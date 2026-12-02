# Glob imports hide the dependencies of the `app` submodules

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

17 sous-modules de `src/app/` commencent par `use super::*;` et reposent sur les imports
rassemblés dans `src/app/mod.rs` (419 lignes, en grande partie des `use`). Les
dépendances réelles de chaque fichier sont invisibles, les imports inutilisés ne sont
plus signalés et le découpage de gros fichiers comme `src/app/application.rs` en devient
plus risqué.

Le même schéma existe hors de `app` : 13 autres fichiers de `src/` (`config/`,
`config_edit/`, `graphics/kitty/`, `settings/view/`) importent `super::*` en dehors de
leurs tests, et `src/app/mod.rs` réexporte `application` par `pub use
self::application::*`.

## Objectif

Que chaque module de `src/` déclare explicitement ce qu'il utilise, que chaque `mod.rs`
ne garde que ce qui lui est propre, et que les imports globaux ne puissent pas revenir.

## Décisions actées

- **Périmètre** : tout `src/`, pas seulement `src/app/` (30 fichiers au total).
- **Tests** : `use super::*;` reste permis dans les modules de test.
- **Réexportations** : toutes les réexportations globales (`pub use self::x::*`, dont
  `pub use self::application::*` et `mux_protocol` dans `lib.rs`) deviennent des
  listes explicites, pour que l'API de chaque module se lise dans son parent.
- **Garde-fou** : le lint clippy `wildcard_imports` est activé dans `Cargo.toml` au
  niveau `warn`, comme les lints de `cargo-lints-section` ; la CI (`-D warnings`) échoue
  si un import global réapparaît hors tests.
- **Livraison** : une seule PR, changement mécanique sans modification de comportement.

## Ordre des bugs

- **Dépend de [flat-module-layout](../flat-module-layout/overview.md)** : les imports
  explicites s'écrivent après le regroupement des modules, avec les chemins définitifs.
- **Recoupe [cargo-lints-section](../cargo-lints-section/overview.md)** : les deux
  ajoutent des lints à la section `[lints]` de `Cargo.toml`, sans ordre imposé.
