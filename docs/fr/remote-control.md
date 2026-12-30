[English](../en/remote-control.md) · [Español](../es/remote-control.md) · [Deutsch](../de/remote-control.md) · [Italiano](../it/remote-control.md)

# Pilotage

La commande `graphene ctl` s'adresse au Graphene en cours d'exécution depuis un shell ou un
script. Elle liste les fenêtres, les onglets et les panneaux, les ouvre, les ferme, leur
donne le focus, y écrit, lit leur texte et signale ce qui s'y passe.

`graphene ctl --help` liste les actions, et `graphene ctl <action> --help` les options de
l'une d'elles.

## Lister les fenêtres, onglets et panneaux

```bash
graphene ctl list
```

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  build  [focused]
├─ tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  build  [active]
│  ├─ pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  build  cwd:/home/ada/app  cmd:cargo build  [active]
│  └─ pane 0197a3c4-08d7-7e42-b6c1-5a4b3c2d1e0f  ~/app  cwd:/home/ada/app
└─ tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60  ~
   └─ pane 0197a3c5-91a9-7d14-8e9f-7c6b5a493827  ~  cwd:/home/ada  [active]
```

Chaque ligne donne un identifiant, un titre et, pour un panneau, son dossier (`cwd:`) et la
commande qui y tourne (`cmd:`). Sans
l'[intégration shell](command-blocks.md#intégration-shell), la commande n'est que le nom du
programme. Les marques entre crochets signalent ce qui est particulier :

| Marque                    | Signification                                                        |
|---------------------------|----------------------------------------------------------------------|
| `focused`                 | La fenêtre a le focus du clavier                                     |
| `active`                  | L'onglet affiché par la fenêtre, le panneau qui a le focus dans son onglet |
| `quick terminal`          | La fenêtre est le [quick terminal](quick-terminal.md)                |
| `hidden`                  | Le quick terminal tourne, mais n'est pas à l'écran                    |
| `detached`                | La fenêtre est fermée, ses programmes gardés en arrière-plan         |
| `not responding`          | La fenêtre n'a pas répondu en 2 secondes : ses onglets ne sont pas listés |
| `too old to be controlled` | La fenêtre a une version sans pilotage : ses onglets ne sont pas listés |

Un identifiant reste le même tant que sa fenêtre, son onglet ou son panneau existe, même
quand la fenêtre est fermée en gardant ses programmes puis reprise. Les programmes d'un
panneau trouvent son identifiant dans la variable `GRAPHENE_PANE_ID`.

## Choisir une cible

| Option            | Cible                                                                   |
|-------------------|-------------------------------------------------------------------------|
| `--window <id>`   | La fenêtre qui a cet identifiant                                        |
| `--tab <id>`      | L'onglet qui a cet identifiant                                          |
| `--pane <id>`     | Le panneau qui a cet identifiant                                        |
| `--match <filtre>` | Les panneaux qui correspondent ; répétez-la pour ajouter des conditions, toutes à remplir |

| Filtre          | Correspond à                                                              |
|-----------------|---------------------------------------------------------------------------|
| `title:<texte>` | Un titre du panneau ou de son onglet qui contient le texte                |
| `cwd:<texte>`   | Un dossier qui contient le texte ; un `~` au début est votre dossier personnel |
| `cmd:<texte>`   | Une commande en cours qui contient le texte                               |
| `kind:<genre>`  | `quick` pour le quick terminal, `normal` pour les autres fenêtres         |

```bash
graphene ctl list --match cwd:~/app
graphene ctl list --match title:build --match cmd:cargo
graphene ctl list --match kind:quick
graphene ctl list --pane "$GRAPHENE_PANE_ID"
```

Le texte est cherché tel quel, en distinguant majuscules et minuscules. Quand rien ne
correspond, la commande affiche une erreur et se termine avec le code 1.

`list` affiche tout ce qui correspond, et tout sans cible. Les actions qui suivent prennent
une seule cible, sauf `new-window` et `watch`, qui n'en prennent pas :

- Sans cible, elles s'appliquent au panneau où tourne la commande ou, hors de Graphene, au
  panneau actif de la dernière fenêtre qui a eu le focus. Un
  [quick terminal](quick-terminal.md) masqué passe après les fenêtres à l'écran.
- Une fenêtre désigne son onglet actif, et un onglet son panneau actif.
- Quand `--match` trouve plusieurs cibles, rien n'est fait : l'erreur les liste avec leurs
  identifiants.

## Ouvrir des fenêtres, onglets et panneaux

```bash
graphene ctl new-window --cwd ~/app
graphene ctl new-tab --title logs --cwd /var/log -- tail -f syslog
graphene ctl split --direction down --ratio 0.3
graphene ctl new-tab --profile prod
graphene ctl open-layout dev
```

`new-window` ouvre une fenêtre, `new-tab` un onglet dans la fenêtre cible, et `split` coupe
le panneau cible en deux. Le nouveau panneau prend le
[profil par défaut](profiles-and-layouts.md#profil-par-défaut), ou celui de `--profile`. Il
lance le programme écrit après `--`, sinon celui de son profil ou votre shell, et prend le
focus. `open-layout` ouvre les onglets d'un
[layout](profiles-and-layouts.md#fichiers-de-layout) après ceux de la fenêtre cible.

`new-window` démarre Graphene quand il ne tourne pas. `new-tab` et `open-layout` sans cible
aussi : ils ouvrent une fenêtre quand aucune n'est à l'écran, même avec un quick terminal
masqué. La fenêtre s'ouvre à côté des fenêtres détachées, sans les reprendre, et reste en
dehors de la [session enregistrée](configuration.md#window).

| Option               | Action             | Effet                                                                                  |
|----------------------|--------------------|----------------------------------------------------------------------------------------|
| `--cwd <dossier>`    | `new-window`, `new-tab`, `split` | Démarre dans ce dossier, au lieu de celui du profil, sinon du panneau actif ou, pour `new-window`, de la commande |
| `--title <texte>`    | `new-window`, `new-tab` | Nomme l'onglet                                                                    |
| `--profile <nom>`    | `new-window`, `new-tab`, `split` | Utilise ce [profil](profiles-and-layouts.md) ; `--cwd` et le programme après `--` l'emportent sur les siens |
| `--layout <nom>`     | `new-window`       | Ouvre les onglets de ce layout. Seul `--cwd` l'accompagne, pour les panneaux auxquels le layout ne donne pas de dossier |
| `--direction <côté>` | `split`            | Place le nouveau panneau à droite (`right`, par défaut) ou en dessous (`down`)         |
| `--ratio <nombre>`   | `split`            | Donne au nouveau panneau cette part du panneau divisé, entre 0 et 1 (`0.5` par défaut) |

Elles affichent les identifiants de la fenêtre, de l'onglet et du nouveau panneau :

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04
tab 0197a3c8-22b1-7c40-a5d6-4e3f2a1b0c9d
pane 0197a3c8-22b0-7f12-91c3-8d7e6f5a4b3c
```

