[English](../en/command-blocks.md) · [Español](../es/command-blocks.md) · [Deutsch](../de/command-blocks.md) · [Italiano](../it/command-blocks.md)

# Blocs de commande

Avec zsh, bash ou fish, Graphene regroupe chaque commande et sa sortie dans un
**bloc** : une carte avec une barre colorée qui indique si la commande a réussi, que
vous pouvez sélectionner, copier et replier.

Les raccourcis de l'application cités sur cette page sont ceux de Linux. Sous macOS ils utilisent `Cmd` : voir [Raccourcis macOS](keybindings.md#raccourcis-macos).

- [Intégration shell](#intégration-shell)
- [Shells tapés dans un shell intégré](#shells-tapés-dans-un-shell-intégré)
- [Shells sans l'intégration](#shells-sans-lintégration)
- [Sessions SSH](#sessions-ssh)
- [Blocs](#blocs)
- [Ligne d'en-tête](#ligne-den-tête)
- [Sélectionner un bloc](#sélectionner-un-bloc)
- [Copier une commande ou sa sortie](#copier-une-commande-ou-sa-sortie)
- [Replier](#replier)
- [Signets](#signets)
- [Défilement](#défilement)
- [Rechercher dans l'historique](#rechercher-dans-lhistorique)

## Intégration shell

Les blocs ont besoin de savoir où chaque commande commence et se termine. Graphene
l'apprend grâce à un petit script d'intégration qu'il charge dans votre shell au
moment de le lancer.

- **Shells pris en charge** : zsh, bash et fish, lus dans la variable d'environnement
  `SHELL`.
- **Rien à installer** : vos fichiers de configuration (`.zshrc`, `.bashrc`,
  `config.fish`...) ne sont pas modifiés, et ils sont chargés comme d'habitude. Les
  thèmes d'invite comme powerlevel10k continuent de fonctionner.
- **Le shell lancé par Graphene** est intégré, ainsi que les hôtes que vous joignez
  avec `ssh` depuis celui-ci (voir [Sessions SSH](#sessions-ssh)), les
  [shells que vous y tapez](#shells-tapés-dans-un-shell-intégré) et ceux que vous
  [ouvrez avec `sudo`](#shells-ouverts-avec-sudo),
  [`su`](#shells-ouverts-avec-su) ou [dans un conteneur](#shells-ouverts-dans-un-conteneur).
  Un autre shell lancé dedans (comme `kubectl exec`) a des blocs quand il envoie les
  marques standard (voir
  [Shells dans un shell intégré](#shells-dans-un-shell-intégré)).
- **macOS** : le shell démarre comme shell de connexion, comme dans Terminal.app. Le
  Bash du système (3.2) a les blocs mais pas l'[éditeur de saisie](input-editor.md) ;
  zsh, le shell par défaut de macOS, est entièrement pris en charge.
- Les autres shells (nushell, xonsh...) fonctionnent normalement. Ils ont des blocs quand
  ils envoient les marques standard (voir [Shells sans l'intégration](#shells-sans-lintégration)).

Pour lancer le shell sans l'intégration, définissez `GRAPHENE_SHELL_INTEGRATION=0` dans
l'environnement de Graphene :

```bash
GRAPHENE_SHELL_INTEGRATION=0 graphene
```

## Shells tapés dans un shell intégré

Tapez `bash`, `zsh` ou `fish` dans un shell intégré : le nouveau shell est intégré lui
aussi, sans rien à configurer. Ses commandes forment des blocs complets, avec leur ligne de
commande, leur statut, leur répertoire, la copie, la relance, la recherche dans
l'historique et l'[éditeur de saisie](input-editor.md). Il en va de même dans les shells
que vous lancez à partir de là, et sur un hôte joint avec `ssh`.

- **Ce qui est intégré** : un shell que vous utilisez vous-même, seul ou avec `-i`, `-l`
  ou `--login` (aussi `-P` et `--private` pour fish). Avec quoi que ce soit d'autre (un
  script, `-c`, une autre option), dans un tube ou dans un script, la commande s'exécute
  telle que vous l'avez tapée.
- **Le premier bloc** est celui de la commande que vous avez tapée (`bash`) : il se termine
  au démarrage du nouveau shell. Les blocs suivants sont ceux de ce shell, jusqu'à ce
  qu'il se ferme.
- **Votre configuration l'emporte** : une fonction à vous nommée `bash`, `zsh` ou `fish`
  n'est pas touchée, et `command bash` lance un shell ordinaire. Un shell lancé autrement
  (par son chemin, comme `/bin/bash`, ou avec `exec`) est ordinaire.
- **Notification** : aucune n'annonce la fin du shell que vous avez tapé.
- **Pour le désactiver** : décochez **Intégrer les sous-shells** dans la section
  **Historique** de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres), ou
  mettez [`scrollback.subshell_integration`](configuration.md#scrollback) à `false`. Cela
  s'applique dès la commande suivante, aussi dans les shells déjà ouverts.

Un fichier de démarrage du nouveau shell qui le remplace (`exec fish` à la fin de
`~/.bashrc`) le laisse sans blocs : tapez-y `command bash`, ou désactivez le réglage.

### Shells ouverts avec sudo

Un shell ouvert avec `sudo` dans un shell intégré est intégré lui aussi, sans rien à
configurer : `sudo -i`, puis chaque commande que vous tapez forme un bloc complet, tout
comme un `bash` tapé là.

- **Ce qui est intégré** : `sudo -i`, `sudo -s`, `sudo bash` (ou `zsh`, `fish`),
  `sudo su` et `sudo su -`, aussi pour un autre utilisateur (`sudo -u utilisateur -i`,
  `sudo su - utilisateur`), quand le shell à ouvrir est bash, zsh ou fish. Tout autre
  usage de `sudo` (une commande, `-l`, `-v`, `-k`, `-e`, `-b`, une autre option, un tube,
  un script) s'exécute tel que vous l'avez tapé. `sudo su` demande le `su` de
  util-linux, comme `su` ci-dessous, et `sudo -u utilisateur su` n'est pas intégré.
- **Mot de passe** : `sudo` le demande comme d'habitude, une seule fois.
- **Vos règles sudoers s'appliquent** : `sudo` reçoit la demande du même shell ou `su` que
  celui tapé, avec des arguments qui démarrent l'intégration. Une règle qui fixe aussi ces
  arguments (comme `/bin/bash ""`) les refuse : tapez-y `command sudo`. Les journaux de
  `sudo` montrent cette ligne de commande plus longue.
- **Rien n'est laissé** : les scripts sont copiés dans des dossiers de `/tmp`, supprimés à
  la fin du shell. Rien n'est écrit dans votre dossier personnel ni dans celui de l'autre
  utilisateur.
- **Comme shell de connexion** : `sudo -i` démarre dans le dossier personnel de
  l'utilisateur et lit ses fichiers de connexion. Dans bash, quittez-le avec `exit` ou
  `Ctrl+D` : `logout` et `~/.bash_logout` n'y fonctionnent pas, et c'est le service PAM de
  `sudo` qui s'applique au lieu de `sudo-i`.
- **Votre configuration l'emporte** : une fonction ou un alias à vous nommé `sudo` est
  utilisé tel que vous l'avez écrit (`alias sudo='sudo '` garde l'intégration), et
  `command sudo` ouvre un shell ordinaire. Le même réglage le désactive.

### Shells ouverts avec su

Un shell ouvert avec `su` dans un shell intégré est intégré lui aussi, sans rien à
configurer : `su -`, puis chaque commande que vous tapez forme un bloc complet.

- **Ce qui est intégré** : `su`, `su -` (ou `su -l`, `su --login`), `su utilisateur` et
  `su - utilisateur`, quand le shell de cet utilisateur est bash, zsh ou fish. Tout le
  reste (`-c`, `-s`, `-p`, une autre option, un tube, un script) s'exécute tel que vous
  l'avez tapé.
- **Linux seulement** : le `su` de util-linux, que fournissent la plupart des
  distributions. Avec un autre (macOS, BSD, BusyBox, shadow), `su` s'exécute tel que vous
  l'avez tapé ; voir [shells dans un shell intégré](#shells-dans-un-shell-intégré).
- **Mot de passe** : `su` le demande comme d'habitude, une seule fois.
- **Rien ne reste** : comme avec `sudo`, les scripts sont copiés dans des dossiers de
  `/tmp`, supprimés à la fin du shell.
- **Fichiers de connexion** : avec `su -`, les fichiers de connexion de l'utilisateur
  (comme `/etc/profile` ou `~/.bash_profile`) peuvent être lus deux fois.
- **Votre configuration l'emporte** : une fonction ou un alias à vous nommé `su` est
  utilisé tel que vous l'avez écrit, et `command su` ouvre un shell ordinaire. Le même
  réglage le désactive.

### Shells ouverts dans un conteneur

Un shell ouvert dans un conteneur avec `docker` ou `podman` depuis un shell intégré est
intégré lui aussi, sans rien configurer : `docker exec -it mon-conteneur bash`, puis chaque
commande tapée forme un bloc complet.

- **Ce qui est intégré** : `exec -it`, `run -it` et `compose exec` (aussi écrits
  `container exec` et `container run`), avec `docker` ou `podman`, quand vous nommez
  `bash`, `zsh` ou `fish`, seul ou par son chemin, avec au plus `-i`, `-l` ou `--login`.
  Les options courantes (`-u`, `-w`, `-e`, `--name`, `-v`, `--rm`, `--context`, `-f`...)
  sont conservées.
- **Ce qui s'exécute tel que vous l'avez tapé** : une autre commande ou un autre shell
  (`sh`), un script ou `-c`, sans terminal (`-t` absent, `compose exec -T`), un conteneur
  détaché (`-d`), un tube, un script, une option que Graphene ne connaît pas, et
  `compose run`.
- **Images avec un point d'entrée** : `run` n'est intégré que pour une image déjà présente
  sur votre machine et sans `ENTRYPOINT`, et sans `--entrypoint` ni `--pull=always` : un
  point d'entrée recevrait les arguments ajoutés pour l'intégration. `exec` sur le
  conteneur démarré est intégré.
- **Dans le conteneur** : ses blocs sont ceux d'une autre machine : ils affichent le nom du
  conteneur ou du service, et leurs chemins ne sont pas cliquables.
- **Ce qu'il faut au conteneur** : `sh`, `base64` et un `/tmp` accessible en écriture, où
  les scripts sont gardés tant que le shell tourne. Sinon, vous avez le shell simple.
- **Ligne de commande du conteneur** : le moteur lance le shell que vous avez nommé, avec
  des arguments qui démarrent l'intégration. `docker ps` et `docker inspect` les affichent
  pour un conteneur de `run`.
- **Votre configuration l'emporte** : une fonction ou un alias à vous nommé `docker` ou
  `podman` est utilisé tel que vous l'avez écrit, de même que `sudo docker`.
  `command docker` ouvre un shell simple. Le même réglage désactive l'intégration.

## Shells sans l'intégration

Beaucoup de shells savent marquer le début et la fin d'une commande avec les séquences
standard OSC 133. Dans un shell lancé par Graphene sans son intégration, Graphene découpe
les blocs à ces marques.

- **nushell** : rien à configurer, il envoie les marques par défaut.
- **bash ou zsh sans l'intégration** : envoyez les marques vous-même, comme ci-dessous.
- **Ce qu'un tel bloc a** : le découpage entre les commandes, le statut et la durée, le
  repli, la copie, les [signets](#signets), l'export, la [vue structurée](#vue-structurée),
  le [filtrage](#filtrer-une-sortie) et les déclencheurs.
- **Ce qu'il n'a pas** : l'[éditeur de saisie](input-editor.md), l'[historique des
  blocs](#historique-des-blocs) et la [relance](#relancer-une-commande). Copier la
  commande prend la dernière ligne de l'en-tête du bloc.
- Seuls le début (`133;C`) et la fin (`133;D`) d'une commande sont lus, jamais les marques
  de l'invite, que les thèmes d'invite réécrivent.
- Dans un shell avec l'intégration, qui découpe lui-même ses blocs, les marques qu'il
  envoie sont ignorées. Elles sont lues dans les
  [shells lancés dedans](#shells-dans-un-shell-intégré).
- Les marques ne sont pas authentifiées : un fichier qui en contient, affiché à l'écran,
  découpe aussi des blocs.

Pour bash 4.4 ou plus récent, dans `~/.bashrc` :

```bash
PS0='\e]133;C\a'
PROMPT_COMMAND='printf "\033]133;D;%s\007" "$?"'
```

Pour zsh, dans `~/.zshrc` :

```zsh
preexec() { print -n '\e]133;C\a' }
precmd() { print -n "\e]133;D;$?\a" }
```

Pour désactiver ce découpage, décochez **Blocs par les marques standard** dans la section **Historique** de la
[fenêtre des paramètres](configuration.md#fenêtre-des-paramètres), ou mettez
[`scrollback.standard_marks`](configuration.md#scrollback) à `false`. Un bloc déjà ouvert
se termine encore à sa marque.

### Shells dans un shell intégré

Un shell lancé par une commande d'un shell intégré, comme `kubectl exec`, est
lui aussi découpé en blocs quand il envoie les marques. Cela fonctionne aussi dans une
[session SSH](#sessions-ssh). Les
[shells que vous tapez](#shells-tapés-dans-un-shell-intégré) et ceux
ouverts avec [`sudo`](#shells-ouverts-avec-sudo),
[`su`](#shells-ouverts-avec-su) ou [dans un conteneur](#shells-ouverts-dans-un-conteneur)
n'ont besoin de rien de tout cela.

- **Dès sa première commande** : le bloc de la commande externe (`su`) se termine là,
  et les blocs suivants sont ceux du shell interne, jusqu'à la fin de la commande externe.
- **Ce qu'ont les blocs internes** : la même chose que dans un
  [shell sans l'intégration](#shells-sans-lintégration).
- **Notification** : celle de la commande externe annonce sa fin, avec son statut et sa
  durée totale.
- **Avant la première coupe** : avec une invite sur plusieurs lignes, ses premières lignes
  restent à la fin du bloc de la commande externe, pour la première commande interne
  seulement.
- Une commande qui n'a rien affiché avant la première marque n'est pas découpée.

nushell et fish 4 envoient les marques par défaut. Un bash ou un zsh doit y recevoir les
lignes données plus haut dans son propre fichier de démarrage, car Graphene ne le modifie
pas :

- après `su`, dans le `~/.bashrc` ou le `~/.zshrc` de l'utilisateur vers lequel vous passez ;
- dans un conteneur atteint autrement, dans le `~/.bashrc` de l'utilisateur de l'image, ajoutées dans son
  `Dockerfile` ou tapées à l'invite pour une seule session :

  ```bash
  kubectl exec -it my-pod -- bash
  PS0='\e]133;C\a'
  PROMPT_COMMAND='printf "\033]133;D;%s\007" "$?"'
  ```


### Répertoire courant

Graphene lit le répertoire courant auprès du shell qu'il a lancé. Un shell lancé dedans
peut être ailleurs : il indique son répertoire avec la séquence standard OSC 7,
`file://hôte/chemin`, que nushell envoie par défaut (sauf sous Windows). Ce répertoire
sert alors aux titres des panneaux et des onglets, aux nouveaux onglets et panneaux et aux
chemins des blocs.

- **Où il est lu** : dans un shell sans l'intégration, et dans un
  [shell dans un shell intégré](#shells-dans-un-shell-intégré), de sa première coupe à sa
  fin.
- **Cette machine seulement** : l'hôte doit être vide, `localhost` ou le nom de cette
  machine, le répertoire d'un conteneur ou d'un hôte distant est donc ignoré.
- **Répertoire où vous ne pouvez pas entrer** (`/root` après `sudo -i`) : il ne sert ni aux
  titres ni aux nouveaux onglets, qui gardent le répertoire du shell lancé par Graphene.
- Désactivé avec les blocs par les marques standard.

Pour qu'un bash ou un zsh indique son répertoire, remplacez la ligne qui envoie la marque
de fin :

```bash
PROMPT_COMMAND='printf "\033]133;D;%s\007\033]7;file://%s%s\007" "$?" "$HOSTNAME" "$PWD"'
```

```zsh
precmd() { print -n "\e]133;D;$?\a\e]7;file://$HOST$PWD\a" }
```

## Sessions SSH

Tapez `ssh hôte` comme d'habitude dans un shell intégré : les commandes lancées sur
l'hôte forment des blocs, avec leur état, le repli, la copie et la recherche dans
l'historique, et l'[éditeur de saisie](input-editor.md) y fonctionne. Il n'y a rien à
installer sur l'hôte. Un `ssh` lancé depuis l'hôte garde aussi l'intégration.

- **Sur l'hôte** : le shell de connexion doit être zsh, bash ou fish, et `base64` doit
  être disponible. Le shell démarre comme shell de connexion.
- **Étiquette d'hôte** : un bloc exécuté sur un hôte affiche `utilisateur@hôte` à
  droite de sa [ligne d'en-tête](#ligne-den-tête), ou de sa première ligne sans elle,
  sauf si la commande va jusque-là. Les titres du panneau
  et de l'onglet deviennent `utilisateur@hôte:répertoire`, sauf si un programme pose
  son propre titre.
- **Sans blocs** : avec un autre shell (sh, ash, nushell...), sans `base64`, ou quand
  les scripts ne peuvent pas être écrits, un encart en bas à droite des panneaux indique
  **Blocs indisponibles sur utilisateur@hôte** avec la raison, et la session continue
  normalement. Un clic ferme l'encart.
- **Connexion coupée** : quand la connexion est perdue à l'invite de l'hôte (`ssh` sort
  avec le code 255), le bloc de cette invite est marqué en échec et garde le message de
  `ssh`. Vous pouvez [vous reconnecter](#reconnexion) depuis là.
- **`ssh` brut** : `command ssh hôte` contourne l'intégration pour une connexion. Une
  fonction `ssh` que vous avez définie l'emporte sur celle de Graphene. Une connexion
  avec une commande distante, sans terminal (`-T`, `-N`, `-W`, `-f`...), ou réglée
  ainsi dans `~/.ssh/config` (`RemoteCommand`, `RequestTTY no`), n'est pas modifiée,
  comme `graphene -e ssh hôte`.

Ce qui est envoyé à l'hôte dépend du mode, réglé pour tous les hôtes ou hôte par hôte
dans la [section `[ssh]`](configuration.md#ssh) de la configuration :

| Mode | Valeur | Effet |
|---|---|---|
| Cache (par défaut) | `"cache"` | Les scripts sont copiés une fois dans `~/.cache/graphene/shell-integration` sur l'hôte et réutilisés. Les versions inutilisées depuis 30 jours sont supprimées. |
| Sans trace | `"ephemeral"` | Les scripts sont envoyés à chaque connexion dans un dossier temporaire, supprimé à la sortie du shell. |
| Demander | `"ask"` | Un dialogue s'ouvre à la première connexion vers un `utilisateur@hôte`. |
| Désactivé | `"off"` | Aucune intégration : un `ssh` brut. |

Le mode et les exceptions par hôte se règlent aussi dans la section **SSH** de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres).

Le dialogue propose **Garder en cache** (`Enter`), **Sans trace** et **Désactiver**, et
mémorise le choix dans la configuration. `Escape` connecte sans intégration et ne
mémorise rien.

Quand le `ssh` a été lancé depuis un hôte, une ligne sous le titre l'indique : **Demandé
depuis user@host**.

### Hôtes dans la palette de commandes

La [palette de commandes](tabs-and-panes.md#palette-de-commandes) liste les hôtes de
`~/.ssh/config` en entrées **Se connecter à**, dans le groupe **Hôtes SSH** ; tapez `ssh`
pour ne voir qu'eux.

- Les noms sont ceux des lignes `Host`, fichiers inclus (`Include`) compris. Les motifs
  (`*`, `?`, `!`) ne sont pas listés. Le fichier est lu à chaque ouverture de la palette,
  et jamais écrit.
- Une destination absente de la liste se tape après `ssh `, par exemple
  `ssh user@serveur` ou `ssh ssh://user@serveur:2222` : son entrée vient en tête. C'est un
  seul mot, les options ne sont donc pas acceptées.
- `Enter` ou un clic ouvre l'hôte dans un nouvel onglet, avec `Shift` dans un panneau à
  droite, avec `Alt` (`Option` sur macOS) dans un panneau en dessous. Le pied de la
  palette rappelle ces touches. Dans un onglet tmux, ou quand le panneau est trop petit
  pour être divisé, un nouvel onglet s'ouvre à la place.
- Le panneau lance le shell du profil par défaut, sans la commande de ce profil, et y
  tape `ssh hôte` : l'intégration ci-dessus s'applique, la ligne est dans l'historique du
  shell, et le panneau reste ouvert après la déconnexion.
- Les règles du [changement automatique](profiles-and-layouts.md#changement-automatique)
  s'appliquent comme pour un `ssh` saisi : `host` correspond au nom listé comme à son
  `HostName`, si bien que `host ~ "prod*"` peut donner à vos hôtes de production leur
  propre apparence.

### Reconnexion

Quand `ssh` échoue ou que sa connexion est coupée (code de sortie 255), le bloc reçoit un bouton
**Reconnecter en SSH** sous son chevron. Il relance la même ligne de commande `ssh`, que vous l'ayez
tapée ou que vous ayez ouvert l'hôte depuis la palette de commandes. Rien n'est retenté tout seul.

- Le bouton n'est que sur le dernier bloc de ce genre, et disparaît dès que vous lancez une autre
  connexion SSH.
- La même action est dans la palette de commandes, et vous pouvez lui associer un raccourci avec
  `ssh_reconnect` (voir [Raccourcis](keybindings.md)).
- La commande ne s'exécute qu'à une invite du shell où vous l'avez tapée : le shell local, ou l'hôte
  depuis lequel vous avez lancé un autre `ssh`. Comme pour
  [relancer une commande](#relancer-une-commande), ce que vous avez tapé est mis de côté, et un message dit
  pourquoi quand rien ne peut être lancé.
- Un bloc trop bas pour contenir le bouton n'en a pas : utilisez la palette de commandes ou votre
  raccourci.
- Une commande distante qui sort elle-même avec le code 255, suivie de la sortie de l'hôte, est
  prise pour une connexion coupée.
- Une connexion qui se fait sans l'intégration à cause de ses options (commande distante, `-N`,
  `-T`...) n'est pas proposée.

## Blocs

Chaque bloc est une carte qui contient l'invite et la commande que vous avez tapée, puis
sa sortie. La barre dans sa marge gauche indique son état :

| Couleur de la barre | Signification                          |
|---------------------|----------------------------------------|
| Jaune               | La commande est en cours d'exécution   |
| Verte               | Elle s'est terminée avec succès (code de sortie 0) |
| Rouge               | Elle a échoué (tout autre code de sortie) |

Tant que le pointeur est dans la marge gauche d’un bloc, sa barre s’élargit, même sur un
bloc sans couleur de statut, le pointeur devient une main et une infobulle indique ce qu’un
clic y fait (voir [Sélectionner un bloc](#sélectionner-un-bloc)).

Une commande en échec se reconnaît aussi sans les couleurs : sa barre est en tirets. Un
interrupteur sous **Blocs en échec**, dans la section **Blocs** de la
[fenêtre des paramètres](configuration.md#fenêtre-des-paramètres), désactive les tirets, comme
la [section `[blocks]`](configuration.md#blocks) de la configuration.

Pendant l'exécution de la commande, la progression qu'elle signale (voir
[Onglets et panneaux](tabs-and-panes.md#progression)) est aussi dessinée sur le bord
inférieur de sa carte.

Les programmes plein écran (`vim`, `htop`, `less`...) fonctionnent comme d'habitude ;
leur écran n'est pas découpé en blocs.

## Ligne d'en-tête

Au-dessus de la commande, chaque bloc qui exécute ou a exécuté une commande a une ligne
d'en-tête. Une invite vide et une ligne abandonnée avec `Ctrl+C` n'en ont pas.

| Élément        | Affiché                                                            |
|----------------|--------------------------------------------------------------------|
| Code de retour | Quand la commande a échoué, sous la forme `✗ 1`, à gauche          |
| Durée          | Quand elle a duré 1 s ou plus, comme `42 s` ou `2 min 13 s` ; elle avance pendant l'exécution |
| Heure de lancement | Quand la commande a été lancée, après la durée, comme `14:32`, avec la date si ce n'est pas aujourd'hui |

Le chevron de repli, l'icône et le nom du [signet](#signets), et l'[hôte](#sessions-ssh)
d'un bloc distant sont à droite de cette ligne. Quand la fenêtre est trop étroite,
l'heure est retirée en premier, puis la durée, et le code de retour reste. Un bloc plus
haut que la fenêtre garde sa ligne d'en-tête et sa commande sous les yeux pendant que sa
sortie défile.

Quand le pointeur survole un bloc, des boutons s'affichent aussi à droite de cette
ligne, chacun nommé par une infobulle :

| Bouton                              | Effet                                             |
|-------------------------------------|---------------------------------------------------|
| **Relancer le bloc**                | [Relance la commande](#relancer-une-commande) de ce bloc ; estompé quand c'est impossible, son info-bulle disant pourquoi, et absent pendant l'exécution |
| **Copier la commande du bloc**      | Copie la commande de ce bloc                      |
| **Copier la sortie du bloc**        | Copie la sortie de ce bloc ; absent pendant l'exécution, et pour une commande sans sortie |
| **Menu du bloc** (`⋯`)              | Ouvre sous le bouton les seules actions de ce bloc ; le clic droit propose aussi celles du panneau |

À leur droite, une case à cocher [sélectionne le bloc](#sélectionner-un-bloc).

Tant qu'un bloc est [surveillé](#relancer-à-chaque-changement), sa ligne d'en-tête indique
**Surveillé**, avec à droite un bouton carré qui arrête la surveillance, visible avec ou sans le
pointeur. La ligne existe pour ce bloc même si tous ses éléments sont désactivés.

Les boutons de copie prennent ce bloc seul, quelle que soit la sélection.

C'est le shell qui donne l'heure de lancement : elle reste donc affichée quand une
fenêtre est reprise ; sur un hôte distant, elle suit l'horloge de cet hôte. Sans elle
(Bash antérieur à 4.2), Graphene utilise sa propre horloge, et une commande encore en cours dans une fenêtre reprise n'affiche pas de durée.

Chaque élément a un interrupteur dans la section **Blocs** de
la [fenêtre des réglages](configuration.md#fenêtre-des-paramètres), et dans la
[section `[blocks]`](configuration.md#blocks) de la configuration. Tous désactivés,
la ligne d'en-tête disparaît, et le chevron, le signet et l'hôte sont sur la première
ligne de la commande.

## Commandes en échec

Quand une des erreurs les plus courantes arrête une commande, une ou deux phrases sous
son bloc disent ce qui s'est passé, sans l'assistant et sans rien envoyer nulle part.
Quand une commande aide à comprendre, elle est écrite dessous avec deux boutons :
**Insérer** la place à l'invite, où rien ne s'exécute tant que vous n'appuyez pas sur
`Entrée`, et **Exécuter** la lance aussitôt ; ce que vous aviez saisi est mis de côté et
revient à l'invite suivante. **Exécuter** n'est pas proposé quand la commande ne tient pas
dans le panneau ou contient des caractères cachés, ni quand le shell ne peut pas mettre la
ligne saisie de côté.

| Erreur                        | Commande suggérée                                              |
|-------------------------------|----------------------------------------------------------------|
| Commande introuvable          | Une recherche de paquet, avec `apt`, `dnf`, `pacman`, `zypper` ou `brew`, selon ce que vous avez |
| Droits refusés                | `chmod +x` pour un script lancé par son chemin, sinon `ls -l`  |
| Fichier ou dossier absent     | `ls -la` du dossier qui devrait le contenir                    |
| Port déjà utilisé             | `ss` sous Linux, `lsof` sous macOS, pour trouver le programme qui l'occupe |
| Disque plein                  | `df -h`                                                        |

L'explication ne s'affiche que sous la dernière commande en échec, et disparaît quand une
autre commande a été exécutée (une ligne vide ou `Ctrl+C` la laissent). Elle est masquée
tant que son bloc est [replié](#replier) et sous les programmes en plein écran. Son texte
ne fait pas partie de la sortie : il n'est pas sélectionnable, et les copies, les exports
et `graphene ctl` l'ignorent. Les boutons ne sont actifs qu'à l'invite.

- Les erreurs sont reconnues au code de retour et aux messages du shell et du système en
  anglais, français, espagnol, allemand et italien. Sans certitude, rien ne s'affiche.
- Après une commande exécutée sur un [hôte distant](#sessions-ssh), ni recherche de paquet
  ni commande de port ne sont proposées, ce système étant inconnu.
- Il faut l'[intégration shell](#intégration-shell), comme pour les blocs eux-mêmes.
- `help.tips = false`, ou **Astuces et explications** dans les paramètres,
  les désactive (voir [Configuration](configuration.md#help)).

## Sélectionner un bloc

| Pour                                     | Utilisez                                                            |
|------------------------------------------|---------------------------------------------------------------------|
| Sélectionner un bloc                     | Cliquez sur son en-tête ou sa barre d’état                          |
| Sélectionner une suite de blocs          | `Maj` + clic sur un en-tête ou une barre d’état                     |
| Ajouter ou retirer un bloc               | `Ctrl` + clic (`Cmd` sous macOS) sur un en-tête ou une barre d’état |
| Ajouter ou retirer un bloc               | Cliquez sur sa case ; `Maj` + clic sélectionne une suite de blocs   |
| Sélectionner le bloc précédent / suivant | `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown`                         |
| Ajouter ou retirer un bloc | **Sélectionner le bloc** / **Désélectionner le bloc** dans le sous-menu **Bloc** du menu du clic droit |
| Sélectionner une suite de blocs | **Sélectionner jusqu’ici** dans le sous-menu **Bloc** |
| Sélectionner tous les blocs | **Sélectionner tous les blocs** dans la palette de commandes |
| Tout désélectionner | **Tout désélectionner** dans le sous-menu **Bloc**, dans le menu du clic droit hors d’un bloc ou la palette de commandes |

La ligne d’en-tête est cliquable en dehors de sa case, de ses boutons et de ses icônes. Faire glisser depuis
cette ligne sélectionne son texte à la place, y compris avec `Maj`, qui étend la sélection
de texte.

Une case à cocher apparaît sur la ligne d’en-tête du bloc survolé, à son extrémité droite, juste avant le chevron de repli.
Dès qu’un bloc est sélectionné, tous les blocs montrent leur case, cochée sur les blocs
sélectionnés. Un clic ajoute le bloc à la sélection ou l’en retire, et `Maj` + clic
sélectionne tous les blocs depuis le dernier cliqué jusqu’à celui-ci. Sans ligne d’en-tête,
les cases n’apparaissent que pendant une sélection, à la fin de la première ligne de chaque
bloc, par-dessus ses trois dernières colonnes. L’invite et les programmes en plein écran
n’en ont pas, et une fenêtre trop étroite pour la case à côté du code de sortie l’omet.

Tant que des blocs sont sélectionnés, une barre en bas du panneau affiche leur nombre,
avec trois boutons. **Copier** copie le texte des blocs sélectionnés, **Exporter** ouvre la
[fenêtre d'export](#exporter-des-blocs) sur ces blocs, et reste grisé tant qu'aucun n'a de commande
terminée, et **Annuler** désélectionne tout. La barre flotte sur les dernières lignes sans
les déplacer, et un programme qui utilise la souris ne reçoit aucun de ses clics.

Le bloc en cours, le dernier du pane (la commande qui tourne ou l'invite en attente de
saisie), se sélectionne aussi : `Ctrl+Shift+PageDown` y mène depuis le dernier bloc
terminé, et le sélectionne directement quand aucun bloc ne l'est. Sur le bloc en cours,
`Ctrl+Shift+PageDown` ne fait plus rien. Pendant que sa commande tourne, sa commande se
copie, mais sa sortie seulement une fois la commande terminée. À l'invite, il n'a rien à
copier.

`Maj` + clic sélectionne tous les blocs depuis le dernier cliqué (sans `Maj`) jusqu'à
celui-ci. `Ctrl` + clic (`Cmd` sous macOS) ajoute un bloc à la sélection, ou l'en retire. Un clic simple
revient à un seul bloc, tout comme un raccourci de navigation, qui part du dernier bloc
cliqué.

Le menu du clic droit d’un bloc, et le menu du bouton de sa ligne d’en-tête, proposent la
même chose sans le clavier. Tous deux commencent par **Copier la commande du bloc**,
**Copier la sortie du bloc** et **Copier le bloc** (la commande, puis sa sortie), pour un bloc terminé, puis rangent le reste dans des
sous-menus : **Bloc** (relancer, copier, exporter, replier, vue structurée, filtre, signet
et sélection), **Données** (les copies d’une [vue structurée](#vue-structurée)) et
**Assistant**. **Sélectionner le bloc** l’ajoute à la sélection. **Sélectionner
jusqu’ici** sélectionne depuis le dernier bloc cliqué ou sélectionné par le menu, et reste
grisé tant qu’il n’y en a pas. **Sélectionner tous les blocs** prend les blocs terminés et
la commande en cours. Ces deux actions n’ont pas de raccourci : vous pouvez leur en
associer un avec `select_all_blocks` et `clear_block_selection` (voir [Raccourcis
clavier](keybindings.md)).

Les raccourcis de copie et de repli agissent sur les blocs sélectionnés. Sans bloc
sélectionné, ils agissent sur le dernier bloc terminé. Avec plusieurs blocs, les textes
copiés sont mis bout à bout, du plus ancien au plus récent, et le repli les replie tous,
ou les déplie tous quand il n'y en a plus à replier. Un clic droit sur un bloc
sélectionné applique le menu à toute la sélection ; sur un autre bloc, à ce bloc seul.

## Copier une commande ou sa sortie

| Copier                                 | Utilisez                                            |
|----------------------------------------|-----------------------------------------------------|
| La commande du bloc                    | `Ctrl+Shift+Alt+C`, ou **Copier la commande du bloc** dans le menu du clic droit |
| La sortie du bloc                      | `Ctrl+Shift+Alt+O`, ou **Copier la sortie du bloc** dans le menu du clic droit  |
| La commande et sa sortie               | **Copier le bloc** dans le menu du clic droit                                   |

Les [boutons de la ligne d'en-tête](#ligne-den-tête) les copient aussi, à la souris.

Le texte part dans le presse-papiers, nettoyé comme pour toute copie (voir
[Sélection et presse-papiers](selection-and-clipboard.md#ce-qui-est-copié)).

L'assistant peut être interrogé sur un bloc : voir [Depuis un bloc](assistant.md#depuis-un-bloc).

## Relancer une commande

**Relancer le bloc**, dans le sous-menu **Bloc** du menu du clic droit, la palette de commandes ou les
[boutons de la ligne d'en-tête](#ligne-den-tête), relance la commande d'un bloc à l'invite. Elle n'a
pas de raccourci : vous pouvez en associer un à `rerun_block` (voir [Raccourcis](keybindings.md)).
Elle agit sur un seul bloc : s'il y en a plusieurs sélectionnés, le plus récent ; sans sélection, le
dernier bloc terminé.

Ce que vous avez saisi à l'invite est mis de côté et revient à la suivante, et la commande entre dans
l'historique du shell comme si vous l'aviez saisie.

Elle est indisponible, le menu et le bouton disant pourquoi, quand :

- le shell n'attend pas à son invite, ou n'a pas d'intégration capable de mettre de côté ce qui est
  saisi ;
- le bloc n'a pas de commande : invite vide ou ligne abandonnée avec `Ctrl+C` ;
- l'invite est sur un autre [hôte](#sessions-ssh) que celui où la commande a été lancée ;
- la commande contient des caractères cachés ou de contrôle, ou plusieurs lignes que le shell
  exécuterait une à une.

La palette de commandes ne la propose que lorsqu'elle peut être lancée.

### Dans le répertoire du bloc

Quand l'invite n'est plus dans le répertoire où la commande a été lancée, une boîte de dialogue
demande où la relancer :

- **Répertoire d'origine** (`Entrée`) l'exécute là-bas. Aucun `cd` n'apparaît, ni dans le terminal ni
  dans l'historique du shell, et le shell est de retour dans le répertoire courant à l'invite
  suivante, avec son répertoire précédent (`cd -`) et le code de sortie de la commande. Un `cd` fait
  par la commande elle-même est donc annulé.
- **Lancer ici** l'exécute dans le répertoire courant.
- **Annuler** (`Échap`) ne lance rien.

Si le répertoire est inaccessible, par exemple parce qu'il a été supprimé, rien n'est lancé et un
message le signale.

Un shell démarré avant cette version de Graphene, ou dont le collage encadré est désactivé, ne peut
pas changer de répertoire pour une seule commande : la boîte ne propose alors que **Lancer ici**. Avec
bash, l'invite n'est pas redessinée après le changement de répertoire : elle montre encore le
répertoire courant devant la commande ; le bloc enregistre le bon. zsh n'exécute pas vos hooks de
changement de répertoire (`chpwd`, et `direnv` avec eux) pour ce changement.

## Relancer à chaque changement

**Relancer le bloc à chaque changement**, dans le sous-menu **Bloc** du menu du clic droit ou la palette de commandes,
relance la commande d'un bloc dès qu'un fichier change, pour garder à jour le résultat de tests ou
d'une compilation. Elle n'a pas de raccourci : vous pouvez en associer un à `watch_block`, et à
`stop_watch` pour arrêter.

Une boîte demande :

- le **répertoire surveillé**, celui où la commande a été lancée sauf si vous en saisissez un autre.
  Un chemin relatif part de celui-ci, et `~` désigne votre dossier personnel ;
- ce qu'il faut **ignorer aussi** : des motifs écrits comme dans un `.gitignore`, un par ligne, par
  exemple `*.md` puis `dist/`.

`Tab` passe d'un champ à l'autre et `Échap` annule. `Entrée` démarre depuis le champ du répertoire ;
dans les motifs elle ajoute une ligne, et `Ctrl+Entrée` (`Cmd+Entrée` sur macOS) démarre. La commande est lancée tout de
suite, puis après chaque changement, une fois les fichiers stables pendant un cinquième de seconde.
Les changements faits pendant son exécution donnent une seule relance après elle. Chaque exécution a
lieu dans le répertoire du bloc, comme avec [**Répertoire d'origine**](#dans-le-répertoire-du-bloc),
et c'est une commande comme une autre : elle entre dans l'historique du shell.

Sous le bloc de départ, qui reste, les exécutions n'ont qu'un seul bloc : chacune remplace le bloc
de la précédente dès qu'elle démarre, et reste repliée si celle-ci l'était. Une exécution qui porte
un [signet](#signets) est conservée. Les exécutions remplacées ne reviennent pas quand la fenêtre
est détachée puis restaurée, mais l'[historique des blocs](#historique-des-blocs) enregistre
chacune d'elles quand il est activé.

Les fichiers exclus par les `.gitignore` sont ignorés, comme tout le contenu de `.git`.

Une commande qui écrit dans un fichier surveillé, comme un formateur ou une compilation dont la
sortie n'est pas ignorée, se relance sans fin. Arrêtez la surveillance, puis redémarrez-la avec ce
fichier dans **Ignorer aussi**.

La mention **Surveillé** est sur le bloc de la dernière exécution. La surveillance s'arrête :

- avec son bouton, **Arrêter la surveillance** en tête du menu du clic droit, où que vous cliquiez dans le panneau, ou la palette de commandes ;
- dès que vous saisissez, collez, déposez un fichier ou envoyez des touches dans le panneau ;
- quand l'écran est effacé (`clear`, `Ctrl+L`, ou une commande surveillée qui l'efface elle-même) ;
- quand le shell change d'hôte, avec `ssh` ou en en revenant ;
- quand le panneau est fermé, ou la fenêtre détachée ou restaurée ;
- quand le répertoire surveillé est supprimé, ou que les fichiers ne peuvent plus être surveillés ;
  sous Linux, une grande arborescence peut atteindre la limite système de fichiers surveillés
  (`fs.inotify.max_user_watches`).

Seuls les blocs locaux peuvent être surveillés, depuis une invite locale. Une exécution attend que le
shell soit à son invite.

La notification d'une commande longue (voir [Notifications](configuration.md#notifications)) n'est envoyée, pour
une exécution surveillée, que si elle fait passer d'un succès à un échec, ou l'inverse.

## Exporter des blocs

`Ctrl+Shift+Alt+S`, ou **Exporter le bloc…** dans le sous-menu **Bloc** du menu du clic droit (**Exporter les N blocs…** quand plusieurs sont sélectionnés), ouvre une
fenêtre qui copie ou enregistre les blocs sélectionnés, ou le dernier terminé, dans
l'ordre du terminal. Chaque bloc contient sa commande après un `$` (jamais l'invite), toute sa
sortie, rien d'autre, hormis ce qu'elle [masque](#masquer-les-secrets). Une commande en cours ne s'exporte pas.
Dans une image, la barre de chaque bloc garde la couleur de son statut.

| Format                                 | Ce qui part dans le presse-papiers                  |
|----------------------------------------|-----------------------------------------------------|
| **Markdown**                           | Le texte dans des blocs de code                     |
| **HTML**                               | Du texte enrichi aux couleurs du thème ; un éditeur de texte reçoit le texte brut |
| **Texte ANSI**                         | Le texte avec ses séquences de couleur              |
| **Image PNG**                          | Une image des blocs aux couleurs du thème           |

La fenêtre montre un aperçu du format choisi, et s'ouvre sur le dernier format copié ou
enregistré, Markdown la première fois. **Copier** la ferme. **Enregistrer…** demande un
fichier dans la boîte de dialogue du système, proposé sous le nom `graphene-export.md`,
`.html`, `.ansi` ou `.png`, y écrit le format affiché et ferme la fenêtre ; un fichier
impossible à écrire est signalé dans la fenêtre. `Échap` ou **Fermer** laisse le
presse-papiers et vos fichiers tels quels. Une image trop grande pour la carte graphique
n'est pas dessinée : exportez moins de blocs, ou choisissez un format texte.

### Masquer les secrets

**Masquer les secrets**, cochée la première fois, remplace les jetons, les clés et les mots de
passe des commandes et de leur sortie par `[secret 1]`, `[secret 2]`…, avec le même numéro pour
la même valeur. La case vaut pour l'aperçu et pour tous les formats, image comprise, et la
fenêtre retient votre choix comme le format. Le contenu des images affichées dans une sortie
n'est pas masqué. Les [règles](configuration.md#secrets) qui reconnaissent les secrets peuvent être modifiées et complétées.

**Masquer mon identité**, décochée la première fois et retenue de la même façon, remplace votre
nom d'utilisateur par `[user]`, le nom de la machine par `[host]` et votre dossier personnel par
`~`. Pour les blocs d'un hôte distant, son utilisateur, sa machine et son dossier personnel sont
aussi masqués ; un bloc exporté depuis l'[historique](#historique-des-blocs) n'a pas de dossier
personnel distant, qui n'est pas enregistré. Les noms sont cherchés comme des mots entiers, avec
la même casse ; `root` et les noms de moins de trois caractères sont laissés tels quels.

L'aperçu des formats texte souligne ce qui est masqué, et vous pouvez le corriger :

| Pour                                             | Faites                                            |
|--------------------------------------------------|---------------------------------------------------|
| Lire la valeur d'origine                         | Survolez une partie soulignée                     |
| Afficher la valeur, alors soulignée en tirets    | Cliquez dessus                                    |
| La masquer à nouveau                             | Cliquez sur la valeur soulignée en tirets         |
| Masquer un passage                               | Sélectionnez-le, puis **Masquer la sélection**    |

Une correction vaut pour toutes les occurrences de la valeur, dans tous les formats, et pour
l'export en cours seulement : le suivant repart des deux cases. L'image ne se corrige pas :
faites la correction depuis un format texte, puis choisissez **Image PNG**.

La détection ne trouve pas tout : vérifiez l'aperçu avant de partager. Copier une commande ou sa
sortie hors de cette fenêtre ne masque rien.

## Comparer des blocs

Pour voir ce qui a changé entre deux exécutions, deux lancements de tests ou deux plans par
exemple, sélectionnez les deux blocs (`Ctrl` + clic sur leur ligne d'en-tête, `Cmd` sur
macOS), puis choisissez **Comparer les sorties** dans le sous-menu **Bloc** du menu du clic
droit, ou dans la palette de commandes. Seules deux commandes terminées du même panneau
peuvent être sélectionnées ensemble.

Un seul bloc terminé se compare de deux autres façons, depuis les mêmes endroits :

- **Comparer à l'exécution précédente** le compare à la dernière exécution antérieure, dans
  le même panneau, de la même commande, dans le même dossier et sur le même hôte. Quand le
  panneau n'en a pas, elle est cherchée dans l'[historique des blocs](#historique-des-blocs),
  s'il est activé, et un message indique qu'il n'y en a pas là non plus. Sans l'historique,
  l'entrée est grisée dans le menu quand le panneau n'a pas d'exécution précédente ; avec un
  raccourci, un message l'indique.
- **Marquer pour comparaison** sur un bloc, puis **Comparer avec le bloc marqué** sur un
  autre, compare les deux, même depuis un autre panneau ou onglet de la fenêtre. Une fenêtre
  garde une seule marque : marquer un autre bloc la remplace, et elle disparaît avec son bloc
  (panneau fermé, bloc sorti de l'historique de défilement, ou effacé depuis la fenêtre de
  l'historique).

Les exécutions des sessions passées se marquent et se comparent aussi depuis la
[fenêtre de l'historique](#fenêtre-de-lhistorique).

Depuis la palette de commandes ou un raccourci, ces actions visent le bloc sélectionné, sinon
le dernier terminé. Aucune de ces actions n'a de raccourci par défaut : attribuez-en un à
`compare_blocks`, `compare_previous`, `mark_for_compare` et `compare_with_marked` (voir
[Raccourcis clavier](keybindings.md)).

La comparaison s'ouvre dans son propre onglet, nommé `Diff :` suivi de la commande du bloc le
plus récent. Le bloc le plus ancien est à gauche de l'en-tête et le plus récent à droite,
chacun avec sa commande, son dossier, son hôte, son heure de lancement, son code de retour et
sa durée. En dessous, une barre indique les lignes ajoutées (`+`) et retirées (`−`) et porte
les boutons, puis vient la différence des deux sorties :

- Une ligne retirée commence par `-`, une ligne ajoutée par `+` ; dans une ligne modifiée,
  les caractères changés sont surlignés.
- Les passages identiques sont repliés, sauf trois lignes autour de chaque écart : cliquez
  sur « n lignes identiques » pour en déplier un.
- Seules les sorties sont comparées, sans leurs couleurs ni leurs espaces de fin. Les lignes
  ne sont pas coupées : faites défiler sur le côté, ou utilisez les flèches, `PageUp`,
  `PageDown`, `Home` et `End`.

La barre propose aussi :

| Bouton | Effet |
|-----------------------------|-----------------------------------------------------------------|
| **Précédent** / **Suivant** | Va à l'écart précédent ou suivant, marqué sur sa gauche, comme `p` et `n`. Le compte à côté indique sur lequel vous êtes |
| **Unifiée** / **Côte à côte** | Place les lignes retirées au-dessus des lignes ajoutées dans une colonne, ou l'ancienne sortie à gauche et la récente à droite, les deux défilant ensemble sur le côté. Votre choix est mémorisé |
| **Inverser les côtés** | Met chaque sortie à la place de l'autre : ce qui était ajouté apparaît retiré |
| **Ignorer dates, durées, identifiants** | Écarte de la comparaison ce qui change d'une exécution à l'autre. Désactivé au départ ; votre choix est mémorisé |
| **Copier le diff** | Copie toute la comparaison en diff unifié, du côté gauche vers le côté droit, chacun désigné par sa commande et son heure de lancement. Rien à copier quand les sorties sont identiques |

Avec **Ignorer dates, durées, identifiants** coché, les lignes sont comparées sans :

- les dates (`2027-01-31`, `31/01/2027`, format syslog `Jan  3 08:09:10`) et les heures, avec
  leur fraction et leur fuseau horaire ;
- les durées, comme `450ms`, `1.23s`, `2m 3s` ou `4.5 seconds` ;
- les identifiants : UUID, adresses `0x…`, empreintes d'au moins sept caractères hexadécimaux
  mêlant chiffres et lettres, et numéros de processus (`pid=123`, ou trois chiffres et plus
  entre crochets, comme `sshd[1234]`).

Les lignes qui ne diffèrent que par ces valeurs s'affichent comme identiques (la vue unifiée
montre le texte du côté récent), et dans une ligne modifiée elles ne sont pas surlignées. La
détection est intégrée : elle n'a pas de réglage, et une valeur qu'elle ne reconnaît pas reste
un écart.

Le diff copié reprend les lignes telles qu'elles ont été écrites, avec trois lignes identiques
autour de chaque écart, repliées ou non à l'écran. Avec le bruit ignoré, il ne contient que les
écarts affichés : `patch` ne peut pas l'appliquer.

L'[historique](#historique-des-blocs) masque les secrets qu'il reconnaît avant de les
écrire. Quand un côté en vient, ils sont aussi masqués de l'autre côté, pour ne pas compter
comme des écarts, et l'onglet le signale.

Comparer de nouveau les deux mêmes blocs affiche leur onglet. Une comparaison garde une copie
des deux blocs : fermer leur panneau ne la change pas. Fermez-la comme un onglet, avec son
`×`, un clic du milieu ou le raccourci de fermeture d'onglet ; elle ne revient pas à la
réouverture de la fenêtre.

## Replier

Un bloc replié cache sa sortie derrière une seule ligne « n lignes masquées ».

| Pour                                   | Utilisez                                            |
|----------------------------------------|-----------------------------------------------------|
| Replier / déplier un bloc              | Cliquez sur le chevron en haut à droite de sa carte, `Ctrl+Shift+Z`, ou **Replier le bloc** / **Déplier le bloc** dans le sous-menu **Bloc** |
| Déplier un bloc replié                 | Cliquez sur sa ligne « n lignes masquées »          |
| Replier tous les blocs terminés, ou tous les déplier | `Ctrl+Shift+Alt+Z`                    |

Une sortie plus haute que la fenêtre est repliée automatiquement à la fin de sa
commande. Dépliez-la pour la lire.

## Signets

Marquez un bloc d'un signet pour le retrouver dans un long historique, et le garder quand l'historique est plein.

| Pour                                   | Avec                                                |
|----------------------------------------|-----------------------------------------------------|
| Marquer un bloc, ou retirer son signet | Cliquez sur l'icône de ruban à gauche du chevron, `Ctrl+Shift+M`, ou **Marquer le bloc** / **Retirer le signet** dans le sous-menu **Bloc** |
| Sélectionner le bloc marqué précédent / suivant | `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown` |
| Lister les blocs marqués                        | `Ctrl+Alt+B`                            |
| Nommer un signet | **Nommer le signet** dans le sous-menu **Bloc** ou la palette de commandes, ou double-clic sur le nom |

La liste montre les blocs marqués du panneau, le plus récent en premier : le nom, ou
la commande, avec son statut. Saisissez du texte pour filtrer sur le nom ou la
commande, puis `Entrée` pour aller au bloc.

L'icône apparaît sur la carte survolée, et reste, pleine, sur un bloc marqué. Sans bloc sélectionné, `Ctrl+Shift+M` agit sur le dernier bloc terminé. La commande en cours se marque par son icône, ou une fois sélectionnée ; son signet reste quand elle se termine. Une invite vide n'a rien à marquer.

Sans bloc sélectionné, `Ctrl+Alt+PageUp` sélectionne le bloc marqué le plus récent. Au dernier bloc marqué dans un sens, le raccourci ne fait plus rien.

Les blocs marqués ne comptent pas dans l'historique : ils ont leur propre plafond, égal à [`scrollback.lines`](configuration.md#scrollback), si bien qu'une grosse sortie ne peut pas les effacer. Au-delà de ce plafond, le plus ancien bloc marqué est supprimé. Retirer un signet ne supprime rien sur le moment. Les signets, leurs noms et leurs blocs reviennent quand une fenêtre est reprise (voir [Onglets et panneaux](tabs-and-panes.md)), et disparaissent avec leur panneau. Un signet posé moins d'une seconde avant un plantage peut être perdu, de même que les plus anciens blocs marqués d'un panneau au-delà de 32 Mio de sortie (surtout des images), et une image d'abord envoyée dans un bloc supprimé.

Un signet peut porter un nom, facultatif : marquer n'en demande jamais. Le nom se saisit dans une boîte comme celle du renommage d'onglet, et s'affiche en haut à droite de la carte, à côté de l'icône, y compris sur un bloc replié ; il est tronqué par `…` si la place manque. Nommer un bloc non marqué le marque. Un nom vide laisse le signet sans nom, et retirer le signet efface le nom.

Un [déclencheur](triggers.md#signets) peut aussi marquer un bloc quand la sortie de sa commande correspond à un motif.

## Vue structurée

Quand la sortie d'une commande est du JSON, du JSON Lines, du YAML, du TOML, du
CSV, du TSV ou un tableau aligné en colonnes (`ps`, `docker ps`, `kubectl get`), sa ligne
de commande affiche une étiquette avec le format. La vue remplace la sortie dans le bloc et
suit les couleurs du thème : un arbre pour les documents, avec le premier niveau déplié,
un tableau pour les lignes. Repli, défilement, sélection et recherche marchent comme dans
le texte.

| Pour | Utilisez |
|---|---|
| Afficher la vue structurée | Cliquez sur l'étiquette (`JSON`, `CSV`, `Tableau`...), `Ctrl+Shift+J`, ou **Afficher en JSON** dans le sous-menu **Bloc** |
| Revenir au texte | Cliquez sur l'étiquette **Texte**, `Ctrl+Shift+J`, ou **Afficher le texte** dans le sous-menu **Bloc** |
| Replier ou déplier un nœud | Cliquez sur sa ligne `▸` / `▾` |
| Trier une colonne : croissant, décroissant, aucun | Cliquez sur son en-tête |
| Filtrer les lignes ou les nœuds | Cliquez sur la ligne **Filtre :** en tête de la vue, puis tapez |

Sans bloc sélectionné, `Ctrl+Shift+J` agit sur le dernier bloc terminé. Chaque bloc
s'ouvre en texte. Pour une sortie de plus de 1 Mio, l'étiquette porte `⚠` : la vue peut
être lente.

### Pendant que la commande tourne

Le CSV, le TSV, le JSON Lines et les tableaux alignés se lisent ligne par ligne : leur
étiquette apparaît dès que deux lignes complètes sont affichées, et une vue ouverte suit la
sortie, au plus quatre fois par seconde. Les documents JSON, YAML et TOML ne sont proposés
qu'à la fin de la commande. La vue reste alors ouverte, avec ses replis, son tri et son
filtre, si la sortie entière a le même format ; sinon elle se ferme. Cliquez sur
l'étiquette de la commande en cours, ou sélectionnez son bloc pour utiliser
`Ctrl+Shift+J`.

Les nombres sont triés par valeur, le texte sans tenir compte de la casse, les cellules
vides en dernier. Le filtre ignore la casse : un tableau garde les lignes dont une cellule
contient le texte, un arbre les nœuds dont la clé ou la valeur le contient, sous leurs
parents dépliés. Tant que le filtre a le clavier, rien de ce que vous tapez ne va au
shell ; `Échap`, `Entrée` ou un clic ailleurs le lui rendent. Ailleurs dans la vue, un
clic sélectionne du texte comme d'habitude. Fermer la vue oublie les replis, le tri et le
filtre.

Un clic droit dans la vue, puis **Données**, copie ce qui est sous le pointeur, ou toute la sortie :

| Entrée | Sur un arbre | Sur un tableau |
|---|---|---|
| Copier la valeur | La valeur du nœud, en JSON compact pour un objet ou un tableau | La cellule |
| Copier la ligne | - | L'enregistrement, tel qu'écrit dans la sortie |
| Copier le sous-arbre | L'objet ou le tableau, en JSON indenté | - |
| Copier le chemin | Son chemin en syntaxe `jq` (`.items[0].name`) | - |
| Copier tout | La sortie, telle qu'écrite | La sortie, telle qu'écrite |
| Exporter les données | JSON, YAML, TOML, CSV ou Markdown, dans le presse-papiers | Pareil |

Exporter les données ne propose que les conversions possibles : TOML demande un objet à la
racine et aucun `null`, CSV un tableau ou une liste d'objets ou de listes sans imbrication.
Avec un tri ou un filtre, les deux dernières entrées sont doublées : **l'affichage** (les
lignes filtrées dans l'ordre du tri, ou les nœuds filtrés, au format de la sortie) et
**tout** (dans l'ordre de la sortie). Une sortie de plus de 1 Mio est convertie en arrière-plan,
puis placée dans le presse-papiers.

## Filtrer une sortie

Affinez la sortie d'une commande sans la relancer avec `| grep` ou `| jq` : sa ligne de
commande porte une étiquette **Filtrer** quand la sortie compte au moins deux lignes, ou est du JSON. Le
filtre remplace la sortie dans le bloc, avec une ligne par étape, puis les lignes qui
les passent toutes, avec leurs couleurs. La sortie elle-même reste telle quelle.

| Pour | Faites |
|---|---|
| Ouvrir le filtre | Cliquez sur l'étiquette **Filtrer**, `Ctrl+Shift+L`, ou **Filtrer la sortie** dans le sous-menu **Bloc** |
| Revenir au texte | Cliquez sur l'étiquette **Texte**, `Ctrl+Shift+L`, ou **Afficher le texte** dans le sous-menu **Bloc** |
| Ajouter une étape texte | `Entrée`, ou cliquez sur **+ texte** |
| Ajouter une étape jq, sur du JSON ou JSON Lines | Cliquez sur **+ jq** |
| Retirer une étape | Cliquez sur son `×` |
| Garder ou exclure les lignes trouvées | Cliquez sur **garder** / **exclure** |
| Lire le motif comme une regex | Cliquez sur `.*` |
| Respecter la casse | Cliquez sur `Aa` |
| Afficher des lignes autour de chaque résultat | Cliquez sur **avant** ou **après**, puis saisissez un nombre |
| Aller au champ suivant ou précédent | `Tab`, `Shift+Tab` |
| Rendre le clavier au shell | `Échap`, ou cliquez ailleurs |
| Copier les lignes affichées | **Copier le résultat** dans le sous-menu **Bloc** du bloc |
| Copier la commande shell équivalente | **Copier en commande** dans le sous-menu **Bloc** du bloc |

Chaque étape filtre ce que laisse la précédente, comme une chaîne de `grep`. Une étape
cherche le texte tel quel, sans tenir compte de la casse, sauf si `.*` ou `Aa` est activé ;
un interrupteur activé est mis en surbrillance. **avant** et **après** sont les `-B` et
`-A` de `grep` : les groupes de lignes qui ne se touchent pas sont séparés par `--`. Une
ligne coupée par le terminal compte pour une seule. Une étape au motif vide est ignorée,
comme une étape dont la regex est invalide, avec la raison sur sa ligne. Le compteur sous
les étapes dit combien de lignes restent.

Le filtre d'une commande en cours (`tail -f`, une compilation) suit sa sortie : les lignes
qui passent s'affichent à mesure qu'elles sont écrites, la ligne en cours d'écriture mise de
côté, et le filtre reste quand la commande se termine. Un bloc en bas suit les nouvelles
lignes ; remonté, il reste en place. Modifier une étape ramène à la fin. Il n'y a pas de
filtre tant qu'un programme plein écran utilise l'écran alternatif (`vim`, `less`), ni sans
[intégration shell](#intégration-shell), qui permet de distinguer les commandes.

Sans bloc sélectionné, `Ctrl+Shift+L` agit sur le dernier bloc terminé, ou sur la commande
en cours quand il n'y en a pas. Tant qu'un champ du
filtre a le clavier, rien de ce que vous tapez ne va au shell. La sélection et la
recherche portent sur les lignes affichées ; la copie de la sortie du bloc, son export et
l'assistant utilisent toujours la sortie entière. Les étapes durent autant que le bloc,
filtre fermé compris, et rien n'en est écrit sur le disque. Un bloc affiche son filtre ou
une [vue structurée](#vue-structurée), pas les deux.

**Copier en commande** donne la commande du bloc suivie d'un `grep` ou d'un `jq` par étape, à relancer ou
à mettre dans un script : `make 2>&1 | grep -F -i error | grep -F -v -i warning`. Une étape
littérale s'écrit `grep -F`, une regex `grep -E`, une étape jq `jq '...'`. Plusieurs commandes (`;`, `&&`, `||`,
`&`, plusieurs lignes) sont d'abord groupées, avec `{ ...; }`, ou `begin; ...; end` quand le
shell du panneau est fish. L'entrée est grisée quand la commande n'est pas connue. Vérifiez
une regex avant de vous y fier : le filtre ne lit pas exactement la syntaxe de `grep -E`
(`\d`, par exemple, est un chiffre dans le filtre mais pas pour `grep -E`).

### Les étapes jq

Sur une sortie reconnue comme JSON ou JSON Lines, **+ jq** ajoute une étape qui exécute un
programme [jq](https://jqlang.org/manual/), comme `.items[] | select(.size > 10) | .name`.
jq lui-même n'a pas besoin d'être installé. L'étape lit ce que laissent les étapes
précédentes, comme une suite de valeurs JSON, et écrit du JSON indenté, sans les couleurs
de la sortie ; les étapes texte qui la suivent filtrent ce texte. Les programmes sont
relancés à mesure que vous tapez : un programme incomplet ou invalide est ignoré, avec la
raison sur sa ligne, tout comme un programme qui échoue sans rien écrire.

Tant que le résultat est du JSON, l'étiquette de format de la ligne de commande (`JSON`,
`JSON lines`) l'ouvre dans la [vue structurée](#vue-structurée) ; plusieurs valeurs
s'affichent comme une liste. Cliquez de nouveau sur l'étiquette, ou appuyez sur
`Ctrl+Shift+J`, pour revenir au filtre.

Sur une commande en cours, une étape jq attend tant que le JSON est incomplet : elle garde
son dernier résultat et l'indique sur sa ligne. **+ jq** n'est proposé qu'une fois la
sortie reconnue comme JSON : pour un document JSON unique, quand la commande se termine.

Les programmes sont exécutés par [jaq](https://gedenkt.at/jaq/manual/), qui diffère de jq
sur quelques points :

- une définition ne peut pas s'appeler elle-même (`def f: ... f ...;`) : les fonctions
  intégrées `recurse`, `while`, `until` et `repeat` fonctionnent ;
- `input`, `inputs`, `import` et `include` ne sont pas disponibles ;
- certaines fonctions et certains messages d'erreur diffèrent, voir le manuel de jaq.

Une étape écrit au plus 10 000 valeurs, 20 000 lignes ou 1 Mio, puis indique que sa sortie
a été coupée ; une entrée imbriquée sur plus de 256 niveaux est refusée. Un programme qui
boucle sans rien écrire (`repeat(empty)`) ou construit une valeur énorme (`[range(1e12)]`)
ne peut pas être interrompu : les étapes jq et les commandes en cours de la fenêtre ne
sont plus filtrées jusqu'à sa fin, et il peut prendre beaucoup de mémoire. Fermez la
fenêtre pour l'arrêter.

## Défilement

Un bloc affiche au plus la hauteur d'une fenêtre ; une sortie plus longue défile à
l'intérieur de sa carte. Au début ou à la fin de cette sortie, le défilement continue
dans l'historique.

| Pour                                            | Utilisez                                 |
|-------------------------------------------------|------------------------------------------|
| Faire défiler le bloc sous le pointeur, ou l'historique | Molette de la souris              |
| Faire défiler le bloc sélectionné, ou l'historique | `Shift+PageUp` / `Shift+PageDown`     |
| Haut / bas de l'historique                      | `Shift+Home` / `Shift+End` (hors de l'invite) |

## Rechercher dans l'historique

`Ctrl+Shift+F` ouvre une barre de recherche en haut à droite du pane actif. Elle
cherche dans tout l'historique du pane pendant la frappe et surligne chaque occurrence ;
l'occurrence courante ressort dans une autre couleur (deux [couleurs de thème](themes.md),
**Occurrences de la recherche** et **Occurrence courante de la recherche**).

Les [triggers](triggers.md#surlignage) surlignent en permanence vos propres motifs dans la
sortie, sans ouvrir la recherche.

| Pour                                   | Utilisez                                            |
|----------------------------------------|-----------------------------------------------------|
| Ouvrir la barre de recherche, ou lui redonner le clavier | `Ctrl+Shift+F`, ou **Rechercher dans l'historique du panneau** dans la palette de commandes |
| Aller à l'occurrence plus ancienne / plus récente | `Enter` / `Shift+Enter`, ou les boutons `↑` / `↓` |
| Fermer la barre                        | `Escape`, ou le bouton `×`                           |
| Rendre le clavier au shell, barre ouverte | Cliquez dans le contenu du pane                  |
| Redonner le clavier à la barre         | Cliquez sur la barre, ou `Ctrl+Shift+F`             |

Le champ de la barre s'édite comme les autres
[champs de texte](keybindings.md#champs-de-texte) : déplacez le curseur, sélectionnez une
partie du texte, copiez, coupez et collez.

**Correspondance.** La recherche ignore la casse par défaut. Trois bascules à côté du
champ la modifient :

| Bascule | Activée                                                        |
|---------|----------------------------------------------------------------|
| `Aa`    | Majuscules et minuscules sont distinguées                      |
| `.*`    | Le texte est une expression régulière (`Regex invalide` s'affiche tant qu'elle n'est pas valide) |
| `ab`    | Seuls les mots entiers correspondent                           |

Une occurrence peut s'étendre sur une ligne que le terminal a renvoyée à la ligne.

**Filtres.** Deux sélecteurs gardent une partie de l'historique ; cliquez sur l'un pour
passer à sa valeur suivante :

| Sélecteur | Valeurs                                                      |
|-----------|--------------------------------------------------------------|
| Zone      | **Tout**, **Commandes** (le texte de la commande, sans l'invite), **Sorties** |
| Statut    | **Tous**, **Succès**, **Échecs** (les blocs encore en cours sont exclus des deux derniers) |

Ils sont grisés sans [intégration shell](#intégration-shell) : la recherche porte alors
sur tout l'historique, qui n'est pas découpé en blocs.

**Compteur.** La barre affiche l'occurrence courante et le nombre d'occurrences, par
exemple `2/7`. Les occurrences sont comptées depuis le bas : `1` est la plus récente.
`Enter` remonte vers les occurrences plus anciennes et repart du bas après la plus
ancienne. Au-delà de 10 000 occurrences, le compteur affiche `10000+`.

**Aller à une occurrence.** À l'ouverture de la barre, l'occurrence courante est la plus
récente au-dessus du bas de la vue. Aller à une occurrence fait défiler l'historique, ou
la sortie de son bloc, pour la montrer ; un bloc replié se déplie quand une occurrence
de sa sortie devient la courante. La sortie ajoutée pendant que la barre est ouverte
rejoint les occurrences sans déplacer la vue. `Escape` laisse la vue sur la dernière
occurrence montrée.

**Le champ.** `Left` / `Right`, `Home` / `End`, `Backspace`, `Delete` et
`Ctrl+Backspace` (effacer un mot ; `Alt+Backspace` sous macOS) modifient le texte ; `Ctrl+Shift+V` colle, les
retours à la ligne devenant des espaces. Tant que la barre a le clavier, rien de ce que
vous tapez ne part au shell, mais les autres raccourcis de Graphene marchent toujours.
Un pane étroit masque d'abord les sélecteurs, puis les bascules.

**Non cherchés :** la ligne de commande en cours de saisie, et l'écran d'un programme
plein écran (`vim`, `less`, `htop`...). Pendant qu'un tel programme tourne,
`Ctrl+Shift+F` ne fait rien, et une barre ouverte se ferme.

Les raccourcis sont modifiables : voir [Raccourcis clavier](keybindings.md).

## Historique des blocs

Graphene peut conserver les commandes terminées et leur sortie après la fermeture de leur
panneau. L'historique est **désactivé par défaut** : rien n'est écrit sur le disque avant
que vous ne l'activiez, avec **Enregistrer l'historique** dans la section
**Historique des blocs** de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres), ou
`enabled` dans [`[history]`](configuration.md#history).

Il enregistre, pour chaque commande exécutée et terminée : la ligne de commande, son
prompt et toute sa sortie avec ses couleurs, son code de retour, son heure de lancement,
sa durée et son dossier. La sortie est celle que le bloc contient encore à la fin de la
commande, au plus le nombre de lignes de l'[historique du terminal](configuration.md#scrollback) ;
les images sont laissées de côté.

**Une commande encore en cours à la fermeture de son panneau** est aussi enregistrée, comme
**interrompue** : sa sortie jusque-là, le temps écoulé et aucun code de retour, avec les mêmes
masquages et exclusions. Cela concerne les fermetures qui peuvent être
[annulées](tabs-and-panes.md#rouvrir-les-onglets-et-panneaux-fermés) ; fermer la fenêtre ou son dernier panneau n'enregistre rien
de plus, pas plus qu'une commande qui termine son shell (`exit`).

**Un onglet ou un panneau rouvert** retrouve sa sortie précédente depuis l'historique : voir
[rouvrir les onglets et panneaux fermés](tabs-and-panes.md#rouvrir-les-onglets-et-panneaux-fermés). Une commande encore en
cours est marquée **interrompue** sur son bloc.

**Les secrets reconnus sont masqués avant toute écriture.** Les clés, jetons et mots de
passe que Graphene reconnaît, dans la ligne de commande, son prompt et la sortie, sont
enregistrés sous la forme `[secret 1]`, `[secret 2]`..., avec le même numéro pour la même
valeur dans un bloc. Ce sont ceux que l'[assistant masque](assistant.md#ce-qui-est-envoyé).

**La détection n'est pas exhaustive** : un secret écrit d'une façon que Graphene ne
reconnaît pas est enregistré tel quel.

Ne sont pas enregistrés :

- les lignes de commande vides ou abandonnées ;
- les commandes d'un hôte distant, dans une [session SSH](#sessions-ssh), sauf s'il est listé
  (la commande `ssh` tapée sur votre machine est enregistrée) ;
- les commandes que vous excluez, voir ci-dessous ;
- les commandes terminées alors qu'aucune fenêtre n'était ouverte, quand le shell ne donne pas
  d'heure de lancement (Bash antérieur à 4.2) ;
- les commandes d'un [panneau ou onglet privé](#panneaux-et-onglets-privés) ;
- les commandes d'un shell sans [intégration](#intégration-shell).

**Les commandes terminées alors qu'aucune fenêtre n'était ouverte** (une fenêtre laissée au
[serveur multiplexeur](tabs-and-panes.md#fermeture-et-confirmation)) sont enregistrées à la
reprise de la fenêtre, avec les mêmes exclusions, si elles ont été lancées après la dernière
activation de l'historique et après le dernier **Tout effacer**, et dans la limite d'âge.
Chaque commande est enregistrée une seule fois, quel que soit le nombre de reprises de sa
fenêtre ; une commande effacée ne revient pas, et celles d'un panneau privé restent écartées.
Seul ce que Graphene conserve encore de la sortie du panneau peut être enregistré, et rien
quand il a perdu ce que la fenêtre avait retenu du panneau.

**Les hôtes distants s'ajoutent un par un.** Sous **Hôtes SSH enregistrés**, ou dans `hosts`,
écrivez chacun sous la forme `user@host`, exactement comme la
[ligne d'en-tête](#ligne-den-tête) de ses blocs le montre (l'utilisateur et l'hôte que `ssh`
tire de sa configuration, pas un alias). Seuls les blocs lancés dans une
[session SSH](#sessions-ssh) avec l'intégration ont un hôte.

**Les exclusions** écartent certaines commandes :

- **Commandes exclues** (`exclude_commands`) : motifs comparés à toute la ligne de commande,
  `*` remplaçant n'importe quel texte. `vault *` exclut `vault kv get api` mais pas
  `sudo vault status` ; `*--password*` exclut toute ligne contenant `--password`.
- **Dossiers exclus** (`exclude_directories`) : les commandes lancées dans ces dossiers ou
  leurs sous-dossiers. Écrivez un chemin complet, ou commençant par `~/` ; `~` est votre
  dossier personnel sur cet ordinateur : pour un dossier d'un hôte distant, écrivez le chemin
  complet.

Sans l'intégration (`command ssh host`, un hôte avec un autre shell, **Désactiver** dans la
boîte de dialogue), tout ce qu'une session `ssh` affiche reste dans un seul bloc **local**,
celui de la commande `ssh`, qui est enregistré. Excluez `ssh *` pour l'écarter.

Les exclusions et les hôtes s'appliquent aux commandes terminées à partir de ce moment : ce
qui est déjà enregistré reste.

La base est `history/history.db` dans le dossier d'état de Graphene
(`~/.local/state/graphene/`, ou `$XDG_STATE_HOME/graphene/`), lisible par vous seul et
chiffrée. Sa clé est gardée dans le trousseau de votre système (GNOME Keyring, KWallet,
KeePassXC, le Trousseau de macOS). Sans trousseau, l'historique ne peut pas être activé :
rien n'est jamais écrit en clair.

La section **Historique des blocs** des réglages indique s'il enregistre, sinon pourquoi,
et la taille qu'il occupe :

- **En pause** : le trousseau est verrouillé. Les 100 dernières commandes attendent en
  mémoire et sont écrites une fois qu'il est déverrouillé (**Déverrouiller**) ; fermer la
  fenêtre les perd.
- **Indisponible** : pas de trousseau, ou le trousseau n'a plus la clé de l'historique
  enregistré. **Tout effacer** le supprime alors et repart de zéro.

Les blocs les plus anciens sont supprimés dès qu'ils ont plus de 90 jours ou que
l'historique dépasse 500 Mio ; les deux limites sont réglables. **Tout effacer…** supprime
tous les blocs enregistrés, après confirmation. Désactiver l'historique arrête
l'enregistrement et conserve ce qu'il contient.

### Fenêtre de l'historique

**Rechercher dans l’historique des blocs** (`open_history`), dans la
[palette de commandes](tabs-and-panes.md#palette-de-commandes), ouvre les blocs enregistrés par-dessus
la fenêtre ; son [raccourci](keybindings.md) est `Ctrl+Alt+F` (`Cmd+Alt+F` sous macOS). La liste montre les blocs
les plus récents d'abord, chacun avec sa commande, le moment et le lieu de son exécution, sa
durée, son code de retour s'il a échoué et **interrompue** si son panneau a été fermé pendant
son exécution. L'aperçu à côté montre le bloc sélectionné : son
invite, sa commande et sa sortie, aux couleurs du thème. Une ligne plus longue que l'aperçu continue à la ligne. Tirez le coin inférieur droit de la fenêtre pour la redimensionner, ce qui élargit l'aperçu ; un double-clic à cet endroit lui rend sa taille d'origine.

- La **recherche** trouve un texte dans les commandes et leur sortie, sans tenir compte de la
  casse. Les secrets masqués sont introuvables : ils ne sont pas enregistrés.
- **En échec seulement** garde les commandes sorties avec un code non nul.
- **Ce dossier seulement** garde celles lancées dans le dossier du panneau d'où la fenêtre a
  été ouverte.
- **Tous les hôtes** permet de se limiter aux commandes locales ou à un hôte distant, une fois
  des blocs distants enregistrés.
- **Toute période** permet de se limiter aux dernières 24 heures, ou aux 7, 30 ou 90 derniers
  jours.

`Haut` et `Bas` déplacent la sélection, `PageHaut` et `PageBas` de dix blocs, `Entrée`
réinsère la commande et `Échap` ferme la fenêtre. Les blocs plus anciens sont chargés quand
vous atteignez la fin de la liste.

Les boutons sous la liste agissent sur le bloc sélectionné :

- **Réinsérer** place sa commande à l'invite du panneau actif, sans l'exécuter : ce qui est
  déjà tapé reste. Le shell doit attendre à son invite, avec
  l'[intégration shell](#intégration-shell). Une commande de plusieurs lignes demande un shell
  avec le collage encadré (bracketed paste) ; sans lui, ses retours à la ligne
  l'exécuteraient, elle est donc refusée. Les commandes contenant des caractères cachés ou de
  contrôle sont refusées aussi. La fenêtre dit pourquoi.
- **Copier** met la commande, sa sortie ou les deux dans le presse-papiers, en texte brut.
- **Comparer** marque le bloc (**Marquer pour comparaison**), ou le
  [compare](#comparer-des-blocs) au bloc marqué, d'un panneau ou de l'historique
  (**Comparer avec le bloc marqué**), ce qui ferme la fenêtre. Le pied de la fenêtre indique
  quand le bloc sélectionné est celui marqué. Une commande interrompue ne se compare pas.
- **Exporter…** ouvre la [fenêtre d'export](#exporter-des-blocs) sur le bloc, dessiné aux
  couleurs du thème et à la largeur du panneau actif, pour le copier ou l'enregistrer en
  Markdown, HTML, texte ANSI ou PNG.
- **Effacer** retire ce bloc, les blocs de la période choisie dans les filtres (seulement
  ceux qui correspondent aussi à la recherche et aux autres filtres), ou tout. Chaque
  effacement demande une confirmation et est irréversible. Un bloc effacé ne revient pas
  quand sa fenêtre est reprise.

**Les secrets masqués restent masqués** : ce qui est copié, réinséré ou exporté contient
`[secret 1]` à leur place, puisque la valeur n'a jamais été enregistrée. Remplacez-le avant
d'exécuter la commande.

Quand rien ne peut être lu ou enregistré, la fenêtre dit pourquoi et propose la sortie :
**Activer** quand l'historique est désactivé (les blocs enregistrés restent lisibles),
**Déverrouiller** quand le trousseau est verrouillé, **Réessayer** quand il est indisponible,
et **Effacer et repartir** quand le trousseau n'a plus la clé de l'historique.

### Panneaux et onglets privés

Un panneau privé n'enregistre rien dans l'historique. **Panneau privé**
(`toggle_pane_private`) active ou arrête ce mode pour le panneau actif, et **Onglet privé**
(`toggle_tab_private`) pour tous les panneaux de l'onglet : ils deviennent tous privés, ou
plus aucun s'ils l'étaient tous. Les deux sont dans la
[palette de commandes](tabs-and-panes.md#palette-de-commandes), avec les [raccourcis](keybindings.md) `Ctrl+Alt+P` pour le panneau et `Ctrl+Shift+Alt+P` pour l'onglet (`Cmd` à la place de `Ctrl` sous macOS). Un grand cadenas discret apparaît derrière le texte d'un panneau privé, et un petit sur sa barre de titre et sur l'onglet qui le contient.

Une commande n'est pas enregistrée si son panneau était privé à un moment de son exécution,
même si le mode a été arrêté avant sa fin. Un panneau obtenu en divisant un panneau privé
est privé aussi ; un nouvel onglet ou une nouvelle fenêtre ne l'est pas. Le mode est gardé
quand la fenêtre est détachée puis rouverte, quand la dernière session est restaurée et
quand un onglet ou un panneau fermé est rouvert.

Le mode privé ne concerne que l'historique des blocs : l'écran, le défilement, les blocs du
panneau et l'historique de votre shell ne changent pas.
