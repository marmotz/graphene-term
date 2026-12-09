[English](../en/snippet-editor.md) · [Español](../es/snippet-editor.md) · [Deutsch](../de/snippet-editor.md) · [Italiano](../it/snippet-editor.md)

# Éditeur de snippets

La section **Snippets** de l'[onglet des paramètres](configuration.md#onglet-des-paramètres)
crée et modifie les fichiers de [snippets](snippets.md), sans écrire de TOML à la main.
Ouvrez-la avec `Ctrl+,`, puis cliquez sur **Snippets** dans la barre latérale.

- [L'arbre](#larbre)
- [Ajouter des dossiers et des projets](#ajouter-des-dossiers-et-des-projets)
- [Dossiers, fichiers et snippets](#dossiers-fichiers-et-snippets)
- [Le formulaire d'un snippet](#le-formulaire-dun-snippet)
- [Paramètres](#paramètres)
- [Avertissements](#avertissements)
- [Un exemple complet](#un-exemple-complet)

## L'arbre

Sous l'interrupteur et le champ qui ajoute un dossier, la section montre une boîte par
endroit où vivent des snippets, dans l'ordre où Graphene les lit :

1. le dossier global (`snippets/` dans le [dossier de configuration](configuration.md#emplacement-des-fichiers)) ;
2. les projets trouvés depuis le dossier courant de chaque panneau de la fenêtre ;
3. les dossiers que vous avez ajoutés.

Une boîte liste ses dossiers, ses fichiers et, sous chaque fichier, ses snippets. L'arbre
est lu à l'ouverture de la section et après chacun de vos changements. Si vous modifiez
un fichier à la main pendant que la section est ouverte, changez quelque chose ici ou
rouvrez la section pour le voir.

**Charger les snippets des projets**, en haut, est le réglage `snippets.project` : il
active ou désactive les dossiers `.graphene/snippets/`.

## Ajouter des dossiers et des projets

**Ajouter un dossier** prend le chemin d'un dossier ; `~` désigne votre dossier personnel.
Le dossier doit exister. Un dossier qui contient `.graphene/snippets/` est ajouté comme
projet, tout autre comme dossier de snippets. Il est écrit dans `snippets.folders`.

Le bouton **Retirer** d'un dossier ajouté l'enlève de la liste et laisse ses fichiers
tranquilles.

**Créer .graphene/snippets dans le dossier courant** s'affiche quand le dossier courant du
panneau actif n'a pas encore de dossier de projet. Il crée le dossier, prêt pour les
snippets que vous gardez avec ce projet.

## Dossiers, fichiers et snippets

Chaque dossier et chaque fichier a ses propres boutons :

- sur un dossier, **Nouveau dossier**, **Nouveau fichier**, **Renommer** et **Supprimer** ;
- sur un fichier, **Nouveau snippet**, **Renommer** et **Supprimer** ;
- sur un snippet, **Modifier** et **Supprimer**.

Un nouveau dossier ou fichier demande d'abord un nom : un nom sans barre oblique, pas
encore utilisé à cet endroit. Les noms de fichier reçoivent l'extension `.toml` pour vous.

Une suppression demande confirmation. Supprimer un dossier supprime tout ce qu'il contient,
et supprimer le dernier snippet d'un fichier supprime le fichier. Rien de cela ne peut être
annulé.

## Le formulaire d'un snippet

**Nouveau snippet** et **Modifier** ouvrent le formulaire sous le fichier. **Enregistrer**
écrit le fichier en gardant ses commentaires et sa mise en forme, et met `updated` à la
date du jour. **Annuler**, ou `Échap`, ferme le formulaire sans rien écrire.

| Champ | Quoi saisir |
|---|---|
| Nom | Le nom affiché dans la palette de commandes. Unique dans son fichier. |
| Commande | Le texte à insérer. `Entrée` passe à la ligne : une commande sur plusieurs lignes est insérée telle quelle. Écrivez `{{nom}}` là où une valeur est demandée. |
| Description | Une phrase affichée à côté du nom, et cherchée avec lui. |
| Étiquettes | Des mots séparés par des virgules, pour retrouver le snippet par sujet. |
| Auteur, URL, E-mail | Qui a écrit le snippet et comment le joindre. Facultatifs, utiles pour un dossier partagé. |
| Paramètres | Une ligne par paramètre trouvé dans la commande : voir ci-dessous. |

Ajouter un second snippet à un fichier qui en contient un le transforme en fichier
`[[snippets]]`, le premier snippet gardant son nom.

## Paramètres

Un paramètre est un nom entre doubles accolades dans la commande, comme `{{conteneur}}`.
Le formulaire les liste pendant que vous saisissez la commande : vous ne les déclarez pas
vous-même. Pour chacun, vous pouvez définir :

- une **valeur par défaut**, sélectionnée dans le [formulaire qui demande les valeurs](snippets.md#remplir-les-paramètres)
  à l'insertion du snippet, si bien que `Entrée` l'accepte ;
- un **texte d'aide**, affiché sous le champ dans ce formulaire.

Un nom utilise des lettres, des chiffres, `_` et `-`, et ne commence pas par un chiffre.
Les espaces autour du nom sont permis (`{{ conteneur }}`). Un même nom utilisé deux fois
n'est demandé qu'une fois. Tout autre contenu entre doubles accolades reste du texte.

## Avertissements

Sous un fichier, une ligne signale ce qui ne va pas :

- une erreur de syntaxe : le fichier est ignoré tant que vous ne la corrigez pas ;
- un snippet sans `name`, qui est ignoré ;
- un nom qu'un fichier précédent de la même boîte définit déjà : ce snippet est ignoré ;
- un paramètre déclaré dans le fichier (une valeur par défaut ou un texte d'aide) et non
  utilisé dans la commande.

Les erreurs de lecture sont aussi écrites dans le [journal](configuration.md#journaux).

## Un exemple complet

Pour enregistrer une commande qui ouvre un shell dans un conteneur :

1. Cliquez sur **Nouveau fichier** sur le dossier global et nommez-le `docker`.
2. Cliquez sur **Nouveau snippet** sur ce fichier.
3. Saisissez le nom `Shell dans un conteneur`.
4. Saisissez la commande `docker exec -it {{conteneur}} {{shell}}`. Les deux paramètres
   apparaissent en dessous.
5. Donnez à `shell` la valeur par défaut `sh`, et à `conteneur` le texte d'aide `Nom ou id`.
6. Cliquez sur **Enregistrer**.

Ouvrez ensuite la palette de snippets avec `Ctrl+Shift+S`, choisissez le snippet, remplissez
le conteneur et appuyez sur `Entrée` : la commande est insérée au prompt, pas exécutée.
