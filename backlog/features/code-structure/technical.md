# Conception technique : découper les gros blocs du code

Voir [overview.md](overview.md). Aucun changement visible : chaque PR porte un changeset
`--type none`, ne change aucun identifiant de `i18n/*.ftl` et ne touche pas aux guides
utilisateur. Les numéros de ligne sont ceux de `53999cc5`.

## 1. Lint `too_many_lines` (en premier)

- `Cargo.toml`, `[lints.clippy]` : `too_many_lines = "warn"`, seuil par défaut (100).
- 57 fonctions dépassent le seuil, dont 12 dans les tests.
- Chacune reçoit `#[expect(clippy::too_many_lines, reason = "...")]`, tests compris.
- `expect` et non `allow` : quand un ticket suivant raccourcit une fonction, le compilateur
  signale l'attribut devenu inutile.

## 2. `Session` : un ticket par sous-état

`Session` (`src/app/mod.rs:255`) a une centaine de champs.

Règle : le sous-état devient un champ de `Session`. Les méthodes qui ne lisent que lui
passent sur son `impl`. Celles qui touchent aussi `workspace`, `window` ou `overlay`
restent des `impl Session`, dans le module du sous-état. Pas de trait ni de contexte
passé en paramètre : ce serait plus d'indirection pour le même couplage.

| Sous-état (module)                     | Champs                                                                                                                                                      |
|----------------------------------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `Hover` (`app/hover.rs`)               | `hovered_cell`, `hovered_card`, `hovered_link`, `path_hover`, `hovered_button`, `slow_view_hovered`, `tooltip_hidden`, `pointer`                              |
| `HintState` (`app/hints.rs`)           | `hints`, `hint_entries`, `hint_lookup`, `hint_menu`, `hint_help_since`, `hint_help_fading`                                                                    |
| `Banners` (`app/banners.rs`, nouveau)  | `config_banner`, `refused_text`, `ssh_unsupported`, `tmux_too_old`, `local_banner`, `runtime_refusal`, `restart_banner`, `update`, `ignored_tag`               |
| `TmuxUi` (`app/tmux.rs`)               | `tmux_cards_drawn`, `hovered_tmux_tab`                                                                                                                       |
| `AssistantUi` (existe déjà)            | `hovered_assistant`, plus les méthodes d'`assistant_panel.rs:110` qui ne lisent que `self.assistant`                                                          |

- `mouse_position`, `drag`, `lookup` et `links` restent dans `Session` : plusieurs
  sous-systèmes les lisent.
- `TmuxUi` reste petit : `tmux.rs` et `tmux_actions.rs` travaillent surtout sur
  `workspace`.
- Les tests qui construisent ou lisent ces champs suivent le déplacement.

## 3. `i18n` : sous-énumérations

État : `Msg` (`src/i18n.rs:1168`) est plate, `fluent` (`:2336`, 761 lignes) relie chaque
variante à son identifiant. Le test tient à la main `variant_index`, `VARIANT_COUNT` et
`all_messages` (`src/i18n/tests.rs:19`, `:432`, `:797`). Environ 97 fichiers utilisent
`Msg`.

Retenu : `Msg::Assistant(AssistantMsg::Explain)`, sur le modèle de `ConfigMsg` et
`LayoutMsg`, avec une `macro_rules` maison qui déclare la variante et son identifiant au
même endroit.

```rust
messages! {
    pub enum AssistantMsg {
        Explain => "assistant-explain",
        SendClear { number: usize } => "assistant-send-clear",
    }
}
```

La macro produit l'énumération et `fn fluent(&self, args)`. Les champs nommés deviennent
des arguments Fluent du même nom. Les cas calculés (`assistant_error`, `ai_key`) restent
des variantes qui délèguent à une fonction.

Écartés : garder `Msg` plate et découper seulement `fluent` (l'énumération reste en un
bloc) ; un `derive` (demande une crate proc-macro pour le même résultat).

Modules sous `src/i18n/` : `assistant`, `settings`, `errors`, `actions` (actions, menus,
palette), `terminal` (bannières, panneaux, blocs, tmux), `format` (nombres et dates).
`i18n.rs` garde `Lang`, les bundles, `UiText` et `text`. Les tests se répartissent dans
`src/i18n/<module>/tests.rs`.

Tickets : la macro avec `assistant`, puis un par module.

## 4. `draw` (`src/app/redraw.rs:202`, 532 lignes)

Quatre étapes nommées, `draw` ne fait plus que les enchaîner :

1. Collecte des boîtes et bannières (`:203` à `:236`).
2. Capture des panneaux (`:237` à `:504`) : disposition, barres de recherche, polices,
   panneaux.
3. Interface (`:505` à `:615`) : `chrome::scene::build` et ses ajouts.
4. egui puis envoi au GPU (`:616` à la fin).

