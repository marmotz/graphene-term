# Commande de redémarrage : conception technique

Décisions produit : [overview.md](overview.md).

## Comportement existant

- Le CLI parse les commandes et options dans [`src/main.rs`](../../../src/main.rs#L174)
  (`command`). `--restart` n'existe pas encore ; les options publiques sans valeur sont
  recensées dans `FLAGS` ([`src/main.rs`](../../../src/main.rs#L150), tableau typé
  `[&str; 8]`) et reproduites dans `HELP` ([`src/main.rs`](../../../src/main.rs#L122)).
  `--help` l'emporte sur toute autre option. Les commandes à client léger
  (`--quick-toggle`, `--quick-quit`) passent par une fonction de `src/lib.rs` qui rend
  `Result<(), String>`, et `client_result` imprime l'erreur et sort avec le code `1`
  ([`src/main.rs`](../../../src/main.rs#L69)).
- Le redémarrage d'une fenêtre est déjà orchestré par
  [`src/app/restart.rs`](../../../src/app/restart.rs#L24) : `Reopen` décrit la fenêtre
  serveur à rattacher (`Attach`) ou la session locale à restaurer (`Restore`), et
  `Plan` garde le mode quick, son état visible/caché et les arguments du nouveau
  processus. `Session::restart` ([L99](../../../src/app/restart.rs#L99)) prépare le
  rattachement de la fenêtre courante puis quitte l'event loop ; sans connexion
  (`Host::Local`), il passe par `request_close(Target::Restart)`, qui demande une
  confirmation quand un programme tourne, puis `restart_local`
  ([L150](../../../src/app/restart.rs#L150)) sauvegarde un instantané de session. Un
  programme local ne survit pas au redémarrage.
- À la sortie, `App::exiting` laisse la fenêtre au serveur et construit le `Plan` ;
  celui-ci est lancé après la fermeture de la fenêtre et de sa connexion
  ([`src/app/application.rs`](../../../src/app/application.rs#L790),
  [`src/app/application.rs`](../../../src/app/application.rs#L1089)).
- Le CLI peut demander le handoff du serveur avec le message existant
  `ClientMessage::Upgrade { exe }`
  ([`src/mux/protocol.rs`](../../../src/mux/protocol.rs#L174)), figé pour la vie du
  protocole (`Hello` aussi). Le serveur l'accepte si le `Hello` du client annonce un
  `handoff_format` au moins égal à celui que le serveur écrit, sans comparer les versions
  ([`Server::upgrade`](../../../src/mux/server/mod.rs#L858)). À l'échec, il ferme
  seulement la connexion du demandeur ; au succès, `exec` ferme toutes les connexions.
- La politique automatique du client est plus restrictive : `upgradable()` ne demande
  le handoff que si le serveur est strictement plus ancien
  ([`src/mux/client.rs`](../../../src/mux/client.rs#L276)), d'où l'impossibilité de
  remplacer un serveur de version identique par le chemin ordinaire.
- Le handoff écrit les fenêtres, leurs dispositions, les PTY, leurs PID, les journaux et
  les entrées en attente, puis exécute `exe --mux --resume <fd>` en conservant les
  descripteurs du listener, du verrou et des PTY
  ([`Server::hand_over`](../../../src/mux/server/mod.rs#L878),
  [`write_state`](../../../src/mux/server/mod.rs#L909)). Les fenêtres actives deviennent
  détachées dans l'état transféré ; celles déjà détachées gardent leur date. Le listener
  est adopté tel quel par le nouveau processus : le fichier socket n'est pas recréé
  (seul `bind`, [L186](../../../src/mux/server/mod.rs#L186), le supprime et le recrée,
  au démarrage d'un serveur neuf).
- À chaque connexion acceptée, le serveur envoie son `Hello` avant même que le client
  ait parlé ([`Server::accept`](../../../src/mux/server/mod.rs#L623)). Recevoir ce
  `Hello` prouve donc que le serveur a accepté la connexion.
- `Launcher::current()` utilise le chemin stable du binaire courant via
  `update::installed::executable()` ; celui-ci tient compte du remplacement d'un
  binaire pendant son exécution et des AppImages
  ([`src/mux/client.rs`](../../../src/mux/client.rs#L107),
  [`src/update/installed.rs`](../../../src/update/installed.rs#L55)).
- Côté fenêtre, `Session::follow_server` ne relance une fenêtre que lorsque le serveur a
  fermé la connexion, écoute toujours (`client::listens`) et qu'une version plus récente
  est installée (`moved`, [`src/app/restart.rs`](../../../src/app/restart.rs#L116) et
  [L180](../../../src/app/restart.rs#L180) ;
  [`src/app/application.rs`](../../../src/app/application.rs#L890)). La fenêtre
  relancée (`--attach`) se reconnecte par `Connection::reopen`, qui attend jusqu'à
  `UPGRADE_TIMEOUT` (5 s) que le nouveau binaire salue
  ([`src/mux/client.rs`](../../../src/mux/client.rs#L557)).

## Flux retenu

### `graphene --restart`

Nouvelle commande `Command::Restart`, traitée avant tout démarrage d'interface.

**Parsing** (`src/main.rs`). `--restart` rejoint `FLAGS` (9 entrées) et `HELP`. Dans
`command`, `--help` garde la priorité ; sinon, si `--restart` est présent avec une autre
option ou avec `-e`/`-E`, la fonction rend l'erreur
`--restart cannot be combined with other options` (décision produit : aucune
combinaison). Cette règle est vérifiée après le contrôle des arguments inconnus, pour
qu'un argument inconnu garde son message actuel.

**Dispatch.** `lib.rs` expose `restart() -> Result<RestartOutcome, String>` avec
`RestartOutcome::{Done, NoServer}`. Dans `main`, `Done` termine avec le code `0`, sans
sortie (comme `--quick-toggle` et `--quick-quit`) ; `Err` passe par `client_result` (code
`1`). `NoServer` poursuit comme un lancement ordinaire : même chemin que `graphene` sans
argument (horloge de perf, logger, `graphene::run` avec les valeurs par défaut). Aucun
serveur « contrôleur » n'est lancé.

**Contrôleur** (nouvelle fonction de `src/mux/client.rs`, `restart_server(dir, launcher)`).
Elle ne démarre jamais de serveur : `greet` et `connect` actuels le font quand le socket
est absent, donc `greet` est factorisé pour recevoir la connexion déjà ouverte, et le
contrôleur ouvre ses flux par `UnixStream::connect(socket_path(dir))`.

1. Connexion d'essai. Socket absent ou connexion refusée (`NotFound`,
   `ConnectionRefused`) : `NoServer`. Autre erreur : échec.
2. Connexion d'observation `O` : lire le `Hello` du serveur, puis envoyer le nôtre. La
   lecture du `Hello` du serveur avant la suite est obligatoire : elle garantit que `O`
   est acceptée, donc fermée par l'`exec`. Sans elle, `O` pourrait rester dans la file du
   listener hérité et survivre au handoff, que le contrôleur prendrait alors pour un
   échec.
3. Si le serveur est plus récent que ce binaire (`newer`), refuser avec le message
   existant `ConnectError::Newer` : remplacer un serveur plus récent par ce binaire
   serait une rétrogradation. Un `handoff_format` du serveur que ce binaire ne lit pas
   est refusé de même.
4. Connexion de commande `C` : `Hello`, puis `Upgrade { exe: Launcher::current().program }`,
   puis attente de la fermeture de `C`, bornée par `UPGRADE_TIMEOUT` (comme `hand_over`
   aujourd'hui).
5. `C` fermée : lire `O` avec un court délai de grâce (de l'ordre de quelques centaines
   de ms). `O` fermée (EOF ou reset) : l'`exec` a eu lieu. `O` encore ouverte après le
   délai : le serveur a refusé ou échoué, et poursuit sur son ancien processus. Erreur
   `the server did not hand over`.
6. Après un `exec`, confirmer la reprise : se reconnecter (sans démarrer de serveur),
   recevoir son `Hello` dans `UPGRADE_TIMEOUT`, et vérifier que l'identité du fichier
   socket (voir plus bas) est celle relevée à l'étape 1. Hello absent, socket absent ou
   identité différente : erreur `the server did not come back after the handover`.

Le message `Upgrade` existant suffit : aucun nouveau message, aucun changement du format
de handoff ni de `Hello`. La CLI n'ouvre aucune fenêtre ; les fenêtres déjà ouvertes
reviennent d'elles-mêmes (voir plus bas) et les fenêtres détachées restent détachées. Les
fenêtres locales (`Host::Local`) ne sont pas touchées : elles n'ont aucune connexion au
serveur et le CLI n'a pas de canal vers elles.

### Action de la palette

Nouvelle action `Action::Restart`, via le flux d'actions existant :

- [`src/input/mod.rs`](../../../src/input/mod.rs#L17) : variante, `Action::ALL`
  ([L129](../../../src/input/mod.rs#L129) pour le motif), identifiant stable `restart`
  ([L183](../../../src/input/mod.rs#L183)), libellé `Msg::Restart`
  ([L247](../../../src/input/mod.rs#L247)), groupe `Application`
  ([L328](../../../src/input/mod.rs#L328)). Pas de raccourci par défaut. Les `match`
  exhaustifs qui listent les actions (`settings_tab.rs`, `context_menu.rs`,
  `keyboard.rs`) sont signalés par le compilateur.
- [`src/i18n.rs`](../../../src/i18n.rs) : variante `Msg::Restart`, identifiant Fluent,
  poids de tri, et les sept fichiers de langue `i18n/*.ftl` (libellé et description).
- [`src/renderer/chrome/command_palette.rs`](../../../src/renderer/chrome/command_palette.rs#L205) :
  disponibilité (toujours offerte, dans une fenêtre serveur comme dans une fenêtre
  locale), entrée filtrable et récente.
- [`src/app/keyboard.rs`](../../../src/app/keyboard.rs#L26) : dispatch vers `Session`.
- [`src/help/actions.rs`](../../../src/help/actions.rs) : entrée d'aide de l'action.

**Fenêtre serveur (`Host::Remote`).** Nouvelle méthode `Connection::upgrade(exe)` qui
envoie `ClientMessage::Upgrade` sur la connexion de la fenêtre, avec
`Launcher::current().program`, et n'attend aucune réponse. La fenêtre ne prépare ni
`Reopen` ni `Plan` : le serveur ferme sa connexion dans les deux cas (`exec` au succès,
`closed = true` du demandeur à l'échec, `Server::upgrade`). La fermeture marque la
connexion `interrupted`, les panes finissent, et le chemin générique `follow_server`
relance la fenêtre en `Reopen::Attach` (section suivante). Le chemin est donc le même que
pour le CLI, et le repli de la décision produit en découle sans code dédié : à l'échec,
seule la fenêtre initiatrice, dont la connexion a été fermée, se relance sur le serveur
existant, et les autres connexions restent ouvertes.

**Fenêtre locale (`Host::Local`).** Comportement existant inchangé : `Session::restart`
passe par `request_close(Target::Restart)`, qui garde sa confirmation quand un programme
tourne (ses programmes s'arrêtent, contrairement à une fenêtre serveur), puis
`restart_local`.

### Reprise de toutes les fenêtres attachées

La condition de `moved` devient : le serveur écoute et (une version plus récente est
installée **ou** c'est le même serveur qu'à l'ouverture de la connexion).

**Identité du serveur.** `ServerIdentity { dev, ino, mtime_s, mtime_ns }`, lue sur le
fichier du socket mux du runtime dir avec `std::fs::metadata` et
`std::os::unix::fs::MetadataExt` (sans `unsafe`, même code sur Linux et macOS) :

- relevée par `Connection::open_within` juste après le premier `greet`, et rangée dans
  `Inner` ;
- comparée par `Connection::same_server(dir)` à celle du fichier courant, au moment où la
  fenêtre reçoit la fin de ses panes (`follow_server`) ;
- le listener transmis à travers `exec` est le même fichier : l'identité est inchangée,
  c'est un handoff. Après un plantage, un nouveau serveur appelle `bind`, qui supprime
  puis recrée le fichier : la date de modification diffère, même si l'inode est
  réutilisé ;
- socket absent, ou erreur de lecture : identité inconnue, donc différente.

La détection n'exige ni changement de `Hello`, ni fausse version « plus récente ». Le
serveur qui a fait `exec` n'est pas attendu par `follow_server` : la fenêtre relancée
(`--attach <id>`) attend le `Hello` du nouveau binaire par `Connection::reopen` (5 s), ce
qui évite de bloquer le thread de l'interface.

Les connexions des fenêtres attachées sont toutes fermées par l'`exec` ; chacune suit
alors son propre `WindowId`. Les fenêtres détachées ne sont pas ouvertes : le handoff les
conserve avec leur ordre. La fenêtre quick suit le même chemin et son `Plan` conserve son
mode visible/caché et libère son verrou avant son relancement.

## Alternatives écartées

| Alternative | Pourquoi elle n'est pas retenue |
|-------------|----------------------------------|
| Réutiliser seulement `Session::restart` / `--attach` | Remplace une fenêtre mais ne demande pas le handoff du serveur et ne déclenche pas la reprise des autres fenêtres. |
| Simuler une version supérieure pour forcer `upgradable()` | Fausse la comparaison semver et mélange une action explicite avec la détection d'une mise à jour. `Upgrade` est déjà accepté par le serveur sans comparaison de version. |
| Nouvelle commande ou nouveau champ de protocole pour le handoff | `Upgrade` est figé et fait le travail ; une seconde connexion permet de détecter son résultat sans migration. |
| Identité du serveur par PID (`SO_PEERCRED`) | Robuste, mais du `unsafe` par plateforme, et l'équivalent macOS n'existe pas dans le code (le serveur n'y lit que l'uid par `getpeereid`). Le fichier socket suffit. |
| Identité par dev et inode seuls | Un serveur recréé après un plantage peut récupérer le même inode ; la date de modification lève ce doute. |
| Palette : préparer `Reopen::Attach` puis demander le handoff | Duplique le chemin générique `follow_server` et traite l'échec à part ; la fermeture de la connexion déclenche déjà la bonne reprise. |
| Ouvrir toutes les fenêtres détachées au redémarrage | Contraire à la décision produit : leur état détaché est préservé comme lors d'une mise à jour. |
| Un canal de contrôle pour joindre les fenêtres locales depuis le CLI | Cas rare, programmes arrêtés de toute façon ; hors périmètre (overview). |

## Conséquences et documentation

- Pas de migration du format `handoff::FORMAT` ni de modification de `Hello` ou
  `ClientMessage::Upgrade`.
- `--restart` sans serveur suit exactement le lancement normal ; avec un serveur, c'est
  un contrôleur sans fenêtre ; combiné à une autre option, c'est une erreur.
- Aucun réglage n'est ajouté ; `config.default.toml` ne change pas. L'action `restart`
  est recherchable dans la palette (`Ctrl+Shift+P`) et personnalisable comme les autres
  actions (sans raccourci par défaut).
- Mettre à jour, dans les cinq langues (`docs/{en,fr,es,de,it}/`) : `getting-started.md`
  (la commande `--restart` avec les autres options), `configuration.md` (section du
  redémarrage après une mise à jour), `tabs-and-panes.md` (redémarrer en gardant les
  programmes) et `keybindings.md` (ligne `restart` du tableau des actions, sans
  raccourci par défaut). Le guide embarqué est déjà alimenté par ces pages
  ([`src/help/guide.rs`](../../../src/help/guide.rs#L23)) : aucune nouvelle page ni entrée
  dans `pages!`. Mêmes titres, même nombre de tableaux dans les cinq versions.
- Mettre à jour les listes **Features** de `README.md` et `README.fr.md`. La table
  **Comparison** compare déjà la survie des programmes ; `--restart` ajoute un moyen de
  déclencher un comportement existant, pas une capacité à comparer : pas de nouvelle
  ligne.
- Mettre à jour [`docs/dev/architecture.md`](../../../docs/dev/architecture.md) :
  l'en-tête de `main.rs` (liste des options, `--restart`), les lignes de
  `app/restart.rs` ([L121](../../../docs/dev/architecture.md#L121)) et de
  `mux/client.rs` ([L163](../../../docs/dev/architecture.md#L163)) pour le handoff
  explicite, le contrôleur et l'identité du serveur. Ajouter dans `docs/dev/decisions.md`
  la décision d'identité par fichier socket et du contrôleur à deux connexions.
- Ajouter un changeset `feature` avec un texte destiné aux utilisateurs
  (`node scripts/changeset.mjs add --type feature --message <text>`).

## Tests

- `src/main.rs` : `--restart` parsé seul ; présent dans `HELP` ; `--help` prioritaire ;
  erreur avec chaque autre option et avec `-e`/`-E` ; argument inconnu garde son message.
- `tests/mux_client.rs` et `tests/mux_server.rs` (harnais existants) :
  - sans serveur, le contrôleur rend `NoServer`, ne démarre rien et ne crée ni socket ni
    verrou ;
  - avec serveur, le handoff explicite à version identique reprend serveur, PTY et
    journaux, et le contrôleur rend `Done` ;
  - `O` est fermée sur handoff réussi et reste ouverte si le serveur refuse
    (`handoff_format` illisible) ou échoue (binaire introuvable) : le contrôleur rend
    l'erreur et les autres connexions restent ouvertes ;
  - course : une connexion `O` qui n'a pas reçu le `Hello` du serveur n'est jamais prise
    pour un handoff réussi ;
  - serveur plus récent que le binaire : refus avec `Newer`.
- Identité du serveur : conservée après un handoff ; différente après suppression et
  recréation du socket (y compris à inode réutilisé, la date seule différant) ; socket
  absent : différente ; `follow_server` relance sur identité conservée sans version plus
  récente, ne relance pas sur identité différente.
- `src/app/restart.rs` : plusieurs fenêtres attachées reviennent chacune avec leur
  `WindowId` ; une fenêtre détachée reste détachée ; le quick terminal conserve son état ;
  depuis la palette, un échec du handoff ne ferme ni ne relance les autres fenêtres ; une
  fenêtre locale garde `restart_local` et sa confirmation.
- `src/input`, `src/renderer/chrome/command_palette.rs`, `src/help/actions.rs`,
  `src/i18n.rs` : l'action est listée, filtrable, disponible dans les deux modes et
  lancée ; libellé et description existent dans les sept fichiers de langue ; cible d'aide correcte.
- Documentation : le test de parité des cinq langues (fichiers, niveaux de titres,
  tableaux) passe avec les pages modifiées.
- Vérification manuelle : lancer plusieurs fenêtres avec un programme long (par ex.
  `sleep` et une barre de progression), exécuter `graphene --restart` depuis un shell
  d'une de ces fenêtres, puis depuis un autre terminal, puis depuis la palette ; constater
  la reprise de toutes les fenêtres attachées, la continuité des programmes, l'absence de
  nouvelle fenêtre CLI, le maintien des fenêtres détachées, et le code de sortie non nul
  avec une option en trop.

## Découpage en tâches d'implémentation

1. [#463](https://github.com/marmotz/graphene-term/issues/463) : Fenêtres : suivre un handoff du serveur à version identique (identité du serveur, `follow_server`).
2. [#464](https://github.com/marmotz/graphene-term/issues/464) : Client mux : contrôleur de redémarrage du serveur (dépend de #463).
3. [#465](https://github.com/marmotz/graphene-term/issues/465) : Palette de commandes : action Redémarrer (dépend de #463).
4. [#466](https://github.com/marmotz/graphene-term/issues/466) : CLI : commande `graphene --restart` (dépend de #464).
5. [#467](https://github.com/marmotz/graphene-term/issues/467) : Documentation et changeset de la commande de redémarrage (dépend de #465 et #466).
