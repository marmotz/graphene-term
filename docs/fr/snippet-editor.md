[English](../en/snippet-editor.md) · [Español](../es/snippet-editor.md) · [Deutsch](../de/snippet-editor.md) · [Italiano](../it/snippet-editor.md)

# Éditeur de snippets

La section **Snippets** de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres)
crée et modifie les fichiers de [snippets](snippets.md), sans écrire de TOML à la main.
Ouvrez-la avec `Ctrl+,`, puis cliquez sur **Snippets** dans la barre latérale.

Les raccourcis de l'application cités sur cette page sont ceux de Linux. Sous macOS ils utilisent `Cmd` : voir [Raccourcis macOS](keybindings.md#raccourcis-macos).

- [L'emplacement](#lemplacement)
- [Ajouter des emplacements](#ajouter-des-emplacements)
- [Catégories et snippets](#catégories-et-snippets)
- [Rechercher](#rechercher)
- [Le formulaire d'un snippet](#le-formulaire-dun-snippet)
- [Paramètres](#paramètres)
- [Avertissements](#avertissements)
- [Un exemple complet](#un-exemple-complet)

## L'emplacement

Sous l'interrupteur, un sélecteur choisit l'emplacement dont vous voyez les snippets, dans
l'ordre où Graphene les lit :

1. **Snippets globaux**, le dossier global (`snippets/` dans le [dossier de configuration](configuration.md#emplacement-des-fichiers)) ;
2. **Dossier courant :** suivi du chemin du dossier courant du panneau actif ;
3. **Projet** suivi du nom de son dossier, pour chaque projet trouvé depuis le dossier
   courant de chaque panneau de la fenêtre ;
4. les dossiers que vous avez ajoutés, nommés d'après leur dossier.

Deux emplacements de même nom montrent leur chemin à côté. Le chemin de l'emplacement
choisi s'affiche sous le sélecteur, avec **Retirer** quand vous l'avez ajouté.

**Snippets globaux** est l'emplacement montré à l'ouverture de la section. Choisissez **Dossier
courant** pour garder des snippets avec le dossier dans lequel vous travaillez :
`.graphene/snippets/` n'a pas besoin d'exister, il est créé au premier snippet ou à la
première catégorie. L'entrée suit le panneau actif tant que les réglages sont ouverts :
changer de dossier ou de panneau change les snippets que vous voyez. Tant que vous saisissez
un snippet ou un nom, déplacez une catégorie ou confirmez une suppression, la section reste
sur le dossier de départ. Un dossier à l'intérieur d'un projet est proposé aussi, à côté du
projet lui-même. L'entrée n'est pas là quand le dossier courant est déjà un emplacement à lui
seul (le dossier global, ou un dossier de snippets que vous avez ajouté), ni quand le
panneau actif n'a pas de dossier local.

Viennent ensuite un champ de recherche et les boutons **Nouvelle catégorie** et **Nouveau
snippet**, puis l'arbre : chaque catégorie est un en-tête qui liste ses snippets (le nom,
la première ligne de la commande, **Modifier** et **Supprimer**), et les snippets qui sont
dans aucune catégorie sont sous **Sans catégorie**. Les fichiers ne sont jamais montrés :
une catégorie est un dossier, et chaque snippet est rangé dans son propre fichier.

L'arbre est lu à l'ouverture de la section et après chacun de vos changements. Si vous
modifiez un fichier à la main pendant que la section est ouverte, changez quelque chose
ici ou rouvrez la section pour le voir.

**Charger les snippets des projets**, en haut, est le réglage `snippets.project` : il
active ou désactive les dossiers `.graphene/snippets/`.

## Ajouter des emplacements

**Ajouter un emplacement** ouvre un champ qui prend le chemin d'un dossier ; `~` désigne
votre dossier personnel. Le dossier doit exister. Un dossier qui contient
`.graphene/snippets/` est ajouté comme projet, tout autre comme dossier de snippets. Il
est écrit dans `snippets.folders`.

Le bouton **Retirer** d'un emplacement ajouté l'enlève de la liste et laisse ses fichiers
tranquilles.

## Catégories et snippets

Une catégorie est un dossier de l'emplacement, et elle peut contenir d'autres catégories.
Chacune a ses propres boutons :

- **Nouveau snippet**, pour écrire un snippet dans cette catégorie ;
- **Sous-catégorie**, pour créer une catégorie à l'intérieur ;
- **Renommer** ;
- **Déplacer**, pour la mettre, avec tout ce qu'elle contient, dans une autre catégorie ou
  à la racine de l'emplacement. Il n'est pas proposé quand il n'y a nulle part où aller,
  et il est refusé quand la destination a déjà une catégorie de ce nom ;
- **Supprimer**.

**Nouvelle catégorie**, à côté du champ de recherche, crée une catégorie à la racine de
l'emplacement. Un snippet a **Modifier** et **Supprimer**.

Une nouvelle catégorie demande d'abord un nom : un nom sans barre oblique, pas encore
utilisé à cet endroit. Un nom de snippet est unique dans tout l'emplacement, quelle que
soit sa catégorie.

Une suppression demande confirmation. Supprimer une catégorie supprime tout ce qu'elle
contient, et supprimer un snippet supprime son fichier. Rien de cela ne peut être annulé.

## Rechercher

Le champ de recherche filtre l'arbre sur le nom, la commande, la description et les
étiquettes des snippets, sans tenir compte de la casse. Pendant la recherche, les
catégories sans résultat sont masquées et les autres sont ouvertes.

## Le formulaire d'un snippet

**Nouveau snippet** et **Modifier** ouvrent le formulaire : à la place du snippet pour
**Modifier**, à la fin de la catégorie (ou de **Sans catégorie**) pour un nouveau.
**Enregistrer** écrit le fichier en gardant ses commentaires et sa mise en forme, et met
`updated` à la date du jour. **Annuler**, ou `Échap`, ferme le formulaire sans rien écrire.

| Champ | Quoi saisir |
|---|---|
| Nom | Le nom affiché dans la palette de commandes. Unique dans son emplacement. |
| Catégorie | **Sans catégorie**, ou une catégorie de l'emplacement, écrite `docker / compose`. En choisir une autre déplace le snippet. |
| Commande | Le texte à insérer. `Entrée` passe à la ligne : une commande sur plusieurs lignes est insérée telle quelle. Écrivez `{{nom}}` là où une valeur est demandée. |
| Description | Une phrase affichée à côté du nom, et cherchée avec lui. |
| Paramètres | Une ligne par paramètre trouvé dans la commande : voir ci-dessous. |

Les **Options avancées**, repliées par défaut, contiennent les champs facultatifs : les
étiquettes (des mots séparés par des virgules, pour retrouver le snippet par sujet), et
l'auteur, l'URL et l'e-mail, qui disent qui a écrit le snippet et comment le joindre,
utiles pour un dossier partagé.

Un nouveau snippet est enregistré dans son propre fichier, nommé d'après lui, dans le
dossier de sa catégorie. Un snippet qui vit dans un fichier écrit à la main avec plusieurs
snippets est modifié sur place, et les autres sont laissés tels quels.

## Paramètres

Un paramètre est un nom entre doubles accolades dans la commande, comme `{{conteneur}}`.
Le formulaire les liste pendant que vous saisissez la commande : vous ne les déclarez pas
vous-même. Pour chacun, vous pouvez définir :

- une **valeur par défaut**, sélectionnée dans le [popup qui demande les valeurs](snippets.md#remplir-les-paramètres)
  à l'insertion du snippet, si bien que `Entrée` l'accepte ;
- un **texte d'aide**, affiché sous le champ dans ce formulaire.

Un nom utilise des lettres, des chiffres, `_` et `-`, et ne commence pas par un chiffre.
Les espaces autour du nom sont permis (`{{ conteneur }}`). Un même nom utilisé deux fois
n'est demandé qu'une fois. Tout autre contenu entre doubles accolades reste du texte.

## Avertissements

Sous l'arbre, un bloc liste ce qui ne va pas dans les fichiers de l'emplacement, une ligne
chacun avec le chemin du fichier. C'est le seul endroit où un nom de fichier apparaît, car
un fichier illisible n'a aucun snippet à montrer :

- une erreur de syntaxe : le fichier est ignoré tant que vous ne la corrigez pas ;
- un snippet sans `name`, qui est ignoré ;
- un nom qu'un fichier précédent du même emplacement définit déjà : ce snippet est ignoré ;
- un paramètre déclaré dans le fichier (une valeur par défaut ou un texte d'aide) et non
  utilisé dans la commande.

Les erreurs de lecture sont aussi écrites dans le [journal](configuration.md#journaux).

## Un exemple complet

Pour enregistrer une commande qui ouvre un shell dans un conteneur :

1. Cliquez sur **Nouvelle catégorie** et nommez-la `docker`.
2. Cliquez sur **Nouveau snippet** sur la catégorie `docker`.
3. Saisissez le nom `Shell dans un conteneur`.
4. Saisissez la commande `docker exec -it {{conteneur}} {{shell}}`. Les deux paramètres
   apparaissent en dessous.
5. Donnez à `shell` la valeur par défaut `sh`, et à `conteneur` le texte d'aide `Nom ou id`.
6. Cliquez sur **Enregistrer**.

Ouvrez ensuite la palette de snippets avec `Ctrl+Shift+S`, choisissez le snippet, remplissez
le conteneur et appuyez sur `Entrée` : la commande est insérée au prompt, pas exécutée.
