[English](../en/profiles-and-layouts.md) · [Español](../es/profiles-and-layouts.md) · [Deutsch](../de/profiles-and-layouts.md) · [Italiano](../it/profiles-and-layouts.md)

# Profils et layouts

Un **profil** est un jeu de réglages nommé pour un panneau : le programme qu'il lance,
son répertoire, son environnement et ses couleurs.

Un **layout** est une disposition nommée d'onglets et de splits, avec ce que chacun de ses panneaux lance.

- [Fichiers de profil](#fichiers-de-profil)
- [Clés d'un profil](#clés-dun-profil)
- [Couleurs d'un panneau](#couleurs-dun-panneau)
- [Police d'un panneau](#police-dun-panneau)
- [Couleur d'onglet d'un profil](#couleur-donglet-dun-profil)
- [Profil par défaut](#profil-par-défaut)
- [Changement automatique](#changement-automatique)
- [Modifier dans les réglages](#modifier-dans-les-réglages)
- [Sessions enregistrées](#sessions-enregistrées)
- [Fichiers de layout](#fichiers-de-layout)
- [Ouvrir un layout](#ouvrir-un-layout)
- [Ouverture au lancement](#ouverture-au-lancement)
- [Raccourcis, palette et menu](#raccourcis-palette-et-menu)
- [Enregistrer la fenêtre comme layout](#enregistrer-la-fenêtre-comme-layout)
- [Modifier les layouts dans les réglages](#modifier-les-layouts-dans-les-réglages)

## Fichiers de profil

Chaque profil est un fichier du dossier `profiles`, à côté de `config.toml`
(`~/.config/graphene/profiles/` sous Linux). Son nom est celui du fichier sans
`.toml`. Toutes les clés sont facultatives :

```toml
# profiles/prod.toml
command = ["ssh", "prod"]
cwd = "~/work/api"
theme = "gruvbox-dark"

[env]
AWS_PROFILE = "prod"

[font]
family = "JetBrains Mono"
size = 14

[colors]
background = "#3b0000"
```

## Clés d'un profil

| Clé | Effet |
|-----|-------|
| `command` | Programme lancé à la place de votre shell, puis ses arguments. Sans elle, votre shell démarre avec son intégration. |
| `cwd` | Répertoire de départ, `~` pour votre dossier personnel. Sans elle, le répertoire du panneau actif. Un répertoire disparu donne son parent le plus proche. |
| `[env]` | Variables ajoutées à l'environnement du programme. |
| `theme` | Thème du panneau, par son nom : voir [couleurs d'un panneau](#couleurs-dun-panneau). |
| `tab_color` | Couleur des onglets dont le panneau actif a ce profil : `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` ou `#rrggbb`. Voir [couleur d'onglet d'un profil](#couleur-donglet-dun-profil). |
| `[font]` | `family`, `size` (des points de 6 à 72, ou `"+2"` / `"-1"` par rapport à `font.size`), `line_height`, `letter_spacing`, `fallback`, et la famille et le style `bold_*`, `italic_*` et `bold_italic_*`. Voir [police d'un panneau](#police-dun-panneau). |
| `[colors]`, `[ui]` | Couleurs remplaçant celles du thème, avec les clés d'un [fichier de thème](themes.md). |

Un fichier est lu clé par clé : une erreur est décrite dans la bannière en haut de la
fenêtre, avec le fichier, la ligne et la clé, et le reste du profil s'applique.
Enregistrer un profil le relit : ses couleurs valent aussitôt pour les panneaux ouverts, sa
commande, son répertoire et ses variables pour les panneaux ouverts ensuite.

## Couleurs d'un panneau

`theme` et `[colors]` / `[ui]` changent la grille et la barre de titre des panneaux du
profil : un fond rouge pour la production, par exemple. La barre d'onglets, la bannière,
les menus, les dialogues et les paramètres gardent le thème de la fenêtre.

- `theme` nomme un thème intégré ou [un thème à vous](themes.md). Sans lui, le profil
  part du thème de la fenêtre.
- `[colors]` et `[ui]` remplacent certaines couleurs de ce thème, les autres restent.
- Un thème inexistant est signalé dans la bannière, et le panneau garde le thème de la
  fenêtre.

Enregistrer le profil, son fichier de thème ou la configuration recolore aussitôt les
panneaux ouverts.

## Police d'un panneau

`[font]` change la police de la grille des panneaux du profil. Les barres de titre et le
reste de l'interface gardent la leur.

- `family` nomme la police de la grille. Sans elle, le panneau utilise `font.family`.
- `size` est un nombre de points, de 6 à 72, ou une chaîne signée comme `"+2"` ou `"-1"`
  ajoutée à `font.size`. Sans elle, le panneau utilise `font.size`.
- `line_height` (1,0 à 2,0) et `letter_spacing` (-2 à 10 pixels logiques) règlent l'espace entre
  les lignes et entre les caractères. Sans elles, le panneau utilise celles de
  [`[font]`](configuration.md#font).
- `fallback` liste les familles essayées pour les caractères absents de la police. Elle
  remplace `font.fallback`, sans s'y ajouter ; `[]` retire la liste pour le panneau.
- `bold_family`, `bold_style`, `italic_family`, `italic_style`, `bold_italic_family` et
  `bold_italic_style` choisissent les polices du gras et de l'italique. Chaque clé remplace
  à elle seule celle de [`[font]`](configuration.md#font) ; une clé absente ou vide la garde.
- Le [zoom du panneau](keybindings.md#défilement-et-taille-de-police) s'ajoute par-dessus, et
  le réinitialiser revient à la taille du profil.
- Les ligatures et `font.features` sont ceux de `config.toml` pour tous les panneaux.

Enregistrer le profil ou la configuration change aussitôt la police des panneaux ouverts.

## Couleur d'onglet d'un profil

`tab_color` colore l'onglet tant qu'un panneau du profil est son panneau actif : l'onglet de
votre shell de production passe au rouge, et reprend son aspect ordinaire quand vous
passez à un autre panneau.

- Les couleurs nommées sont celles du thème de la fenêtre, pas de celui du profil.
- Une [couleur donnée à l'onglet](tabs-and-panes.md#couleurs-des-onglets) l'emporte sur
  celle du profil.
- Les règles de [changement automatique](#changement-automatique) la changent comme le
  reste de l'apparence.

## Profil par défaut

`profiles.default` nomme le profil des panneaux ouverts sans profil : le premier
panneau, les nouveaux onglets et les divisions. Choisissez-le dans la section
**Profils** de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres), ou
dans `config.toml` :

```toml
[profiles]
default = "work"
```

Avec `graphene -e <programme>`, le programme est lancé dans le premier panneau à la
place de la commande du profil, dans le répertoire d'où vous l'avez lancé ; les
variables du profil s'appliquent toujours.

## Changement automatique

Des règles changent l'apparence d'un panneau selon ce qui y tourne : un fond rouge tant
que vous êtes `root` ou sur un hôte de production, une police plus grande dans le dossier
de vos présentations. Elles s'écrivent dans `config.toml`, chacune avec un `profile` et
une condition `when` :

```toml
# config.toml
[[profiles.rules]]
profile = "danger"
when = 'user == "root" || host ~ "prod*"'

[[profiles.rules]]
profile = "big"
when = 'dir ~ "~/slides/**" && !(command == "vim")'
```

| Champ | Ce qu'il contient |
|-------|-------------------|
| `user` | L'utilisateur du programme au premier plan, `root` sous `sudo`. Dans une session ssh, celui avec lequel vous êtes connecté. |
| `host` | L'hôte d'une [session ssh](command-blocks.md), sans l'utilisateur : son `HostName` et le nom que vous avez saisi pour lui, comme un alias de `~/.ssh/config`. Rempli seulement là. |
| `dir` | Le répertoire courant, celui de l'hôte dans une session ssh. `~` au début désigne le répertoire personnel de cet endroit. |
| `command` | Le programme au premier plan, votre shell à son invite. Dans une session ssh, seulement pendant qu'une commande tourne. |

- `==` et `!=` comparent la valeur entière. `~` et `!~` la confrontent à un motif : `*`
  vaut n'importe quel texte, `?` un caractère. Dans `dir`, `*` et `?` restent dans un
  répertoire et `**` les traverse : `~/slides/**` désigne ce répertoire et tout ce qu'il
  contient.
- `&&`, `||`, `!` et les parenthèses combinent les tests ; `&&` l'emporte sur `||`. Les
  chaînes sont entre guillemets doubles, `\"` et `\\` valant un guillemet et une barre
  oblique inverse.
- Un test sur une valeur que le panneau n'a pas est faux, `!=` et `!~` compris :
  `host != "prod"` est faux sur votre machine, `!(host == "prod")` est vrai.
- Un test `host` avec `==` ou `~` est vrai quand l'un des deux noms correspond : après
  `ssh prod`, avec `HostName 10.0.0.1`, `host ~ "prod*"` et `host ~ "10.*"` s'appliquent
  toutes les deux. `!=` et `!~` en sont le contraire, vrais quand aucun ne correspond. Les
  noms ne sont connus qu'avec l'[intégration au shell](command-blocks.md#sessions-ssh)
  active sur l'hôte, donc pas en mode `off`.
- Seule l'apparence du profil s'applique : thème, couleurs, police et couleur d'onglet. Un programme déjà
  lancé garde sa commande, son répertoire et ses variables.
- Quand plusieurs règles correspondent, elles se cumulent dans l'ordre du fichier : la
  première qui fixe une valeur la garde, les suivantes fixent le reste, et le profil du
  panneau passe en dernier.
- Quand plus aucune règle ne correspond, le panneau reprend son apparence.

Une condition mal écrite est signalée dans la bannière avec sa colonne, et la règle est
ignorée. Les panneaux sont examinés peu après une sortie, au plus une fois par seconde.
Sous macOS, un panneau qui ne passe pas par le serveur en arrière-plan donne votre shell
comme `command`.

## Modifier dans les réglages

La section **Profils** de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres)
modifie tout ce qui précède sans ouvrir de fichier :

- **Profil par défaut**, en haut.
- **Profils** : la liste à gauche, avec **Nouveau profil**, **Dupliquer**, **Renommer** et
  **Supprimer** ; les champs du profil sélectionné à droite. Une commande se saisit sur une
  ligne, avec des guillemets autour d'un mot contenant des espaces ; un champ vide retire sa
  clé. Renommer un profil met à jour le profil par défaut, les règles,
  les layouts et les raccourcis qui le nomment.
- **Règles** : une ligne chacune, avec son profil et sa condition, vérifiée pendant la
  saisie. Les flèches changent leur priorité. Une nouvelle règle s'ajoute une fois sa
  condition valide.

Les changements sont écrits aussitôt dans les fichiers, vos commentaires sont conservés.

## Sessions enregistrées

Un panneau retient son profil : la [restauration de session](configuration.md#window)
relance sa commande et ses variables, dans le répertoire où était le panneau. Une
fenêtre reprise avec ses programmes les garde tels quels.

## Fichiers de layout

Chaque layout est un fichier du dossier `layouts`, à côté de `config.toml`
(`~/.config/graphene/layouts/` sous Linux). Son nom est celui du fichier sans
`.toml`. Il liste les onglets dans des tables `[[tab]]` :

```toml
# layouts/dev.toml
[[tab]]
title = "api"
active = true

[tab.split]
direction = "right"
ratio = 0.6

[tab.split.first]
profile = "server"

[tab.split.second.split]
direction = "down"

[tab.split.second.split.first]
command = ["npm", "run", "dev"]
cwd = "~/work/api/front"

[tab.split.second.split.second]
profile = "prod"
focus = true

[[tab]]
title = "notes"
[tab.pane]
cwd = "~/notes"
```

Un onglet contient un panneau, `[tab.pane]`, ou un split, `[tab.split]`. Un split a un
côté `first` et un côté `second`, chacun étant un panneau ou un `split` à son tour.

| Clé | Effet |
|-----|--------------|
| `title` | Titre de l'onglet. Sans elle, le titre automatique. |
| `active` | L'onglet montré une fois le layout ouvert, sinon le premier. |
| `direction` | `"right"` place `first` à gauche, `"down"` le place en haut. |
| `ratio` | Part de `first`, entre 0 et 1, 0.5 par défaut. Un panneau n'est jamais plus petit que 10 colonnes sur 3 lignes. |
| `profile` | [Profil](#fichiers-de-profil) du panneau, sinon le profil par défaut. |
| `command`, `cwd`, `[env]` | Ce que le panneau lance, à la place de ce que dit son profil. `command` est saisie dans votre shell, qui reste ouvert quand elle se termine. Sans `cwd` ici ni dans le profil, le répertoire du panneau actif ; un dossier disparu donne son plus proche parent. |
| `focus` | Le panneau qui a le clavier dans son onglet, sinon le premier. |
| `color` | [Couleur](tabs-and-panes.md#couleurs-des-onglets) de l'onglet : `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` ou `#rrggbb`. Sans elle, celle du profil. |
| `icon` | [Icône](tabs-and-panes.md#icônes-des-onglets) de l'onglet : `shell`, `editor`, `ssh`, `docker`, `kubernetes`, `git`, `python`, `rust`, `javascript`, `java`, `database`, `build`, `packages`, `files`, `pager`, `monitor`, `network`, `assistant` ou `program`. Sans elle, l'icône automatique. |
| `group` | `name` du `[[group]]` de l'onglet. Les onglets d'un groupe sont rapprochés. |
| `name`, `color`, `collapsed` | D'un `[[group]]` : le nom du [groupe](tabs-and-panes.md#groupes-donglets), unique dans le fichier, sa couleur (écrite comme celle d'un onglet ; sans elle, l'une est choisie) et s'il s'ouvre replié. Le groupe de l'onglet affiché s'ouvre déplié. |

Les onglets peuvent aussi avoir une couleur, une icône et un groupe. Un groupe est une
table `[[group]]`, que ses onglets nomment :

```toml
[[group]]
name = "api"
color = "green"
collapsed = false

[[tab]]
group = "api"
color = "#aa3355"
icon = "docker"
[tab.pane]
```

Une erreur est décrite dans la bannière à l'ouverture du layout, et le reste du
fichier s'applique.

## Ouvrir un layout

Ses onglets sont ajoutés après le dernier de la fenêtre, qui montre l'onglet actif.
Rien n'est fermé et aucun programme ne s'arrête. Un panneau qui ne peut pas démarrer
est laissé de côté.

## Ouverture au lancement

`window.startup` dit ce qu'un lancement ouvre. Choisissez-le dans la section **Fenêtre**
de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres) (le layout par défaut
dans sa section **Layouts**), ou dans `config.toml` :

```toml
[window]
startup = "layout"

[layouts]
default = "dev"
```

- `"fresh"` (par défaut) : une fenêtre avec un seul panneau.
- `"session"` : les fenêtres de la dernière session, voir la
  [restauration de session](configuration.md#window).
- `"layout"` : le layout nommé par `layouts.default`. S'il n'est pas défini ou ne peut
  pas être lu, la fenêtre s'ouvre avec un seul panneau et la bannière dit pourquoi.
- `"picker"` : une liste demande quoi ouvrir : la dernière session s'il y en a une, un
  layout ou une fenêtre vide. On y cherche comme dans la palette de commandes ; `Échap`
  garde la fenêtre vide. Sans session ni layout, rien n'est demandé.

`graphene --layout <nom>` ouvre le layout `<nom>`, quoi que dise `window.startup`.
L'option est refusée avec `-e`, `-E`, `--quick` ou `--restore-session`.

Un layout ouvert au lancement prend la place du panneau vide de la fenêtre. Le
[quick terminal](quick-terminal.md), `-e`, `-E` et `--no-restore` n'ouvrent aucun layout
et ne demandent rien.

## Raccourcis, palette et menu

Une fois les profils et les layouts créés, lancez-les depuis :

- le chevron à côté du `+` de la barre d'onglets (sous lui quand la barre est sur un côté) :
  un nouvel onglet de chaque profil, celui par défaut en premier et signalé, chaque
  layout, et **Enregistrer comme layout** ;
- la [palette de commandes](tabs-and-panes.md#palette-de-commandes) : **Ouvrir le layout**,
  **Nouvel onglet**, **Scinder à droite** et **Scinder en bas** pour chaque profil, et
  **Enregistrer comme layout** ;
- un script, avec [`graphene ctl`](remote-control.md#ouvrir-des-fenêtres-onglets-et-panneaux) :
  `new-tab --profile prod` ou `open-layout dev` ;
- un raccourci à vous, réglé dans le groupe **Layouts et profils** de la section
  **Clavier** de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres), ou dans
  [`keybindings.toml`](keybindings.md#noms-des-actions) :

```toml
[keybindings]
"Ctrl+Alt+P" = "new_tab_profile:prod"
"Ctrl+Alt+D" = "open_layout:dev"
```

Un raccourci qui nomme un profil ou un layout sans fichier est conservé : l'appuyer le
signale dans le bandeau.

## Enregistrer la fenêtre comme layout

La fenêtre est enregistrée telle qu'elle est : onglets, splits et leurs tailles,
titres, couleurs et icônes que vous avez choisies, groupes, onglet et panneaux actifs, répertoire et profil de chaque panneau. Les
programmes lancés dans les panneaux ne sont pas enregistrés : un panneau relance son
shell, ou la commande de son profil. Un nom déjà pris demande confirmation avant de
remplacer le fichier.

## Modifier les layouts dans les réglages

La section **Layouts** de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres)
modifie les layouts sans ouvrir de fichier :

- **Layout par défaut**, en haut : celui ouvert au lancement avec `window.startup = "layout"`.
- La liste à gauche, avec **Nouveau layout**, **Enregistrer la fenêtre…**, **Renommer** et
  **Supprimer**. Renommer un layout met à jour le layout par défaut et les raccourcis qui
  l'ouvrent.
- À droite, les onglets du layout : ajoutez-les, renommez-les, déplacez-les, supprimez-les et
  choisissez celui affiché à l'ouverture.
- Au-dessus de l'aperçu, la couleur, l'icône et le groupe de l'onglet. Saisissez un nom pour
  créer un groupe, puis renommez-le, colorez-le, faites-le s'ouvrir replié ou dissolvez-le.
- En dessous, un aperçu à l'échelle de l'onglet. Cliquez sur un panneau pour modifier son
  profil, sa commande, son répertoire, ses variables et dire s'il est actif ; scindez-le à
  droite ou en bas, ou supprimez-le ; glissez une bordure pour le redimensionner.

Les changements sont écrits aussitôt dans le fichier, vos commentaires sont conservés. Un
fichier contenant une erreur est affiché avec ses erreurs et reste intact tant que vous ne
l'avez pas corrigé à la main.
