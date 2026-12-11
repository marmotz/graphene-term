# Conception technique : UI des snippets

Décisions produit : [overview.md](overview.md).

## État actuel

- [view/snippets.rs](../../../src/settings/view/snippets.rs) dessine une boîte par
  emplacement (`root_box`, ligne 257), puis dossiers (`folder_body`, 354), fichiers
  (`file_frame`, 387) et snippets. Chaque niveau a ses boutons : c'est ce qui expose le
  stockage.
- [settings/snippets.rs](../../../src/settings/snippets.rs) fournit les emplacements
  (`roots`), les opérations (`SnippetOp`) et le brouillon du formulaire (`Draft`).
- [snippets/tree.rs](../../../src/snippets/tree.rs) lit un emplacement : dossiers (vides
  compris), fichiers, snippets et avertissements par fichier. Les doublons de nom sont
  calculés sur tout l'emplacement (`mark_duplicates`, ligne 133), comme dans
  `discovery::load_dir`.
- [snippets/edit.rs](../../../src/snippets/edit.rs) écrit avec `toml_edit` en gardant les
  commentaires. Aucune opération ne déplace un snippet.

## Choix retenu

La lecture (`tree`, `discovery`, `file`) et le format ne changent pas. Seuls changent la
vue, le modèle de l'éditeur et deux opérations d'écriture. Aucune migration.

Alternative écartée : un modèle « catégories » séparé de l'arbre. `Tree` contient déjà
tout ; la vue n'a qu'à aplatir les fichiers d'un dossier en une liste de snippets.

## Disposition

De haut en bas :

1. Interrupteur `snippets.project` et son aide (inchangés).
2. Sélecteur d'emplacement : un choix par `Root`, puis **Ajouter un emplacement**, qui
   déplie le champ actuel (`add_folder_row`) et le bouton
   `.graphene/snippets` du dossier courant (`creatable_project`).
3. Chemin de l'emplacement affiché, en petit, avec **Retirer** s'il vient de
   `snippets.folders`.
4. Recherche, **Nouvelle catégorie**, **Nouveau snippet**.
5. Arbre des catégories et sous-catégories (`CollapsingHeader`). Chacune liste ses
   snippets (nom, première ligne de la commande, **Modifier**, **Supprimer**) et ses
   actions **Nouveau snippet**, **Sous-catégorie**, **Renommer**, **Déplacer**,
   **Supprimer**. Les snippets à la racine sont sous **Sans catégorie**.
6. Avertissements : un bloc sous l'arbre, un par `Notice`, avec le chemin du fichier
   relatif à l'emplacement. C'est le seul endroit où un nom de fichier apparaît, car un
   fichier illisible n'a aucun snippet à montrer.

Libellés des emplacements : **Mes snippets** (global), **Projet <nom du dossier>**, nom du
dossier pour un dossier ajouté ; le chemin complet départage deux noms identiques.

L'emplacement choisi est gardé dans `SnippetsUi` par son `Root::dir` (pas par index) ;
s'il disparaît, on revient au premier.

### Recherche

Champ qui filtre l'emplacement affiché sur le nom, la commande, la description et les
étiquettes, sans tenir compte de la casse. Pendant une recherche, les catégories sans
résultat sont masquées et les autres ouvertes. Le filtre est une fonction pure
`Tree -> Tree` dans `settings/snippets.rs`, testable sans interface.

### Formulaire

Champs : Nom, Catégorie, Commande, Description, Paramètres. Étiquettes, Auteur, URL et
E-mail passent dans un `CollapsingHeader` **Options avancées**, fermé par défaut même si
un de ces champs est rempli.

La liste **Catégorie** ne contient que **Sans catégorie** et les dossiers de l'emplacement
affiché (chemins relatifs, `docker / compose`). Sortir de l'emplacement est donc
impossible par construction.

## Modèle

Dans `settings/snippets.rs` :

- `Draft` remplace son `file: PathBuf` par `source: Option<PathBuf>` (fichier du snippet
  modifié) et `category: PathBuf` (dossier choisi).
