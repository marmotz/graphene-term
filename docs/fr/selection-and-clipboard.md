[English](../en/selection-and-clipboard.md) · [Español](../es/selection-and-clipboard.md) · [Deutsch](../de/selection-and-clipboard.md) · [Italiano](../it/selection-and-clipboard.md)

# Sélection et presse-papiers

Les raccourcis de l'application cités sur cette page sont ceux de Linux. Sous macOS ils utilisent `Cmd` : voir [Raccourcis macOS](keybindings.md#raccourcis-macos).

- [Sélectionner à la souris](#sélectionner-à-la-souris)
- [Copier](#copier)
- [Ce qui est copié](#ce-qui-est-copié)
- [Mode copie](#mode-copie)
- [Coller](#coller)
- [Déposer des fichiers](#déposer-des-fichiers)
- [Quand un programme utilise la souris](#quand-un-programme-utilise-la-souris)

## Sélectionner à la souris

| Pour                                 | Utilisez                                                     |
|--------------------------------------|--------------------------------------------------------------|
| Sélectionner du texte                | Glisser avec le bouton gauche                                |
| Sélectionner un mot                  | Double clic                                                  |
| Sélectionner une ligne entière       | Triple clic                                                  |
| Sélectionner un rectangle (colonnes) | `Ctrl` + glisser avec le bouton gauche (`Option` sous macOS) |
| Étendre la sélection                 | `Shift` + clic gauche                                        |

- Glisser au-delà du haut ou du bas d'un panneau le fait défiler.
- Ce qui compte comme un mot pour un double clic est défini par `word_separators` dans
  la [configuration](configuration.md#selection). Par défaut, une URL ou un
  `hôte:port` forme un seul mot.
- Pour sélectionner tout un [bloc de commande](command-blocks.md#sélectionner-un-bloc),
  cliquez sur son en-tête ou sa barre d'état ; `Maj` ou `Ctrl` + clic (`Cmd` sous macOS) en sélectionne plusieurs.
- La sélection reste tant que le programme redessine le même texte ; elle est effacée
  quand vous tapez, quand vous collez, ou quand le texte sélectionné change.

À l'invite du shell, vous pouvez aussi sélectionner votre ligne de commande au clavier :
voir [Éditeur de saisie](input-editor.md).

## Copier

| Copier vers                      | Comment                                      |
|----------------------------------|----------------------------------------------|
| Le presse-papiers                | `Ctrl+Shift+C` (ou la touche `Copy`), ou **Copier** dans le menu du clic droit |
| La sélection primaire (Linux)    | Automatique : relâcher la souris après une sélection l'y copie |

`Ctrl+Shift+C` n'envoie jamais `Ctrl+C` au programme, même sans sélection : il ne peut
donc pas interrompre une commande par erreur.

Certains bureaux Wayland ne gèrent pas la sélection primaire ; le presse-papiers
fonctionne quand même.

Pour coller un bloc de commande entier avec ses couleurs, ou en image, utilisez la
[fenêtre d'export](command-blocks.md#exporter-des-blocs).

Avec du texte sélectionné, **Créer un trigger**, sous **Fermer le panneau** dans le menu du clic
droit, crée un [trigger](triggers.md#créer-un-trigger-depuis-une-sélection) qui cherche sa
première ligne.

### Les programmes qui copient du texte

Un programme peut écrire dans le presse-papiers (OSC 52) : c'est ainsi que Neovim ou tmux
copient, aussi par SSH. Seul le programme du panneau actif d'une fenêtre qui a le focus le
peut : ailleurs, rien n'est écrit. La lecture du presse-papiers par ce moyen est toujours
refusée.

**Écritures du presse-papiers par les programmes**, dans la section **Sélection** des
paramètres (`clipboard.program_write` dans la
[configuration](configuration.md#clipboard)), décide de ce qui se passe :

| Valeur                  | Effet |
|-------------------------|-------|
| **Autoriser** (défaut)  | Le texte est copié |
| **Demander**            | Une boîte de dialogue montre le texte et attend votre accord |
| **Refuser**             | Rien n'est copié, sans message |

Une petite note en bas à droite des panneaux signale chaque texte copié et chaque écriture
refusée, sauf avec **Refuser**. La boîte de dialogue s'utilise comme celle qui précède un
[collage de plusieurs lignes](#coller-plusieurs-lignes) : **Annuler** a le focus à
l'ouverture. Elle montre les huit premières lignes, caractères de contrôle et invisibles
écrits sous la forme `<U+001B>`. Tant qu'une boîte ou un menu est ouvert, une écriture
qu'il faudrait confirmer est refusée.

Ces encarts s'empilent, trois au plus, le plus récent en bas : un quatrième prend la place
du plus ancien, et un même message n'est pas affiché deux fois. Chacun porte l'icône de
son niveau. Une information, comme un texte copié, se ferme au bout de 5 secondes ; une
erreur, comme une écriture refusée, prend les couleurs d'erreur du thème et se ferme au
bout de 10 secondes. Un encart sous la souris reste affiché, et son décompte reprend quand
la souris le quitte. Un clic ne ferme que cet encart.

Les échecs sont signalés par les mêmes encarts d'erreur : une copie refusée par le système,
un collage ou une adresse abandonnés parce qu'une boîte est ouverte sur la fenêtre, une
adresse que Graphene n'ouvre pas, un chemin déposé non inséré, un shell ou un éditeur qui
ne démarre pas, les entrées récentes de la palette de commandes non enregistrées, et une
commande de l'[assistant](assistant.md) non insérée ou non exécutée.

## Ce qui est copié

Le texte copié est nettoyé pour bien se coller :

- les espaces en fin de ligne sont retirés ;
- l'indentation commune à toutes les lignes est retirée ;
- il n'y a pas de retour à la ligne final : coller une commande copiée ne la lance donc
  jamais toute seule.

Une sélection qui contient une image (voir [Images et liens](images-and-links.md))
place aussi l'image dans le presse-papiers, à côté du texte : coller dans un éditeur
d'images ou une messagerie donne l'image.

## Mode copie

Appuyez sur `Ctrl+Shift+Y` (`Cmd+Shift+Y` sur macOS), ou choisissez **Mode copie** dans la
palette de commandes, pour déplacer un curseur dans la sortie au clavier. Le curseur part
de la dernière ligne visible, ou de la première ligne du [bloc](command-blocks.md#sélectionner-un-bloc) sélectionné.

| Touches                                | Déplacer le curseur                 |
|----------------------------------------|-------------------------------------|
| Flèches, ou `H` `J` `K` `L`            | D'une case ou d'une ligne           |
| `W` / `B` / `E`                        | Mot suivant / précédent / fin du mot |
| `0` ou `Home`, `$` ou `End`, `^`       | Début / fin de la ligne, premier caractère |
| `PageUp` / `PageDown`                  | D'une page                          |
| `G` / `Shift+G`                        | Début / fin du bloc                 |
| `[` / `]`                              | Bloc précédent / suivant, sur sa première ligne |
| `/` ou `Ctrl+Shift+F`                  | [Rechercher](command-blocks.md#rechercher-dans-lhistorique), pour aller à un résultat |

| Touches                 | Sélectionner et copier                                 |
|-------------------------|--------------------------------------------------------|
| `V`                     | Sélectionner des caractères depuis le curseur, ou arrêter |
| `Shift+V`               | Sélectionner des lignes entières                       |
| `Ctrl+V`                | Sélectionner un rectangle                              |
| `Shift` + flèches       | Sélectionner en se déplaçant                           |
| `Y` ou `Enter`          | Copier la sélection et sortir                          |

- Une sélection va de son départ au curseur, les deux compris, et reste dans le bloc. Les
  autres déplacements l'étendent. `Shift+V` ou `Ctrl+V` change le type d'une sélection déjà
  commencée.
- La ligne de résumé d'un bloc replié vaut pour toute sa sortie masquée.
- Le texte copié va dans le presse-papiers, [nettoyé](#ce-qui-est-copié) comme une
  sélection à la souris, et le panneau revient en bas. Sans sélection, `Y` et `Enter`
  sortent sans rien copier.

- Le curseur reste dans son bloc : sa ligne de commande, puis sa sortie. `[` et `]` sautent
  au bloc précédent ou suivant, ce qui abandonne la sélection.
- `Z` [replie](command-blocks.md#replier) ou déplie le bloc du curseur et garde la
  sélection. Un bloc replié se réduit à sa ligne de commande et à sa ligne de résumé.
- `/`, `Ctrl+Shift+F` (`Cmd+F` sur macOS) ouvrent la
  [barre de recherche](command-blocks.md#rechercher-dans-lhistorique), qui a alors le clavier. Elle
  cherche dans ce que contient l'écran figé, et le curseur va sur le résultat courant :
  `Enter` et `Shift+Enter` le font passer de l'un à l'autre. Un résultat dans un autre bloc
  abandonne la sélection, un résultat dans une sortie repliée est sur sa ligne de résumé.
  `Esc` ferme la barre et laisse le curseur sur le résultat, toujours en mode copie. Si une
  recherche est déjà ouverte à l'entrée dans le mode, le curseur part de son résultat
  courant. Il n'y a pas de recherche dans un programme plein écran.
- L'écran est figé : ce que le programme écrit entre-temps s'affiche quand vous sortez.
- Dans un programme plein écran (`vim`, `less`...), le curseur ne parcourt que l'écran
  visible : il n'y a ni bloc à atteindre ni à replier. Il n'y en a pas non plus sans
  intégration du shell, où tout l'historique forme un seul bloc.
- La molette fait défiler sans sortir ; le déplacement suivant revient au curseur.
- Pour sortir : `Esc`, un clic, un autre panneau ou onglet, un redimensionnement du
  panneau, un menu, une boîte de dialogue ou une autre fenêtre. Le panneau revient en bas.

La sélection à la souris est effacée à l'entrée dans le mode. Les touches se changent,
comme celles des autres [modes](keybindings.md#modes), dans le mode `copy`.

## Coller

| Coller                           | Utilisez                                     |
|----------------------------------|----------------------------------------------|
| Le presse-papiers                | `Ctrl+Shift+V`, `Shift+Insert` (ou la touche `Paste`), ou **Coller** dans le menu du clic droit |
| La sélection primaire (Linux)    | Clic du milieu                               |

Quand le programme le demande (la plupart des shells et des éditeurs le font), le texte
collé est marqué comme un collage (« bracketed paste ») : le programme n'exécute donc
pas les lignes collées une par une.

Les caractères de contrôle sont retirés du texte collé, sauf les tabulations et les sauts
de ligne : le programme n'en prend ainsi jamais une partie pour une frappe au clavier. Quand des
caractères sont retirés, un petit encart en bas à droite des panneaux le signale ; il se
ferme au bout de 5 secondes, ou d'un clic.

### Coller plusieurs lignes

Un programme qui ne protège pas les collages exécute chaque ligne collée dès qu'elle
arrive. Quand le texte à coller contient un saut de ligne, même un seul à la fin, et qu'un
tel programme le recevrait, Graphene demande d'abord : le dialogue montre les huit
premières lignes et compte les autres. Cela concerne le presse-papiers, la sélection
primaire et **Insérer** des [hints](hints.md#le-menu-daction) ; les snippets et les
commandes de l'[assistant](assistant.md) ne sont pas concernés.

| Touche                        | Dans le dialogue                      |
|-------------------------------|---------------------------------------|
| `Entrée`                      | Active le bouton en surbrillance      |
| `Tab`, `Maj+Tab`, les flèches | Déplacent la surbrillance             |
| `Échap`                       | Annule                                |
| `Espace`                      | Coche **Ne plus demander**            |

**Annuler** est en surbrillance à l'ouverture : `Entrée` ne colle donc rien à elle seule,
cliquez sur **Coller** ou allez d'abord dessus. Pendant la
[diffusion](tabs-and-panes.md#diffusion), un seul dialogue vaut pour tous les panneaux.
**Ne plus demander** prend effet quand vous collez ; **Confirmer les collages de plusieurs
lignes**, dans la section **Sélection** des paramètres (`clipboard.confirm_paste` dans la
[configuration](configuration.md#clipboard)), rétablit la question.

## Déposer des fichiers

Déposez un fichier ou un dossier sur la fenêtre pour insérer son chemin là où vous tapez.
Le chemin est collé, protégé pour le shell quand il le faut et suivi d'une espace : rien
ne s'exécute avant que vous n'appuyiez sur `Enter`. Plusieurs fichiers donnent leurs
chemins à la suite.

- Le chemin va aux mêmes panneaux qu'un collage : le panneau actif, ou tous les panneaux
  de l'onglet pendant la [diffusion](tabs-and-panes.md#diffusion) de la saisie.
- Dans une session `ssh`, le chemin reste celui de votre ordinateur, utilisable par `scp`.
- Quand le [panneau de l'assistant](assistant.md#images) a le clavier, le fichier est joint
  à la question.
- Le dépôt est ignoré tant qu'un dialogue, un menu, la palette de commandes, les réglages,
  la fenêtre d'export, la barre de recherche ou le filtre d'une vue a le clavier.
- Un fichier dont le nom contient un caractère de contrôle (un saut de ligne, par exemple)
  ou n'est pas en UTF-8 valide n'est pas inséré ; les autres le sont.

## Quand un programme utilise la souris

Certains programmes (`vim`, `htop`, `tmux`, `mc`...) utilisent eux-mêmes la souris.
Dans leur écran, les clics, les glisser et la molette vont au programme, pas à
Graphene.

- Maintenez `Shift` pour sélectionner, étendre la sélection ou faire un clic droit
  comme d'habitude malgré tout.
- Pour y ouvrir un [lien](images-and-links.md#liens-cliquables), faites `Ctrl` + clic (`Cmd` sous macOS)
  dessus.
- `Ctrl` + molette (`Cmd` sous macOS) change toujours la taille de police du panneau, elle ne va
  jamais au programme.
- Dans un programme plein écran qui n'utilise pas la souris (`less`, `man`...), la
  molette fait défiler le programme en lui envoyant des flèches.
- Les clics sur la barre de titre d'un panneau, sur l'en-tête, la barre d'état ou le chevron d'un
  bloc, et sur les blocs de commande précédents sont toujours pour Graphene.
