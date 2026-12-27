# Découper les gros blocs du code

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Refactoring interne, sans effet visible.

- `struct Session` (`src/app/mod.rs`) a 108 champs, avec des `impl` dans 32 fichiers.
- `src/i18n.rs` fait 3 944 lignes, dont un `match` de plus de 700 lignes.
- `draw` (`src/app/redraw.rs`) fait plus de 500 lignes.
- `create_session` et `run_app` (`src/app/application.rs`) enchaînent leurs étapes sans
  les nommer.
- La recherche et le filtre traitent les touches presque à l'identique
  (`src/app/keyboard.rs`).
- La table des touches A à Z existe en double (`src/input/keybindings.rs`,
  `src/input/keyboard_protocol.rs`).
- `docs/dev/architecture.md` fait 2 872 lignes.
- 51 fonctions dépassent 100 lignes.

## Objectif

Pouvoir modifier une partie de l'application en ne lisant qu'elle.

## Décisions actées

Périmètre complet, un ticket par bloc, livrable indépendamment :

- **`Session`** : des sous-états avec leurs méthodes (survol, hints, bannières, tmux,
  assistant), un ticket par sous-état.
- **`i18n`** : un module par domaine (réglages, erreurs, assistant, dates et nombres), et
  un mécanisme qui relie chaque variante à son identifiant.
- **`draw`** : séparer collecte, capture des panneaux, interface et envoi au GPU.
- **`create_session` et `run_app`** : des étapes nommées.
- Une fonction commune pour la recherche et le filtre, une seule table des touches.
- **`architecture.md`** : une page par sous-système et un index.
- **Garde-fou** : lint `clippy::too_many_lines`, avec un `expect` motivé sur les
  fonctions existantes. Pas de limite de taille des fichiers.

## Ordre des features

À faire avant les autres features du backlog : elles touchent ces mêmes fichiers et
partiront d'un code déjà découpé. Ce n'est pas une dépendance stricte.
