[English](../en/snippets.md) · [Español](../es/snippets.md) · [Deutsch](../de/snippets.md) · [Italiano](../it/snippets.md)

# Snippets

Un snippet est une commande enregistrée une fois et insérée au prompt chaque fois qu'on
en a besoin, depuis la [palette de commandes](tabs-and-panes.md#palette-de-commandes).
Les snippets sont de simples fichiers TOML, globaux ou rangés avec un projet.

- [Insérer un snippet](#insérer-un-snippet)
- [Remplir les paramètres](#remplir-les-paramètres)
- [Où se trouvent les snippets](#où-se-trouvent-les-snippets)
- [Fichiers de snippets](#fichiers-de-snippets)
- [Modifier les snippets](#modifier-les-snippets)

## Insérer un snippet

`Ctrl+Shift+S` ouvre la palette de commandes sur les seuls snippets. Ils sont aussi
listés dans la palette complète (`Ctrl+Shift+P`), après les actions et avant les onglets.

- Tapez pour filtrer. La recherche porte sur le nom, la description et les étiquettes
  d'un snippet ; seul le nom est surligné.
- Le bord droit d'une ligne indique d'où vient le snippet : `global`, ou le dossier de
  son projet, votre dossier personnel étant écrit `~`. Le snippet sélectionné affiche sa
  description sous son nom.
- `Entrée` insère le snippet au curseur du prompt, comme un collage : rien ne s'exécute
  avant un nouvel appui sur `Entrée`, et une commande de plusieurs lignes est insérée
  telle qu'elle est écrite. Avec une [diffusion](tabs-and-panes.md#diffusion) active, il
  va dans chaque panneau qui reçoit votre saisie.
- Un snippet avec des paramètres ouvre d'abord un [formulaire](#remplir-les-paramètres).
- Les snippets ne s'ajoutent pas aux actions récentes de la palette.

Les snippets proposés sont ceux du dossier courant du panneau actif. Ils sont relus à
chaque ouverture de la palette.

## Remplir les paramètres

Choisir un snippet dont la commande contient des paramètres `{{nom}}` ouvre un formulaire
sur la fenêtre au lieu de l'insérer.

- Le nom du snippet et sa description viennent d'abord, puis un champ par paramètre,
  chacun commençant par sa valeur par défaut, entièrement sélectionnée : taper la remplace.
  L'aide d'un paramètre est écrite en petit sous son champ.
- Un aperçu en bas montre la commande telle qu'elle sera insérée, remplie avec ce que
  contiennent les champs à cet instant. Une longue commande est coupée après quatre lignes.
- `Tab` et `Bas` passent au champ suivant, `Maj+Tab` et `Haut` au précédent, en bouclant ;
  un clic sur un champ le rend actif. Au-delà de six paramètres, le formulaire défile pour
  garder le champ actif visible.
- `Entrée` insère la commande remplie, comme un snippet sans paramètre (voir
  [plus haut](#insérer-un-snippet)). `Échap`, ou un clic en dehors du formulaire, le ferme
  sans rien insérer.
- Une méthode de saisie (chinois, japonais, coréen...) écrit dans le champ actif, sa
  composition étant affichée après le texte.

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

La section **Snippets** de l'[onglet des paramètres](configuration.md#onglet-des-paramètres)
(`Ctrl+,`) crée et modifie les fichiers de snippets, sans écrire de TOML à la main.
L'arbre est lu à l'ouverture de la section et après chacun de vos changements.

- **Charger les snippets des projets**, en haut, est le réglage `snippets.project`.
- **Ajouter un dossier** prend le chemin d'un dossier (`~` désigne votre dossier
  personnel), qui doit exister. Un dossier qui contient `.graphene/snippets/` est ajouté
  comme projet, tout autre comme dossier de snippets ; il est écrit dans
  `snippets.folders`. Le bouton **Retirer** de son cadre le sort de la liste sans toucher
  aux fichiers.
- **Créer .graphene/snippets dans le dossier courant** apparaît quand le dossier courant
  du pane actif n'a pas encore de dossier de projet.
- Il y a un cadre par racine : le dossier global, les projets trouvés depuis le dossier
  courant de chaque pane de la fenêtre, puis les dossiers ajoutés. Un cadre montre ses
  dossiers, ses fichiers et leurs snippets.
- Sur un dossier ou un fichier, des boutons créent un dossier, un fichier ou un snippet, et
  le renomment ou le suppriment. Une suppression demande confirmation ; supprimer un
  dossier supprime tout son contenu, et supprimer le dernier snippet d'un fichier supprime
  le fichier.
- Le formulaire d'un snippet contient le nom, la commande (sur plusieurs lignes), la
  description, les tags (séparés par des virgules), l'auteur, l'URL et l'e-mail, puis les
  paramètres trouvés dans la commande, chacun avec une valeur par défaut et un texte
  d'aide. **Enregistrer** écrit le fichier en gardant ses commentaires et sa mise en page,
  et met `updated` à la date du jour. Ajouter un second snippet à un fichier qui n'en
  contient qu'un le réécrit en `[[snippets]]`, le premier snippet gardant son nom.
  `Échap` ferme le formulaire.
- Sous un fichier, une ligne signale ce qui ne va pas : une erreur de syntaxe, un snippet
  sans `name`, un nom qu'un fichier précédent de la racine définit déjà (le snippet est
  ignoré), un paramètre déclaré mais absent de la commande.
