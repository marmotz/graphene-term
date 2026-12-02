# Duplicated and inconsistent private directory logic — conception technique

Voir [overview.md](overview.md) pour les décisions produit.

## État actuel

### Deux règles de dossier privé

- [`config::paths::create_private_dir`](../../../src/config/paths.rs) (ligne 106) :
  `DirBuilder::new().recursive(true).mode(0o700).create(dir)` puis
  `set_permissions(dir, 0o700)`. Aucun contrôle de propriétaire ; `set_permissions`
  suit les liens symboliques, donc un lien `graphene -> /ailleurs` fait passer la
  cible en `0700` et la socket du mux y est créée.
- [`shell_integration::private_dir`](../../../src/shell_integration.rs) (ligne 202) :
  `create_dir_all(parent)` puis `DirBuilder::new().mode(0o700).create(dir)` ; sur
  `AlreadyExists`, `symlink_metadata` et refus (`PermissionDenied`) si ce n'est pas un
  dossier, pas à l'utilisateur, ou inscriptible par le groupe ou les autres
  (`mode & 0o022`). Un dossier à soi en `0755` est donc refusé, alors que le mux
  l'accepte et le corrige.

### Deux calculs du même dossier

- [`config::paths::runtime_dir_from`](../../../src/config/paths.rs) (ligne 86) :
  `$XDG_RUNTIME_DIR/graphene` si la variable est absolue et hors macOS, sinon
  `<$TMPDIR absolu, sinon /tmp>/graphene-<uid>`.
- [`shell_integration::root_dir`](../../../src/shell_integration.rs) (ligne 99) :
  `$XDG_RUNTIME_DIR/graphene` dès que la variable est non vide (relative acceptée,
  macOS compris), sinon `std::env::temp_dir()/graphene-<uid>` ; puis
  `/shell-integration`.

Sur Linux avec un `XDG_RUNTIME_DIR` absolu (cas courant), les deux tombent sur le même
dossier `$XDG_RUNTIME_DIR/graphene`. Ils divergent avec un `XDG_RUNTIME_DIR` relatif,
ou sur macOS avec `XDG_RUNTIME_DIR` défini.

### Appelants de `config::runtime_dir`

| Appelant | Comportement en erreur |
| --- | --- |
| [`Host::connect`](../../../src/terminal.rs) (ligne 159) | log `ConnectError::NoRuntimeDir`, `Host::Local` |
| [`Host::connect_attaching`](../../../src/terminal.rs) (ligne 196) | idem |
| [`run_mux`](../../../src/lib.rs) (ligne 126) | erreur du processus `--mux` |
| [`quick_toggle`](../../../src/lib.rs) (ligne 104) | message `no runtime folder: …` |
| [`run_quick`, `listen_quick`](../../../src/app/application.rs) (lignes 978, 1006) | erreur `anyhow` |
| [`hotkey`](../../../src/app/hotkey.rs) (ligne 115) | log |

L'intégration shell ([`shell_integration::prepare`](../../../src/shell_integration.rs),
ligne 65) tourne dans le processus qui lance le shell : le serveur mux, ou la fenêtre
quand elle est en `Host::Local`. Si `install` échoue, elle log et lance le shell sans
intégration.

### Bandeau des programmes locaux

Une fenêtre en `Host::Local` affiche le bandeau
[`Banner::local_programs`](../../../src/banner.rs) (ligne 68), message
`Msg::LocalPrograms` (`local-programs` dans `i18n/*.ftl`), fermable par `×`. Il est
choisi par [`Shown::pick`](../../../src/banner.rs) (ligne 88) depuis
[`Session::shown_banner`](../../../src/app/geometry.rs) (ligne 8), à partir du booléen
`Session::local_banner` ([app/mod.rs:282](../../../src/app/mod.rs),
[application.rs:306](../../../src/app/application.rs),
[attach.rs:163](../../../src/app/attach.rs)).

