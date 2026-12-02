# No crate-level lint configuration : conception technique

Voir [overview.md](overview.md) pour les décisions produit.

## État actuel

- [`Cargo.toml`](../../../Cargo.toml) n'a pas de section `[lints]`.
- [`clippy.toml`](../../../clippy.toml) ne contient que les `disallowed-methods` de la
  fenêtre Settings.
- La CI lance `cargo clippy --all-targets --locked -- -D warnings` dans les jobs
  `check-linux` et `check-macos` ([`.github/workflows/ci.yml`](../../../.github/workflows/ci.yml)).
  Le job macOS est le seul à voir les branches `cfg(target_os = "macos")`.
- Toolchain `stable` (rustc 1.99), édition 2024 : `#[expect(..., reason = "...")]`
  (1.81) et `<[T]>::as_chunks` (1.88) sont disponibles.

## Mesure (Linux, commit `de72218`)

`cargo clippy --all-targets` avec les 9 lints retenus en `-W` et les exemptions de tests
de `clippy.toml` (voir plus bas) : **137 avertissements**.

| Où | Nombre | Lints |
|---|---|---|
| `src/` + `build.rs` (production) | 55 | 38 `expect_used`/`unwrap_used`, 13 `print_*`, 4 `undocumented_unsafe_blocks` |
| `tests/*.rs`, `benches/render.rs` (helpers hors `#[test]`) | 82 | `unwrap_used`, `expect_used`, `print_*` |

Sans les exemptions de tests : 1440. `dbg_macro`, `todo`, `unimplemented`,
`unsafe_op_in_unsafe_fn` : 0 occurrence. Les modules macOS n'ont pas pu être mesurés
(la compilation croisée de `ring` échoue) : lecture manuelle, aucun `unwrap`/`expect`/
`print`, 11 blocs `unsafe` sur 14 précédés d'un `SAFETY` ; le job CI macOS tranchera.

## Conception

### 1. Section `[lints]` de `Cargo.toml`

```toml
[lints.rust]
unsafe_op_in_unsafe_fn = "warn"

[lints.clippy]
undocumented_unsafe_blocks = "warn"
dbg_macro = "warn"
todo = "warn"
unimplemented = "warn"
print_stdout = "warn"
print_stderr = "warn"
unwrap_used = "warn"
expect_used = "warn"
```

S'applique à toutes les cibles du paquet (lib, bin, `build.rs`, tests, benches). Le
`-D warnings` de la CI reste inchangé : il rend ces `warn` bloquants.

### 2. Exemption des tests

- `clippy.toml` : `allow-unwrap-in-tests`, `allow-expect-in-tests`,
  `allow-print-in-tests`, `allow-dbg-in-tests` à `true`. Couvre les fonctions `#[test]`
  et les modules `#[cfg(test)]`.
