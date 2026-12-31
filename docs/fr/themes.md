[English](../en/themes.md) · [Español](../es/themes.md) · [Deutsch](../de/themes.md) · [Italiano](../it/themes.md)

# Thèmes

Un thème définit les couleurs du terminal (texte, fond, curseur, sélection, les 16
couleurs ANSI) et de l'interface de Graphene (barre d'onglets, bordures des panneaux,
palette de commandes, bandeaux).

Les raccourcis de l'application cités sur cette page sont ceux de Linux. Sous macOS ils utilisent `Cmd` : voir [Raccourcis macOS](keybindings.md#raccourcis-macos).

- [Choisir un thème](#choisir-un-thème)
- [Thèmes intégrés](#thèmes-intégrés)
- [Suivre le mode clair/sombre du système](#suivre-le-mode-clairsombre-du-système)
- [Contraste minimal](#contraste-minimal)
- [Thèmes personnalisés](#thèmes-personnalisés)
- [Importer un thème](#importer-un-thème)
- [Éditeur de thème](#éditeur-de-thème)
- [Format d'un fichier de thème](#format-dun-fichier-de-thème)
- [Fond translucide](#fond-translucide)

## Choisir un thème

Chacun de ces moyens change le thème aussitôt :

- clic droit dans la fenêtre, puis **Thèmes** : survoler un thème (ou l'atteindre avec
  les flèches) l'affiche en aperçu dans le terminal, et fermer le menu sans en choisir
  un rétablit les couleurs. Quand les thèmes ne tiennent pas tous dans la hauteur de la
  fenêtre, la dernière ligne, **Plus...**, ouvre les suivants ;
- la section **Thème** de la fenêtre des paramètres (`Ctrl+,`) ;
- `name` dans la section `[theme]` du [fichier de configuration](configuration.md) :

  ```toml
  [theme]
  name = "gruvbox-dark"
  ```

Le menu et la fenêtre des paramètres écrivent ce même paramètre dans le fichier de
configuration.

Un [profil](profiles-and-layouts.md#couleurs-dun-panneau) peut donner à certains
panneaux un thème à eux.

## Thèmes intégrés

| Nom                       | Type                   |
|---------------------------|------------------------|
| `graphene-night`          | sombre (par défaut)    |
| `graphene-day`            | clair                  |
| `graphene-contrast-dark`  | sombre, fort contraste |
| `graphene-contrast-light` | clair, fort contraste  |
| `solarized-dark`          | sombre                 |
| `solarized-light`         | clair                  |
| `gruvbox-dark`            | sombre                 |
| `gruvbox-light`           | clair                  |
| `catppuccin-mocha`        | sombre                 |
| `catppuccin-latte`        | clair                  |
| `dracula`                 | sombre                 |
| `nord`                    | sombre                 |
| `tokyo-night`             | sombre                 |
| `one-dark`                | sombre                 |
| `rose-pine`               | sombre                 |
| `rose-pine-dawn`          | clair                  |
| `everforest-dark`         | sombre                 |
| `kanagawa`                | sombre                 |
| `ayu-dark`                | sombre                 |
| `nightfox`                | sombre                 |

Dans les deux thèmes à fort contraste, le texte et les couleurs ANSI atteignent au
moins 7:1 sur le fond, sauf le noir dans le sombre et le blanc dans le clair, que les
programmes dessinent surtout comme des fonds.

Leurs fichiers sont dans le dossier [themes/](../../themes/) du dépôt, un bon point de
départ pour créer le vôtre.

## Suivre le mode clair/sombre du système

Définissez à la fois `light` et `dark` dans la section `[theme]` :

```toml
[theme]
light = "graphene-day"
dark = "graphene-night"
```

Graphene utilise alors le thème `light` quand votre système est en mode clair et le
thème `dark` sinon, et bascule dès que le mode du système change. `name` n'est pas
utilisé tant que les deux sont définis ; si un seul des deux l'est, c'est `name` qui
s'applique.

Graphene lit le mode du système via le portail de paramètres du bureau
(`xdg-desktop-portal`), fourni par la plupart des bureaux Linux. Quand il n'est pas
disponible, le thème `dark` est utilisé.

Quand votre système demande aussi plus de contraste, Graphene utilise
`graphene-contrast-light` ou `graphene-contrast-dark` à la place de vos deux thèmes, puis
les reprend dès que le système ne le demande plus. Un thème que vous choisissez dans le
menu **Thèmes** ou dans la fenêtre des réglages pour le mode en cours l'emporte sur le thème
à fort contraste jusqu'au prochain changement d'apparence du système (clair ou sombre,
ou contraste). Ce choix n'est pas enregistré : après un redémarrage, le thème à fort
contraste revient.

## Contraste minimal

Un programme peut afficher un texte dans des couleurs peu lisibles sur le fond de votre
thème. `minimum_contrast` dans la section `[theme]`, ou **Contraste minimal** dans la
section **Thème** de la fenêtre des paramètres, corrige ce texte à l'affichage :

```toml
[theme]
minimum_contrast = "readable"
```

| Valeur       | Contraste minimal                                              |
|--------------|----------------------------------------------------------------|
| `"off"`      | aucun (par défaut) : les couleurs sont affichées telles quelles |
| `"readable"` | 4,5:1                                                          |
| `"strong"`   | 7:1                                                            |

La couleur du texte est rapprochée du blanc sur un fond sombre, ou du noir sur un fond
clair, jusqu'à atteindre le rapport ; le fond ne change jamais. Quand aucune couleur ne
l'atteint, le blanc ou le noir est utilisé. Un texte déjà assez contrasté garde sa
couleur.

Certaines couleurs ne sont pas touchées : un texte écrit de la couleur de son fond (masqué
par le programme), les filets, les blocs et les séparateurs Powerline, et les images. Les
panneaux inactifs restent atténués. L'interface (onglets, palette de commandes,
paramètres) et les [exports](command-blocks.md#exporter-des-blocs) gardent les couleurs du
thème. Sur un [fond translucide](#fond-translucide), le rapport est mesuré avec la couleur
de fond du thème.

## Thèmes personnalisés

Un thème est un fichier `.toml` placé dans le dossier `themes` à côté de votre fichier
de configuration :

| Système | Dossier des thèmes                                    |
|---------|-------------------------------------------------------|
| Linux   | `~/.config/graphene/themes/`                          |
| macOS   | `~/Library/Application Support/graphene/themes/`      |

Le nom du fichier, sans `.toml`, est le nom du thème : `themes/mon-theme.toml`
s'utilise avec `name = "mon-theme"`, et il apparaît dans le menu des thèmes et dans
la fenêtre des paramètres.

- Un fichier de thème qui porte le nom d'un thème intégré le remplace.
- Un fichier de thème n'a besoin que des couleurs qu'il change : chaque couleur absente
  vient de `graphene-night`.
- Enregistrer le fichier du thème en cours l'applique aussitôt.
- Une couleur invalide ou une clé inconnue est signalée dans le bandeau et
  ignorée ; un nom qui ne correspond à aucun thème revient à `graphene-night`.

Pour créer ou modifier un thème sans éditer son fichier à la main, utilisez
l'[éditeur de thème](#éditeur-de-thème).

## Importer un thème

Graphene lit les fichiers de thème d'iTerm2, Kitty, Alacritty et Ghostty, et enregistre
leurs couleurs comme [un de vos thèmes](#thèmes-personnalisés), depuis
l'[éditeur de thème](#éditeur-de-thème) ou en ligne de commande.

Dans la section **Import de thème**, au-dessus de l'éditeur de thème, **Importer un thème…** ouvre un sélecteur de fichier. Le thème
importé s'affiche dans l'éditeur et les terminaux prennent ses couleurs, mais rien n'est
encore écrit :

- Modifiez les couleurs voulues, et le **Nom du thème** (d'abord celui du fichier).
- **Enregistrer** écrit le thème et l'ajoute à la liste, sans l'activer : les terminaux
  reprennent le thème en cours. **Annuler**, ou fermer la fenêtre des réglages,
  l'abandonne.
- Quand un de vos thèmes porte ce nom, **Remplacer** l'écrase, ou saisissez un autre nom.
  Le nom d'un thème intégré ne peut pas être utilisé.
- Ce que l'import a laissé de côté est listé sous le nom.

En ligne de commande :

```sh
graphene --import-theme ~/Downloads/Dracula.itermcolors
graphene --import-theme colors.toml --name my-theme
```

- Un fichier `.itermcolors` est lu comme un thème iTerm2, un fichier `.toml` comme un
  thème Alacritty, tout autre fichier comme un thème Kitty ou Ghostty, selon ses lignes.
- Le thème porte le nom du fichier, sans extension ni point initial ; `--name` lui donne
  un autre nom en ligne de commande.
- Il n'est pas activé : [choisissez-le](#choisir-un-thème) comme n'importe quel thème.
- Seules les couleurs sont lues, ni les polices ni les raccourcis. Les couleurs absentes
  du fichier, et celles de l'interface de Graphene, sont déduites des autres ;
  modifiez-les dans l'[éditeur de thème](#éditeur-de-thème).
- Seules les couleurs hexadécimales sont lues. Les autres (noms de couleurs, OKLCH) sont
  signalées et remplacées par des couleurs déduites, et les fichiers inclus (`include` de
  Kitty, `import` d'Alacritty) ne sont pas lus.
- En ligne de commande, un de vos thèmes de même nom n'est écrasé qu'avec `--replace`.
  Le nom d'un thème intégré est refusé : utilisez `--name`.
- Le fichier doit définir une couleur de fond ou de texte, et ne pas dépasser 1 Mio.

La commande affiche le fichier écrit. Quand rien n'est importé, elle en affiche la raison
et se termine avec le code 1.

## Éditeur de thème

L'**Éditeur de thème** se trouve en bas de la section **Thème** de la fenêtre des
paramètres (`Ctrl+,`). **Thème à modifier** choisit le thème à changer ; il s'ouvre sur
le thème en cours, mais n'importe quel thème peut être modifié sans l'activer.

- **Les couleurs** sont groupées en **Couleurs du terminal**, **Couleurs ANSI
  normales**, **Couleurs ANSI vives** et **Couleurs de l'interface**. Un clic sur une
  pastille ouvre un sélecteur de couleur ; la couleur est écrite dans le fichier du
  thème à la fermeture du sélecteur. Pendant le choix d'une couleur du thème en cours,
  le terminal l'affiche aussitôt ; pour un autre thème, seule la pastille change.
- À côté de chaque pastille, son **code `#rrggbb`** peut être sélectionné, copié, ou
  remplacé en saisissant ou en collant un code (le `#` est facultatif). La couleur est
  écrite quand le champ perd le focus (`Entrée` ou un clic ailleurs) ; `Échap` abandonne
  le code saisi.
- **Texte sélectionné** a une case **Garder la couleur du texte** : cochée, le texte
  sélectionné garde sa propre couleur (`selection_foreground = ""`).
- **Les thèmes intégrés ne sont pas modifiables** : leurs pastilles, **Renommer** et
  **Supprimer** sont désactivés. Utilisez d'abord **Dupliquer** ; la copie devient le
  thème en cours et le thème modifié.
- **Dupliquer** et **Renommer** demandent un **Nouveau nom** (**Valider** ou `Entrée`,
  **Annuler** ou `Échap`). Renommer met à jour `name`, `light` et `dark` de la section
  `[theme]` qui nommaient l'ancien thème.
- **Supprimer** demande confirmation, puis efface le fichier du thème ; `name`, `light`
  et `dark` qui le nommaient reviennent à `graphene-night`.
- Un nom ne peut pas être vide, contenir `/` ou `\`, commencer par un point, ni être
  celui d'un thème existant (intégré ou personnel).
- **Importer un thème…** lit un thème d'un autre terminal : voir
  [importer un thème](#importer-un-thème).
- **Ouvrir le dossier des thèmes** ouvre le dossier `themes/` de votre configuration
  dans le gestionnaire de fichiers, en le créant s'il n'existe pas.

L'éditeur ne change que les clés modifiées : les commentaires et le reste d'un fichier
de thème écrit à la main sont conservés.

## Format d'un fichier de thème

Les couleurs s'écrivent `"#rrggbb"`. Un thème complet a ces clés :

```toml
[colors]
foreground = "#d7dae0"
background = "#14161b"
cursor = "#82aaff"
cursor_text = "#14161b"          # text under a block cursor
selection_background = "#33508a"
selection_foreground = ""        # empty: selected text keeps its own color

[colors.normal]                  # ANSI colors 0 to 7
black = "#1c1f26"
red = "#f0717b"
green = "#9ed072"
yellow = "#e7c664"
blue = "#6cb6ff"
magenta = "#c792ea"
cyan = "#5fd7d7"
white = "#c8ccd4"

[colors.bright]                  # ANSI colors 8 to 15
black = "#5c6370"
red = "#ff8b92"
green = "#b5e890"
yellow = "#ffd982"
blue = "#8ecaff"
magenta = "#dcb0ff"
cyan = "#82eaea"
white = "#f2f4f8"

[ui]
tab_bar_background = "#0f1115"
tab_active_background = "#2a2e38"
tab_active_text = "#d7dae0"
tab_inactive_text = "#7f8590"
pane_border = "#2a2e37"
pane_broadcast = "#5fd7d7"       # title bars of the broadcast panes
palette_background = "#1c1f26"
palette_text = "#d7dae0"
palette_match = "#82aaff"        # matched letters in the command palette
palette_selection_background = "#2e3440"
banner_background = "#5c2a30"
banner_text = "#f2f4f8"
search_match_background = "#4a3f1c"    # search matches: scrollback, settings
search_current_background = "#7a5400"  # current scrollback search match
hint_label_foreground = "#101010"      # hint labels, then their targets
hint_label_background = "#ffc82e"
hint_target_background = "#3e361e"
hint_checked_background = "#33508a"    # checked hint targets
```

Ce sont les valeurs de `graphene-night`.

Les quatre clés `hint_*` colorent les étiquettes du mode hints, leurs cibles et les
cibles cochées. Un thème qui les omet a des étiquettes sombres sur ambre, des cibles
teintées de cet ambre sur son `background`, et des cibles cochées dans sa
`selection_background`.

Quelques précisions sur les clés :

- `cursor_text` : couleur du texte sous un curseur en bloc ;
- `selection_foreground` vide : le texte sélectionné garde sa propre couleur ;
- `[colors.normal]` et `[colors.bright]` : couleurs ANSI 0 à 7 et 8 à 15 ;
- `palette_match` : lettres trouvées dans la palette de commandes ;
- `search_match_background` et `search_current_background` : fond des occurrences de la
  [recherche dans l'historique](command-blocks.md#rechercher-dans-lhistorique) et de l'occurrence courante ; le texte garde sa couleur.

Un thème qui ne change que le fond :

```toml
[colors]
background = "#000000"
```

## Fond translucide

`background_opacity` dans la section `[window]` rend le fond transparent, de `0.0`
(transparent) à `1.0` (opaque, la valeur par défaut) :

```toml
[window]
background_opacity = 0.9
```

Seul le fond par défaut devient translucide : les fonds colorés dessinés par les
programmes, la sélection et le curseur restent opaques ; les cartes de blocs sont teintées de façon translucide, le bureau les traverse. Sous Linux, cela nécessite un
compositeur (intégré à la plupart des bureaux).