## Conception retenue

### 1. Une seule fonction `config::paths::create_private_dir`

Réécrite dans `src/config/paths.rs`, visibilité `pub(crate)` (aujourd'hui
`pub(super)`), utilisée par `runtime_dir` et, à travers lui, par l'intégration shell.
`shell_integration::private_dir` est supprimée.

Règle (décision de l'overview) :

1. `create_dir_all(parent)` avec les droits par défaut, comme
   `shell_integration::private_dir` aujourd'hui : seul le dernier niveau est privé.
2. `DirBuilder::new().mode(0o700).create(dir)` ; `AlreadyExists` n'est pas une erreur.
3. Ouverture du dossier par `OpenOptions` avec
   `custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)` :
   - `ELOOP` : refus « lien symbolique » ;
   - `ENOTDIR` : refus « pas un dossier ».
4. `file.metadata()` (`fstat`) : `uid != getuid()` : refus « autre propriétaire ».
5. Si `mode & 0o777 != 0o700` : `file.set_permissions(0o700)` (`fchmod`), ce qui
   corrige un dossier à soi trop ouvert.

Contrôles et `chmod` portent sur le descripteur ouvert, pas sur le chemin : le dossier
ne peut pas être remplacé par un lien entre le contrôle et le `chmod`.

**Alternatives écartées**

- Garder `symlink_metadata` puis `set_permissions(path)` : course entre contrôle et
  `chmod`, qui suit les liens. `O_NOFOLLOW` ne coûte rien de plus.
- Refuser un dossier à soi trop ouvert (règle actuelle de l'intégration shell) :
  écarté par l'overview, un dossier laissé par une ancienne version bloquerait le
  démarrage.

### 2. Erreur typée `NotPrivateDir`

Nouveau type dans `src/config/paths.rs` :

```rust
pub struct NotPrivateDir { pub dir: PathBuf, pub reason: NotPrivateReason }
pub enum NotPrivateReason { Symlink, NotADirectory, OtherOwner }
```

`create_private_dir` le renvoie dans un
`io::Error::new(ErrorKind::PermissionDenied, NotPrivateDir { .. })`, et
`NotPrivateDir::of(&io::Error) -> Option<&NotPrivateDir>` le retrouve
(`get_ref()` puis `downcast_ref`).

Retenu parce que `runtime_dir() -> io::Result<PathBuf>` garde sa signature : aucun des
appelants ni `ConnectError::NoRuntimeDir(io::Error)`
([mux/client.rs:69](../../../src/mux/client.rs)) ne change. Écarté : un type d'erreur
dédié en retour de `runtime_dir`, qui modifierait tous les appelants pour un seul
consommateur (le bandeau).

### 3. Un seul calcul du dossier runtime

- `shell_integration::root_dir` est supprimée ; `prepare` prend
  `config::runtime_dir()` puis `.join("shell-integration")`. Un échec désactive
  l'intégration, avec le log actuel.
- `install(root)` ne crée plus le parent : `runtime_dir` l'a déjà créé et vérifié.
  Les sous-dossiers (`shell-integration/zsh`, etc.) restent créés par
  `DirBuilder::recursive(true).mode(0o700)` dans ce dossier privé.
- `shell_integration::uid()` n'a plus d'usage et disparaît.

Conséquence : sur macOS avec `XDG_RUNTIME_DIR` défini, et partout avec un
`XDG_RUNTIME_DIR` relatif, les scripts sont écrits dans
`<$TMPDIR>/graphene-<uid>/shell-integration` au lieu de l'ancien emplacement. Les
scripts sont réécrits à chaque démarrage : pas de migration.

### 4. Bandeau des programmes locaux enrichi

Décision : le refus s'affiche dans le bandeau existant, pas dans un bandeau de plus.

- `Session` gagne `runtime_refusal: Option<NotPrivateDir>`, renseigné quand la
  fenêtre est en `Host::Local` : à sa création
  ([application.rs:306](../../../src/app/application.rs)) et dans
  [attach.rs:162](../../../src/app/attach.rs), en rappelant `config::runtime_dir()`
  et en gardant `NotPrivateDir::of(&error)`. Le rappel est idempotent et évite de
  faire remonter l'erreur à travers `Host`.
- `Shown::pick` reçoit `Option<&NotPrivateDir>` en plus de `local` ;
  `Banner::local_programs(lang, refusal)` choisit :
  - sans refus : `Msg::LocalPrograms` (inchangé) ;
  - avec refus : nouveau `Msg::LocalProgramsRefused { dir, reason }`, par exemple
    *Folder /run/user/1000/graphene refused (symbolic link): programs in this window
    will stop when it closes*.
- Le bouton `×` et la priorité (après les erreurs de configuration, avant la mise à
  jour) ne changent pas.
- i18n : `Msg::LocalProgramsRefused` et une raison traduite par `NotPrivateReason`,
  ajoutés aux mêmes tables que `LocalPrograms` ([i18n.rs](../../../src/i18n.rs),
  lignes 635, 1202, 1757, 1998) et dans chaque `i18n/*.ftl` qui définit
  `local-programs`.

Le refus est détecté dans la fenêtre : l'intégration shell utilisant le même dossier,
un dossier refusé empêche aussi le mux de démarrer et la fenêtre passe en
`Host::Local`. Le bandeau couvre donc les deux usages.

## Tests

- `src/config/paths.rs` :
  - dossier absent créé en `0700` (test existant
    `private_dir_is_created_with_mode_0700`, conservé) ;
  - dossier à soi en `0755` repassé en `0700` sans erreur ;
  - lien symbolique vers un dossier `0700` refusé (`Symlink`), cible inchangée ;
  - fichier à la place du dossier refusé (`NotADirectory`) ;
  - `NotPrivateDir::of` retrouve l'erreur depuis l'`io::Error`.
  - Le cas « autre propriétaire » ne se reproduit pas sans root : la décision est
    isolée dans une fonction pure (uid du dossier, uid courant) testée seule.
- `src/shell_integration.rs` : `install_refuses_a_folder_others_can_write`,
  `install_refuses_a_symlink` et `root_in_runtime_dir_or_per_user_temp_dir` sont
  supprimés (couverts par `paths.rs`, ou fonction supprimée) ;
  `install_writes_every_script_in_a_private_folder` est adapté (plus de création du
  parent).
- `src/banner.rs` : texte du bandeau avec et sans refus, `Shown::pick` avec refus.
- `tests/mux_server.rs` : `the_socket_folder_is_private` inchangé.

## Documentation

- `docs/dev/architecture.md` (lignes 624 et 1140) : un seul dossier runtime, sa règle
  (création `0700`, correction du mode, refus lien / autre propriétaire), scripts dans
  `config::runtime_dir()/shell-integration`.
- `docs/dev/decisions.md` : courte entrée sur le choix `O_NOFOLLOW` + `fchmod`.
- `docs/en/tabs-and-panes.md` et `docs/fr/tabs-and-panes.md` (bandeau des programmes
  locaux, ligne 204 en anglais) : le bandeau peut nommer un dossier refusé et la
  raison, et quoi faire (supprimer le lien ou le dossier fautif).
- Ni `README` ni `config.default.toml` : aucune option ni fonctionnalité nouvelle.

## Découpage en tâches d'implémentation

1. [#291](https://github.com/marmotz/graphene-term/issues/291) : règle unique du
   dossier privé, erreur `NotPrivateDir`, un seul calcul du dossier runtime
   (sections 1 à 3), docs `docs/dev`.
2. [#293](https://github.com/marmotz/graphene-term/issues/293) : bandeau des
   programmes locaux enrichi, i18n, docs utilisateur (section 4). Dépend de #291.