- Ces options ne couvrent pas les helpers des crates d'intégration. Chaque fichier
  `tests/*.rs` et `benches/render.rs` porte en tête
  `#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, clippy::print_stderr)]`
  (`allow` et non `expect` : tous les fichiers n'utilisent pas tous les lints).

Alternative écartée : réécrire les 82 helpers. Contraire à la décision « tests
exemptés ».

### 3. Blocs `unsafe` sans `SAFETY`

- [`src/mux/server/pty.rs:243`](../../../src/mux/server/pty.rs), `:257`, `:267` : le
  second `fcntl` (dans la condition `||`) n'a pas son propre commentaire. Scinder en deux
  instructions, chacune précédée de son `// SAFETY:`.
- [`src/terminal.rs:673`](../../../src/terminal.rs) : le `SAFETY` précède la closure et
  non le bloc. Le déplacer juste au-dessus de `unsafe { CStr::from_ptr(ptr) }`.

### 4. Sorties CLI : module dédié

Nouveau module `src/cli_output.rs`, seul autorisé à écrire sur stdout/stderr :

```rust
#![expect(clippy::print_stdout, clippy::print_stderr, reason = "command-line output")]

pub fn print(args: fmt::Arguments<'_>)   // print!, + flush pour les invites
pub fn println(args: fmt::Arguments<'_>) // println!
pub fn eprintln(args: fmt::Arguments<'_>) // eprintln!
```

Exposé par `lib.rs` (`pub mod cli_output`) pour que le binaire l'utilise. Appels
remplacés :
- [`src/main.rs`](../../../src/main.rs) : 5 (`--help`, `--version`, erreurs).
- [`src/config_edit/prune.rs`](../../../src/config_edit/prune.rs) `prune_config` : 8
  (dialogue de `--prune-config` ; le `flush` de l'invite passe dans `print`).

Alternative écartée : `#[expect]` sur `main()` et `prune_config()` (choix utilisateur
pour un point de sortie unique).

### 5. `expect`/`unwrap` de production

Règle : réécrire sans panique quand un idiome simple existe, sinon
`#[expect(clippy::expect_used, reason = "...")]` sur l'instruction (ou la plus petite
fonction englobante), la raison reprenant l'invariant.

| Site | Traitement |
|---|---|
| `graphics/sixel.rs:65`, `:131` (`last_mut` d'un vecteur non vide) | `if let Some(last)` |
| `mux/protocol.rs:340`, `:373` (`try_into` de 4 octets) | `first_chunk::<4>()` |
| `mux/protocol.rs:515` (champs de 8 octets) | `as_chunks::<8>()` |
| `renderer/atlas.rs:97`, `timeline.rs:524` (élément juste poussé) | garder l'indice avant `push` |
| `search.rs:238`, `mux/server/registry.rs:135/161/174` (vérifié plus haut) | `let ... else` sur le même test, si le flux le permet ; sinon `#[expect]` |
| `i18n.rs:743-874` (7, données ICU/Fluent embarquées), `keybindings.rs:360`, `theme.rs:347/499`, `update/mod.rs:67/164`, `shell_integration.rs:189` (constantes du binaire) | `#[expect]` : couvertes par les tests existants qui chargent chaque langue, thème et raccourci |
| `mux/protocol.rs:310/489`, `mux/layout.rs:50` (sérialisation de types maîtrisés), `mux/server/tray/linux.rs:422/472`, `pty.rs:497`, `atomic_file.rs:47`, `config_edit/mod.rs:166/231`, `config_edit/prune.rs:168`, `app/overlays.rs:548`, `view.rs:391` | `#[expect]` |
| `build.rs:24`, `:30` | `#[expect]` : un script de build signale ses erreurs en paniquant |

Le tableau est un point de départ : l'implémentation peut basculer un site d'une colonne
à l'autre, la CI (Linux et macOS) faisant foi.

### 6. Documentation

Pas de changement visible pour l'utilisateur : ni `docs/en/`, `docs/fr/`, ni README.

- [`docs/dev/decisions.md`](../../../docs/dev/decisions.md), section **Stack** : nouvelle
  entrée « Lint policy in `Cargo.toml` » (lints retenus, `warn` + `-D warnings` en CI,
  exemption des tests, module `cli_output`, règle `#[expect]` avec raison).
- [`docs/dev/development.md`](../../../docs/dev/development.md) et
  [`CONTRIBUTING.md`](../../../CONTRIBUTING.md) : une ligne indiquant que les lints sont
  déclarés dans `Cargo.toml` (les commandes restent les mêmes).

## Conséquences

- Tout futur `unwrap`/`expect`/`println!` de production ou bloc `unsafe` sans `SAFETY`
  fait échouer la CI.
- `cargo clippy` en local affiche désormais ces avertissements sans `-D warnings`.
- Les `#[allow(...)]` existants (`dead_code`, etc.) ne sont pas touchés.

## Tests

- `tests/ci_workflow.rs` ne vérifie pas la commande clippy : rien à adapter.
- Tests unitaires de `cli_output` impossibles sans capturer stdout ; la non-régression
  vient de `tests/config_prune_command.rs` (sortie de `--prune-config`) et
  `tests/version.rs` (`--version`), à relancer.
- Validation finale : `cargo clippy --all-targets --locked -- -D warnings` et
  `cargo test --locked` verts sur Linux, puis jobs CI macOS verts.

## Découpage en tâches d'implémentation

1. Déclarer la politique de lints dans `Cargo.toml` et mettre le code en conformité
   (§1 à §6), après #292 :
   [#299](https://github.com/marmotz/graphene-term/issues/299)
