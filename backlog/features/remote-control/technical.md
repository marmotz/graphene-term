# Pilotage externe : conception technique

Décisions produit : [overview.md](overview.md).

## Vue d'ensemble

```
graphene ctl <action>  --mux.sock-->  serveur mux  --relais-->  fenêtre attachée (app)
                                      |                          exécute, répond
                                      +-- répond seul : fenêtres détachées (journal rejoué)
```

- Un seul point d'entrée, le socket du serveur de multiplexage (`mux.sock`,
  [src/mux/server/mod.rs:59](../../../src/mux/server/mod.rs)), déjà protégé par le dossier
  `0700` et le contrôle d'uid de chaque connexion.
- Le serveur connaît toutes les fenêtres (attachées ou non) mais pas leurs onglets ni leurs
  blocs : ceux-ci vivent dans le processus de la fenêtre (`Workspace`,
  [src/workspace/mod.rs:166](../../../src/workspace/mod.rs) ; `Timeline`). Il relaie donc les
  actions aux fenêtres attachées et ne traite lui-même que les fenêtres détachées.
- Le protocole de pilotage est interne (pas de contrat public) : seule la CLI est documentée.

### Alternatives écartées

- **Un socket par fenêtre** (`ctl-<pid>.sock`) : couvre les fenêtres en repli local, mais
  pas les fenêtres détachées, et ajoute un thread d'écoute par fenêtre.
- **Protocole public** (JSON documenté) : un contrat à maintenir, écarté au niveau produit.
- **`clap` pour la CLI** : une dépendance de plus alors que [src/main.rs:174](../../../src/main.rs)
  analyse déjà les options à la main ; `ctl` garde ce style avec une table par action.

### Limite assumée