Les valeurs passent d'une étape à l'autre par des structures locales au module. Les
panneaux empruntent `workspace` : l'étape 2 rend une valeur liée à cet emprunt, et les
champs « dessinés » (`tip_drawn`, `toast_drawn`, `tmux_cards_drawn`) s'écrivent après.
Les étapes vont dans `app/redraw/`.

## 5. `create_session` et `run_app`

- `create_session` (`src/app/application.rs:264`, 287 lignes) : attributs de la fenêtre,
  création et réglages de la fenêtre, GPU et premier panneau, moteur de rendu et effets,
  construction de `Session`, restauration ou ouverture.
- `run_app` (`:1567`, 142 lignes) : configuration et nouveautés, hôte et rattachement,
  session enregistrée, construction d'`App` et boucle.

À faire après le §2 : les sous-états raccourcissent le littéral `Session`.

## 6. Recherche, filtre et table des touches

- `search_key` et `filter_key` (`src/app/keyboard.rs:599`) répètent la résolution du
  raccourci, le lancement d'un `launch`, le `BarContext` et l'application d'une
  `FieldOp` avec collage et copie. Deux méthodes communes : `resolve_bar_key` (rend
  `None` si un `launch` a été lancé) et `apply_field_op`. Les deux `match` finaux restent
  distincts, leurs effets diffèrent.
- `physical_letter` (`src/input/keybindings.rs`) et le début de `base_layout_char`
  (`src/input/keyboard_protocol.rs`) sont la même table. Une seule `physical_letter` dans
  `src/input/physical_keys.rs` ; `base_layout_char` l'appelle puis traite le reste.

## 7. `docs/dev/architecture.md`

`architecture.md` devient l'index (introduction, **Stack**, liens). Pages dans
`docs/dev/architecture/` :

| Page                  | Sections actuelles                                                              |
|-----------------------|---------------------------------------------------------------------------------|
| `modules.md`          | Modules                                                                          |
| `session.md`          | Session and panes, Layouts, Appearance per pane, Tab rename, Window startup      |
| `ui.md`               | Context menus, Command palette, Settings tab, Help panel                         |
| `threads.md`          | Threads                                                                          |
| `command-blocks.md`   | Command blocks                                                                   |
| `rendering.md`        | Rendering pipeline                                                               |
| `input.md`            | Input                                                                            |
| `multiplexing.md`     | Multiplexing protocol                                                            |

À mettre à jour : la règle **Modules** d'`AGENTS.md`, les liens `#glyphs` de
`docs/dev/decisions.md`, `docs/dev/README.md`, et les `technical.md` du backlog qui
citent une section.

## Ordre

1. §1 (lint).
2. §7 (documentation) : les tickets suivants mettent à jour de petites pages.
3. §6, puis §2 (un par sous-état), puis §4 et §5.
4. §3 en dernier : il touche le plus de fichiers.

Deux tickets du code ne se font pas en parallèle : ils modifient les mêmes fichiers.

## Découpage en tâches d'implémentation

- [#605](https://github.com/marmotz/graphene-term/issues/605) build: enable the clippy too_many_lines lint
- [#606](https://github.com/marmotz/graphene-term/issues/606) docs: split the architecture page by subsystem
- [#607](https://github.com/marmotz/graphene-term/issues/607) refactor: share the search and filter key handling
- [#608](https://github.com/marmotz/graphene-term/issues/608) refactor: keep a single physical letter key table
- [#609](https://github.com/marmotz/graphene-term/issues/609) refactor: group the Hover state of Session
- [#610](https://github.com/marmotz/graphene-term/issues/610) refactor: group the HintState state of Session
- [#611](https://github.com/marmotz/graphene-term/issues/611) refactor: group the Banners state of Session
- [#612](https://github.com/marmotz/graphene-term/issues/612) refactor: group the TmuxUi state of Session
- [#613](https://github.com/marmotz/graphene-term/issues/613) refactor: move the assistant state and methods into AssistantUi
- [#614](https://github.com/marmotz/graphene-term/issues/614) refactor: split the window draw into named steps
- [#615](https://github.com/marmotz/graphene-term/issues/615) refactor: split create_session and run_app into named steps
- [#616](https://github.com/marmotz/graphene-term/issues/616) refactor: add the messages! macro and move the assistant messages
- [#617](https://github.com/marmotz/graphene-term/issues/617) refactor: split the settings messages into their own i18n module
- [#618](https://github.com/marmotz/graphene-term/issues/618) refactor: split the errors messages into their own i18n module
- [#619](https://github.com/marmotz/graphene-term/issues/619) refactor: split the actions messages into their own i18n module
- [#620](https://github.com/marmotz/graphene-term/issues/620) refactor: split the terminal messages into their own i18n module
- [#621](https://github.com/marmotz/graphene-term/issues/621) refactor: move number and date formatting into i18n::format