Un layout affiche les identifiants de tous les onglets qu'il a ouverts, chacun suivi de ses
panneaux.

Un profil ou un layout qui n'existe pas, ou un fichier de layout qui ne donne rien à ouvrir,
est une erreur : rien ne s'ouvre. Avec une erreur moins grave dans le fichier, le reste
s'ouvre et le bandeau de la fenêtre dit ce qui ne va pas.

## Donner le focus et fermer

```bash
graphene ctl focus --match title:logs
graphene ctl close --tab 0197a3c8-22b1-7c40-a5d6-4e3f2a1b0c9d
```

Les deux s'appliquent à la fenêtre de `--window` (ou de `--match kind:`), à l'onglet de
`--tab`, sinon à un panneau.

- `focus` affiche la cible et met sa fenêtre au premier plan. Sous Wayland, le bureau peut
  laisser la fenêtre derrière les autres : la commande le dit.
- `close` ne demande jamais de confirmation, même quand un programme tourne. Une fenêtre
  suit [`on_close`](tabs-and-panes.md#fermeture-et-confirmation) : ses programmes continuent
  en arrière-plan avec `keep`, et s'arrêtent avec `stop` comme avec `ask`.

## Écrire dans un panneau

```bash
graphene ctl send-text --match cwd:~/app $'cargo test\n'
graphene ctl send-text --stdin --pane "$pane" < commands.txt
graphene ctl send-key --match title:build ctrl+c up enter
```

`send-text` tape le texte tel quel, ou celui de son entrée standard avec `--stdin` (1 Mio au
plus). Un retour à la ligne appuie sur `Entrée` : sans lui, le shell attend avec le texte à
son invite. `send-key` appuie sur des touches l'une après l'autre, écrites comme dans les
[raccourcis clavier](keybindings.md). Écrivez `--` avant un texte qui commence par un tiret.

Seul le panneau cible les reçoit, même quand la saisie va à plusieurs panneaux.

## Lire un panneau

```bash
graphene ctl get-text --match title:build
graphene ctl get-text --pane "$pane" --history > history.txt
graphene ctl get-text --pane "$pane" --block 1 --ansi
```

`get-text` affiche le texte du panneau cible :

| Option             | Texte                                                                           |
|--------------------|---------------------------------------------------------------------------------|
| `--screen`         | Les dernières lignes, autant que l'écran en compte, depuis le dernier effacement (par défaut) |
| `--history`        | Tout ce que le panneau garde, [blocs repliés](command-blocks.md) compris         |
| `--block <nombre>` | Un bloc de commande terminé : `1` est le dernier, `2` l'avant-dernier            |
| `--ansi`           | Garde les couleurs et les attributs, en séquences ANSI ; se combine aux autres options |

- Les lignes coupées par la largeur du panneau sont recollées, et les blancs à leur fin
  sont retirés, comme quand vous les copiez.
- Les lignes ne dépendent pas de ce que vous avez fait défiler ou replié dans la fenêtre. Un
  programme en plein écran, comme un éditeur, donne son propre écran.
- Un bloc, c'est sa commande, sa sortie, puis la façon dont il s'est terminé. La commande en
  cours ne compte pas : sa sortie est dans l'écran et l'historique. La sortie est celle que
  vous copieriez, sans l'indentation commune à toutes ses lignes ; `--ansi` la garde.

```text
cargo test
error: could not compile `app`
[exit code 101]
```

Les blocs ont besoin de l'[intégration shell](command-blocks.md#intégration-shell).

## Agir sur une fenêtre détachée

Une fenêtre fermée en gardant ses programmes en arrière-plan répond aussi, sans s'ouvrir :

```bash
graphene ctl get-text --match title:build
graphene ctl show --match title:build
```

- `send-text`, `send-key` et `get-text` fonctionnent comme dans une fenêtre ouverte.
- `close` arrête les programmes du panneau, de l'onglet ou de la fenêtre, quelle que soit la
  valeur de `on_close`.
- `show` rouvre la fenêtre, ses programmes toujours en cours. Une fenêtre déjà ouverte reste
  telle quelle.
- `new-tab`, `open-layout`, `split` et `focus` sont refusés : rouvrez d'abord la fenêtre avec `show`.

`get-text` et `send-key` parcourent toute la sortie gardée pour le panneau : après une très
longue sortie, ils peuvent prendre quelques secondes. Ils sont abandonnés avec une erreur au
bout de 10 secondes.

## Afficher et masquer le quick terminal

```bash
graphene ctl show --match kind:quick
graphene ctl hide --match kind:quick
```

Le [quick terminal](quick-terminal.md) répond comme toute autre fenêtre, avec `kind:quick`
pour le désigner. Deux actions l'affichent et le masquent :

- `show` le fait glisser à l'écran et lui donne le focus. Quand il ne tourne pas, `show` le
  démarre, et Graphene avec lui. Il doit être
  [activé](quick-terminal.md#activer-le-quick-terminal).
- `hide` le fait glisser hors de l'écran ; ses programmes continuent. L'action échoue quand
  le quick terminal ne tourne pas, et sur toute autre fenêtre.

Contrairement à `graphene --quick-toggle`, elles peuvent être répétées : `show` ne masque
jamais un quick terminal affiché, et `hide` ne l'affiche jamais. Tant qu'il est masqué, les
autres actions y agissent sans l'afficher, sauf `focus`.

## Suivre ce qui se passe

```bash
graphene ctl watch
graphene ctl watch --event command-finished --event pane-exited
```

`watch` affiche une ligne par événement, dès qu'il arrive, jusqu'à ce que vous appuyiez sur
`Ctrl+C`. `--event` ne garde que les événements d'un type ; répétez-le pour en garder
plusieurs.

```text
tab-opened  window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60
command-finished  window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  [exit code 101]  4.2s  cargo test
```

| Événement                    | Quand                                                                                                            | Champs de `--json`, en plus de `type` et `window` |
|------------------------------|------------------------------------------------------------------------------------------------------------------|---------------------------------------------------|
| `window-opened`              | Une fenêtre s'est ouverte, ou une fenêtre détachée s'est rouverte                                                | Aucun |
| `window-detached`            | Une fenêtre s'est fermée, ses programmes gardés en arrière-plan                                                  | Aucun |
| `window-closed`              | Une fenêtre s'est fermée, ou le dernier programme d'une fenêtre détachée s'est terminé                           | Aucun |
| `tab-opened`, `tab-closed`   | Un onglet s'est ouvert ou fermé                                                                                  | `tab` |
| `pane-opened`, `pane-closed` | Un panneau s'est ouvert ou fermé                                                                                 | `tab`, `pane` |
| `pane-exited`                | Le programme d'un panneau s'est terminé de lui-même                                                              | `pane`, `exit_code` (`null` quand un signal l'a arrêté) |
| `command-finished`           | Une commande s'est terminée dans un panneau (demande l'[intégration shell](command-blocks.md#intégration-shell)) | `tab`, `pane`, `command`, `exit_code` (`null` s'il est inconnu), `duration_ms` |
| `focus-changed`              | Un autre panneau a reçu le focus du clavier                                                                      | `tab`, `pane` |

- Une fenêtre qui s'ouvre ou se ferme avec ses onglets et ses panneaux ne donne que
  l'événement de la fenêtre.
- `pane-exited` précède le `pane-closed` de son panneau, ou le `window-closed` de sa fenêtre.
  Un panneau que vous fermez ne donne pas de `pane-exited`.
- Afficher le quick terminal donne `focus-changed` une fois qu'il a le focus ; le masquer ne
  donne pas d'événement propre.
- Un panneau déplacé dans un autre onglet ne s'ouvre ni ne se ferme ; seul son onglet le peut.
- Dans une fenêtre détachée, les commandes ne sont pas suivies : seuls les programmes qui se
  terminent et ce qui se ferme sont signalés.

Avec `--json`, chaque ligne est un objet JSON :

```bash
graphene ctl watch --event command-finished --json | jq -r '"\(.exit_code) \(.command)"'
```

`watch` ne démarre pas Graphene, et se termine avec le code de sortie 3 quand Graphene
s'arrête ou que son processus d'arrière-plan est mis à jour ou redémarré : relancez-le pour
continuer. Si ce qui lit sa sortie est trop lent, il se termine avec une erreur plutôt que de
sauter des événements. Tant qu'il tourne, le processus d'arrière-plan reste en cours, même
sans aucune fenêtre.

## L'utiliser dans un script

`--json` affiche un objet JSON. Celui de `list` contient `windows`, chacune avec ses
`tabs`, chacun avec ses `panes`.

```bash
graphene ctl list --json
```

| Objet   | Champs                                                                            |
|---------|-----------------------------------------------------------------------------------|
| Fenêtre | `id`, `kind` (`normal` ou `quick`), `title`, `attached` (`false` quand elle est détachée), `hidden` (`true` pour un quick terminal masqué), `focused`, `focused_at_ms` (dernier focus, en millisecondes depuis 1970, ou `null`), `controllable`, `responding`, `tabs` |
| Onglet  | `id`, `title`, `active`, `panes`                                                  |
| Panneau | `id`, `title`, `cwd` et `command` (`null` quand ils sont inconnus), `active`      |

`new-window`, `new-tab`, `open-layout` et `split` affichent les identifiants `window`, `tab`
et `pane` ; un layout donne ceux qu'il montre, et `tabs`, tous les onglets ouverts, avec leur
identifiant `tab` et ceux de leurs `panes`. `focus` affiche `raised`, `false` quand la
fenêtre a pu rester derrière les autres ; `get-text` affiche `text` ou, pour un bloc,
`command` (`null` si elle est vide), `output`, `status` (`success`, `failure`, `unknown`,
`cancelled` ou `empty`) et `exit_code` (`null` s'il est inconnu) ; les autres actions
affichent un objet vide.

```bash
pane=$(graphene ctl split --json | jq -r .pane)
graphene ctl send-text --pane "$pane" $'make\n'
graphene ctl get-text --pane "$pane" --block 1 --json | jq .exit_code
```

`send-text` n'attend pas la fin de la commande : d'ici là, le bloc 1 est le précédent.

Les erreurs vont sur la sortie d'erreur, et le code de sortie les distingue :

| Code | Signification                                                                        |
|------|--------------------------------------------------------------------------------------|
| 0    | Fait                                                                                 |
| 1    | Refusé : aucune ou plusieurs cibles correspondent, ou l'action est impossible        |
| 2    | Arguments incorrects                                                                 |
| 3    | Graphene ne tourne pas, et seuls `new-window`, `new-tab`, `open-layout` et `show --match kind:quick` le démarrent ; ou il s'est arrêté pendant `watch` |
| 4    | Le pilotage est désactivé                                                            |

## Le désactiver

Seul votre propre utilisateur peut se servir de `graphene ctl` sur vos fenêtres. Pour le
refuser aussi à vos programmes, désactivez **Autoriser le pilotage** dans la section
**Fenêtre** de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres), ou
écrivez dans `config.toml` :

```toml
[window]
remote_control = false
```

Le changement s'applique à la commande suivante, sans redémarrer Graphene. Un `watch` en
cours se termine à l'événement suivant.

## Limites

- Un historique de plus de 80 Mo environ, couleurs comprises, est refusé : lisez l'écran ou
  un bloc.
- Une fenêtre qui ne répond pas en 2 secondes est abandonnée avec une erreur, mais peut
  encore exécuter l'action plus tard. L'envoi du texte d'un panneau (`get-text`) dispose de
  10 secondes, comme une fenêtre nouvelle ou rouverte pour s'ouvrir.
- Une fenêtre qui fait tourner ses programmes elle-même, comme le dit le bandeau en haut
  (voir [Fermeture](tabs-and-panes.md#fermeture-et-confirmation)), n'est pas listée.
- Après une mise à jour de Graphene, le premier `graphene ctl` fait passer le processus
  d'arrière-plan à la nouvelle version, comme l'ouverture d'une fenêtre : les fenêtres de
  l'ancienne version se ferment et se rouvrent, leurs programmes toujours en cours.
- `send-text` et `send-key` sont refusés dans le panneau de contrôle d'une
  [session tmux](tmux.md), qui exécuterait ce qui est tapé comme ses commandes : utilisez
  `tmux send-keys`.
