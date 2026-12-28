# Gestionnaire d'hôtes SSH : conception technique

Cadrage produit : [overview.md](overview.md).

## 1. Lecture de `~/.ssh/config`

Aucun parsing n'existe en Rust : seul le wrapper appelle `ssh -G`.

Nouveau module `src/config/ssh_config.rs` (famille `config`, tests dans
`ssh_config/tests.rs`, `docs/dev/architecture/modules.md` à jour si la famille change) :

- `hosts(home: &Path) -> Vec<String>` : noms des lignes `Host` (plusieurs par ligne),
  dans l'ordre de lecture, sans doublon.
- Ignorés : motifs avec `*`, `?` ou `!`, noms commençant par `-`. Les blocs `Match` ne
  donnent pas de nom.
- `Include` : suivi où qu'il apparaisse, chemins relatifs à `~/.ssh`, `~` développé,
  jokers, profondeur maximale 16 (limite d'OpenSSH).
- Fichier absent : liste vide. Fichier illisible : `log::warn!`, les autres sont lus.
- Dépendance ajoutée : `glob = "0.3"` pour les jokers d'`Include`. Écarté : un crate de
  parsing `ssh_config`, inutile pour ne lire que `Host` et `Include`.

La lecture se fait à chaque ouverture de la palette (`Session::open_palette`,
`src/app/overlays.rs:250`), qui reconstruit déjà toutes ses entrées. Pas de watcher :
`src/config/watcher.rs` ne couvre que le dossier de Graphene. `/etc/ssh/ssh_config` n'est
pas lu.

## 2. Palette

Dans `src/renderer/chrome/command_palette.rs` :

- `Command::Host(String)` (`:89`), entrées « Se connecter à <hôte> », mot-clé `ssh`. À
  ajouter à `leaves_settings` (`src/app/settings_tab.rs:148`).
- Saisie libre : quand la requête commence par `ssh ` et que la suite est une destination
  valide, `refilter()` (`:794`) place une entrée en tête, sur le modèle de l'entrée
  « secret » (`:837`). Une destination valide est un seul mot, sans `-` initial, composé
  de `[A-Za-z0-9_.@:%+/\[\]-]` (`ssh://` compris).
- Placement : `key()` (`:709`) ignore les modificateurs sur Entrée et le clic appelle
  `choose(index)` (`src/app/overlays.rs:986`). `choose` reçoit les modificateurs pour les
  hôtes : Entrée = nouvel onglet, Maj+Entrée = panneau à droite, Alt+Entrée = panneau en
  dessous ; idem au clic. Le pied de la palette l'indique quand un hôte est sélectionné.
- Récents (`recent_rank`, `:782`) : ajouter un identifiant pour les hôtes.
- Dans un onglet tmux, `split_with` refuse : Maj/Alt+Entrée ouvrent un onglet.

Écarté : trois entrées par hôte, comme pour les profiles (`Launch::NewTab/SplitRight/
SplitDown`). La liste triplerait.

## 3. Ouverture d'un hôte

Même mécanisme que les layouts (`leaf_spawn`, `src/app/layouts.rs:421`) :

- `new_tab_with` / `split_with` (`src/app/panes.rs:195`, `:122`) avec le profile par
  défaut, puis `spec.program = None`. `PaneStart::over` (`:433`) ne sait pas effacer la
  commande d'un profile : ajouter ce cas.
- `Pane.startup_line = "ssh <hôte>"`, tapée par `type_startup_line`
  (`src/terminal/pane.rs:290`). Citation par `command_line` (`layouts.rs:454`, rendu
  `pub(super)`). Comme pour les layouts, l'appeler une fois après le spawn pour un shell
  sans intégration (`layouts.rs:99`).

La ligne entre dans l'historique du shell. Écarté : `ssh` comme programme du panneau (pas
d'intégration, panneau fermé à la coupure).

Aucun changement du protocole mux.

## 4. Règles de profile sur l'alias

Aujourd'hui `host` est le `HostName` résolu : le wrapper annonce `user@$hostname`
(`shell-integration/ssh/graphene-ssh`) et `RuleContext::remote`
(`src/terminal/context.rs:28`) garde ce qui suit `@`.

Décision : une règle `host` est vraie pour l'alias **ou** le `HostName`.

- `graphene-ssh` ajoute un champ à `ssh-mode` : `ssh-mode;id;host;token;alias` (base64).
  L'alias est la destination sans `ssh://`, `user@`, `/` final, ni `:port` (URL seulement).
- `Signal::SshMode`, `Link` et `Level` (`src/timeline/ssh.rs`) reçoivent
  `alias: Option<String>`, avec `#[serde(default)]` sur `Link`. Longueur bornée par
  `MAX_HOST_LEN`.
- `RuleContext` reçoit `host_alias`. Dans `src/config/rules.rs`, `==` et `~` sont vrais si
  l'un des deux correspond ; `!=` et `!~` sont leur négation (vrais si aucun ne
  correspond).

Écarté : un champ `alias` séparé (choix utilisateur).

