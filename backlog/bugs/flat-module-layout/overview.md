# Flat module layout of the crate root

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

`src/lib.rs` déclare une soixantaine de modules au même niveau. Plusieurs forment des
familles naturelles mais restent éparpillés, par exemple :

- recherche et sélection : `selection`, `timeline_selection`, `search`, `pane_search` ;
- saisie : `input`, `input_editor`, `keyboard_protocol`, `ime`, `mouse`.

Cette organisation à plat rend la navigation et la compréhension des responsabilités
plus difficiles à mesure que le projet grandit.

## Objectif

Regrouper les modules apparentés dans des sous-modules cohérents, sans changer le
comportement, et mettre à jour `docs/dev/` en conséquence.

## Décisions actées

- **Aucun changement de comportement** : déplacements et renommages de chemins
  uniquement.
- **Périmètre** : les fichiers `.rs` à plat de la racine de `src/`, plus les dossiers
  existants qui appartiennent à la même famille (ex. `config` + `config_edit`,
  `renderer` + `graphics` + `chrome`).
- **Profondeur libre** : un seul niveau par défaut, sous-familles permises quand une
  famille grossit.
- **Carte des familles** (frontières fines ajustables dans `technical.md`) :

  | Famille    | Modules                                                                    |
  |------------|----------------------------------------------------------------------------|
  | `input`    | input, input_editor, keyboard_protocol, keybindings, ime, mouse            |
  | `search`   | search, pane_search, selection, timeline_selection                         |
  | `timeline` | timeline, view, block_actions, fold_animation, signals, shell_integration  |
  | `terminal` | terminal, pty, pane, process, progress, links, layout                      |
  | `theme`    | theme, theme_edit, palette, appearance                                     |
  | `config`   | config, config_edit, watcher                                               |
  | `renderer` | renderer, frame, frame_cache, cursor_blink, banner, chrome, graphics       |
  | `platform` | x11_window, opener, atomic_file, taskbar, hotkey, clipboard, notifications |
  | `state`    | session, window_state                                                      |

  Restent à la racine : `app`, `mux`, `settings`, `workspace`, `quick_terminal`,
  `update`, `i18n`, `easter_eggs`, `perf`, `build_version`.
- **Livraison en une seule PR**, pour ne jamais avoir d'état intermédiaire à moitié
  rangé.
- **Règle durable** : la carte des familles est documentée dans
  `docs/dev/architecture.md`, et une règle courte dans `AGENTS.md` impose que tout
  nouveau module rejoigne une famille plutôt que la racine.

## Ordre des bugs

- **Avant [app-glob-imports](../app-glob-imports/overview.md)** : ce bug-là remplace les
  imports globaux par des imports explicites une fois les modules regroupés ici.
- **Avant [cargo-lints-section](../cargo-lints-section/overview.md)** : la mise en
  conformité aux lints touche les fichiers déplacés ici.
- **Après [stale-dead-code-allows](../stale-dead-code-allows/overview.md)** : ce
  nettoyage retire du code mort dans des fichiers déplacés ici.
- **Avant [silently-ignored-errors](../silently-ignored-errors/overview.md)** : la revue
  des erreurs ignorées touche une partie des fichiers déplacés ici.