- `Draft::op` prend les noms de **tout l'emplacement** : un nom déjà pris dans une autre
  catégorie est refusé (`NameProblem::Taken`). La lecture garde sa règle actuelle ; un
  doublon écrit à la main reste signalé dans les avertissements.
- `NameProblem` : un nouveau snippet n'a plus besoin d'un nom de fichier valide. Le nom du
  fichier est dérivé du nom du snippet.

Opérations (`SnippetOp`) :

| Opération | Effet |
|---|---|
| `CreateSnippet { folder, snippet }` | Nouvelle : un fichier au format racine |
| `UpdateSnippet { file, name, snippet }` | Inchangée : modifie dans le fichier d'origine |
| `MoveSnippet { file, name, folder, snippet }` | Nouvelle : enregistre et change de catégorie |
| `MoveFolder { folder, parent }` | Nouvelle : change la catégorie parente |
| `DeleteSnippet`, `CreateFolder`, `RenameFolder`, `DeleteFolder` | Inchangées |
| `CreateFile`, `RenameFile`, `DeleteFile`, `AddSnippet` | Supprimées, avec leurs fonctions de `edit.rs` |

## Écritures

Dans `snippets/edit.rs` :

- **Nom de fichier** : le nom du snippet, séparateurs et `\0` remplacés par `-` ; `.`,
  `..` ou vide donnent `snippet`. S'il existe, suffixe `-2`, `-3`… La clé `name` est
  écrite dès que le nom diffère du nom du fichier.
- **Renommer un snippet** ne renomme pas son fichier : `apply` écrit déjà `name`.
- **`move_snippet`** : la table d'origine est reprise du document source, pour garder
  commentaires, clés inconnues et `[params]`, puis les champs du formulaire sont
  appliqués. Ordre : écrire la destination, puis retirer de la source
  (`delete_snippet`, qui supprime un fichier devenu vide). Un échec laisse un doublon,
  jamais une perte. Aucun `rename` : une catégorie peut être un lien symbolique vers un
  autre disque.
- Un fichier à un seul snippet est déplacé en entier (même texte), avec suffixe et `name`
  en cas de collision.
- **`move_folder`** : `fs::rename` vers le nouveau parent. Refusé si un dossier de même
  nom existe, ou si le parent est le dossier lui-même ou un de ses descendants. Entre deux
  disques, `rename` échoue et l'erreur est affichée : pas de copie récursive.
- La liste des destinations de **Déplacer** ne contient que des dossiers du même
  emplacement, sans le dossier déplacé ni ses descendants.

## Textes, documentation, tests

- `locales/*.ftl` et `src/i18n.rs` : supprimer les messages des fichiers
  (`SnippetsNewFile`, `SnippetsNewFolder`…), ajouter ceux des catégories, du sélecteur,
  de la recherche et des options avancées. `SnippetLabel` gagne `Category`.
- `docs/{en,fr,es,de,it}/snippet-editor.md` : réécrire l'arbre, la création et l'exemple.
  Les liens `snippet-editor` et `the-snippet-form` ouverts par la vue doivent suivre les
  nouveaux titres.
- `docs/{en,fr,es,de,it}/snippets.md`, `README.md`, `README.fr.md` : vérifier la mention
  de l'éditeur.
- Un changeset `change`.
- Tests : `edit.rs` (création, déplacement depuis les deux formats, collisions, dossier
  dans son propre descendant), `settings/snippets.rs` (nom unique, filtre), et les tests
  de disposition de [view/mod.rs](../../../src/settings/view/mod.rs) (lignes 2918 et
  suivantes), à remplacer.

Hors périmètre : palette de commandes, format des fichiers, règles de lecture.

## Découpage en tâches d'implémentation

1. [#483](https://github.com/marmotz/graphene-term/issues/483) : créer et déplacer snippets et catégories.
2. [#484](https://github.com/marmotz/graphene-term/issues/484) : modèle des catégories, recherche et noms uniques (après #483).
3. [#485](https://github.com/marmotz/graphene-term/issues/485) : nouvelle interface, textes et documentation (après #483 et #484).
