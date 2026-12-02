# Errors silently ignored with `let _ =` : conception technique

Voir [overview.md](overview.md) pour les décisions produit. Relevés faits sur `develop` à
`de72218`. Les chemins sont ceux d'avant
[flat-module-layout](../flat-module-layout/overview.md), qui passe en premier.

## Mesure

`cargo clippy --all-targets -- -W clippy::let_underscore_must_use` :

| Où | Nombre |
|---|---|
| Production, Linux | 34 |
| Production, hors Linux (lecture manuelle : `mux/server/mod.rs:148`, `notifications/macos.rs:331`) | 2 |
| Tests unitaires de `src/` | 40 |
| Tests d'intégration (`tests/*.rs`, 7 fichiers) | 16 |

Les `let _ = variable` liés à la plateforme et les deux `let _ = self.reader.parse(...)`
de `mux/client.rs:404,413` ne sont pas signalés : rien à y faire.

## Conception

### 1. Lint et exemption des tests

`Cargo.toml`, dans la section `[lints.clippy]` (créée ici si
[cargo-lints-section](../cargo-lints-section/technical.md) n'est pas passé) :

```toml
let_underscore_must_use = "warn"
```

Le `-D warnings` de la CI le rend bloquant. `clippy.toml` n'est pas utilisé pour
l'exemption des tests, qui passe par des attributs :

- `src/lib.rs` : `#![cfg_attr(test, allow(clippy::let_underscore_must_use))]`. La
  bibliothèque est aussi compilée sans `cfg(test)` par `--all-targets`, donc le code de
  production reste contrôlé.
- `#![allow(clippy::let_underscore_must_use)]` en tête des 7 fichiers concernés :
  `arch_package_script`, `benchmark_script`, `macos_package_script`, `mux_client`,
  `mux_server`, `package_script`, `release_notes_script`.

Vérifié dans un crate jetable avec clippy 1.99 : un `#[expect]` de production reste
satisfait sous le `cfg_attr(test, allow)`, sans `unfulfilled_lint_expectations`.

Le lint ne voit ni `.ok();` ni `drop(result)`. Ils ne doivent pas servir à le
contourner : la règle est écrite dans la documentation (§5).

### 2. Erreurs à journaliser (14 `let _ =`)

| Site | Traitement |
|---|---|
| `app/terminal_events.rs:78`, écriture OSC 52 | `warn`, par `Session::set_clipboard` (`app/copy_paste.rs:57`), qui journalise déjà `copy failed` |
| `pty.rs:63`, `poller.notify()` | `warn` : la saisie de l'utilisateur attendrait le prochain réveil |
| `settings/view/mod.rs:226`, `settings/view/theme_editor.rs:119,126,308,335,345` | `warn`, par une méthode commune (voir ci-dessous) |
| `atomic_file.rs:57`, `sync_all` du dossier | `debug` : le fichier est déjà en place |
| `atomic_file.rs:62`, suppression du fichier temporaire | `debug` : l'erreur d'origine est renvoyée |
| `mux/server/mod.rs:106`, suppression du socket | `debug` |
| `mux/server/mod.rs:844`, `set_inherited(fd, false)` | `debug` : l'erreur d'origine est renvoyée |
| `pty.rs:583`, `deregister` | `debug` |
| `app/application.rs:1180`, `child.wait()` | `debug` |

**Opérations de thème.** `Edits::theme_op` (`settings/view/mod.rs:104`) ne peut échouer
que sur un nom refusé (`Duplicate`, `Rename`). Les six sites ne passent que `SetColor` ou
`Delete`. Nouvelle méthode `Edits::push_theme_op(&mut self, model, op)`, qui appelle
`theme_op` et journalise un refus inattendu. `SettingsWindow::leave`
(`settings/mod.rs:231`, `if let Ok` muet) l'utilise aussi. `confirm_name`, qui affiche
l'erreur, garde `theme_op`.

Alternative écartée : six `#[expect]` avec la même raison. Plus verbeux, et un futur cas
d'échec resterait muet.

### 3. Erreurs ignorées volontairement (22 `let _ =`)

`#[expect(clippy::let_underscore_must_use, reason = "...")]` sur l'instruction. Un
commentaire existant qui dit la même chose devient la raison, sans doublon.

| Sites | Raison |
|---|---|
| `app/application.rs:569,1079,1085`, `app/hotkey.rs:73`, `terminal.rs:108`, `notifications/linux.rs:241`, `notifications/macos.rs:331` | la boucle d'événements peut être déjà fermée |
| `app/application.rs:567` | seule la première valeur est attendue |
| `mux/client.rs:754,889,895,910` | le demandeur a pu abandonner après son délai |
| `mux/client.rs:1474` (`testing`, compilé hors `cfg(test)`) | le test a pu se terminer |
| `notifications/backend.rs:101`, `taskbar/mod.rs:150` | le thread du backend a pu s'arrêter |
| `renderer/offscreen.rs:101` | la lecture a pu être abandonnée |
| `mux/client.rs:725`, `shutdown` | le socket peut être déjà fermé |
| `mux/server/wake.rs:111`, `compare_exchange` | un autre `Wake` a pris la place |
| `mux/server/mod.rs:148` | le fichier n'existe normalement pas ; sinon `create_new` échoue juste après |
| `renderer/x11_presenter.rs:198`, `free_gc` | le serveur X libère le contexte avec la connexion |
| `app/quick.rs:403`, `request_inner_size` | la taille arrive par l'événement `Resized` |
| `config_edit/prune.rs:301`, `flush` de l'invite | la réponse est lue même si l'invite ne s'affiche pas |

Si cargo-lints-section est passé avant, le `flush` se trouve dans `cli_output::print`,
et l'exception y est portée.

### 4. Erreurs avalées par `.ok()` ou `unwrap_or_default()`

**Presse-papiers.** Quatre lectures muettes : collage (`app/copy_paste.rs:8`), collage
dans la recherche (`app/keyboard.rs:369`), lecture OSC 52 (`app/terminal_events.rs:85`),
et test de la palette (`app/overlays.rs:74`). Elles passent par une fonction de
`src/clipboard/mod.rs` :

```rust
/// The text read from the clipboard. An empty clipboard, or one without text, is not a
/// failure; any other error is logged at `level`.
pub fn text_or_log(result: Result<String, arboard::Error>, level: log::Level) -> Option<String>
```

- `arboard::Error::ContentNotAvailable` (presse-papiers vide ou sans texte) : `None`
  sans log. C'est un état normal.
- Autre erreur : `warn` pour les trois lectures demandées, `debug` pour la palette, qui
  ne fait que décider si « Coller » est proposé.
- La réponse OSC 52 reste un texte vide en cas d'échec : le programme attend une réponse.

**Autres sites :**

| Site | Traitement |
|---|---|
| `theme.rs:370`, `read_dir` des thèmes | `debug`, sauf `NotFound` (dossier facultatif) |
| `atomic_file.rs:18`, `metadata` | `debug`, sauf `NotFound` (nouveau fichier) : les permissions ne sont pas reprises |
| `mux/client.rs:768`, réponse hors délai | `debug` |
| `mux/server/mod.rs:235`, `current_exe` | `debug` : repli sur `graphene` du `PATH` |
| `terminal.rs:411`, `current_dir` | `debug` : le serveur choisit le dossier |
| `mux/server/tray/linux.rs:464,518,519` | `debug` : une entrée du menu disparaîtrait |
| `graphics/kitty/media.rs:109`, `canonicalize` | commentaire : un dossier absent ne contient aucun fichier |
| `renderer/mod.rs:980,982,984`, `Headless::new` | `debug` : réservé aux tests et benches, `None` documenté |
| `config_edit/migration.rs:28,46,72,83` | commentaire court : un fichier invalide n'est jamais réécrit, et sa lecture signale l'erreur |
| `config_edit/completion.rs:653,662` | commentaire : texte embarqué, repli sur le modèle brut |

**Sans changement** :

- les conversions et analyses où l'échec veut dire « pas de valeur » (`parse().ok()`,
  `try_from().ok()`, `from_utf8().ok()`, `env::var().ok()`) et les `unwrap_or_default()`
  sur une `Option` : aucune erreur n'est perdue ;
