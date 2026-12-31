# Conception technique : snippets du dossier courant

Voir [overview.md](overview.md).

## Existant

- Les emplacements viennent de `roots()` (`src/settings/snippets.rs:56`) : global, projets
  trouvés depuis les volets, dossiers de `snippets.folders`.
- Le seul moyen de créer un projet dans le dossier courant est le bouton affiché quand
  `self.adding` est vrai (`src/settings/view/snippets.rs:514`), via `creatable_project`
  (`src/settings/snippets.rs:101`) et `SnippetOp::CreateProjectDir` (`:386`).
- La réactivité au changement de dossier existe déjà : le terminal publie ses dossiers à
  chaque tour de boucle (`src/app/settings_link.rs:168`), les réglages se redessinent à
  réception (`src/settings/window/mod.rs:501`) et les relisent (`:366`).
- L'écriture crée les dossiers manquants : `create_folder` (`src/snippets/edit.rs:31`) et
  `write_new` (`:243`) utilisent `create_dir_all`. Aucune opération nouvelle n'est requise
  pour créer `.graphene/snippets/` au premier snippet ou à la première catégorie.

## Conception retenue

### Modèle (`src/settings/snippets.rs`)

- `Root` reçoit `current: bool`.
- `roots()` ajoute toujours l'emplacement du dossier courant quand `env.active_dir` est un
  dossier existant : `kind = Project`, `base = active_dir`,
  `dir = active_dir/.graphene/snippets`, arbre vide si le dossier n'existe pas
  (`tree::scan` le gère, `src/snippets/tree.rs`). Il est placé juste après le global.
- Si ce `dir` est déjà un emplacement (projet d'un volet ou de `snippets.folders`), il est
  marqué `current` et déplacé à cette place, sans doublon ; `configured` est conservé,
  donc **Retirer** reste disponible.
- Il n'est pas ajouté si le dossier courant est lui-même la racine d'un emplacement (dossier
  global, dossier ajouté sans `.graphene/`) : règle actuelle de `creatable_project`.
- Un projet parent reste listé à côté du dossier courant (`projet` et `projet/src`).
- `RootLabel` reçoit `current` ; le libellé est « Dossier courant : <chemin> » (avec `~`).
  Le dossier courant est exclu du calcul des homonymes de `root_labels`.

### Vue (`src/settings/view/snippets.rs`)

- Nouvel état `follow_current: bool`, vrai quand l'entrée choisie dans le sélecteur est le
  dossier courant. `shown_index` retourne alors l'emplacement `current`, quel que soit son
  chemin ; sinon il cherche `selected` comme aujourd'hui.
- `BeforeSearch` sauvegarde et restaure `follow_current` ; une navigation depuis la
  recherche des réglages (`:156`) le remet à faux.
- À l'ouverture, l'emplacement reste **Snippets globaux**.
- Si le volet actif n'a pas de dossier local (tmux distant), l'entrée disparaît et la vue
  retombe sur le premier emplacement ; le suivi reprend quand un dossier revient.
- Sous le sélecteur, quand `.graphene/snippets/` n'existe pas encore : indication courte
  « .graphene/snippets sera créé au premier snippet ».

### Saisie en cours (`src/settings/mod.rs:581`)

`wants_snippet_dirs` retourne faux tant qu'un formulaire, un nommage, un déplacement ou une
confirmation est ouvert. L'environnement reste celui du début de la saisie, donc
l'enregistrement se fait dans le dossier d'origine. Le redessin qui suit **Enregistrer** ou
**Annuler** applique le nouveau dossier.

### Supprimé

Le bouton « Créer .graphene/snippets », `creatable_project` (modèle et fonction),
`SnippetOp::CreateProjectDir` et le message `snippets-create-project-dir`.

### Renommage

`snippets-global-root` (`i18n/en-US.ftl:187`) passe de « My snippets » à « Global snippets »,
« Snippets globaux » en français, avec l'équivalent dans les autres langues. La clé ne change
pas. Les pages du guide qui citent l'ancien libellé sont mises à jour.

## Alternatives écartées

- Sortir le bouton existant de « Ajouter un emplacement » : une étape de plus, et crée un
  dossier vide avant tout snippet.
- Faire suivre le formulaire ouvert au nouveau dossier : risque d'enregistrer au mauvais
  endroit.

## Conséquences

- Messages : ajout de `snippets-current-root` et `snippets-current-pending`, retrait de
  `snippets-create-project-dir` (`i18n/*.ftl`, `src/i18n/settings.rs:40`,
  `src/i18n/settings/tests.rs:89`).
- Tests à remplacer : `src/settings/view/tests.rs:3295`,
  `src/settings/snippets/tests.rs:101` et `:361`, `src/settings/model/tests.rs:1919`.
- Tests à ajouter : emplacement courant (absent, existant, sous un projet, doublon), suivi
  après changement de dossier, gel pendant une saisie, création au premier snippet.
- Documentation : `docs/<lang>/snippet-editor.md` (« The location », « Adding locations »).
- Changeset de type `fix`.
- Rien ne change dans la palette ni dans le format des fichiers ; aucune clé de
  configuration.

## Découpage en tâches d'implémentation

- [#794](https://github.com/marmotz/graphene-term/issues/794) : proposer le dossier courant comme emplacement de snippets.
- [#795](https://github.com/marmotz/graphene-term/issues/795) : renommer « Mes snippets » en « Snippets globaux ».
