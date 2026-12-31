[English](../en/getting-started.md) · [Español](../es/getting-started.md) · [Deutsch](../de/getting-started.md) · [Italiano](../it/getting-started.md)

# Premiers pas

Les raccourcis de l'application cités sur cette page sont ceux de Linux. Sous macOS ils utilisent `Cmd` : voir [Raccourcis macOS](keybindings.md#raccourcis-macos).

## Premier lancement

Lancez **Graphene Term** depuis le menu des applications, ou tapez `graphene` dans un
autre terminal.

Une fenêtre s'ouvre avec votre shell habituel (celui de `$SHELL`). Au premier
lancement, Graphene écrit aussi son fichier de configuration, avec tous les paramètres
en commentaire (voir [Configuration](configuration.md)) ; inutile de le modifier pour
commencer.

Si votre shell est zsh, bash ou fish, Graphene met en place son
[intégration shell](command-blocks.md#intégration-shell) tout seul : vos fichiers de
configuration du shell ne sont pas modifiés.

## Cinq choses à essayer

1. **Les blocs de commande.** Lancez quelques commandes, par exemple `ls` puis
   `false`. Chaque commande et sa sortie forment un bloc avec une barre colorée à
   gauche : verte en cas de succès, rouge en cas d'échec, jaune pendant l'exécution.
   Cliquez sur la barre pour sélectionner le bloc, puis appuyez sur `Ctrl+Shift+Alt+O`
   pour copier sa sortie, ou sur `Ctrl+Shift+Z` pour le replier.
   Voir [Blocs de commande](command-blocks.md).
2. **La palette de commandes.** Appuyez sur `Ctrl+Shift+P`, tapez quelques lettres
   (`diviser`, `onglet`, `police`...) puis `Entrée`. Toutes les actions y sont, avec
   leur raccourci. Voir [Onglets et panneaux](tabs-and-panes.md#palette-de-commandes).
3. **Diviser la fenêtre.** Appuyez sur `Ctrl+Shift+E` pour diviser à droite,
   `Ctrl+Shift+O` pour diviser en bas. Cliquez dans un panneau ou utilisez
   `Ctrl+Shift+Flèche` pour passer de l'un à l'autre, et faites glisser la barre de
   titre d'un panneau pour le déplacer. Voir [Onglets et panneaux](tabs-and-panes.md).
4. **La fenêtre des paramètres.** Appuyez sur `Ctrl+,` pour changer la police, le
   curseur, les raccourcis clavier et plus encore. Les changements s'appliquent
   aussitôt. Voir [Configuration](configuration.md#fenêtre-des-paramètres).
5. **Un thème.** Faites un clic droit dans la fenêtre, ouvrez **Thèmes** et choisissez-en
   un ; ou réglez-le dans la fenêtre des paramètres. Voir [Thèmes](themes.md).

À l'invite du shell, vous pouvez aussi cliquer dans votre ligne de commande pour y
déplacer le curseur, et sélectionner du texte avec `Shift+Flèche` comme dans un
éditeur : voir [Éditeur de saisie](input-editor.md).

## Le panneau d'aide

Ce guide est intégré à Graphene. Appuyez sur `Ctrl+Shift+F1`, ou lancez **Aide** depuis
la palette de commandes, pour l'ouvrir dans un panneau à droite de la fenêtre ; appuyez
de nouveau pour le fermer. Le panneau s'ouvre sur la dernière page lue, l'index la
première fois.

- La barre d'onglets et les panneaux lui font de la place à sa gauche, comme pour une
  fenêtre plus étroite. Faites glisser son bord gauche pour changer sa largeur : entre
  280 points et 60 % de la fenêtre, en laissant toujours 20 colonnes au terminal. La
  largeur est retenue pour la fois suivante.
- Les flèches du haut reviennent en arrière et en avant dans les pages lues ; le menu à
  côté liste toutes les pages, après l'[aide-mémoire des raccourcis](keybindings.md#aide-mémoire)
  (`Ctrl+Shift+?`) et le [journal des versions](#le-journal-des-versions). Le lien du bas ouvre la page sur GitHub.
- Le bouton soleil ou lune à côté du menu fait passer le panneau d'un thème clair à
  un thème sombre, pour le panneau seulement. Il suit le thème du terminal tant que
  vous n'en avez pas choisi un ; votre choix est retenu.
- Le champ en dessous cherche dans toutes les pages du guide pendant la frappe, sans
  tenir compte de la casse ni des accents (`ecran` trouve `écran`), code compris. Les
  sections trouvées remplacent la page, chacune sous le titre de sa page : cliquez-en
  une pour l'ouvrir à son titre, les correspondances surlignées. Cliquez de nouveau
  dans le champ pour retrouver la liste ; videz-le pour revoir la page.
  La croix au bout du champ le vide.
- Les liens vers une autre page du guide s'ouvrent dans le panneau. Les liens vers autre
  chose (le guide dans une autre langue, la documentation des contributeurs, un site)
  s'ouvrent dans votre navigateur.
- Le panneau ne prend le clavier qu'une fois cliqué : le terminal le garde jusque-là.
  Cliqué, `Échap` le ferme et rend le clavier au panneau du terminal ; un clic dans un
  panneau du terminal le lui rend aussi. Les raccourcis de Graphene restent actifs.
- **En savoir plus** dans la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres)
  l'ouvre dans le dernier terminal utilisé. Il fonctionne aussi dans le
  [quick terminal](quick-terminal.md).
- Dans la [palette de commandes](tabs-and-panes.md#palette-de-commandes), `F1` l'ouvre
  à la section de l'action sélectionnée.

Le guide suit la langue de l'interface : anglais, français, espagnol, allemand ou
italien (français pour `fr-CA`). Les guides espagnol, allemand et italien sont traduits
par IA et pas encore relus.

## La fenêtre des premiers pas

Au premier lancement, une fenêtre **Premiers pas** s'ouvre sur le terminal, en quatre
étapes :

- **Thème** : suivre ou non l'apparence du système, et choisir le thème, ou les thèmes
  clair et sombre.
- **Police** : la famille de police et sa taille.
- **Astuces et assistant** : garder ou non les [astuces](#astuces) et les
  [explications des commandes en échec](command-blocks.md#commandes-en-échec), et, si
  vous voulez l'[assistant](assistant.md), configurer un fournisseur avec le même
  formulaire que dans la section **Assistant IA** des réglages. Cliquez sur **Tester**,
  puis sur **Enregistrer** : enregistrer un fournisseur active l'assistant, et ce qui est
  saisi sans être enregistré est perdu à la fermeture de la fenêtre.
- **Raccourcis clés** : les touches à connaître, telles qu'elles sont réglées sur votre
  machine : la palette de commandes, le partage, un nouvel onglet, la recherche dans
  l'historique et l'aide.

Les étapes du thème et de la police sont les mêmes réglages que dans la fenêtre des
paramètres. Chaque changement est écrit aussitôt dans `config.toml` et appliqué au
terminal derrière la fenêtre, et quelques lignes d'exemple montrent les couleurs et la
police. Passer la fenêtre garde ce que vous avez changé.

- **Précédent** et **Suivant** parcourent les étapes, et **Terminer** ferme la fenêtre à
  la dernière. **Passer** ou `Échap` la ferment à n'importe quelle étape.
- **Ouvrir l'aide**, à la dernière étape, ferme la fenêtre et ouvre la
  [page d'accueil](welcome.md) dans le panneau d'aide.

Elle s'ouvre une seule fois, dans la première fenêtre ou à la première apparition du
[quick terminal](quick-terminal.md), pas quand le quick terminal démarre caché. Si une
boîte est déjà ouverte, comme le choix d'une disposition au lancement, elle attend sa
fermeture. Après la mise à jour qui l'apporte, elle s'ouvre aussi une fois pour vous.

Tout le monde la voit une fois, et aucun réglage ne la désactive. Rouvrez-la avec
**Premiers pas** dans la palette de commandes.

## La page d'accueil

La [page d'accueil](welcome.md) résume en quelques lignes les fonctions clés de Graphene,
chacune avec son raccourci et sa page. Ouvrez-la depuis la
[fenêtre des premiers pas](#la-fenêtre-des-premiers-pas), depuis le menu des pages du
panneau d'aide, ou avec **Page d'accueil** dans la palette de commandes.

## Le journal des versions

Après une mise à jour, le panneau d'aide s'ouvre de lui-même sur le **Journal des
versions**, intitulé « Nouveautés depuis la version X » : ce que la nouvelle version
apporte depuis la dernière que vous avez lancée. Il s'ouvre une fois par mise à jour,
dans la première fenêtre (ou la première fois que le [quick terminal](quick-terminal.md)
s'affiche), et pas au premier lancement, quand il n'y a pas de version antérieure à
comparer. Il n'utilise pas le réseau. Désactivez-le avec `updates.whats_new = false`, ou
**Afficher les nouveautés après une mise à jour** dans la section **Mises à jour** des
paramètres (voir [Configuration](configuration.md#updates)).

Chaque version montre un résumé de ce qui a changé : les changements proches sont réunis
en une ligne et les plus mineurs sont laissés de côté. **Tous les changements sur
GitHub ›**, sous une version, ouvre la page de sa release, qui les liste tous (en anglais).

Les changements sont groupés par type, les nouveautés en premier, chaque groupe avec son
icône et sa couleur : nouveautés, changements incompatibles, suppressions, obsolescences,
changements, performances, sécurité et correctifs. Les changements incompatibles sont sur
un bandeau teinté au bord rouge, pour que vous les lisiez avant de continuer. Au-delà de
cinq, les correctifs sont repliés en leur nombre : cliquez la ligne pour les déplier.
**En savoir plus ›** sous une entrée ouvre la page du guide qui l'explique.

**Voir tout l'historique**, sous les changements, montre toutes les versions : la
courante dépliée, les autres repliées sur une ligne avec leur date et le nombre de
changements de chaque type ; cliquez une ligne pour la déplier. Rouvrez le journal des
versions, en entier, depuis le menu des pages du panneau d'aide, avec **Journal des
versions** dans la palette de commandes (l'action `changelog`, sans raccourci par défaut),
ou avec le bouton **Journal des versions** sous les paramètres **Mises à jour**. Son lien
du bas ouvre le journal complet, en anglais, sur GitHub.

## Astuces

De temps en temps, une courte astuce s'affiche en bas à droite des panneaux quand une
fonction devient utile : ce qu'elle fait, ses raccourcis tels qu'ils sont réglés, et
**En savoir plus ›**, qui ouvre sa page dans le panneau d'aide. Chaque astuce s'affiche
une seule fois, pour toutes les fenêtres et le quick terminal ; elle reste jusqu'à ce que
vous la fermiez avec **×** ou suiviez son lien.

| Astuce                             | S'affiche quand                                                                       |
|------------------------------------|---------------------------------------------------------------------------------------|
| Deux programmes côte à côte        | chaque onglet n'a toujours qu'un panneau cinq minutes après l'ouverture de la fenêtre |
| Organisez vos panneaux             | vous divisez un panneau pour la première fois                                         |
| Chaque commande est un bloc        | une commande dure plus que `notifications.command_threshold`                          |
| Allez directement à un onglet      | vous ouvrez un troisième onglet                                                       |
| Cherchez plutôt que défiler        | vous remontez de plus de trois pages d'affilée                                        |
| Toutes les actions au même endroit | vous utilisez dix raccourcis sans ouvrir la palette de commandes                      |
| Mode hints                         | vous entrez dans le [mode hints](hints.md) pour la première fois                      |

Une astuce attend tant que la palette de commandes, un dialogue, la fenêtre des premiers
pas ou la page d'accueil est ouvert, et s'affiche une fois fermé.
Désactivez les astuces avec `help.tips = false` (voir [Configuration](configuration.md#help)),
ce qui masque aussi les [explications des commandes en échec](command-blocks.md#commandes-en-échec).

## Options de la ligne de commande

| Commande                           | Effet                                                                |
|------------------------------------|----------------------------------------------------------------------|
| `graphene`                         | Ouvre une fenêtre avec votre shell                                   |
| `graphene -e <programme> [args...]` | Ouvre une fenêtre dont le premier panneau lance `<programme>` au lieu du shell |
| `graphene -E <programme> [args...]` | Comme `-e`, mais la fenêtre reste ouverte après la fin de `<programme>`, jusqu'à l'appui sur une touche |
| `graphene --columns <n> --lines <n>` | Ouvre la fenêtre à la taille d'une grille de `<n>` colonnes et `<n>` lignes |
| `graphene --layout <nom>`          | Ouvre une fenêtre avec le layout `<nom>` (voir [Ouverture au lancement](profiles-and-layouts.md#ouverture-au-lancement)) |
| `graphene --import-theme <fichier> [--name <nom>] [--replace]` | Enregistre les couleurs d'un fichier de thème d'un autre terminal comme un de vos thèmes, sans ouvrir de fenêtre (voir [Importer un thème](themes.md#importer-un-thème)) |
| `graphene --no-restore`            | Ouvre une fenêtre neuve sans restaurer la session sauvegardée, et la garde hors de la session (voir `window.startup` dans [Configuration](configuration.md#window)) |
| `graphene --restore-session <fichier>` | Ouvre la fenêtre sauvegardée dans `<fichier>`. Graphene le lance lui-même pour rouvrir chaque fenêtre d'une session restaurée, ou pour redémarrer après une mise à jour ; inutile de l'utiliser à la main |
| `graphene --quick-toggle`          | Affiche ou masque le quick terminal, en le démarrant si besoin (voir [Quick terminal](quick-terminal.md#lafficher-et-le-masquer)) |
| `graphene --quick-quit`            | Quitte le quick terminal s'il tourne (voir [Quick terminal](quick-terminal.md#quitter-le-quick-terminal)) |
| `graphene --quick [--hidden]`      | Lance le quick terminal, masqué au départ avec `--hidden` (voir [Quick terminal](quick-terminal.md#démarrer-avec-la-session)) |
| `graphene --restart`               | Redémarre Graphene sans arrêter vos programmes : le processus d'arrière-plan passe au binaire courant et les fenêtres attachées se rouvrent. N'accepte aucune autre option (voir [Redémarrer après une mise à jour](configuration.md#redémarrer-après-une-mise-à-jour)) |
| `graphene --version`               | Affiche la version et quitte                                         |
| `graphene --help`                  | Affiche les options de la ligne de commande et quitte                |
| `graphene --prune-config [--yes]`  | Retire du fichier de configuration les paramètres que cette version ne connaît pas (voir [Configuration](configuration.md#retirer-les-paramètres-inconnus)) |

Un argument placé avant `-e` ou `-E` qui ne fait pas partie de ces options est une erreur : Graphene affiche un message et quitte avec le code 2 au lieu d'ouvrir une fenêtre.

### Lancer un programme avec `-e`

`-e` prend tout ce qui le suit comme programme et arguments :

```bash
graphene -e htop
graphene -e ssh my-server
graphene -e vim --clean notes.txt
```

- Le programme est lancé directement, sans shell : il n'a donc pas de blocs de
  commande.
- Quand il se termine, son panneau se ferme ; si c'était le dernier panneau, Graphene
  quitte.
- Les panneaux et onglets ouverts ensuite lancent votre shell comme d'habitude.
- Les options placées après `-e` appartiennent au programme : `graphene -e less --version`
  lance `less --version`. `graphene -e` sans rien derrière est une erreur.

### Garder la fenêtre ouverte avec `-E`

`-E` fonctionne comme `-e`, sauf que la fenêtre ne se ferme pas à la fin du programme :
sa sortie reste lisible.

```bash
graphene -E ls -la
```

- Une fois le programme terminé, le panneau affiche `Programme terminé (code 0).
  Appuyez sur une touche pour fermer.` sous sa sortie, avec le code de retour (ou le
  signal qui l'a arrêté).
- Toute touche ferme le panneau, raccourcis compris ; une touche de modification seule
  (`Shift`, `Ctrl`, `Alt`, `Super`) ne le ferme pas. Le défilement et la sélection à la
  souris restent possibles.
- Utilisez `-e` pour les programmes interactifs et les outils qui comptent sur la
  fermeture de la fenêtre (lanceurs d'applications, `$TERMINAL -e`) ; utilisez `-E`
  pour lire ce qu'une commande a affiché.
- Comme `-e`, `-E` se place en dernier. Si les deux sont donnés, le premier l'emporte
  et l'autre est passé au programme.

### Taille de la fenêtre en cellules

`--columns` et `--lines` dimensionnent la première fenêtre pour qu'elle contienne cette
grille, quels que soient la police et les réglages `window` :
`graphene --columns 120 --lines 40 -e htop`.

- Chacune peut être donnée seule ; l'autre dimension garde la taille configurée.
- La fenêtre s'ouvre sans être maximisée, et sa taille n'est pas retenue pour le
  prochain lancement (`window.startup_mode = "remember"`).
- Le gestionnaire de fenêtres peut tout de même refuser la taille, un gestionnaire en
  mosaïque par exemple.

## Comment les programmes reconnaissent Graphene

Certains programmes s’adaptent au terminal dans lequel ils tournent. Graphene définit
ces variables dans l’environnement des programmes de chaque panneau :

| Variable               | Valeur                                               |
|------------------------|------------------------------------------------------|
| `TERM_PROGRAM`         | `graphene`                                           |
| `TERM_PROGRAM_VERSION` | La version, telle que l’affiche `graphene --version` |
| `TERM`                 | `xterm-256color`                                     |
| `COLORTERM`            | `truecolor`                                          |

Un programme qui ne reçoit pas ces variables, sur une machine distante jointe par SSH par
exemple, peut interroger le terminal lui-même avec la requête XTVERSION (`CSI > q`).
Graphene répond avec son nom et sa version, `graphene(<version>)`. Dans un panneau tmux,
c’est tmux qui répond.

## Pour aller plus loin

- [Raccourcis clavier](keybindings.md) : la liste complète, et comment les modifier.
- [Configuration](configuration.md) : tous les paramètres.
- [Sélection et presse-papiers](selection-and-clipboard.md) et
  [Images et liens](images-and-links.md).
