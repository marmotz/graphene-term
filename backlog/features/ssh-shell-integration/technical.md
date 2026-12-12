# Blocs et intégration shell via SSH : conception technique

Décisions produit : [overview.md](overview.md).

Ce document couvre la première version (`ssh`). La seconde étape (`docker exec`,
`kubectl exec`, `su`, `sudo -i`) réutilisera l'amorceur et les signaux décrits ici ; sa
conception (clés de configuration, détection des commandes) sera écrite après la
livraison de la v1, avant la création de ses tâches.

## État actuel

- Les scripts de `shell-integration/` sont embarqués (`SCRIPTS`, `src/timeline/shell_integration.rs:35`), écrits au démarrage dans `shell-integration/` du dossier runtime (`install`, `src/timeline/shell_integration.rs:181`) et injectés au lancement du shell (`injection_for`, `src/timeline/shell_integration.rs:112`) : `ZDOTDIR` pour zsh, `--posix` + `ENV` pour bash (`--rcfile` + `GRAPHENE_BASH_LOGIN` pour un bash de connexion, sur macOS), `XDG_DATA_DIRS` pour fish.
- Le jeton de session (32 hex, `session_token`, `src/terminal/mod.rs:792`) passe par `GRAPHENE_BLOCK_TOKEN`, que chaque script range dans une variable non exportée (`_graphene_token`, `__graphene_token`).
- Les signaux sont un OSC privé `ESC ] 6973 ; <jeton> ; <type> ; ... ST` (`src/timeline/signals.rs:1`). Le `Scanner` ne connaît qu'un préfixe, `6973;<jeton>;` (`src/timeline/signals.rs:132`).
- `Timeline::signal` (`src/timeline/mod.rs:440`) n'a qu'un niveau : un `start` reçu pendant qu'une commande tourne est **ignoré** (`src/timeline/mod.rs:490`). Aujourd'hui, toute la session `ssh` reste donc dans le bloc de la commande `ssh`.
- Les réponses en ligne à un programme existent déjà : `ModifyOtherKeysQuery` remplit `keyboard.replies` (`src/terminal/pty.rs:106`), écrit dans le PTY. Pendant le rejeu d'un journal, `ReplayGate` jette les `PtyWrite` (`src/mux/client.rs:311`).
- Le titre d'onglet vient de `title_for` (`src/workspace/mod.rs:952`), avec le dossier de `Terminal::title_dir` (`src/terminal/pane.rs:148`), lu dans `/proc` du shell local.
- Une seule boîte de dialogue existe : `Overlay::Confirm(ConfirmClose)` (`src/app/mod.rs:135`, `src/renderer/chrome/dialog.rs:88`), dont la case « Ne plus demander » écrit la configuration par `ConfigEdit`. Les bannières sont ordonnées par `Shown` (`src/renderer/banner.rs:105`).

## Vue d'ensemble

```text
local zsh ──ssh prod──▶ graphene-ssh (sh, local)
                          │ 1. résout user@hostname (ssh -G)
                          │ 2. demande le mode à Graphene (OSC ssh-mode, réponse sur le tty)
                          │ 3. command ssh -t ... '<amorceur base64>'
                          ▼
                 hôte distant : amorceur (sh)
                          │ 4. écrit le paquet (cache ou dossier temporaire)
                          │ 5. envoie `enter` puis lance $SHELL -l avec l'injection
                          ▼
                 zsh/bash/fish distant : mêmes hooks, même jeton, `cwd` à chaque invite
                          │ (un `ssh` ici repasse par graphene-ssh : imbrication)
                          ▼
      fin de ssh : graphene-ssh envoie `leave` avec le statut de ssh
```

Tout le travail côté shell est en **sh POSIX**, parce qu'il doit tourner à l'identique en
local et sur chaque hôte imbriqué, où le binaire Graphene n'existe pas. Graphene garde la
configuration, la boîte de dialogue, l'état des niveaux et le dessin.

## Signaux

Nouveaux types dans `Signal` (`src/timeline/signals.rs:59`), tous avec le jeton de la
session (le même à tous les niveaux : le `Scanner` reste à un préfixe). Les champs
textuels sont en base64, comme la ligne de commande de `start`.

