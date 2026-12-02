# No crate-level lint configuration

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

`Cargo.toml` n'a pas de section `[lints]`. Les règles reposent uniquement sur
`cargo clippy -- -D warnings` en CI. Le code utilise `unsafe` dans une quinzaine de
fichiers (FFI libc, objc2, mmap), documenté par des commentaires `SAFETY`, mais rien ne
garantit que tout nouveau bloc `unsafe` en aura un.

## Objectif

Déclarer les règles de lint dans `Cargo.toml`, en particulier
`unsafe_op_in_unsafe_fn` et `clippy::undocumented_unsafe_blocks`, pour qu'elles
s'appliquent partout, en local comme en CI.

## Décisions actées

- **Périmètre** : lints `unsafe` + un jeu d'hygiène, pas de groupe `pedantic` ni de
  lints de cast.
  - Unsafe : `unsafe_op_in_unsafe_fn` (explicité, déjà actif en édition 2024) et
    `clippy::undocumented_unsafe_blocks`.
  - Hygiène : `clippy::dbg_macro`, `clippy::todo`, `clippy::unimplemented`,
    `clippy::print_stdout`, `clippy::print_stderr`, `clippy::unwrap_used`,
    `clippy::expect_used`.
- **Niveau** : `warn` dans `Cargo.toml` ; la CI garde `-D warnings`, donc tout warning
  y reste bloquant. En local, avertissement sans blocage.
- **Tests** : `unwrap`/`expect` restent autorisés dans le code de test.
- **Code existant** : tout le code de production est mis en conformité dans ce bug
  (propagation d'erreur ou `log` à la place de `unwrap`/`expect`/`println!`). Les
  exceptions légitimes (sortie CLI de `main.rs`, invariants prouvés) sont gardées
  localement avec une justification écrite. La CI est verte à la fin.
- **Hors périmètre** : les `#[allow(...)]` existants (`dead_code`,
  `useless_conversion`, `too_many_arguments`).

## Ordre des bugs

- **Recoupe [app-glob-imports](../app-glob-imports/overview.md)** : il ajoute aussi un
  lint (`clippy::wildcard_imports`, niveau `warn`) à la section `[lints]` de
  `Cargo.toml`. Pas d'ordre imposé : le premier crée la section.

## Ordre des bugs

- **Après [flat-module-layout](../flat-module-layout/overview.md)** : la réorganisation
  des modules racine déplace la plupart des fichiers à corriger ici.
- **Recoupe [silently-ignored-errors](../silently-ignored-errors/overview.md)** : il
  ajoute `clippy::let_underscore_must_use` à la même section `[lints]`. Pas d'ordre
  imposé : le premier crée la section.
