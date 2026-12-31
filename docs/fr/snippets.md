[English](../en/snippets.md) · [Español](../es/snippets.md) · [Deutsch](../de/snippets.md) · [Italiano](../it/snippets.md)

# Snippets

Un snippet est une commande enregistrée une fois et insérée au prompt chaque fois qu'on
en a besoin, depuis la [palette de commandes](tabs-and-panes.md#palette-de-commandes).
Les snippets sont de simples fichiers TOML, globaux ou rangés avec un projet.

Les raccourcis de l'application cités sur cette page sont ceux de Linux. Sous macOS ils utilisent `Cmd` : voir [Raccourcis macOS](keybindings.md#raccourcis-macos).

- [Insérer un snippet](#insérer-un-snippet)
- [Remplir les paramètres](#remplir-les-paramètres)
- [Où se trouvent les snippets](#où-se-trouvent-les-snippets)
- [Fichiers de snippets](#fichiers-de-snippets)
- [Modifier les snippets](#modifier-les-snippets)

## Insérer un snippet

`Ctrl+Shift+S` ouvre la palette de commandes sur les seuls snippets. Ils sont aussi
listés dans la palette complète (`Ctrl+Shift+P`), dans leur groupe **Snippets**.

- Tapez pour filtrer. La recherche porte sur le nom, la description et les étiquettes
  d'un snippet ; seul le nom est surligné.
- Le bord droit d'une ligne indique d'où vient le snippet : `global`, ou le dossier de
  son projet, votre dossier personnel étant écrit `~`. Le snippet sélectionné affiche sa
  description sous son nom.
- `Entrée` insère le snippet au curseur du prompt, comme un collage : rien ne s'exécute
  avant un nouvel appui sur `Entrée`, et une commande de plusieurs lignes est insérée
  telle qu'elle est écrite. Avec une [diffusion](tabs-and-panes.md#diffusion) active, il
  va dans chaque panneau qui reçoit votre saisie.
- Un snippet avec des paramètres ouvre d'abord une [popup](#remplir-les-paramètres).
- Un snippet contenant des [caractères cachés](#caractères-cachés) n'est pas inséré.
- Les snippets ne s'ajoutent pas aux actions récentes de la palette.

Les snippets proposés sont ceux du dossier courant du panneau actif. Ils sont relus à
chaque ouverture de la palette.

La palette et les réglages listent les snippets par nom, sans tenir compte de la casse ;
les nombres comptent comme des nombres, `2` passe donc avant `10`. Commencez un nom par un
numéro pour choisir l'ordre.

### Caractères cachés

Une commande contenant des contrôles bidirectionnels, qui réordonnent le texte affiché, ou des
caractères invisibles n'est peut-être pas celle que vous lisez. Un tel snippet n'est inséré
dans aucun panneau, que les caractères viennent de sa commande ou des valeurs de ses
paramètres, valeurs par défaut comprises. Un encart en bas à droite des panneaux le signale
et montre la partie concernée, chacun de ces caractères écrit sous la forme `<U+202E>` ; un clic
le ferme, de même que le snippet ou le hint inséré ensuite. Les emoji et les écritures qui lient ou font varier leurs
caractères sont acceptés. Les drapeaux de subdivision, comme celui de l'Écosse, et un liant en
fin de mot sont refusés.

## Remplir les paramètres

Choisir un snippet dont la commande contient des paramètres `{{nom}}` ouvre une popup sur
la fenêtre assombrie au lieu de l'insérer. Rien n'est écrit dans le terminal avant la validation.

- La popup montre la commande elle-même, remplie sur place, dans la police et les couleurs
  du terminal : les valeurs sont colorées et se distinguent du reste de la commande, et
  celle qu'on modifie est encadrée. Une longue commande passe à la ligne et défile pour
  garder la valeur active visible. Le nom du snippet et sa description viennent d'abord.
- Sous la commande se trouvent le nom du paramètre actif, sa position (`2/3`) et son aide ;
  un rappel des touches clôt la popup.
- La première valeur est active, son défaut sélectionné : taper la remplace, ou `Gauche` /
  `Droite` placent le curseur au début ou à la fin pour la compléter. Un nom utilisé
  plusieurs fois dans la commande ne se saisit qu'une fois.
- Une valeur se modifie comme les autres [champs de texte](keybindings.md#champs-de-texte) :
  déplacement par caractère ou par mot, sélection d'une partie avec `Shift`, copier, couper
  et coller.
- Un paramètre sans valeur par défaut est obligatoire : son nom s'affiche en gris, remplacé
  dès la saisie, et n'est jamais gardé dans la commande.
- `Tab` passe à la valeur suivante, `Maj+Tab` à la précédente, sans boucler ; un clic sur
  une valeur la rend active et y place le curseur.
- `Entrée` insère la commande remplie, comme un snippet sans paramètre (voir
  [plus haut](#insérer-un-snippet)). Tant qu'une valeur obligatoire est vide, `Entrée` va
  sur la première d'entre elles. `Échap`, ou un clic en dehors de la popup, la ferme sans
  rien insérer.
- Une méthode de saisie (chinois, japonais, coréen...) écrit dans la valeur active, sa
  composition étant affichée au curseur.

## Où se trouvent les snippets

Pour le dossier courant du panneau, Graphene cherche des snippets dans ces dossiers, du
plus profond au moins profond :

| Dossier                                             | Snippets de                                            |
|-----------------------------------------------------|--------------------------------------------------------|
| `.graphene/snippets/` dans le dossier et chacun de ses parents | Le projet (désactivable avec `snippets.project`) |
| Chaque dossier de `snippets.folders` qui contient le dossier  | Un dossier de snippets partagé, ajouté dans les paramètres |
| `snippets/` dans le [dossier de configuration](configuration.md#emplacement-des-fichiers) | Snippets globaux, partout |

Quand deux snippets portent le même nom, le dossier le plus profond l'emporte, puis le
global. Dans un dossier, chaque fichier `*.toml` est lu, sous-dossiers compris, dans
l'ordre de leurs chemins. Un fichier illisible est ignoré et la raison est écrite dans le
[journal](configuration.md#journaux). Voir [`[snippets]`](configuration.md#snippets) pour
les deux paramètres.

## Fichiers de snippets

Un fichier contient un snippet, ses clés à la racine. Son nom est celui du fichier, sans
`.toml`, sauf si `name` est donné.

```toml
# snippets/docker/exec.toml
description = "Shell in a running container"
tags = ["docker"]
command = "docker exec -it {{container}} {{shell}}"
author = "Jane"            # optional
url = "https://example.com" # optional
mail = "jane@example.com"  # optional

[params.shell]
default = "sh"
description = "Shell to start"
```

Un fichier peut contenir plusieurs snippets sous forme de tables `[[snippets]]`, chacune
avec un `name` :

```toml
[[snippets]]
name = "rebase-last"
command = "git rebase -i HEAD~{{n}}"

[snippets.params.n]
default = "3"
```

- `command` est obligatoire. Une chaîne TOML multiligne (`"""..."""`) donne un snippet
  de plusieurs lignes.
- `{{name}}` marque un paramètre, avec des espaces tolérés autour du nom (`{{ n }}`) ; le
  nom utilise des lettres, des chiffres, `_` et `-`, et ne commence pas par un chiffre.
  Tout autre `{{` reste du texte. `[params.name]` donne au paramètre une valeur par défaut
  et un texte d'aide.
- Un fichier ne peut pas mêler un `command` à la racine et des `[[snippets]]`. Dans un
  fichier `[[snippets]]`, un snippet sans `name` est ignoré.

## Modifier les snippets

La section **Snippets** de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres)
(`Ctrl+,`) crée et modifie les fichiers de snippets, sans écrire de TOML à la main. La page
[éditeur de snippets](snippet-editor.md) décrit l'arbre, le formulaire, les paramètres et
les avertissements.
