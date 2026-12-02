# Flat module layout — conception technique

Voir [overview.md](overview.md) pour le contexte et les décisions produit. Relevés faits
sur `develop` à `de72218`.

## État actuel

- [`src/lib.rs:4-61`](../../../src/lib.rs) déclare 56 modules racine en `mod x;`
  (privés, donc visibles de tout le crate). 39 sont des fichiers à plat, 17 des
  dossiers en `mod.rs`.
- Les modules se référencent par `crate::<module>::…` (environ 600 occurrences, dont
  4 imports groupés `use crate::{atomic_file, config};`, ex. `src/session.rs:19`).
  Aucun ne passe par un chemin relatif à la racine.
- Les façades publiques de `lib.rs` pointent vers les modules internes :
  `pub mod bench` (`src/lib.rs:161-174`, utilisé par `benches/render.rs:37`),
  `pub mod mux_protocol` / `mux_client` (`mux` reste à la racine, pas d'impact).
- `include_str!` relatifs, qui cassent si le fichier descend d'un niveau :
  - `src/theme.rs:30-60` → `../themes/*.toml`
  - `src/shell_integration.rs:38-46` → `../shell-integration/…`
  - `src/i18n.rs:714-764` → `../i18n/*.ftl` (`i18n` reste à la racine, pas d'impact)
  - `src/config/mod.rs:34,40` → `../../config.default.toml` (le dossier reste en place)
- `build.rs:8` fait `include!("src/build_version.rs")` : `build_version` reste à la
  racine.
- La CI lance `cargo clippy --all-targets --locked -- -D warnings`
  (`.github/workflows/ci.yml:39,70`). Le lint `clippy::module_inception` (groupe
  `style`, actif par défaut) refuse un module `terminal::terminal` : c'est une
  contrainte, pas un choix.
- Cibles de log : `env_logger` filtre sur `module_path!()`. Seul `graphene::perf` est
  documenté (`docs/dev/development.md:78,90`) et `perf` reste à la racine.

## Conception retenue

### Arborescence cible

Le module homonyme de sa famille devient le `mod.rs` de la famille (contrainte
`module_inception`). Le préfixe redondant avec la famille est retiré
(`config_edit` → `config::edit`, `theme_edit` → `theme::edit`) ; les autres noms sont
gardés tels quels.

| Avant                           | Après                                   |
|---------------------------------|-----------------------------------------|
| `input.rs`                      | `input/mod.rs`                          |
| `input_editor.rs`               | `input/input_editor.rs`                 |
| `keyboard_protocol.rs`          | `input/keyboard_protocol.rs`            |
| `keybindings.rs`                | `input/keybindings.rs`                  |
| `ime.rs`, `mouse.rs`            | `input/ime.rs`, `input/mouse.rs`        |
| `search.rs`                     | `search/mod.rs`                         |
| `pane_search.rs`                | `search/pane_search.rs`                 |
| `selection.rs`                  | `search/selection.rs`                   |
| `timeline_selection.rs`         | `search/timeline_selection.rs`          |
| `timeline.rs`                   | `timeline/mod.rs`                       |
| `view.rs`, `block_actions.rs`   | `timeline/view.rs`, `timeline/block_actions.rs` |
| `fold_animation.rs`             | `timeline/fold_animation.rs`            |
| `signals.rs`                    | `timeline/signals.rs`                   |
| `shell_integration.rs`          | `timeline/shell_integration.rs`         |
| `terminal.rs`                   | `terminal/mod.rs`                       |
| `pty.rs`, `pane.rs`             | `terminal/pty.rs`, `terminal/pane.rs`   |
| `process.rs`, `progress.rs`     | `terminal/process.rs`, `terminal/progress.rs` |
| `links.rs`, `layout.rs`         | `terminal/links.rs`, `terminal/layout.rs` |
| `theme.rs`                      | `theme/mod.rs`                          |
| `theme_edit.rs`                 | `theme/edit.rs`                         |
| `palette.rs`, `appearance.rs`   | `theme/palette.rs`, `theme/appearance.rs` |
| `config/` (inchangé)            | `config/mod.rs` + sous-modules actuels  |
| `config_edit/`                  | `config/edit/`                          |
| `watcher.rs`                    | `config/watcher.rs`                     |
| `renderer/` (inchangé)          | `renderer/mod.rs` + sous-modules actuels |
| `frame.rs`, `frame_cache.rs`    | `renderer/frame.rs`, `renderer/frame_cache.rs` |
| `cursor_blink.rs`, `banner.rs`  | `renderer/cursor_blink.rs`, `renderer/banner.rs` |
| `chrome/`, `graphics/`          | `renderer/chrome/`, `renderer/graphics/` |
| `x11_window.rs`                 | `platform/x11_window.rs` (garde son `#[cfg(target_os = "linux")]`) |
| `opener.rs`, `atomic_file.rs`   | `platform/opener.rs`, `platform/atomic_file.rs` |
| `taskbar/`, `hotkey/`           | `platform/taskbar/`, `platform/hotkey/` |
| `clipboard/`, `notifications/`  | `platform/clipboard/`, `platform/notifications/` |
| —                               | `platform/mod.rs` (déclarations seules) |
| `session.rs`, `window_state.rs` | `state/session.rs`, `state/window_state.rs` |
| —                               | `state/mod.rs` (déclarations seules)    |

Restent à la racine : `app`, `mux`, `settings`, `workspace`, `quick_terminal`,
`update`, `i18n`, `easter_eggs`, `perf`, `build_version`. `lib.rs` passe de 56 à
19 déclarations.

Pas de collision de noms : `renderer::scene` et `renderer::chrome::scene` existent
déjà dans deux modules distincts, `renderer::progress_bar` et `terminal::progress`
aussi.

### Visibilité

Les familles sont déclarées `mod x;` dans `lib.rs` (comme aujourd'hui). Dans une
famille, un sous-module utilisé hors de la famille est déclaré `pub mod`, les autres
restent `mod` : c'est déjà la convention de `src/renderer/mod.rs:3-14`. La visibilité
effective reste bornée au crate puisque la famille est privée.

### Chemins

Réécriture complète : chaque `crate::pty::X` devient `crate::terminal::pty::X`, sans
re-export de confort. Les imports groupés sont reformés par `cargo fmt`. Les façades
de `lib.rs` (`bench`, `run`, `quick_toggle`, `prune_config`…) gardent leurs noms
publics et ne changent que leurs chemins internes : `benches/` et `tests/` ne bougent
pas.

### Fichiers inclus

Un `../` de plus dans les `include_str!` de `theme/mod.rs` et
`timeline/shell_integration.rs`. Les autres `include_str!`/`include!` restent valides.

### Historique

Déplacements par `git mv`, dans un commit sans autre modification, puis un commit de
réécriture des chemins : `git log --follow` et `git blame` restent utilisables.

## Alternatives écartées

- **Nouvelle famille `render/`** contenant `renderer/` : `render::renderer::…`
  redondant et un niveau de plus. `renderer/` devient la famille.
- **Re-exports `pub(crate) use` à la racine des familles** : chemins courts, mais deux
  chemins pour un même item et une structure invisible dans les imports.
- **Style `foo.rs` + `foo/`** pour les nouveaux dossiers : mélangerait deux conventions
  avec les 20 dossiers `mod.rs` existants.
- **`terminal/terminal.rs`** (module homonyme dans sa famille) : refusé par
  `clippy::module_inception` sous `-D warnings`.
- **Une PR par famille** : écartée par l'overview (état intermédiaire à moitié rangé).

## Conséquences vérifiées

- **Comportement** : inchangé. Seules changent les cibles de log non documentées
  (`graphene::pty` → `graphene::terminal::pty`, etc.) ; `graphene::perf` est conservé.
- **Tests** : les tests unitaires suivent leur fichier ; les filtres `cargo test
  pty::` deviennent `cargo test terminal::pty::`. Les tests d'intégration
  (`tests/*.rs`) et `benches/render.rs` n'utilisent que les façades publiques.
- **Vérification** : `cargo build`, `cargo clippy --all-targets --locked -- -D
  warnings`, `cargo test`, `cargo bench --no-run`, sur Linux ; la CI couvre macOS
  (`x11_window` sous `cfg`).
- **Branches en cours** : une PR unique touche presque tous les fichiers de `src/` ;
  à merger quand peu de branches sont ouvertes.

## Documentation

- `docs/dev/architecture.md` : la section **Modules** (arbre `src/`, l. 50 et
  suivantes) est réécrite par famille ; références `src/timeline.rs` (l. 445),
  `src/pty.rs` (l. 468), `src/watcher.rs` (l. 508), `src/appearance.rs` (l. 522),
  `src/keybindings.rs` (l. 936) mises à jour.
- `docs/dev/decisions.md` : `src/pty.rs` (l. 78), `src/keyboard_protocol.rs`
  (l. 361), `src/input_editor.rs` (l. 408).
- `docs/dev/development.md` : références l. 36-97 (dont `src/config.rs` et
  `src/config_edit.rs`, déjà obsolètes) ; exemple `cargo test <module>::` (l. 116)
  illustré avec un chemin de famille.
- `AGENTS.md` : règle courte « tout nouveau module rejoint une famille listée dans
  `docs/dev/architecture.md`, pas la racine de `src/` ».
- `benches/fixtures/README.md:9-17` : commande d'enregistrement historique sur des
  fichiers déjà disparus (`src/config.rs`), laissée telle quelle car elle décrit
  comment les fixtures ont été produites.
- Aucune page utilisateur (`docs/en`, `docs/fr`, README) n'est concernée.

## Découpage en tâches d'implémentation

Les deux tâches sont livrées dans une seule PR.

1. [#292](https://github.com/marmotz/graphene-term/issues/292) — refactor: group the
   crate root modules into families.
2. [#294](https://github.com/marmotz/graphene-term/issues/294) — docs(dev): document
   the module families (dépend de #292).
