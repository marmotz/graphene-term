[English](../en/tabs-and-panes.md) · [Español](../es/tabs-and-panes.md) · [Deutsch](../de/tabs-and-panes.md) · [Italiano](../it/tabs-and-panes.md)

# Onglets et panneaux

Une fenêtre contient des onglets, et chaque onglet peut être divisé en panneaux, chacun
avec son propre shell.

Les raccourcis de l'application cités sur cette page sont ceux de Linux. Sous macOS ils utilisent `Cmd` : voir [Raccourcis macOS](keybindings.md#raccourcis-macos).

- [Onglets](#onglets)
- [Fenêtres](#fenêtres)
- [Panneaux](#panneaux)
- [Barre de titre d'un panneau](#barre-de-titre-dun-panneau)
- [Déplacer les panneaux à la souris](#déplacer-les-panneaux-à-la-souris)
- [Zoom](#zoom)
- [Palette de commandes](#palette-de-commandes)
- [Fermeture et confirmation](#fermeture-et-confirmation)
- [Rouvrir les onglets et panneaux fermés](#rouvrir-les-onglets-et-panneaux-fermés)

Tous les raccourcis ci-dessous sont ceux par défaut ; voir
[Raccourcis clavier](keybindings.md) pour les modifier.

## Onglets

| Pour                                   | Utilisez                                         |
|----------------------------------------|--------------------------------------------------|
| Ouvrir un onglet                       | `Ctrl+Shift+T`, ou cliquez sur `+` dans la barre d'onglets |
| Ouvrir un onglet d'un profil, ou un layout | Cliquez sur le chevron à côté du `+` ([profils et layouts](profiles-and-layouts.md#raccourcis-palette-et-menu)) |
| Fermer l'onglet                        | `Ctrl+Alt+W`, clic du milieu sur l'onglet, ou son `×` |
| Onglet suivant / précédent             | `Ctrl+PageDown` / `Ctrl+PageUp` |
| Aller à l'onglet 1 à 9                 | `Alt+1` ... `Alt+9`                              |
| Afficher un onglet                     | Cliquez dessus                                   |
| Réordonner les onglets                 | Faites glisser un onglet le long de la barre     |
| Détacher l'onglet dans une nouvelle fenêtre | Faites glisser l'onglet hors de la fenêtre       |
| Renommer l'onglet                      | Double-clic sur l'onglet, **Renommer l'onglet** dans son menu ou dans la palette de commandes |
| Déplacer l'onglet vers une autre fenêtre | **Déplacer vers la fenêtre** dans son menu, ou la palette de commandes ([fenêtres](#fenêtres)) |
| Menu de l'onglet (nouvel onglet, fermer, déplacer, groupe, renommer, couleur, icône, paramètres, thèmes, quitter) | Clic droit sur un onglet |

La barre d'onglets est toujours affichée. Sa première case, une icône de réglages, est
n'est pas un onglet : elle ouvre la
[fenêtre des paramètres](configuration.md#fenêtre-des-paramètres). Le bord de la barre
d'onglets est défini par
`position` dans la section `[tabs]` de la [configuration](configuration.md#tabs) :
`"top"` (par défaut), `"bottom"`, `"left"` ou `"right"`. À gauche ou à droite, les
onglets sont empilés.

Les [onglets de comparaison](command-blocks.md#comparer-des-blocs) viennent après les autres
onglets. Ils se cliquent, se ferment et s'atteignent avec les raccourcis d'onglets comme les
autres, mais ne peuvent être ni déplacés, ni renommés, ni groupés, et n'ont pas de menu
d'onglet. Tant que l'un d'eux est affiché, les panneaux sont masqués et les raccourcis qui
agissent sur eux ne font rien.

Un onglet affiche le titre de son panneau actif. Le renommer ouvre une boîte qui
contient ce titre, entièrement sélectionné : tapez le nouveau puis `Entrée`, ou
`Échap` pour le laisser tel quel. Le nom suit l'onglet quand on le déplace, et le titre
de la fenêtre le reprend. Un nom vide revient au titre automatique. Les barres de
titre des panneaux gardent leur propre titre, et un panneau déplacé dans un nouvel
onglet commence avec le titre automatique. La boîte se modifie avec les
[touches d'un champ de texte](keybindings.md#champs-de-texte).

### Couleurs des onglets

Donnez une couleur à un onglet pour le retrouver parmi les autres : clic droit sur
l'onglet, puis **Couleur**.

- **Rouge**, **Vert**, **Jaune**, **Bleu**, **Magenta** et **Cyan** sont ceux du
  [thème](themes.md) : l'onglet suit un changement de thème.
- **Autre...** demande une couleur libre, écrite `#rrggbb`. Un champ vide retire la
  couleur.
- **Par défaut** retire la couleur que vous avez donnée : l'onglet prend celle du
  [profil de son panneau actif](profiles-and-layouts.md#couleur-donglet-dun-profil), s'il
  en a une.

La couleur teinte le fond de l'onglet, plus fortement pour l'onglet affiché, et laisse le
titre tel quel : la teinte est atténuée quand le titre deviendrait difficile à lire. La
couleur suit son onglet quand on le déplace, vers une autre fenêtre aussi, et elle est
restaurée avec la session. Les [layouts](profiles-and-layouts.md#fichiers-de-layout) la gardent aussi.

La [palette de commandes](#palette-de-commandes) colore l'onglet actif, et chacune de ces
actions peut recevoir un [raccourci](keybindings.md) : aucune n'en a par défaut.

### Icônes des onglets

Chaque onglet affiche, avant son titre, une icône du programme lancé dans son panneau
actif : un shell à son invite, un éditeur, `ssh`, les conteneurs (`docker`, `podman`),
Kubernetes, `git`, Python, Rust, JavaScript, Java, les bases de données, les outils de
compilation, les gestionnaires de paquets et de fichiers, les lecteurs paginés, les
moniteurs système, les outils réseau, les assistants IA, ou un engrenage pour tout autre
programme. L'icône suit le focus d'un panneau à l'autre. Une session `ssh` à son invite
affiche l'icône `ssh` quand le panneau a des [blocs de commande](command-blocks.md) sur
l'hôte.

Pour donner à un onglet sa propre icône, clic droit dessus, puis **Icône**. Elle reste
quel que soit le programme lancé, suit l'onglet dans une autre fenêtre et est restaurée
avec la session. Les [layouts](profiles-and-layouts.md#fichiers-de-layout) la gardent aussi.
**Automatique** revient à l'icône du programme. La
[palette de commandes](#palette-de-commandes) fait de même sur l'onglet actif, et chacune
de ces actions peut recevoir un [raccourci](keybindings.md) : aucune n'en a par défaut.

`icons = false` dans la section `[tabs]` de la
[configuration](configuration.md#tabs), ou **Icônes des programmes** dans la fenêtre des
paramètres, désactive les icônes automatiques : seules celles que vous avez choisies sont
affichées.

Hors de Linux, un panneau qui tourne sans le
[processus d'arrière-plan](#fermeture-et-confirmation) ne connaît pas le programme qu'il
exécute : son onglet garde l'icône du shell. Un onglet [tmux](tmux.md) garde sa propre
marque et n'affiche une seconde icône que si vous en avez choisi une.

### Groupes d'onglets

Réunissez les onglets qui vont ensemble dans un groupe, avec un nom et une couleur : clic
droit sur un onglet, puis **Ajouter à un groupe**, **Nouveau groupe d'onglets**, et saisissez
le nom. Le même sous-menu ajoute l'onglet à un groupe existant. Sur un onglet d'un groupe,
**Déplacer vers le groupe** le passe dans un autre, nouveau ou non, et **Retirer du groupe**
l'en sort.

Les onglets d'un groupe suivent son étiquette et portent sa couleur sur leur bord bas dans une
barre en haut ou en bas de la fenêtre, sur leur bord extérieur dans une barre latérale. Chaque
onglet garde sa propre couleur et sa propre icône.

| Pour                           | Faites                                                |
|--------------------------------|-------------------------------------------------------|
| Replier ou déplier le groupe   | Cliquez sur son étiquette                             |
| Déplacer le groupe entier      | Glissez son étiquette le long de la barre             |
| Ajouter un onglet au groupe    | Glissez-le entre deux de ses onglets, ou sur son étiquette |
| Sortir un onglet du groupe     | Glissez-le loin des autres onglets du groupe          |
| Renommer le groupe             | Double-clic sur son étiquette                         |
| Menu du groupe (renommer, couleur, replier, dissoudre) | Clic droit sur son étiquette  |

Un groupe replié ne montre que son étiquette, avec le nombre de ses onglets, les
[notifications](configuration.md#notifications) que vous n'y avez pas vues et la barre d'une
[progression](#progression) en erreur. Aller à l'un de ses onglets, depuis la palette de
commandes ou avec `Alt+1` ... `Alt+9`, déplie le groupe : les onglets masqués gardent leur
numéro. Replier le groupe de l'onglet affiché passe à l'onglet restant le plus proche ; le
dernier groupe réunissant tous les onglets ne peut pas être replié.

**Dissoudre le groupe** le supprime et laisse ses onglets à leur place. Un groupe disparaît
avec son dernier onglet. Les groupes sont restaurés avec la session, et un onglet déplacé
vers une autre fenêtre emmène son groupe. Les [layouts](profiles-and-layouts.md#fichiers-de-layout) les conservent
aussi ; la session ne le fait pas pour les onglets [tmux](tmux.md).

La [palette de commandes](#palette-de-commandes) agit sur le groupe de l'onglet actif :
nouveau groupe, renommer, couleur, replier, dissoudre et en retirer l'onglet. Chacune de ces
actions peut recevoir un [raccourci](keybindings.md) : aucune n'en a par défaut.

## Fenêtres

`Ctrl+Shift+N`, ou **Nouvelle fenêtre** dans la [palette de commandes](#palette-de-commandes),
ouvre une autre fenêtre dont le shell démarre dans le dossier du panneau actif. Depuis le
[quick terminal](quick-terminal.md), elle ouvre une fenêtre ordinaire.

La nouvelle fenêtre contient un seul panneau : [`window.startup`](configuration.md#window)
n'est pas appliqué, les fenêtres gardées en arrière-plan y restent et aucune session
enregistrée n'est rouverte. Elle est enregistrée dans la session comme les autres.

`F11`, ou **Basculer en plein écran** dans la palette de commandes, fait remplir son écran à
la fenêtre, sans bordures, et lui rend sa taille la seconde fois. Le plein écran n'est pas
retenu : au lancement suivant, la fenêtre s'ouvre comme avant. Sur macOS, le raccourci est
`Ctrl+Cmd+F`.

Un onglet peut passer dans une autre fenêtre pendant que ses programmes continuent de tourner.
Faites un clic droit sur l'onglet, ouvrez **Déplacer vers la fenêtre**, puis choisissez **Nouvelle
fenêtre** ou l'une des autres fenêtres, nommées d'après leur onglet actif avec leur nombre
d'onglets. Dans la palette de commandes, **Déplacer l'onglet vers une nouvelle fenêtre** et
**Déplacer l'onglet vers une fenêtre…**, qui liste les fenêtres, agissent sur l'onglet actif.
Aucune des deux n'a de raccourci par défaut.

Vous pouvez aussi faire glisser un onglet hors de la fenêtre. Sous X11, il devient une fenêtre dès
qu'il en sort : votre bureau la déplace avec le pointeur et la place là où vous la lâchez, ancrage
aux bords de l'écran compris, et glisser le seul onglet d'une fenêtre déplace la fenêtre. Lâchez-la
sur la barre d'onglets d'une fenêtre Graphene pour y déplacer l'onglet, entre les onglets où vous la lâchez : celle qu'il a quittée pour
annuler, ou une autre. La fenêtre déplacée devient translucide au-dessus d'une telle barre. Un trait sur la barre montre où il ira. Sous
Wayland et macOS, l'onglet obtient sa propre fenêtre quand vous le relâchez hors de la fenêtre (la
barre de titre compte comme extérieure), et ne peut pas être déposé sur une autre : utilisez
**Déplacer vers la fenêtre**.

L'onglet garde ses découpages, son historique, ses blocs de commandes, ses plis et ses
signets, et la fenêtre qui le reçoit l'affiche et passe au premier plan, là où le système le
permet. Déplacer le seul onglet d'une fenêtre vers une autre ferme la fenêtre qu'il quitte,
sans confirmation. La conversation de l'[assistant](assistant.md), la diffusion, les
notifications non vues et l'attente d'une touche de `-E` ne suivent pas.

Certains onglets ne peuvent pas être déplacés, et rien ne leur est alors proposé : les onglets
tmux et l'onglet qui pilote une session tmux, ceux du [quick terminal](quick-terminal.md) et
ceux d'une fenêtre dont les programmes ne tournent pas en arrière-plan. **Nouvelle fenêtre**
est omis pour un onglet seul dans sa fenêtre. Une fenêtre d'une ancienne version de Graphene
n'est pas listée. Si un onglet ne peut pas atteindre sa destination après son départ, il est
gardé dans une [fenêtre en arrière-plan](#fermeture-et-confirmation).
Relâcher un tel onglet hors de sa fenêtre ne déplace rien.

## Mode présentation

**Activer ou désactiver le mode présentation**, dans la [palette de commandes](#palette-de-commandes)
ou le menu du clic droit d'un panneau ou d'un onglet, rend la fenêtre plus facile à suivre
dans une vidéo ou un partage d'écran ; la même entrée la remet comme avant. Aucun raccourci
par défaut : vous pouvez donner [le vôtre](keybindings.md) à `toggle_presentation_mode`.

Tant qu'il est actif, le texte des panneaux est dessiné à 150 % de sa taille, dans la limite
de 72 points. Réglez le pourcentage avec
[`presentation.text_size`](configuration.md#presentation), de 100, qui garde la taille, à 300.
Le zoom d'un panneau et les polices des [profils](profiles-and-layouts.md) restent
proportionnels, tandis que la barre d'onglets, les panneaux latéraux et les menus gardent
leur taille. Comme lors d'un zoom, les programmes disposent de moins de colonnes et de lignes.

Les raccourcis et les touches spéciales que vous pressez s'affichent dans une carte en bas au
centre des panneaux, par-dessus tout le reste de la fenêtre : les combinaisons avec `Ctrl`,
`Alt` (sauf sous macOS) et `Super` (`Cmd`), les touches comme `Entrée`, `Échap`, `Tab`,
`Retour arrière`, les flèches ou `F1`, et les touches prises par un raccourci, une séquence
ou un [mode](keybindings.md#modes). La carte garde les quatre dernières, dessine chacune comme une touche de clavier, avec son
symbole plutôt que son nom quand les claviers en impriment un (flèches, `Entrée`, `Tab`,
`Page précédente`, les modificateurs de macOS), compte une touche
répétée (`×3`) et retire chacune deux secondes après son dernier appui. **Le texte tapé
n'est jamais affiché**, un mot de passe ne peut donc pas apparaître : ni lettres, chiffres,
ponctuation ou `Espace`, ni les caractères composés avec `AltGr`, `Ctrl+Alt`, `Option` sous
macOS ou une touche morte. Réglez
[`presentation.show_keys`](configuration.md#presentation) à `false` pour n'afficher aucune
touche.

La fenêtre n'envoie pas non plus de
[notification de bureau](configuration.md#notifications), et le badge de son icône n'augmente
pas. Les onglets et les panneaux comptent toujours ce que vous n'avez pas vu, les
notifications retenues par la
[limite de débit](configuration.md#notificationsrate_limit) sont abandonnées au démarrage du
mode, et aucune n'est envoyée ensuite : quitter le mode met seulement le badge à jour. Les
autres fenêtres continuent de notifier. Réglez
[`presentation.mute_notifications`](configuration.md#presentation) à `false` pour garder les
notifications.

Les secrets que Graphene reconnaît, comme les clés, les jetons et les mots de passe, sont
remplacés par des puces (`•`) de même largeur : dans les panneaux (historique, sortie en
cours et ligne que vous tapez), dans les titres des onglets, des panneaux et de la fenêtre,
dans la palette de commandes, les menus, les infobulles des liens, les messages et les
comparaisons. Une valeur reconnue une fois reste masquée partout où elle réapparaît dans la
fenêtre jusqu'à ce que vous quittiez le mode. Les [règles](configuration.md#secrets) sont
les mêmes qu'ailleurs, les vôtres comprises. Seul l'affichage change : **copier un passage
masqué donne le texte réel**. Réglez
[`presentation.mask_secrets`](configuration.md#presentation) à `false` pour ne rien masquer.

**La détection ne trouve pas tous les secrets.** En particulier :

- Un secret n'est masqué qu'une fois reconnu : les premiers caractères d'un jeton comme
  `ghp_…` sont visibles pendant que vous le tapez. À partir de six caractères, un tel début
  est retenu et reste masqué partout jusqu'à ce que vous quittiez le mode.
- Seuls ce qui est à l'écran et les 100 lignes au-dessus sont lus (jusqu'à 100 de plus pour
  compléter une ligne repliée) : ce qui commence plus haut, ou se trouve dans une sortie
  repliée ou cachée, ne l'est pas.
- Un jeton coupé par une colonne d'une vue structurée peut ne pas être reconnu, et
  l'explication d'une commande en échec est lue ligne par ligne.
- Ne sont pas masqués : les images, votre nom d'utilisateur, celui de la machine et votre
  dossier personnel, les dialogues (comme l'aperçu d'un collage ou d'une copie demandée par
  un programme) et les champs de saisie (recherche, requête de la palette, renommage),
  l'[assistant](assistant.md) et la fenêtre d'export, qui ont leur propre masquage.

Le mode ne concerne que la fenêtre où vous l'activez, et un bref toast le signale, en
rappelant les limites de la détection quand les secrets sont masqués. Il ne change aucun
réglage ni aucun zoom : le quitter restaure tout, et il n'est pas repris au lancement
suivant.

## Panneaux

| Pour                                   | Utilisez                                         |
|----------------------------------------|--------------------------------------------------|
| Diviser, nouveau panneau à droite      | `Ctrl+Shift+E`                                   |
| Diviser, nouveau panneau en bas        | `Ctrl+Shift+O`                                   |
| Fermer le panneau                      | `Ctrl+Shift+W`, ou `×` sur sa barre de titre     |
| Donner le focus à un panneau           | Cliquez dedans, ou `Ctrl+Shift+Flèche`           |
| Panneau suivant / précédent            | `Ctrl+Tab` / `Ctrl+Shift+Tab`                  |
| Redimensionner le panneau              | Faites glisser la séparation entre deux panneaux, ou `Ctrl+Shift+Alt+Flèche` |
| Donner la même taille à tous les panneaux | **Égaliser les panneaux** dans la palette de commandes |
| Déplacer le panneau dans un nouvel onglet | **Déplacer le panneau dans un nouvel onglet** dans la palette de commandes, ou faites-le glisser (voir plus bas) |

- Un nouveau panneau démarre dans le dossier courant du panneau actif.
- Un panneau a besoin d'au moins 10 colonnes et 3 lignes : une division qui le rendrait
  plus petit ne fait rien.
- Les panneaux qui n'ont pas le focus sont légèrement assombris.
- À l'invite du shell, `Ctrl+Shift+Left` / `Right` sélectionnent des mots dans la ligne
  de commande (voir [Éditeur de saisie](input-editor.md)) ; quand l'onglet a plusieurs
  panneaux, ils déplacent plutôt le focus.

Pour vous déplacer, diviser ou redimensionner plusieurs fois de suite, ou gérer les onglets, liez un raccourci au [mode](keybindings.md#modes) `panes`, `resize` ou `tabs`.

Les fenêtres d'une session tmux peuvent aussi être des onglets : voir [Sessions tmux](tmux.md).

## Barre de titre d'un panneau

Chaque panneau a en haut une barre de titre qui affiche son titre (défini par le shell
ou le programme en cours, sinon le dossier courant) et un bouton `×`. La barre est fine, un peu plus
claire que le terminal (plus foncée avec un thème clair). Avec plusieurs panneaux, le panneau actif a un cadre à la couleur d'accent et un
titre plus contrasté que les autres ; un panneau seul n'a besoin d'aucun repère. Dans une
[fenêtre tmux](tmux.md), il n'y a pas de cadre : le titre et l'atténuation des autres
panneaux désignent le panneau actif. Les clics sur la barre sont gérés par Graphene et
n'atteignent jamais le programme du panneau.
Dans une [session SSH](command-blocks.md#sessions-ssh), le dossier affiché est celui de
l'hôte, sous la forme `utilisateur@hôte:dossier`.

| Sur la barre de titre | Effet                                 |
|-----------------------|---------------------------------------|
| Clic                  | Donne le focus au panneau             |
| Double clic           | Agrandit le panneau, ou le réduit     |
| `×`                   | Ferme le panneau                      |
| Clic droit            | Menu du panneau                       |
| Glisser               | Déplace le panneau (voir plus bas)    |

Le menu du panneau, qui s'ouvre aussi par un clic droit dans le panneau, propose de copier
et coller, puis de diviser, agrandir et fermer, puis les paramètres, les thèmes et quitter
(et, dans le [quick terminal](quick-terminal.md#quitter-le-quick-terminal), le quitter).
Nouvel onglet et fermer l'onglet sont dans le menu de l'onglet. Tant qu'une commande est
[relancée à chaque changement](command-blocks.md#relancer-à-chaque-changement), **Arrêter
la surveillance** vient en premier. Ouvert sur un [bloc de commande](command-blocks.md)
terminé, le menu propose aussi de copier sa commande ou sa sortie, et range les autres
actions du bloc dans les sous-menus **Bloc**, **Données** et **Assistant** ; elles portent
sur toute la sélection de blocs quand le bloc cliqué en fait partie. Hors d'un bloc, une
sélection propose encore **Assistant**, et des blocs sélectionnés **Tout désélectionner**.
Là où un programme utilise la souris (voir [Sélection et
presse-papiers](selection-and-clipboard.md#quand-un-programme-utilise-la-souris)),
maintenez `Shift` pendant le clic droit dans le panneau.

Un cadenas sur une barre de titre signale un [panneau privé](command-blocks.md#panneaux-et-onglets-privés), dont les
commandes ne sont pas enregistrées dans l'historique des blocs.

## Déplacer les panneaux à la souris

Faites glisser un panneau par sa barre de titre et déposez-le :

- près d'un bord d'un autre panneau : il est placé de ce côté de celui-ci ;
- au milieu d'un autre panneau : les deux panneaux échangent leur place ;
- sur un onglet : il passe dans cet onglet (maintenez-le une seconde au-dessus d'un
  onglet pour afficher cet onglet et le déposer précisément) ;
- sur `+` ou sur la partie vide de la barre d'onglets : il passe dans un nouvel onglet.

Une surbrillance translucide montre où le panneau va atterrir. `Échap` annule le glisser.

## Zoom

`Ctrl+Shift+X`, ou un double clic sur la barre de titre, fait occuper tout l'onglet au
panneau ; la même action rétablit la disposition. Les autres panneaux continuent de
tourner pendant ce temps.

## Diffusion

`Ctrl+Shift+B` envoie ce que vous tapez et collez à tous les panneaux de l'onglet à la
fois ; le même raccourci l'arrête. Chaque panneau traite les touches selon son propre
état (invite, programme en cours). Les raccourcis de Graphene ne sont jamais diffusés :
ils n'agissent que sur le panneau actif. La diffusion continue pendant un zoom.

`Ctrl`+clic (`Cmd` sous macOS) sur un panneau (ou sur sa barre de titre) l'ajoute à la diffusion ou l'en
retire, sans lui donner le focus. Le premier `Ctrl`+clic ajoute aussi le panneau actif :
la diffusion démarre entre les deux panneaux ; sur un lien, `Ctrl`+clic ouvre toujours le lien.
`Ctrl`+glisser (`Option` sous macOS) fait toujours une sélection rectangulaire, sauf là où l'application
capture la souris.
Dans un onglet à un seul panneau, il n'y a personne à qui diffuser : `Ctrl`+clic agit comme ailleurs.

La barre de titre d'un panneau de la diffusion prend la couleur de thème `ui.pane_broadcast`
et commence par `»` suivi du nombre de panneaux.

## Progression

Les programmes qui signalent leur progression avec la séquence `OSC 9;4` (comme
`winget`, `systemd`, certains outils de build et gestionnaires de paquets, ou tout script
qui écrit `\e]9;4;1;50\a`) ont une fine barre de progression sur le bord inférieur de la
barre de titre du panneau et de leur onglet (l'onglet suit son panneau actif). La barre prend la couleur d'accent, rouge après une
erreur, jaune pendant une pause ; une progression inconnue affiche un segment qui
glisse le long de la barre. Elle disparaît quand le programme l'efface, à la fin de la
commande, ou après 15 secondes sans nouvelles. `[window] progress = false` (voir
[Configuration](configuration.md)) masque toutes les barres de progression.

Une erreur et une pause se reconnaissent aussi sans les couleurs : après une erreur, la
partie remplie est en tirets, et pendant une pause deux entailles la coupent près de sa
fin (une partie très courte reste pleine).

Sous Linux, la progression de l'onglet actif s'affiche aussi sur l'icône de Graphene dans
la barre des tâches ou le dock, quand le bureau le permet (KDE Plasma, Ubuntu Dock, Dash
to Dock, Plank, et Cinnamon sous X11). Une erreur ou une pause y affiche sa valeur ; une progression inconnue
n'y affiche pas de barre.

Sous macOS, elle s'affiche en barre sur l'icône de Graphene dans le Dock, dans les mêmes
couleurs que dans la fenêtre ; une progression inconnue remplit toute la barre, atténuée.
Le compteur des notifications non vues reste visible par-dessus.

## Palette de commandes

`Ctrl+Shift+P` ouvre la palette de commandes : toutes les actions avec leur raccourci,
« Insérer un snippet », vos [snippets](snippets.md), les onglets et panneaux ouverts, pour aller
directement à l'un d'eux. Elle liste les [hôtes SSH](command-blocks.md#hôtes-dans-la-palette-de-commandes), pour
s'y connecter. Elle propose aussi « Entrer dans le mode … » pour chaque
[mode](keybindings.md#modes), avec le premier raccourci qui y mène.

- Tapez pour filtrer. La recherche est approximative (`divdr` trouve « Diviser à
  droite ») et ignore la casse et les accents, sauf si vous tapez une majuscule ou une
  lettre accentuée.
- `Up` / `Down` pour choisir, `Entrée` pour lancer, `Échap` pour fermer.
- La fenêtre derrière la palette, panneau d'aide compris, est assombrie ; un clic à cet
  endroit ferme la palette.
- Le texte saisi se corrige là où est la faute : déplacez le curseur, sélectionnez,
  copiez et collez avec les [touches d'un champ de texte](keybindings.md#champs-de-texte).
- L'action sélectionnée affiche ce qu'elle fait sous son nom. `F1`, ou un clic sur `F1`
  en bas de la palette, ouvre sa section de ce guide dans le
  [panneau d'aide](getting-started.md#le-panneau-daide) ; sur un onglet ou un panneau,
  cette section.
- Dans la palette complète, tant que le champ est vide, les entrées sont rangées en groupes titrés : **Récentes**,
  les cinq dernières actions lancées au plus, puis **Onglets** (avec les onglets et
  panneaux ouverts), **Panneaux**, **Presse-papiers**, **Blocs**, **Défilement et
  recherche**, **Police**, **Application**, **Snippets**, **Profils et layouts**,
  **Hôtes SSH** et **Modes**. Une action récente reste aussi dans son groupe, et un groupe vide n'est pas
  affiché.
- Pendant la saisie, la liste est à plat, la meilleure correspondance d'abord, et les
  actions récentes départagent les égalités. Elles sont mémorisées d'un lancement à
  l'autre.
- L'icône à gauche de chaque entrée indique son groupe.
- `Ctrl+Shift+S` ouvre la palette sur les seuls [snippets](snippets.md), comme l'entrée
  « Insérer un snippet ».

Les actions sans raccourci par défaut, comme **Égaliser les panneaux** et
**Déplacer le panneau dans un nouvel onglet**, se lancent d'ici (ou attribuez-leur un
raccourci, voir [Raccourcis clavier](keybindings.md#modifier-les-raccourcis)).

## Fermeture et confirmation

Fermer un panneau, un onglet ou la fenêtre pendant qu'un programme autre que le shell
y tourne (un éditeur, celui [ouvert depuis un chemin](images-and-links.md#chemins-de-fichiers) compris, `ssh`, une compilation...) demande confirmation et nomme le
programme. Quand seul le shell tourne, la fermeture est immédiate. Sous macOS, la
fermeture ne demande confirmation que dans une fenêtre sans le bandeau ci-dessous ;
dans une fenêtre qui l'affiche, elle ne demande jamais confirmation.

Sous macOS, l'entrée **Quit** du menu d'application fait la même chose que fermer la
fenêtre. Quitter depuis le Dock, ou en fermant la session, ne demande rien.

Quand le shell d'un panneau se termine (`exit`, `Ctrl+D`), le panneau se ferme ; quand
le dernier panneau de la fenêtre se ferme, Graphene quitte.

Les programmes des panneaux tournent dans un processus Graphene d'arrière-plan, lancé
avec la première fenêtre, plutôt que dans la fenêtre elle-même. Fermer la fenêtre
pendant que l'un d'eux tourne demande quoi en faire :

- **Garder en arrière-plan** (par défaut, `Entrée`) : la fenêtre se ferme, ses programmes
  continuent.
- **Tout arrêter** : la fenêtre se ferme et ses programmes s'arrêtent.
- **Annuler** (`Échap`) : la fenêtre reste ouverte.

Cochez **Ne plus demander** (ou appuyez sur `Espace`) pour faire de la réponse le
réglage [`window.on_close`](configuration.md#window) : les fenêtres suivantes
l'appliquent alors sans demander. Remettez-le à `"ask"` dans la fenêtre des réglages pour
retrouver le dialogue. Quand seuls des shells tournent, la fenêtre se ferme et ils
s'arrêtent, quel que soit le réglage. Fermer un panneau ou un onglet arrête toujours ses
programmes. Le quick terminal les arrête toujours aussi, puisqu'il repart de zéro ou
se termine.

Si la fenêtre plante, ou a été fermée en gardant ses programmes, ils continuent de
tourner. Le lancement suivant de Graphene la rouvre telle qu'elle était : sa taille, ses onglets, ses panneaux, les noms
des onglets, les blocs repliés et les signets avec leur nom, et dans chaque panneau son écran, son historique et
ses blocs de commande, avec son programme toujours en cours. Les programmes plein écran
(un éditeur, `htop`) redessinent leur écran. Les images reviennent aussi, y compris
celles affichées depuis un fichier temporaire ou une mémoire partagée (`icat`) ; une
image affichée pendant qu'aucune fenêtre n'était ouverte ne revient que si son fichier
existe encore. Chaque fenêtre qui a planté s'ouvre dans sa
propre fenêtre, et un panneau dont le programme s'est terminé entre-temps est retiré.
Les programmes gardés vivent aussi longtemps que votre session de bureau.
La session sauvegardée (`window.startup = "session"`) n'est alors pas restaurée. Un
lancement avec `-e` ouvre toujours une nouvelle fenêtre.

Une mise à jour de Graphene les garde aussi : la première fenêtre de la nouvelle version
fait passer le processus d'arrière-plan à la nouvelle version sans arrêter ses
programmes, et reprend les fenêtres gardées en arrière-plan. Les fenêtres de l'ancienne
version encore ouvertes à ce moment se ferment et se rouvrent sur la nouvelle version, avec
leurs panneaux et leurs programmes toujours en cours ; la fenêtre que vous venez de lancer
peut être l'une d'elles. Pour les faire passer sans lancer d'autre fenêtre, cliquez sur
**Redémarrer** dans le [bandeau](configuration.md#redémarrer-après-une-mise-à-jour) que
chacune affiche une fois la nouvelle version installée : les autres suivent. Une fenêtre
lancée depuis un autre fichier que celui mis à jour (une AppImage téléchargée sous un autre
nom) se ferme, et revient au lancement suivant. Tant que le
[quick terminal](quick-terminal.md) tourne, les fenêtres ordinaires lui laissent ses
onglets ; s'il a planté, la fenêtre suivante les reprend.

Pour redémarrer Graphene à la demande en gardant vos programmes, lancez `graphene --restart` ou **Redémarrer Graphene** dans la palette de commandes : chaque fenêtre attachée au processus d'arrière-plan se rouvre avec ses panneaux et ses programmes toujours en cours, et les fenêtres gardées en arrière-plan restent telles quelles (voir [Redémarrer après une mise à jour](configuration.md#redémarrer-après-une-mise-à-jour)).

Tant qu'une fenêtre est gardée en arrière-plan, une icône dans la zone de notification
(la barre des menus sous macOS) l'indique. Cliquez dessus, ou choisissez **Rouvrir** dans son menu, pour ouvrir
Graphene, qui reprend ces fenêtres ; **Tout arrêter** arrête leurs programmes. L'icône
disparaît avec la dernière d'entre elles. Sous macOS, cliquez dessus pour ouvrir son
menu. Sous Linux, elle demande un panneau qui
affiche les icônes d'état (KDE, Cinnamon, Xfce, ou GNOME avec l'extension
AppIndicator) ; sans lui, chaque fenêtre gardée en arrière-plan affiche à la place une
notification avec un bouton **Rouvrir**.

Quand ce processus ne peut pas être lancé, la fenêtre fait tourner ses
programmes elle-même et un bandeau en haut l'indique : *Les programmes de cette fenêtre
s'arrêteront à sa fermeture*. Cliquez sur **×** pour le masquer.

Quand la cause est le dossier que Graphene partage avec ce processus, le bandeau le nomme
et dit pourquoi il est refusé : *Les programmes s'arrêteront avec cette fenêtre, lien symbolique refusé :
/run/user/1000/graphene*. Ce dossier doit être un vrai dossier qui vous appartient :

- **lien symbolique refusé** ou **ce n'est pas un dossier** : supprimez le lien ou le
  fichier qui se trouve à ce chemin ;
- **dossier d'un autre utilisateur refusé** : demandez à cet utilisateur ou à un
  administrateur de le supprimer, ou lancez Graphene avec `TMPDIR` réglé sur un dossier à
  vous quand le chemin est dans le dossier temporaire.

Fermez ensuite toutes les fenêtres de Graphene et ouvrez-le à nouveau : il crée le
dossier lui-même.

## Rouvrir les onglets et panneaux fermés

`Ctrl+Alt+U`, ou **Rouvrir l'onglet ou le panneau fermé** dans la
[palette de commandes](#palette-de-commandes), fait revenir ce qui a été fermé en dernier. Sous
macOS, le raccourci est `Cmd+Shift+T`. Cela fonctionne quelle que soit la façon dont l'onglet ou le
panneau a disparu : bouton ou raccourci de fermeture, `exit`, `Ctrl+D` ou `graphene ctl close`.

Il revient avec sa disposition, ses dossiers, ses profils, ses tailles de police et son nom, avec
des shells neufs : la fermeture a arrêté ses programmes.

Avec l'[historique des blocs](command-blocks.md#historique-des-blocs) activé, ce qu'affichait
chaque panneau revient au-dessus de son nouveau shell, sous forme de vrais blocs que l'on peut
copier, replier et exporter : les commandes terminées, puis celle qui était en cours à la
fermeture, suivies d'une ligne de séparation. C'est ce que contient l'historique : les commandes
d'un panneau privé, les commandes exclues et celles d'un hôte SSH non listé ne reviennent pas,
les secrets restent masqués, et les blocs les plus récents sont affichés dans la limite de
l'[historique du terminal](configuration.md#scrollback). Les replis et les signets ne sont pas
restaurés. Rien n'est affiché, ni demandé, tant que le trousseau est verrouillé.

La sortie réaffichée reste avec un panneau dont le programme continue de tourner : après que sa
fenêtre a été [détachée](#fermeture-et-confirmation) puis reprise, que son onglet a été déplacé vers une autre fenêtre ou que
Graphene a [redémarré](configuration.md#redémarrer-après-une-mise-à-jour). Elle est alors relue dans l'historique, aux mêmes conditions : ce qui a été
effacé ou purgé entre-temps ne revient pas.

Historique désactivé, comme par défaut, le panneau démarre vide, avec une ligne qui dit que
l'activer conserverait la sortie.

- Un onglet reprend sa place dans la barre d'onglets.
- Un panneau reprend sa place dans son onglet. Il s'ouvre dans un nouvel onglet quand cet onglet
  ou tous ses voisins ont disparu, ou quand la fenêtre est devenue trop petite pour lui.
- Un shell qui s'était terminé redémarre dans le dernier dossier où Graphene l'a vu.

Les 10 dernières fermetures de chaque fenêtre sont gardées, et oubliées à la fermeture de la
fenêtre : fermer le dernier onglet les perd donc. Les onglets et panneaux des
[sessions tmux](tmux.md) ne sont pas gardés.
