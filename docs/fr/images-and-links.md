[English](../en/images-and-links.md) · [Español](../es/images-and-links.md) · [Deutsch](../de/images-and-links.md) · [Italiano](../it/images-and-links.md)

# Images et liens

Les raccourcis de l'application cités sur cette page sont ceux de Linux. Sous macOS ils utilisent `Cmd` : voir [Raccourcis macOS](keybindings.md#raccourcis-macos).

- [Images dans le terminal](#images-dans-le-terminal)
- [Liens cliquables](#liens-cliquables)
- [Chemins de fichiers](#chemins-de-fichiers)

## Images dans le terminal

Les programmes peuvent afficher des images directement dans le terminal. Graphene prend
en charge les deux formats courants :

- le **protocole graphique de kitty** (kitty graphics protocol), images fixes et
  animations, y compris le mode à emplacements réservés utilisé par `tmux` et certains
  éditeurs ;
- les images **sixel**.

Pour essayer, utilisez un programme qui gère l'un de ces formats, comme `chafa` ou
`img2sixel` (libsixel) :

```bash
chafa picture.png
img2sixel picture.png
```

Comportement des images :

- Une image s'insère dans le texte comme un bloc de caractères : elle défile avec la
  sortie, reste dans l'historique, et est effacée quand le programme efface cette
  partie de l'écran.
- Du texte écrit par-dessus une image remplace cette partie de l'image.
- Zoomer la police (`Ctrl+=` / `Ctrl+-`) redimensionne les images avec le texte.
- Rétrécir la fenêtre peut couper une image ; l'élargir à nouveau la rétablit.
- Chaque panneau conserve jusqu'à 256 Mio de données d'image. Une image ou une
  animation très lourde qui dépasse cette limite est refusée.
- Sélectionner et copier une partie de l'écran qui contient une image copie aussi
  l'image (voir [Sélection et presse-papiers](selection-and-clipboard.md#ce-qui-est-copié)).

## Liens cliquables

Graphene rend deux sortes de liens cliquables :

- les **liens définis par les programmes**, qui marquent un morceau de texte comme lien
  (la séquence d'échappement OSC 8 ; `ls --hyperlink`, `gcc`, les outils de `systemd`
  et d'autres peuvent en émettre) ;
- les **URL détectées dans le texte**, qui commencent par `http://`, `https://`,
  `file:` ou `mailto:`. La ponctuation qui suit immédiatement une URL (un point final,
  un guillemet ou une parenthèse fermante) n'en fait pas partie.

Un lien sous le pointeur de la souris est souligné.

| Pour                                                | Utilisez                                          |
|-----------------------------------------------------|---------------------------------------------------|
| Ouvrir un lien                                      | Cliquez dessus (sans bouger la souris)            |
| Ouvrir un lien là où un programme utilise la souris | `Ctrl` + clic (`Cmd` sous macOS)                  |
| Sélectionner du texte dans un lien                  | Glisser, double ou triple clic, ou `Shift` + clic |

Les liens s'ouvrent avec l'application par défaut de votre bureau : votre navigateur
pour les liens web, votre messagerie pour `mailto:`. Un lien `file:` vers un fichier
s'ouvre comme un [chemin de fichier](#chemins-de-fichiers) ; vers un dossier, il s'ouvre
dans votre gestionnaire de fichiers.

Par sécurité, un programme ne peut pas faire faire n'importe quoi à un clic :

- les liens `http`, `https`, `mailto` et `file` s'ouvrent directement ;
- un lien défini par un programme avec un autre schéma (`ssh:`, `vscode:`...) demande
  d'abord. La boîte affiche l'adresse entière, sur plusieurs lignes au besoin, une très
  longue adresse avec son milieu coupé. Les espaces et tous les caractères hors ASCII
  simple y sont écrits `%XX`, pour qu'aucun ne passe pour un autre ; l'adresse ouverte est
  l'originale. **Annuler** a le focus : cliquez sur **Ouvrir**, ou appuyez sur `Tab` puis
  `Entrée` ;
- une adresse sans schéma n'est jamais ouverte ;
- un lien `file://` qui désigne une autre machine (`file://autre-hote/...`) n'est pas
  ouvert : seuls les fichiers de votre propre machine le sont.

Les URL détectées se limitent aux quatre schémas ci-dessus.

Dans la sortie d'une autre machine (une session SSH, ou le bloc d'un
[`ssh` intégré](command-blocks.md#sessions-ssh)), un lien `file:` n'est pas un lien : il
ouvrirait un fichier de votre machine choisi par l'autre. Les autres liens y
fonctionnent.

## Chemins de fichiers

Le chemin d'un fichier existant affiché dans une sortie, comme `src/main.rs:12:5` dans le
message d'un compilateur, d'un linter, d'un test ou de `grep -n`, est lui aussi
cliquable : il est souligné sous le pointeur et s'ouvre à sa ligne. Les mêmes clics que
pour les liens s'appliquent.

- Un chemin avec ou sans `:ligne` ou `:ligne:colonne` est reconnu. Pas les dossiers.
- Un chemin relatif est cherché dans le dossier où la commande a commencé, puis dans celui
  où elle s'est terminée (pour `cd x && make`). Sans
  l'[intégration shell](command-blocks.md#intégration-shell), dans le dossier actuel du
  shell.
- Un chemin avec espaces est reconnu entre guillemets, ou avec ses espaces échappés par
  `\`.
- Rien n'est détecté dans une session SSH (`ssh`, `mosh`...), où le chemin désigne un
  fichier d'une autre machine, ni dans la ligne de commande que vous tapez. Il en va de
  même pour ce que le [`ssh` intégré](command-blocks.md#sessions-ssh) affiche dans son
  propre bloc, comme le message d'accueil de l'hôte, même lancé par un alias.
- D'autres formes comme `fichier(12,5)` ouvrent le fichier sans aller à la ligne.

Graphene choisit l'application dans cet ordre, pour les chemins et les liens `file:` :

1. votre règle pour l'extension du fichier (voir la
   [configuration](configuration.md#links)) ;
2. pour un fichier qui n'est pas du texte (image, PDF, archive) : l'application par défaut
   de votre bureau ;
3. pour un fichier texte : `$VISUAL`, sinon `$EDITOR`, tels que définis dans le shell du
   panneau ;
4. sans aucun des deux : l'application par défaut de votre bureau, sans aller à la ligne.

Les éditeurs avec leur propre fenêtre (VS Code, Zed, JetBrains, Kate, Sublime Text,
Emacs...) se lancent seuls. Les autres (Vim, Neovim, nano, Helix, micro, Kakoune...)
s'ouvrent dans un nouveau panneau, à droite d'un panneau large ou sous un panneau haut.
Quand le panneau est trop petit, l'autre côté est essayé, puis un nouvel onglet. Le
panneau se ferme quand l'éditeur se termine, et le fermer demande confirmation comme pour
tout programme en cours. Pour couper la détection, mettez
[`links.file_paths`](configuration.md#links) à `false`. Vous pouvez aussi la désactiver, et modifier les règles, dans la section **Liens** des réglages.