| Signal | Émis par | Sens |
|---|---|---|
| `ssh-mode;<id>;<user@host>` | `graphene-ssh` | Demande le mode pour cet hôte ; Graphene répond sur le tty |
| `enter;<id>;<user@host>;<home>` | amorceur distant | L'intégration est prête sur l'hôte : un niveau s'ouvre |
| `leave;<id>;<statut>` | `graphene-ssh` | ssh est terminé : le niveau `id` se ferme |
| `cwd;<chemin>` | hooks, à chaque invite | Dossier courant du shell (utile à distance) |
| `unsupported;<user@host>;<raison>` | amorceur | Pas de blocs sur cet hôte (shell, `base64` absent, écriture impossible) |

La `raison` de `unsupported` est un code que Graphene traduit : `shell <nom>` (shell non
pris en charge), `base64` (absent de l'hôte), `write` (dossier non inscriptible) ou
`package` (paquet illisible).

`id` est un nombre aléatoire tiré par `graphene-ssh` à chaque connexion. Il apparie
`enter` et `leave` : si un hôte imbriqué n'a pas pu s'intégrer (pas d'`enter`), son
`leave` ne ferme pas le niveau du dessus par erreur.

**Réponse au `ssh-mode`** : Graphene écrit dans le PTY, comme `keyboard.replies`,
`ESC ] 6973 ; <id> ; <mode> ESC \` avec `mode` parmi `cache`, `ephemeral`, `off`, ou
`ask` (la boîte est ouverte, la vraie réponse suivra). `graphene-ssh` lit le tty en
`stty -echo -icanon` jusqu'au `ESC \`, avec 3 s d'attente pour la première réponse
(passé ce délai : ssh brut), puis sans limite après `ask`. Une demande reçue pendant un
rejeu de journal est ignorée (le `PtyWrite` serait de toute façon jeté).

## Côté shell

### Paquet

Nouveaux fichiers dans `shell-integration/ssh/`, ajoutés à `SCRIPTS` :

- `graphene-ssh` : l'enveloppe (sh).
- `bootstrap.sh` : l'amorceur distant (sh).

Le **paquet** est l'ensemble des fichiers de `SCRIPTS` plus un fichier `version` : une
ligne par fichier, `<chemin> <contenu en base64>`. Pas de `tar`, absent de certains
systèmes minimaux. `version` contient une empreinte FNV-1a 64 bits des contenus,
calculée par Graphene à l'écriture (`install`) : elle change dès qu'un script change,
même sans nouvelle version de Graphene.

### Enveloppe `ssh`

Chaque script (zsh, bash, fish) définit une fonction `ssh` qui lance
`sh "$_graphene_dir/ssh/graphene-ssh" "$@"` avec `GRAPHENE_BLOCK_TOKEN` et
`GRAPHENE_INTEGRATION_DIR` dans l'environnement de cet appel seulement.
`_graphene_dir` vient d'une nouvelle variable `GRAPHENE_INTEGRATION_DIR`, posée par
`injection_for` et rangée comme le jeton. `command ssh` contourne l'enveloppe.

`graphene-ssh` :

1. **Passe la main à `command ssh "$@"`** sans rien faire quand la session n'est pas un
   shell interactif : stdin ou stdout n'est pas un tty, une commande distante suit la
   destination, ou l'une des options `-N -T -W -O -f -G -V -Q -n -s` est présente. Les
   options à argument (`-B -b -c -D -E -e -F -I -i -J -L -l -m -O -o -P -p -Q -R -S -W -w`,
   d'après ssh(1)) sont sautées avec leur valeur pour trouver la destination. Il passe
   aussi la main quand `ssh -G` donne une `remotecommand`, ou `requesttty no`.
2. **Résout l'hôte** : `command ssh -G "$@"` donne `user` et `hostname` après
   `~/.ssh/config`. La clé est `user@hostname` (nom résolu, décision produit). En cas
   d'échec de `ssh -G`, la destination tapée sert de repli.
3. **Demande le mode** (`ssh-mode`). `off` ou pas de réponse : `exec command ssh "$@"`.
4. **Lance** `command ssh -t "$@" "<commande distante>"`, puis envoie
   `leave;<id>;<statut>` et sort avec le statut de ssh.

### Commande distante

ssh transmet la commande au shell de connexion distant, qui peut être sh, bash, zsh,
fish ou tcsh. Elle est donc écrite dans le sous-ensemble commun : `exec sh -c '...'`,
dont le contenu entre apostrophes ne contient ni `'`, ni `\`, ni `!` (seuls caractères
spéciaux entre apostrophes en fish et en tcsh). Ce contenu décode l'amorceur et ses
paramètres (jeton, id, mode, hôte, paquet), passés en base64 : `base64 -d`, ou
`base64 -D` (anciens macOS). Sans `base64`, il envoie `unsupported` et lance
`exec "$SHELL" -l`.

Taille : environ 40 Kio avec le double base64, sous la limite d'un argument Linux
(`MAX_ARG_STRLEN`, 128 Kio). Un test garde la commande sous 64 Kio.

Le jeton apparaît un instant dans `ps` sur l'hôte distant. Accepté : il sert à éviter
les faux signaux accidentels (`cat` d'un fichier), pas à authentifier
(`src/terminal/mod.rs:795`).

### Amorceur distant

1. **Shell** : `basename "$SHELL"`. Autre que zsh, bash ou fish : `unsupported`, puis
   `exec "$SHELL" -l`.
2. **Dossier** :
   - `cache` : `${XDG_CACHE_HOME:-$HOME/.cache}/graphene/shell-integration/<empreinte>`,
     en 0700. Écrit seulement s'il manque, dans `<dossier>.tmp-$$` puis `mv` (même
     raison que `install` : un autre shell ne lit jamais un script à moitié écrit).
     `version` est touché à chaque usage ; les dossiers voisins non touchés depuis
     30 jours sont supprimés (`find -mtime +30`).
   - `ephemeral` : `mktemp -d` (0700), supprimé quand le shell se termine ou que la
     connexion tombe (`trap` sur `EXIT HUP TERM`). L'amorceur reste donc le parent du
     shell au lieu de faire `exec`. Seul un `kill -9` laisse un dossier dans le dossier
     temporaire du système.
   - Écriture impossible : `unsupported`, puis shell brut.
3. **Injection** : les mêmes variables que `injection_for` en mode connexion
   (`macos = true`, puisqu'un ssh interactif donne un shell de connexion) : `ZDOTDIR` +
   `-l` pour zsh, `--rcfile` + `GRAPHENE_BASH_LOGIN=1` pour bash, `XDG_DATA_DIRS` + `-l`
   pour fish, plus `GRAPHENE_BLOCK_TOKEN` et `GRAPHENE_INTEGRATION_DIR`.
4. **Envoie `enter`**, puis lance le shell.

`TERM` reste celui que ssh transmet (`xterm-256color`, `src/terminal/mod.rs:396`).

### Hooks

Les trois scripts envoient `cwd` avant chaque `prompt` (`$PWD`, en base64). Le même
signal `cwd;<base64>` est prévu par les [chemins de fichiers cliquables](../clickable-file-paths/technical.md#répertoire-dun-bloc)
([#341](https://github.com/marmotz/graphene-term/issues/341), envoyé avant `start`, gardé
dans `Block::directory`) : la première tâche livrée crée `Signal::Cwd`, l'autre le
réutilise. Un envoi avant `prompt` suffit aux deux usages, puisque le dossier ne change
pas entre l'invite et le `start` qui la suit. En local,
c'est un signal de plus, sans effet : le dossier local se lit toujours dans `/proc`.
Imbrication : sur l'hôte distant, la fonction `ssh` existe de la même façon, avec son
propre `_graphene_dir`, et `graphene-ssh` refait un paquet depuis ce dossier.

## Graphene

### Configuration

Nouvelle section, dans `config/` (`Config`, `src/config/mod.rs:69`) et
`config.default.toml` :

```toml
[ssh]
# cache, ephemeral, ask ou off
integration = "cache"

[ssh.hosts]
"deploy@prod.example.com" = "ephemeral"
"backup.example.com" = "off"     # sans user : vaut pour tous les utilisateurs
```

Recherche : `user@hostname`, puis `hostname`, puis `integration`. Une valeur inconnue
est une erreur de configuration (bannière existante), et la valeur par défaut
s'applique. Le dialogue `ask` écrit sa réponse dans `[ssh.hosts]` par `ConfigEdit`,
comme « Ne plus demander » du dialogue de fermeture.

### Niveaux dans la timeline

`Timeline` gagne `levels: Vec<Level>`, avec `Level { id, host, home, cwd }`.

- `enter` pendant `Phase::Running` : le bloc en cours (la commande `ssh prod`, avec les
  questions de mot de passe et la bannière du serveur) se termine avec
  `Status::Success`, sans `PaneNotice::CommandFinished`. Le niveau est empilé, un
  nouveau bloc s'ouvre en `Phase::Prompt`. Dans une autre phase, `enter` est ignoré.
- `leave` dont l'`id` est celui du sommet : le bloc en cours se termine (en
  `Phase::Running`, par exemple `exit`, avec le statut de ssh ; en `Phase::Prompt`,
  avec `Status::Empty`), puis le niveau est dépilé. Un `id` situé plus bas dans la pile
  ferme aussi les niveaux imbriqués au-dessus (leur `leave` est perdu quand la connexion
  extérieure tombe) ; un `id` absent de la pile est ignoré. Le
  `end` local de la commande `ssh`, qui arrive ensuite en `Phase::Prompt`, est déjà
  ignoré (`src/timeline/mod.rs:490`).
- `cwd` met à jour `cwd` du sommet ; sans niveau, il est ignoré.
- `Block` et `Current` gagnent `host: Option<Arc<str>>`, recopié du sommet à
  l'ouverture du bloc.

Le rejeu d'un journal reconstruit les niveaux, puisqu'il rejoue les signaux. Limite :
si l'éviction a retiré l'`enter` du journal, les blocs rejoués après lui n'ont plus
d'étiquette.

`Timeline::remote() -> Option<&Level>` est l'accès que [Layouts](../layouts/overview.md)
utilisera pour ses déclencheurs automatiques.

### Titre et nouveau pane

`Terminal::title_dir` renvoie, quand un niveau est ouvert, `user@host:<cwd>`, avec
`home` remplacé par `~`. `current_dir`, qui sert de dossier de départ d'un nouveau pane,
reste le dossier local : un split d'un pane distant s'ouvre en local, dans le dossier où
`ssh` a été lancé.

### Étiquette sur les cartes

`Card` (`src/renderer/frame.rs:118`) gagne `host: Option<Arc<str>>`. Le texte
`user@host` est dessiné en petit, couleur atténuée du thème, aligné à droite sur la
première ligne de la carte, à gauche du chevron. Il est coupé avec `…` quand il prend
plus d'un quart de la largeur, et masqué quand la commande occupe déjà la ligne
jusque-là. Rendu vérifié par un test sur les formes dessinées (`scene.rs`, comme
`running_card_shows_its_progress_on_its_bottom_edge`).

### Dialogue « demander »

Nouvel `Overlay::SshMode(SshModeRequest { pane, id, host })`, dessiné par
`renderer/chrome/dialog.rs` avec les styles de `ConfirmClose`. Titre « Intégration
shell sur `user@host` », une phrase courte d'explication en texte secondaire, puis trois
boutons : « Garder en cache » (par défaut), « Sans trace », « Désactiver ». Échap vaut
« Désactiver » pour cette connexion, sans rien écrire. Un autre choix est écrit dans
`[ssh.hosts]` et répondu au PTY. Une demande venant d'un pane en arrière-plan attend
que le dialogue en cours se ferme (une demande à la fois par fenêtre).

### Avertissement

`unsupported` ajoute `Shown::Ssh(Banner)` (`src/renderer/banner.rs:105`), placée après
`Config` : « Blocs indisponibles sur `user@host` : <raison> », avec la croix de
fermeture existante. Message traduit dans `i18n.rs`. La session continue sans blocs.

### Modules

- `timeline/ssh.rs` : niveaux, parsing des champs des nouveaux signaux, paquet et
  empreinte.
- `config/` : section `[ssh]`.
- `renderer/chrome/dialog.rs` : dialogue du mode.

Aucun nouveau dossier à la racine de `src/` : `docs/dev/architecture.md` (section
**Modules**) cite `timeline/ssh.rs` dans la famille `timeline`.

## Alternatives écartées

- **Commande dédiée (`graphene ssh`)** : écartée par la décision produit (déclenchement
  transparent).
- **Logique en Rust dans le binaire** : impossible sur l'hôte imbriqué, où Graphene
  n'existe pas. Le sh POSIX tourne partout.
- **Paquet envoyé par le terminal (comme le kitten ssh)** : invisible dans `ps`, mais
  demande de lire le tty en mode brut dans l'amorceur pour 40 Kio. La commande ssh
  suffit (décision prise).
- **Cache qui évite tout envoi** : il faudrait une première connexion pour savoir si le
  cache existe. Le paquet voyage donc à chaque connexion dans les deux modes ; le cache
  économise l'écriture et garde les fichiers d'une connexion à l'autre.
- **Effacer les fichiers « sans trace » dès leur chargement** : le ssh imbriqué devrait
  garder le paquet en mémoire dans chaque shell. Effacement en fin de session retenu.
- **OSC 7 pour le dossier courant** : il n'est lu nulle part aujourd'hui, et un signal
  avec jeton évite qu'un programme ne le fausse. `cwd` privé retenu.
- **Blocs distants dessinés dans le bloc `ssh`** : écarté au profit d'un bloc
  d'ouverture fermé à `enter` (décision prise).

## Tests

- `signals.rs` : parsing des cinq nouveaux signaux, champs base64 invalides, mauvais
  jeton.
- `timeline` : `enter` / `leave` appariés et non appariés, imbrication sur deux niveaux,
  `exit` distant, connexion coupée à l'invite, étiquette des blocs, `cwd`, rejeu.
- `shell_integration.rs` : le paquet contient tous les `SCRIPTS` et `version` ;
  l'empreinte change avec un script ; la commande distante ne contient ni `'`, ni `\`,
  ni `!`, et fait moins de 64 Kio.
- Scripts (tests Rust lançant `sh`, comme les tests actuels des scripts) :
  `graphene-ssh` avec un faux `ssh` dans le `PATH` (passage direct selon les options,
  `ssh -G`, réponses `off`/`cache`/`ask`, délai sans réponse, `leave` et statut) ;
  amorceur avec un faux `$SHELL` (variables injectées par shell, `cache` puis
  réutilisation, `ephemeral` effacé à la sortie et sur `SIGHUP`, shell non pris en
  charge, `enter` émis).
- Configuration : lecture de `[ssh]`, ordre de recherche, valeur inconnue, écriture
  depuis le dialogue.
- Rendu : étiquette d'hôte, coupure, masquage ; dialogue et bannière.

## Documentation

- `docs/en/command-blocks.md` et `docs/fr/command-blocks.md` : retirer « `ssh` vers une
  autre machine » des shells non intégrés ; nouvelle section SSH (déclenchement, modes,
  étiquette, repli, `command ssh` pour contourner).
- `docs/*/configuration.md` et `config.default.toml` : section `[ssh]`.
- `README.md` / `README.fr.md` : liste **Features** ; ligne du tableau **Comparison**
  (vérifier le support de chaque terminal avant de remplir).
- `docs/dev/architecture.md` : section Command blocks (signaux, niveaux, amorceur),
  **Modules** ; `docs/dev/decisions.md` : transport par la commande ssh, sh POSIX.
- Changeset `feature`.

## Découpage en tâches d'implémentation

1. [#431](https://github.com/marmotz/graphene-term/issues/431) Signaux et niveaux distants dans la timeline.
2. [#432](https://github.com/marmotz/graphene-term/issues/432) Section `[ssh]` de la configuration.
3. [#436](https://github.com/marmotz/graphene-term/issues/436) Enveloppe `ssh`, amorceur distant et paquet d'intégration (dépend de #431).
4. [#437](https://github.com/marmotz/graphene-term/issues/437) Réponse au mode et dialogue « demander » (dépend de #431, #432).
5. [#439](https://github.com/marmotz/graphene-term/issues/439) Étiquette d'hôte, titre distant et bannière d'avertissement (dépend de #431).
6. [#441](https://github.com/marmotz/graphene-term/issues/441) Documentation, configuration par défaut et changeset (dépend de #436, #437, #439).