Une fenêtre en repli local (`Host::Local` : serveur injoignable, plus récent, dossier
d'exécution refusé) n'est ni listée ni pilotable. Sa bannière `Shown::Local` le dit déjà ;
la documentation du pilotage le rappelle.

## Modules

Tout rejoint des familles existantes (`docs/dev/architecture.md`, **Modules**) :

| Module                     | Rôle                                                                  |
|----------------------------|-----------------------------------------------------------------------|
| `mux::control::mod`        | Types du pilotage : `Request`, `Reply`, `Target`, `Snapshot` (purs, serde) |
| `mux::control::events`     | Événements de `watch` et comparaison de deux états d'une fenêtre (pur) |
| `mux::control::cli`        | Analyse des arguments de `graphene ctl`, sortie lisible ou `--json` (pur) |
| `mux::control::client`     | Connexion, `Hello`, passation à un serveur plus ancien, requête, flux `watch` |
| `mux::control::named`      | Profil ou layout demandé par son nom : lu et vérifié avant d'ouvrir    |
| `mux::control::target`     | Résolution d'une cible (id, filtres, pane courant) sur un `Snapshot` (pur) |
| `mux::control::text`       | Réponse de `get-text` depuis un `Term` et sa `Timeline` (pur)         |
| `mux::control::typing`     | Octets écrits par `send-text` et `send-key` (pur)                     |
| `mux::control::headless`   | Rejeu d'un journal dans un `Term` + `Timeline` sans affichage (fenêtres détachées) |
| `mux::server::replays`     | Actions sur les panes détachés : file d'attente et thread de rejeu    |
| `mux::server::control`     | Côté serveur : clients de pilotage, relais, attente des réponses |
| `mux::server::watchers`    | Abonnés de `watch`, événements du serveur, lecteurs trop lents        |
| `app::control`             | Côté fenêtre : exécution d'une `Request`, description de l'état, événements |

`platform::cli_output` reste le seul module qui imprime.

## Identifiants

Décision : **UUID v7** pour les fenêtres, onglets et panes. Fixes, uniques, triables par
date de création. La crate `uuid` est déjà dans `Cargo.lock` (1.29.2, transitive) ; on
l'ajoute en dépendance directe avec la feature `v7` (et `serde`).

| Objet   | Attribué par | Gardé dans                                                       |
|---------|--------------|------------------------------------------------------------------|
| Fenêtre | serveur, à `CreateWindow` | `registry::Window` ([src/mux/server/registry.rs:15](../../../src/mux/server/registry.rs)) |
| Pane    | serveur, à `Spawn`        | `server::Pane`, renvoyé dans `Spawned` à côté de `ServerPaneId` |
| Onglet  | fenêtre, à la création    | `workspace::Tab` et `TabSnapshot` ([src/state/session.rs:80](../../../src/state/session.rs)) |

- Les `ServerPaneId` / `WindowId` (`u64`) restent les ids internes du protocole ; l'UUID est
  l'id montré à l'utilisateur. Les `PaneId` d'une fenêtre ne sortent jamais.
- Durée de vie : un id survit au détachement, au rattachement et à la passation du serveur.
  L'onglet garde le sien partout où va son `TabSnapshot` (blob de layout, session sauvée).
  Une session restaurée relance de nouveaux processus : nouveaux ids de fenêtre et de pane.
- **Passation** : l'en-tête de l'état ([src/mux/server/handoff.rs:20](../../../src/mux/server/handoff.rs))
  gagne les UUID, donc `FORMAT` passe à 3 (le 2 est celui des segments gardés). Le lecteur des
  formats 1 et 2 attribue de nouveaux UUID ; `tests/fixtures/handoff/` gagne la fixture du
  format 3.
- `TabSnapshot.id` est `serde(default)` : un ancien blob ou une ancienne session donne un
  nouvel UUID à la lecture. `SESSION_VERSION` et `LAYOUT_VERSION` inchangées.
- Variable `GRAPHENE_PANE_ID` : posée par le serveur dans l'environnement du pane qu'il
  lance (`Server::spawn`, [src/mux/server/mod.rs:945](../../../src/mux/server/mod.rs)), par-dessus
  `Spawn.env`. C'est le « pane courant » de `ctl` quand aucune cible n'est donnée.

## Protocole

Ajouts à [src/mux/protocol.rs](../../../src/mux/protocol.rs). Messages JSON
(`#[serde(default)]`, comme les autres messages de contrôle).

### Client de pilotage → serveur

- `Hello` inchangé (figé à vie). Puis `ClientMessage::Control(Request)` (type `0x11`) :
  le premier `Control` fait de la connexion un client de pilotage, qui n'aura jamais de
  fenêtre. `ctl` fait d'abord comme `Host::connect`
  ([src/mux/client.rs](../../../src/mux/client.rs)) avec un serveur plus ancien : `Upgrade` si le
  format de passation le permet, puis reconnexion. Un serveur dont le `Hello` annonce un
  format inférieur à `CONTROL_HANDOFF_FORMAT` (3) ne connaît pas `0x11` et couperait la
  connexion : rien ne lui est envoyé, erreur « serveur trop ancien ».
- `Request { request: u64, action: Action, target: Target }`, réponse
  `ServerMessage::ControlReply { request, result: Result<Reply, ControlError> }` (`0x0C`),
  `Reply` étant une énumération typée (`Windows`, `Described`...).
- `Action::Watch { events }` (types voulus, tous si vide) reçoit `Reply::Done`, puis un
  `ServerMessage::ControlEvent(Event)` (`0x0E`) par événement jusqu'à la fermeture de la
  connexion, ou un `ControlReply` en erreur (`Disabled`, `EventsLost`).

### Serveur → fenêtre

- `ServerMessage::Command { request, action, target }` (`0x0D`) : action à exécuter par la
  fenêtre, la cible déjà résolue en un id (fenêtre, onglet ou pane selon l'action). Réponse
  `ClientMessage::CommandDone { request, result }` (`0x12`). Le serveur attend 2 s au plus
  (après 2 s au plus pour la description de la fenêtre), puis répond `ControlError::Timeout`.
  Un numéro de commande ne resert jamais : une réponse tardive est ignorée. Une fenêtre qui
  part sans répondre a fait un `close`, sinon `ControlError::WindowGone`.
- Les créations répondent `Reply::Created { window, tab, pane, tabs }` (`tabs` : tous les
  onglets et panes ouverts, seulement pour un layout ; `tab` et `pane` sont ceux affichés), `focus` répond
  `Reply::Focused { raised }`, le reste `Reply::Done`.
- `ServerMessage::Watching { on, opened }` (`0x0F`) : envoyé à chaque fenêtre pilotable quand
  le premier abonné arrive ou que le dernier part, et à celle qui s'ouvre ou se rattache
  entre-temps (`opened` : son focus est alors un événement) ; une fenêtre n'émet ses événements que si `on`.
- `ClientMessage::Event(Event)` (`0x13`) : événement d'une fenêtre, diffusé aux abonnés
  avec l'id de la fenêtre, que le serveur remplit.
- `CreateWindow` gagne `token: Option<Uuid>` (`serde(default)`) : voir [Nouvelle fenêtre](#nouvelle-fenêtre).

### Versions

- Le serveur garde le format de passation de chaque fenêtre (son `Hello`). Une fenêtre
  antérieure au pilotage (format inférieur à 3) n'est pas relayée : `list` la montre avec
  `"controllable": false`, une action sur elle répond `ControlError::WindowTooOld`.
- Le protocole n'est pas figé (hors `Hello` / `Upgrade`) : il change avec les versions,
  comme le reste.

## Accès

- Réglage `window.remote_control` (`bool`, `true` par défaut), lu par le serveur à chaque
  nouveau client de pilotage (le serveur relit déjà la configuration pour la langue de son
  icône). `false` : `ControlReply` avec `ControlError::Disabled`, code de sortie 4.
- Pas de jeton : le dossier `0700` et le contrôle d'uid du serveur suffisent (même
  utilisateur, décision produit).

## La CLI

`graphene ctl <action> [options]`. Dans [src/main.rs:174](../../../src/main.rs), un premier
argument `ctl` délègue le reste à `mux::control::cli::parse` (nouveau `Command::Ctl`), avant
les règles des autres options. `--help` sur `ctl` et sur chaque action.

| Action          | Options principales                                                        |
|-----------------|-----------------------------------------------------------------------------|
| `list`          | cible (filtre ce qui est listé)                                             |
| `new-window`    | `--cwd`, `--title`, `--profile`, `--layout`, `-- <commande> [args]`          |
| `new-tab`       | cible fenêtre, `--cwd`, `--title`, `--profile`, `-- <commande>`              |
| `split`         | cible pane, `--direction right\|down`, `--ratio`, `--cwd`, `--profile`, `-- <commande>` |
| `close`         | cible (pane, onglet ou fenêtre)                                             |
| `focus`         | cible                                                                       |
| `send-text`     | cible pane, `<texte>` ou `--stdin`                                          |
| `send-key`      | cible pane, `<touches>...` (`ctrl+c`, `enter`)                              |
| `get-text`      | cible pane, `--screen` (défaut) \| `--history` \| `--block <n>`, `--ansi`    |
| `watch`         | `--event <type>` (répétable)                                                |
| `open-layout`   | cible fenêtre, `<nom>`                                                      |
| `show` / `hide` | cible fenêtre : rouvre une fenêtre détachée ; montre ou masque le terminal rapide |

- **Ciblage** : `--window <uuid>`, `--tab <uuid>`, `--pane <uuid>`, ou
  `--match <filtre>` répétable (`title:`, `cwd:`, `cmd:`, `kind:quick` ; tous doivent
  correspondre ; valeur en sous-chaîne, `~` développé pour `cwd`). Sans cible :
  `GRAPHENE_PANE_ID`, sinon le pane actif de la dernière fenêtre qui a eu le focus. Une
  cible ambiguë pour une action qui en veut une seule est une erreur qui liste les
  candidats.
- `close` et `focus` s'appliquent à la plus petite condition donnée : pane (`--pane`, un
  filtre autre que `kind:`, ou aucune cible), onglet (`--tab`), sinon fenêtre.
- `--ratio` est la part du nouveau pane, entre 0 et 1 exclus. `--title` n'existe pas pour
  `split` : un pane n'a pas de titre à lui.
- **Blocs** : `--block 1` est le dernier bloc terminé, `2` l'avant-dernier ; pas d'id de
  bloc exposé (les `BlockId` ne sont pas les mêmes dans la fenêtre et dans un rejeu).
- **Touches** : `Shortcut::parse` ([src/input/keybindings.rs:177](../../../src/input/keybindings.rs))
  pour la syntaxe, déjà connue des raccourcis ; l'encodage se fait là où le mode du terminal
  est connu (fenêtre, ou rejeu headless), par `keyboard_protocol::encode`
  ([src/input/keyboard_protocol.rs:187](../../../src/input/keyboard_protocol.rs)).
- **Sortie** : lisible par défaut (`list` en arbre fenêtre / onglet / pane, une ligne par
  événement pour `watch`), `--json` pour un objet JSON (une ligne par événement pour
  `watch`). Les erreurs vont sur stderr dans les deux cas.
- **Codes de sortie** : 0 succès, 1 action refusée (cible introuvable, ambiguë, délai
  dépassé), 2 erreur d'usage (comme `main` aujourd'hui), 3 aucun serveur joignable,
  4 pilotage désactivé. `watch` interrompu par l'arrêt ou la passation du serveur : 3, sans
  reconnexion.

