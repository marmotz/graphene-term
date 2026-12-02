# Glob imports : conception technique

Voir [overview.md](overview.md) pour le contexte et les décisions produit.

## Ordre avec les autres bugs

- **Dépend de [flat-module-layout](../flat-module-layout/technical.md)** (#292) : ce bug
  passe après le regroupement des modules, pour écrire les imports explicites une seule
  fois avec les chemins définitifs. Les chemins de ce document sont ceux d'avant #292 ;
  après lui, `config_edit/` devient `config/edit/` et `graphics/kitty/` devient
  `renderer/graphics/kitty/` (`app`, `mux`, `settings` restent à la racine). Le relevé
  du lint est à refaire au début de l'implémentation.
- **Recoupe [cargo-lints-section](../cargo-lints-section/overview.md)** : les deux bugs
  écrivent dans la section `[lints]` de `Cargo.toml`. Pas d'ordre imposé : le premier à
  passer crée la section, le second y ajoute ses clés, au même niveau `warn`.

## État actuel (relevé du 2026-12-01, `develop` à `de72218`)

Relevé obtenu avec `cargo clippy --all-targets -- -W clippy::wildcard_imports` (Linux).

### Imports globaux signalés par le lint (31)

| Parent qui sert de « hub » | Sous-modules en `use super::*;` |
|---|---|
| [src/app/mod.rs](../../../src/app/mod.rs) (419 lignes, 71 `use`) | `application`, `attach`, `copy_paste`, `geometry`, `hotkey`, `hover`, `keyboard`, `notices`, `overlays`, `pane_drag`, `panes`, `pointer`, `quick`, `redraw`, `refresh`, `settings_tab`, `terminal_events` (17) |
| [src/config/mod.rs](../../../src/config/mod.rs) | `error`, `files`, `paths`, `reader`, `values` (5) |
| [src/config_edit/mod.rs](../../../src/config_edit/mod.rs) | `completion`, `migration`, `prune` (3) |
| [src/graphics/kitty/mod.rs](../../../src/graphics/kitty/mod.rs) | `command`, `decode` (2) |
| [src/settings/view/mod.rs](../../../src/settings/view/mod.rs) | `shortcuts`, `theme_editor` (2) |
| [src/mux/client.rs](../../../src/mux/client.rs) | module `pub mod testing` (l. 1451), hors `#[cfg(test)]` donc signalé |
| [src/mux/protocol.rs](../../../src/mux/protocol.rs) | module `mod json` (l. 393) |

Cas à part : [src/graphics/kitty/media.rs:3](../../../src/graphics/kitty/media.rs) fait
aussi `use super::*;` mais le lint ne le signale pas. Il est traité comme les autres, à la
main.

### Réexportations globales (13), non couvertes par le lint

Le lint ignore les `use` non privés, ce que le relevé confirme : aucune de ces lignes
n'est signalée.

- [src/app/mod.rs:12](../../../src/app/mod.rs) : `pub use self::application::*;`
  (utilisé par [src/lib.rs:63](../../../src/lib.rs) `pub use app::{GridSize, Program};`
  et `app::run`, `app::run_quick` l. 83 et 92).
- [src/config/mod.rs:27-31](../../../src/config/mod.rs) : `error`, `files`, `paths`,
  `values` en `pub use`, `reader` en `pub(crate) use`.
- [src/config_edit/mod.rs:19-21](../../../src/config_edit/mod.rs) : `completion`,
  `migration`, `prune` en `pub(crate) use`.
- [src/graphics/kitty/mod.rs:37-39](../../../src/graphics/kitty/mod.rs) : `command`,
  `decode`, `media` en `pub(super) use`.
- [src/lib.rs:138](../../../src/lib.rs) : `pub use crate::mux::protocol::*;` dans le
  module caché `mux_protocol`, utilisé par [tests/mux_server.rs](../../../tests/mux_server.rs).

### Hors périmètre (laissés tels quels)

- `use super::*;` dans les modules `#[cfg(test)]` : exemptés par le lint.
- `use crate::timeline::testing::*;` dans les tests de
  [src/pane_search.rs:322](../../../src/pane_search.rs) et
  [src/search.rs:542](../../../src/search.rs), `use super::testing::*;` dans
  [src/timeline.rs:816](../../../src/timeline.rs) : modules de test, non signalés.
- Imports de variantes d'enum (`use NamedKey::*;`, `use EditorCommand::*;`,
  `use wgpu::CompositeAlphaMode::*;`, `use Sequence::*;`) : tous dans des fonctions de
  test, non signalés.

## Conception retenue

### 1. Chemins d'origine, pas `super::`

Chaque sous-module importe chaque nom **depuis son chemin d'origine** (`crate::...`,
crate externe, `std::...`). `super::` ne sert qu'aux éléments **définis** dans le parent
(par exemple `Session`, `DEFAULT_TITLE`, `RESIZE_STEP_CELLS`, `earliest` dans
`app/mod.rs`).

