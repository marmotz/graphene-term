<!-- backlog-sync 2026-12-02T10:37Z — GENERATED, do not hand-edit. Regenerate: skill backlog-sync -->

# Backlog

## Changesets for release tracking  ·  [overview](features/changesets/overview.md)

_tâches créées, voir [technical.md](features/changesets/technical.md)_ — 0/4 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#314](https://github.com/marmotz/graphene-term/issues/314) | feat(release): add the changeset script with the add and check commands | — |
| [ ]  | [#315](https://github.com/marmotz/graphene-term/issues/315) | feat(release): prepare the version and the changelog from the changesets | #314 |
| [ ]  | [#316](https://github.com/marmotz/graphene-term/issues/316) | ci(release): publish the release notes from the changelog | #315 |
| [ ]  | [#317](https://github.com/marmotz/graphene-term/issues/317) | ci: require a changeset in pull requests | #316 |

## ime-input

4/5 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#173](https://github.com/marmotz/graphene-term/issues/173) | [Docs] Documenter la saisie IME et vérifier les plateformes | #171, #172 |
| [x]  | [#169](https://github.com/marmotz/graphene-term/issues/169) | [Config] Option [keyboard] ime | — |
| [x]  | [#170](https://github.com/marmotz/graphene-term/issues/170) | [Saisie] Activation de l'IME, état de composition et texte validé | #169 |
| [x]  | [#171](https://github.com/marmotz/graphene-term/issues/171) | [Rendu] Affichage de la composition au curseur et fenêtre de suggestions | #170 |
| [x]  | [#172](https://github.com/marmotz/graphene-term/issues/172) | [Palette] Saisie IME dans la palette de commandes | #171 |

## Bugs

### Glob imports hide the dependencies of the `app` submodules  ·  [overview](bugs/app-glob-imports/overview.md)

_tâches créées — voir [technical.md](bugs/app-glob-imports/technical.md)_ — 0/4 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#295](https://github.com/marmotz/graphene-term/issues/295) | refactor(app): replace the glob imports of the app submodules with explicit imports | #292 |
| [ ]  | [#296](https://github.com/marmotz/graphene-term/issues/296) | refactor(config, kitty): replace the glob imports of config, config_edit and kitty with explicit imports | #292 |
| [ ]  | [#297](https://github.com/marmotz/graphene-term/issues/297) | refactor(settings, mux): replace the remaining glob imports of settings and mux with explicit imports | #292 |
| [ ]  | [#298](https://github.com/marmotz/graphene-term/issues/298) | chore(lints): enable clippy::wildcard_imports and document explicit imports | #295, #296, #297 |

### No crate-level lint configuration  ·  [overview](bugs/cargo-lints-section/overview.md)

_tâches créées, voir [technical.md](bugs/cargo-lints-section/technical.md)_ — 0/1 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#299](https://github.com/marmotz/graphene-term/issues/299) | chore(lints): declare the lint policy in Cargo.toml | #292 |

### GitHub Actions referenced by mutable tags  ·  [overview](bugs/ci-actions-pinned-by-sha/overview.md)

_tâches créées, voir [technical.md](bugs/ci-actions-pinned-by-sha/technical.md)_ — 0/2 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#289](https://github.com/marmotz/graphene-term/issues/289) | ci: pin GitHub Actions by commit SHA and guard it with a test | — |
| [ ]  | [#290](https://github.com/marmotz/graphene-term/issues/290) | ci: keep pinned GitHub Actions up to date with Dependabot | #289 |

### No dependency vulnerability or license audit in CI  ·  [overview](bugs/ci-dependency-audit/overview.md)

_tâches créées — voir [technical.md](bugs/ci-dependency-audit/technical.md)_ — 0/2 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#300](https://github.com/marmotz/graphene-term/issues/300) | ci: add the cargo-deny configuration for the dependency audit | — |
| [ ]  | [#301](https://github.com/marmotz/graphene-term/issues/301) | ci: run the dependency audit in CI with a weekly issue on failure | #300 |

### Duplicated and inconsistent private directory logic  ·  [overview](bugs/duplicated-private-dir-logic/overview.md)

_tâches créées — voir [technical.md](bugs/duplicated-private-dir-logic/technical.md)_ — 0/2 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#291](https://github.com/marmotz/graphene-term/issues/291) | Private dir: one strict rule and one runtime folder computation | — |
| [ ]  | [#293](https://github.com/marmotz/graphene-term/issues/293) | Private dir: name the refused runtime folder in the local programs banner | #291 |

### Flat module layout of the crate root  ·  [overview](bugs/flat-module-layout/overview.md)

_tâches créées — voir [technical.md](bugs/flat-module-layout/technical.md)_ — 0/2 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#292](https://github.com/marmotz/graphene-term/issues/292) | refactor: group the crate root modules into families | #302 |
| [ ]  | [#294](https://github.com/marmotz/graphene-term/issues/294) | docs(dev): document the module families | #292 |

### Quadratic cost of the mux frame decoder on many buffered frames  ·  [overview](bugs/mux-frame-decoder-quadratic-drain/overview.md)

_tâches créées — voir [technical.md](bugs/mux-frame-decoder-quadratic-drain/technical.md)_ — 0/2 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#304](https://github.com/marmotz/graphene-term/issues/304) | perf(mux): decode frames in linear time and release the memory of big ones | — |
| [ ]  | [#305](https://github.com/marmotz/graphene-term/issues/305) | fix(mux): bound what the server reads from a window per turn | — |

### No rate limit on desktop notifications  ·  [overview](bugs/notification-rate-limit/overview.md)

_tâches créées — voir [technical.md](bugs/notification-rate-limit/technical.md)_ — 0/3 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#309](https://github.com/marmotz/graphene-term/issues/309) | refactor(config): support nested tables in config.toml completion and pruning | — |
| [ ]  | [#310](https://github.com/marmotz/graphene-term/issues/310) | fix(notifications): limit the rate of notifications, badge updates and attention requests | #309 |
| [ ]  | [#311](https://github.com/marmotz/graphene-term/issues/311) | feat(settings): edit the notification rate limit in the settings window | #310 |

### Commented-out AUR publishing block in the release workflow  ·  [overview](bugs/release-workflow-commented-aur-block/overview.md)

_tâches créées, voir [technical.md](bugs/release-workflow-commented-aur-block/technical.md)_ — 0/1 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#303](https://github.com/marmotz/graphene-term/issues/303) | ci: remove the commented-out AUR publishing step from the release workflow | — |

### Errors silently ignored with `let _ =`  ·  [overview](bugs/silently-ignored-errors/overview.md)

_tâches créées, voir [technical.md](bugs/silently-ignored-errors/technical.md)_ — 0/3 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#306](https://github.com/marmotz/graphene-term/issues/306) | fix(clipboard): log the clipboard failures of OSC 52 and paste | #292 |
| [ ]  | [#307](https://github.com/marmotz/graphene-term/issues/307) | fix: log the errors dropped by let _ and .ok() | #292 |
| [ ]  | [#308](https://github.com/marmotz/graphene-term/issues/308) | chore(lints): enable clippy::let_underscore_must_use and justify the ignored results | #306, #307 |

### Stale `allow(dead_code)` attributes after the context menu integration  ·  [overview](bugs/stale-dead-code-allows/overview.md)

_tâches créées — voir [technical.md](bugs/stale-dead-code-allows/technical.md)_ — 0/1 tasks done

| Done | Issue | Title | Blocked by |
|------|-------|-------|------------|
| [ ]  | [#302](https://github.com/marmotz/graphene-term/issues/302) | refactor: remove stale allow(dead_code) attributes and the dead code they hide | — |