- les `.map_err(|e| log::…).ok()`, déjà journalisés ;
- les sites dont la documentation de la fonction énonce déjà le cas : `process.rs`
  (processus terminé), `session.rs:168` (`live_kind`), `x11_window.rs:146` (fenêtre
  disparue), `app/panes.rs:144` (position absente sous Wayland), `terminal.rs:709`
  (variables non UTF-8), `search.rs:208` (`invalid` garde l'échec),
  `mux/server/tray/linux.rs:314,316` (`icon_pixmap` journalise).

### 5. Documentation

Aucun changement visible dans l'interface, les raccourcis ou les options : ni
`docs/en/`, `docs/fr/`, ni README. Les pages de configuration décrivent déjà le journal
et `RUST_LOG`.

- [`docs/dev/decisions.md`](../../../docs/dev/decisions.md), section **Stack** : entrée
  « No silently ignored error » (lint, `warn` ou `debug`, `#[expect]` avec raison, pas de
  `.ok();` ni de `drop` pour contourner). À fusionner avec l'entrée « Lint policy » de
  cargo-lints-section si elle existe.
- [`AGENTS.md`](../../../AGENTS.md) : une règle courte, car le lint ne couvre pas les
  `.ok()`.

## Conséquences

- Tout nouveau `let _ =` sur un `Result` ou une valeur `#[must_use]` fait échouer la CI
  sans justification.
- Au niveau de log par défaut (`warn`), seuls les échecs réels du presse-papiers, du
  réveil du PTY et des opérations de thème apparaissent en plus. Un programme qui boucle
  sur OSC 52 avec un presse-papiers en panne répète le message : accepté.
- Les valeurs de retour et le comportement ne changent pas.

## Tests

- `clipboard::text_or_log` : texte rendu ; `None` pour `ContentNotAvailable` et pour une
  autre erreur. Le tri « à journaliser ou non » est une fonction pure, testée à part.
- `Edits::push_theme_op` : `SetColor` et `Delete` ajoutés ; un nom refusé n'ajoute rien.
- `theme::available` sans dossier `themes`, et `write_atomic` sur un fichier nouveau ou
  existant : tests existants à relancer, à compléter si un cas manque.
- Les lignes de log ne sont pas testées : le dépôt n'a pas de capture de journal.
- Validation : `cargo clippy --all-targets --locked -- -D warnings` et
  `cargo test --locked` sur Linux, puis jobs CI macOS pour les deux sites hors Linux.

## Découpage en tâches d'implémentation

1. Journaliser les échecs du presse-papiers, OSC 52 et collage (§2, §4), après #292 :
   [#306](https://github.com/marmotz/graphene-term/issues/306)
2. Journaliser ou commenter les autres erreurs avalées (§2, §4), après #292 :
   [#307](https://github.com/marmotz/graphene-term/issues/307)
3. Activer le lint, justifier les cas volontaires et documenter la règle (§1, §3, §5),
   après #306 et #307 : [#308](https://github.com/marmotz/graphene-term/issues/308)