## Côté serveur

`mux::server::control` dans la boucle `poll` existante (un seul thread, rien de bloquant) :

- `Client` ([src/mux/server/mod.rs:265](../../../src/mux/server/mod.rs)) gagne un `role`
  (`Window` / `Control`) et, pour un client de pilotage, `watch: Option<Watch>` (types voulus).
- **`list`** : le serveur envoie `Command { action: Describe }` à chaque fenêtre attachée
  pilotable et attend toutes les réponses (2 s au plus, une fenêtre muette est listée sans
  détail avec `"responding": false`). La fenêtre donne ses onglets, ses titres et la commande
  en cours ; le serveur ajoute lui-même le répertoire et le programme au premier plan de
  chaque pane, lus sur ses PTY. Les fenêtres détachées sont décrites depuis leur blob
  de layout (`mux::layout::Layout`, [src/mux/layout.rs:33](../../../src/mux/layout.rs)) :
  onglets, titres, et, par pane, répertoire et programme au premier plan déjà lus par
  `pty.rs` pour `QueryCwd` / `QueryForeground`.
- **Résolution de la cible** : sur ce même `Snapshot`, par `control::target` (pur, testé
  seul). Une action sur une cible attachée devient un `Command` vers sa fenêtre ; sur une
  cible détachée, le serveur l'exécute.