Inchangé : les clés `[ssh.hosts]` et l'hôte affiché restent sur `user@hostname`. Les
règles ne s'appliquent qu'avec l'intégration active sur l'hôte (mode différent de `off`).

## 5. Reconnexion

### Détection

Proposée quand le `ssh` sort avec **255**. Aujourd'hui :

- à `enter`, le bloc de la commande `ssh` est fermé en `Success` (`ssh.rs:502`) et `Link`
  ne garde pas la commande ;
- `leave` au prompt distant ferme en `Status::Empty` (`ssh.rs:550`) : le 255 est perdu.

Changements :

- `request_mode` (`ssh.rs:299`) enregistre la ligne de commande courante dans
  `Link.command` (`#[serde(default)]`) et marque le bloc courant avec la connexion.
- Trois cas produisent une offre `{ command, from }` (`from` = hôte du niveau où `ssh` a
  été tapé, `None` en local) sur un bloc (`Block.reconnect`) :
  1. `leave` 255 pendant une commande distante : le bloc fermé par `leave` ;
  2. `leave` 255 au prompt distant : `finish_prompt` avec `Failure(255)` au lieu de
     `Empty` (le texte d'erreur de `ssh`, pris par `detach_header`, est conservé) ;
  3. pas de `enter` (échec de connexion, mode `off`, dialogue annulé) : `end` 255 du bloc
     marqué.

Les connexions que le wrapper passe directement à `ssh` avant `ssh-mode` (commande
distante, `-N`, `-T`, `-W`, `RemoteCommand`...) n'envoient aucun signal : pas d'offre.

Faux positif accepté : un `exit` après une commande distante sortie avec 255.

### Reattach

`Block.reconnect` est reconstruit par le rejeu à partir des signaux et de `Link.command`.
Rien ne passe par `SshEvent`, que le client vide au rejeu (`src/mux/client.rs:764`).

### Interface

- Bouton « Reconnecter » sur le bloc, comme le bouton assistant
  (`AssistantButton`, `src/renderer/frame.rs:309`, `offer_assistant` `:1130`,
  `src/renderer/scene.rs:460`), sur la ligne suivante s'il y en a un. Si la carte est trop
  basse, pas de bouton : l'action reste.
- Seul le dernier bloc avec une offre porte le bouton, et plus aucun dès qu'une nouvelle
  connexion est annoncée.
- `Action::SshReconnect`, sans raccourci par défaut : `src/input/mod.rs` (`ALL`, id,
  label, groupe), `src/i18n/actions.rs`, `src/help/actions.rs`,
  `command_palette::available` (nouveau drapeau de `PaneContext`),
  `src/app/keyboard.rs`, `src/app/settings_tab.rs`, `quick_command`
  (`src/app/control.rs:378`).

Écartées : carte recouvrant le panneau, bannière (elle couvre toute la fenêtre).

### Exécution

La commande est relancée comme le bouton **Execute** de l'assistant : `answer::execution`
(`src/assistant/answer.rs:338`) puis `LineRun` (`src/timeline/run.rs`), qui met de côté la
ligne tapée et la restaure ensuite. Conditions : pane au prompt, niveau courant égal à
`from`, shell capable de mettre la ligne de côté. Un refus est signalé comme pour
l'assistant. La vérification `editing` évite de taper dans un programme sur un panneau
rattaché (`integrated: false`).

À sortir de `assistant` si le partage l'impose (`Refusal`, `execution`), vers `terminal`.

## 6. Réglages

Aucune nouvelle clé de configuration.

## 7. Documentation

`docs/en/` : `command-blocks.md#ssh-sessions` (hôtes, reconnexion),
`profiles-and-layouts.md` (alias dans `host`), `tabs-and-panes.md` (palette),
`keybindings.md` ; `README.md` (Features, Comparison après vérification) ;
`docs/dev/architecture/` (signal `ssh-mode`). Traductions et changeset à la fin.

## 8. Tests

- `ssh_config` : `Include`, jokers, motifs ignorés, récursion, fichier absent.
- Palette : saisie libre valide et refusée, placement selon les modificateurs.
- `timeline/ssh` : les trois cas 255, codes autres, `from` imbriqué, restauration des
  `Link` anciens sans `command` ni `alias`.
- `config/rules` : alias, `HostName`, négations.
- Scripts : champ alias envoyé par `graphene-ssh`.
- Rendu : position du bouton avec et sans bouton assistant.

## Découpage en tâches d'implémentation

- [#734](https://github.com/marmotz/graphene-term/issues/734) : Lecture de `~/.ssh/config`
- [#736](https://github.com/marmotz/graphene-term/issues/736) : Palette et ouverture d'un hôte (après #734)
- [#738](https://github.com/marmotz/graphene-term/issues/738) : Règles de profile sur l'alias
- [#740](https://github.com/marmotz/graphene-term/issues/740) : Détection des connexions à reconnecter
- [#742](https://github.com/marmotz/graphene-term/issues/742) : Bouton et action « Reconnecter » (après #740)