Alternative écartée : appliquer telle quelle la suggestion du lint
(`use super::{PhysicalSize, CellSize, ...}`). Elle est `MachineApplicable` (vérifié sur
les 31 cas) et donc applicable par `cargo clippy --fix`, mais elle garde le parent comme
hub : `app/mod.rs` conserverait ses 71 `use` pour les réacheminer, et les dépendances
réelles resteraient cachées derrière `super::`. Cela contredit l'objectif.

Méthode : pour chaque sous-module, partir de la liste du lint (les noms réellement
utilisés), retrouver pour chaque nom la ligne `use` du parent qui l'apporte et copier ce
chemin dans le sous-module. Les noms définis dans le parent restent en `super::`.

### 2. Nettoyage des parents

Une fois les globs retirés, les `use` du parent qui ne servaient qu'aux sous-modules
deviennent inutilisés : `unused_imports` les signale et la CI (`-D warnings`) refuse de
passer tant qu'ils restent. On les retire (suggestion `cargo fix` du compilateur). Chaque
parent ne garde que ce que son propre code utilise.

### 3. Code propre à une plateforme

Le relevé du lint est fait sous Linux : il ne voit pas ce qui ne compile que sous macOS,
et sa liste contient des noms propres à Linux (`GetExtLinux`, `SetExtLinux`,
`LinuxClipboardKind`, importés sous `#[cfg(target_os = "linux")]` dans
[src/app/mod.rs](../../../src/app/mod.rs)). Règle : un import propre à une plateforme
garde dans le sous-module le même `#[cfg(...)]` que dans le parent. Fichiers concernés
par du code `#[cfg(target_os = "macos")]` : `app/application.rs`, `app/copy_paste.rs`,
`app/quick.rs`, `app/refresh.rs`, `config/paths.rs`. Le job `check-macos` de
[.github/workflows/ci.yml](../../../.github/workflows/ci.yml) (clippy + tests sur macOS)
valide ce point.

### 4. Réexportations explicites

Les 13 réexportations globales deviennent des listes explicites, avec la même
visibilité (`pub`, `pub(crate)`, `pub(super)`). Pour chacune, la liste est celle des
éléments du sous-module effectivement utilisés hors de lui ; un élément qui n'est utilisé
par personne hors du sous-module n'est pas réexporté (le compilateur signale la
réexportation inutile). Pour `lib.rs:138`, la liste couvre ce qu'utilise
`tests/mux_server.rs`.

### 5. Garde-fou

Dans [Cargo.toml](../../../Cargo.toml), nouvelle section :

```toml
[lints.clippy]
wildcard_imports = "warn"
```

Elle s'applique à toutes les cibles (lib, bin `graphene`, bench `render`, tests), en
local comme en CI. Le niveau `warn` suit la convention de `cargo-lints-section` : simple
avertissement en local, bloquant en CI qui lance clippy avec `-D warnings`.
Alternatives écartées : `deny` (niveau différent des autres lints de la section),
`#![deny(clippy::wildcard_imports)]` dans
`lib.rs` et `main.rs` (deux endroits, oubli facile pour une nouvelle cible) ou
`-D clippy::wildcard_imports` dans la CI (invisible en local). Le lint ne couvrant pas
les réexportations, leur forme explicite reste une convention, notée dans la
documentation.

## Conséquences vérifiées

- Aucun changement de comportement ni d'API publique : `graphene::{GridSize, Program}`,
  `app::run`, `app::run_quick` et `graphene::mux_protocol::*` gardent les mêmes noms.
- Les tests existants passent sans modification ; aucun test nouveau n'est pertinent
  pour un changement d'imports. Le lint, bloquant en CI, sert de test de non-régression.
- Les modules de test qui font `use super::*;` continuent de voir ce que le module
  testé importe : rien à changer de leur côté, sauf s'ils utilisaient un nom que le
  parent apportait par ricochet ; la compilation des tests (`--all-targets`) le dira.

## Documentation

- [docs/dev/decisions.md](../../../docs/dev/decisions.md) : nouvelle entrée « Explicit
  imports » (imports depuis le chemin d'origine, réexportations explicites, lint
  `wildcard_imports` bloquant en CI et sa limite sur les réexportations).
- Pas de changement visible par l'utilisateur : ni `docs/en`, ni `docs/fr`, ni README.

## Découpage en tâches d'implémentation

Toutes dépendent de #292 (`flat-module-layout`) et se livrent dans une seule PR.

1. [#295](https://github.com/marmotz/graphene-term/issues/295) : imports explicites des
   17 sous-modules de `app`, réexportation de `application`, nettoyage de `app/mod.rs`.
2. [#296](https://github.com/marmotz/graphene-term/issues/296) : idem pour `config`,
   `config_edit` et `graphics/kitty`, avec leurs 11 réexportations.
3. [#297](https://github.com/marmotz/graphene-term/issues/297) : idem pour
   `settings/view`, `mux/client.rs`, `mux/protocol.rs` et `lib.rs` (`mux_protocol`).
4. [#298](https://github.com/marmotz/graphene-term/issues/298) : lint
   `clippy::wildcard_imports` dans `Cargo.toml` et entrée de `docs/dev/decisions.md`
   (dépend de #295, #296, #297).