- **Actions sur une fenêtre détachée** : `send-text` écrit dans la file d'entrée du pane ;
  `send-key` aussi, après un rejeu qui donne le mode du terminal ; un `send-text` attend
  derrière un `send-key` du même pane, pour garder l'ordre ; `close` retire les panes du
  registre et arrête leurs programmes, quel que soit `on_close` ; `get-text` passe par le
  rejeu. `show` : le serveur ne lance pas de fenêtre (l'affichage et l'environnement sont
  ceux de la commande), il répond `Reply::Attach { window, kind }`, `graphene ctl` lance
  `graphene [--quick] --attach <window>`, et la réponse finale vient au rattachement (10 s au
  plus). Fenêtre normale déjà ouverte : succès immédiat.
  `new-tab`, `split`, `focus`, `open-layout` : `ControlError::Detached`.
- **Événements du serveur** : `window-opened` (`CreateWindow`, `Attach`), `window-detached`,
  `window-closed`, trouvés en comparant le registre d'un tour de boucle à l'autre, et
  `pane-exited` (`PaneExited`, avec le code de sortie). Pour une fenêtre détachée, aussi
  `pane-closed` et `tab-closed`. Ceux des fenêtres arrivent par `ClientMessage::Event`.
- **Lecteur lent** : au-delà de 1 Mio d'événements en attente, l'abonné est abandonné avec
  `EventsLost` ; ni le serveur ni les fenêtres ne l'attendent.

### Rejeu headless (fenêtres détachées)

`mux::control::headless::run(recording, config, action) -> Outcome` : le `PaneOutput` des
fenêtres avec un `Term<VoidListener>` de la taille du PTY (lue sur le PTY ; les tailles
précédentes ne sont pas dans le journal) et une `Timeline` de la
taille d'historique configurée, nourris par le même `OutputReader`
([src/terminal/pty.rs:251](../../../src/terminal/pty.rs)) que le thread `mux reader` utilise
pour un `Replay`. Construits à la demande, jetés après la réponse : aucun état gardé.

- Le jeton de session du pane (dans `PaneLayout`) est donné à l'`OutputReader`, sans quoi les
  signaux de bloc seraient ignorés. Les segments gardés pour les marque-pages sont rejoués
  avant le journal.
- Les fichiers temporaires et mémoires partagées d'images, que leur lecture supprime, sont
  laissés à la fenêtre qui reprendra le pane.
- Le coût (jusqu'à 64 Mio de journal) bloque la boucle : le rejeu tourne dans un thread
  `mux-control-replay`, qui reçoit une copie du journal et renvoie le texte par un canal
  réveillant la boucle par le tube de `wake.rs`. Un seul rejeu à la fois ; les suivants
  attendent, 10 s au plus (`ReplayTimeout`). Un thread qui panique ou ne démarre pas répond
  `ReplayFailed`. Fenêtre reprise entre-temps : l'action lui est relayée.

## Côté fenêtre

`app::control` :

- Le thread `mux reader` passe `Command` au thread UI par `UserEvent::Control { request,
  action, target }` (`client::ControlCommand`, variant à côté de `UserEvent::Quick`,
  [src/terminal/mod.rs:46](../../../src/terminal/mod.rs)). La réponse repart par la `Connection`
  en `CommandDone`.
- **Exécution** : chaque action réutilise les fonctions derrière `run_action`
  (`Session::new_tab_with`, `split_with`, `close`, `close_keeping`), pour un résultat
  identique à un raccourci ; `run_action` lui-même ne rend ni les ids créés ni les échecs, et
  `ClosePane` / `Quit` peuvent ouvrir une boîte de dialogue. `PaneStart`
  ([src/app/panes.rs](../../../src/app/panes.rs)) porte le profil et les surcharges `--cwd` et
  `-- <commande>` du pane créé, qui l'emportent sur ceux du profil ; les layouts passent par
  `Session::append_layout`, commun avec `open_layout` de [Layouts](../layouts/technical.md#accès-une-fois-lancé).
- `send-text` et `send-key` n'écrivent que dans le pane cible, jamais dans ceux de la saisie
  groupée ; un retour à la ligne est la touche `Entrée`, sans collage encadré.
- `close` d'une fenêtre suit `window.on_close` sans boîte de dialogue : `ask` vaut `stop`
  (personne n'est là pour répondre ; le script a demandé la fermeture).
- `focus` montre l'onglet, donne le focus au pane, puis `Window::focus_window` (sous
  Wayland, le compositeur peut le refuser ; la réponse le signale par `"raised": false`
  quand winit ne peut pas le garantir).
- **`get-text`** : `--screen` donne les dernières lignes du pane, autant que l'écran en
  compte et depuis le dernier effacement, à travers les blocs (la grille du `Term` ne contient
  que le bloc courant : après une commande, elle se réduit au prompt) ; sur l'écran
  alternatif, sa grille. `--history` donne tout le
  défilement (blocs repliés compris, dépliés dans le texte) ; `--block <n>` réutilise
  `block_actions::text` ([src/timeline/block_actions.rs:79](../../../src/timeline/block_actions.rs))
  pour la commande et la sortie, et ajoute le `Status`. `--ansi` reconstruit les SGR depuis
  les attributs des cellules, par le rendu ANSI de l'export. Tout est dans
  `timeline::pane_text` et `mux::control::text::read`, qui ne prennent qu'un `Term` et une
  `Timeline` : le rejeu headless les réutilise. Un texte trop long pour un message est refusé
  (`TextTooLong`).
- **Événements** (si `Watching { on: true }`) :
  - `command-finished` (commande, code, durée) depuis `PaneNotice::CommandFinished`, pris
    là où les notices sont déjà relevées ([src/app/terminal_events.rs:38](../../../src/app/terminal_events.rs)) ;
  - `tab-opened` / `tab-closed`, `pane-opened` / `pane-closed`, `focus-changed`, émis par
    `app::control` à partir des changements du `Workspace` (comparaison avec l'état envoyé
    au dernier événement, pour ne rien rater quelle que soit l'origine du changement) ;
  - une fenêtre qui s'ouvre ou se ferme vaut pour ses onglets et ses panes ; un pane changé
    d'onglet ne donne que l'événement de l'onglet.
- Une fenêtre en repli local n'a pas de `Connection` : rien de tout cela ne s'y active.

## Nouvelle fenêtre

`new-window` (et `new-tab` sans cible ni fenêtre attachée pilotable) : le serveur tire un
jeton et répond d'abord `Reply::Open { token }`, puis `ctl` lance
`graphene --control-token <uuid> --control-start <json>` détaché (`setsid`,
`Launcher::open_window`, commun avec `spawn_window`) et attend la réponse finale sur la même
connexion. Pilotage désactivé : `Disabled` au lieu de `Open`, aucune fenêtre n'est lancée.

- `--control-start` porte titre, répertoire, commande, profil et layout (`WindowStart`) en un seul argument
  JSON, qu'aucune valeur de l'utilisateur ne peut faire prendre pour une autre option.
- `--control-token` rejoint `HIDDEN_VALUED` ([src/main.rs:165](../../../src/main.rs)) : la
  fenêtre ne restaure pas la session et ne reprend pas de fenêtre détachée (comme un
  lancement avec `-e`), et envoie le jeton dans son `CreateWindow`.
- Le serveur garde la requête de `ctl` jusqu'au `CreateWindow` qui porte son jeton, puis
  répond avec les ids de la fenêtre, de son onglet et de son pane. L'onglet n'est connu que
  de la fenêtre : après son premier `Spawned`, le serveur lui envoie `Describe`. Délai : 10 s
  (un premier lancement démarre le serveur et le GPU), `ControlError::NotOpened`.
- Échecs : fenêtre partie après son `CreateWindow` (`WindowGone`), programme introuvable
  (`SpawnFailed`), processus terminé avant (vu par `ctl`, qui l'attend). `ctl` parti : la
  requête est oubliée, la fenêtre reste une fenêtre comme les autres.
- `new-window` ne prend pas de cible.
- `open-layout` sans cible ouvre une fenêtre dans les mêmes cas que `new-tab`.

## Profils et layouts

- Un nom est celui du fichier, comme dans l'interface. `mux::control::named` le vérifie avant
  toute ouverture : dans `ctl` après `Reply::Open` pour une nouvelle fenêtre, sinon dans la
  fenêtre. Erreurs `UnknownProfile`, `UnknownLayout`, `InvalidLayout` (fichier qui ne donne
  aucun onglet), code 1. Une erreur partielle ouvre le reste, avec le bandeau.
- `--layout` exclut `--profile`, `--title` et `-- <commande>` (erreur d'usage, code 2) : un
  layout les donne pour chaque pane. `--cwd` reste permis, pour les panes sans répertoire.
- Aucun pane du layout ne démarre : la nouvelle fenêtre se ferme et `ctl` reçoit une erreur.
- Aucun serveur joignable : `ctl` le démarre par le même `Launcher` que les fenêtres, puis
  continue. Les autres actions sans serveur échouent avec le code 3.

## Terminal rapide

Pilotable comme une fenêtre : son `Layout` est de `WindowKind::Quick`
([src/state/session.rs:43](../../../src/state/session.rs)), `list` le montre avec
`"kind": "quick"` (`--match kind:quick`) et `"hidden": true` quand il est masqué. `show` /
`hide` sont relayés à sa fenêtre, qui en fait un `QuickCommand::Show` / `Hide`
([src/quick_terminal/mod.rs:29](../../../src/quick_terminal/mod.rs)) avant de répondre. Les
deux sont idempotents (`QuickStep`).

- **Non lancé** : `show --match kind:quick` reçoit `Reply::StartQuick` (`ctl` démarre le
  serveur au besoin) et passe par le socket du terminal rapide, sinon lance
  `graphene --quick --show`. Pas `--quick-toggle` : deux `show` simultanés, ou un terminal
  rapide en cours de démarrage, le masqueraient. `hide` répond `NoQuick`.
- **Détaché** (processus tué) : `show` le rouvre par `--attach`, refusé (`QuickRunning`) si un
  autre tourne ; `hide` répond `NoQuick`. `kind:quick` désigne d'abord celui qui tourne.
- **Fenêtre normale** : `hide` répond `NotQuick`.
- **`new-tab` sans cible** : un terminal rapide masqué ne compte pas comme une fenêtre
  ouverte, une nouvelle fenêtre s'ouvre. Pour les autres actions sans cible, il passe après
  les fenêtres à l'écran.
- **Événements** : pas de type propre ; `show` donne `focus-changed` quand il reçoit le focus.

## Conséquences vérifiées

- `ServerMessage` / `ClientMessage` : nouveaux types d'octet, sans toucher aux existants ;
  les tests d'octets figés de `Hello` / `Upgrade` ne changent pas.
- `handoff` : `FORMAT` 3, lecteur des formats 1 et 2 conservé, nouvelle fixture ; un état
  écrit par une ancienne version reste lisible.
- `Spawned` gagne l'UUID du pane, `WindowCreated` celui de la fenêtre, `Attached` ceux de la
  fenêtre et de ses panes (`serde(default)`).
- `workspace::Tab` gagne `id: Uuid` : `Tab::new` et `Workspace::restore` le reprennent du
  snapshot ou en tirent un ; `DetachPane` (pane vers nouvel onglet) en tire un nouveau.
- `config` : clé `window.remote_control`, `config.default.toml`, section Window des
  réglages (`settings/model.rs`), pages de configuration en / fr.
- `main.rs` : `ctl` doit être le premier argument ; `graphene --no-restore ctl` reste une
  erreur d'argument inconnu.
- Dépend de [Layouts](../layouts/overview.md) : `Launch`, `Session::open_layout` et les
  profils doivent exister avant les actions `--profile`, `--layout` et `open-layout`.

## Tests

- `mux::control::cli` : analyse de chaque action, erreurs d'usage, sortie lisible et JSON
  (purs).
- `mux::control::target` : ids, filtres, pane courant, ambiguïté (purs, sur des `Snapshot`
  construits à la main).
- `mux::protocol` : aller-retour de chaque nouveau message.
- `mux::server` : bout en bout avec `testing::RemoteShell` et un faux client de pilotage :
  `list` avec une fenêtre attachée et une détachée, relais et délai, `send-text` sur une
  détachée, `Watching`, désactivation, `--control-token`.
- `headless` : rejeu d'un journal avec blocs, `--block 1` identique au texte d'une fenêtre.
- `handoff` : fixture du format 3, lecture des formats 1 et 2.
- `app::control` : chaque action sur un `Workspace` de test, événements émis par différence.

## Documentation

- Page `remote-control.md` dans les cinq langues (actions,
  ciblage, sortie, codes de sortie, limites : repli local, fenêtres détachées, Wayland et le
  focus), liée depuis les index.
- `configuration.md` dans les cinq langues : `window.remote_control`.
- `README.md` / `README.fr.md` : **Features** et ligne **Comparison** (Kitty, WezTerm,
  iTerm2, Ghostty : à vérifier avant de remplir).
- `docs/dev/architecture.md` : modules, protocole, serveur, fenêtre ; `docs/dev/decisions.md` :
  routage par le serveur, UUID v7.
- `--help` de `graphene` mentionne `ctl`.
- Changesets : `feature` (pilotage externe).

## Découpage en tâches d'implémentation

| # | Tâche | Dépend de |
|---|-------|-----------|
| [#416](https://github.com/marmotz/graphene-term/issues/416) | Pilotage : identifiants UUID des fenêtres, onglets et panes | — |
| [#417](https://github.com/marmotz/graphene-term/issues/417) | Pilotage : graphene ctl, canal de pilotage du serveur, list et ciblage | #416 |
| [#418](https://github.com/marmotz/graphene-term/issues/418) | Pilotage : ouvrir, fermer, focus et envoi de texte dans une fenêtre attachée | #417 |
| [#419](https://github.com/marmotz/graphene-term/issues/419) | Pilotage : nouvelle fenêtre et démarrage du serveur par graphene ctl | #418 |
| [#420](https://github.com/marmotz/graphene-term/issues/420) | Pilotage : lire l'écran, l'historique et les blocs d'un pane attaché | #417 |
| [#421](https://github.com/marmotz/graphene-term/issues/421) | Pilotage : fenêtres détachées (rejeu headless, texte, fermeture, réouverture) | #418, #420 |
| [#422](https://github.com/marmotz/graphene-term/issues/422) | Pilotage : flux d'événements graphene ctl watch | #417 |
| [#423](https://github.com/marmotz/graphene-term/issues/423) | Pilotage : terminal rapide (list, show, hide) | #418 |
| [#424](https://github.com/marmotz/graphene-term/issues/424) | Pilotage : layouts et profils (--profile, --layout, open-layout) | #418, #419, #382, #384 |
