# Nouveautés après une mise à jour : conception technique

Décisions produit : [overview.md](overview.md). Dépend de la fenêtre d'aide de
[`in-app-help`](../in-app-help/overview.md), qui n'a pas encore de conception technique :
les points d'appui attendus d'elle sont listés dans [Fenêtre d'aide](#fenêtre-daide).

## Vue d'ensemble

| Élément                  | Où                                         | Écrit par                        | Lu par                          |
|--------------------------|--------------------------------------------|----------------------------------|---------------------------------|
| Changeset (5 langues)    | `.changeset/<nom>.toml`                    | contributeur, `changeset.mjs add` | `changeset.mjs check`, `release` |
| Journal source           | `changelog.toml` (racine)                  | `changeset.mjs release`          | application (embarqué), `notes` |
| Journal lisible          | `CHANGELOG.md` + `CHANGELOG.<fr,es,de,it>.md` | `changeset.mjs release` (généré) | humains, GitHub               |
| Dernière version vue     | `update.json`, champ `seen`                | application                      | application                     |
| Ouverture automatique    | `config.toml`, `updates.whats_new`         | utilisateur, onglet de réglages  | application                     |

Le flux : chaque PR ajoute un changeset TOML avec ses 5 textes. La release l'ajoute à
`changelog.toml`, régénère les 5 fichiers Markdown et supprime le changeset. Le binaire
embarque `changelog.toml` ; au démarrage, si sa version dépasse la dernière vue, la fenêtre
d'aide s'ouvre sur les versions intermédiaires.

## Alternatives écartées

- **Markdown par langue analysé par l'application** : il faudrait retrouver le type d'une
  entrée en reconnaissant le titre traduit de sa section, et enlever les liens de PR par
  motif. Le TOML donne le type et la PR comme champs.
- **Changeset Markdown découpé par langue** (marqueur `[fr]` dans le corps) : un analyseur
  maison de plus. Le TOML est validé par `node` sans dépendance (voir
  [Lecture du TOML en Node](#lecture-du-toml-en-node)).
- **Icônes en glyphes de police ou images** : rendu dépendant de la police (carré pour un
  glyphe absent) ou couleurs figées hors thème. Les formes egui suivent le thème.

## Formats de fichiers

### Changeset

```toml
# .changeset/restart-graphene-from-the-window.toml
type = "feature"
guide = "tabs-and-panes.md#restart"   # optionnel, page du guide (chemin relatif à docs/<lang>/)

en = """
Restart Graphene from the window once a newer version is installed.
"""
fr = """
Redémarrez Graphene depuis la fenêtre dès qu'une version plus récente est installée.
"""
es = """..."""
de = """..."""
it = """..."""
```

- `type` : `breaking`, `removed`, `feature`, `deprecated`, `change`, `performance`,
  `security`, `fix` ou `none`.
- Les 5 textes sont obligatoires sauf pour `none`, où tout texte est optionnel (la raison).
- Texte : Markdown en ligne seulement (paragraphes, listes, `**gras**`, `` `code` ``,
  liens). Titres, blocs de code, citations, images et HTML sont refusés par `checkText`
  ([scripts/changeset.mjs:91](../../../scripts/changeset.mjs)), étendu en conséquence :
  c'est le sous-ensemble que la vue sait afficher.
- `guide` : vérifié par `check` (le fichier `docs/en/<chemin>` existe, l'ancre aussi dans
  ses titres). La même page existe dans chaque langue (règle de synchro de `AGENTS.md`).
- Seules les clés ci-dessus sont acceptées : une clé inconnue (faute de frappe `fr_`) est
  une erreur.

Les fichiers `.changeset/*.md` deviennent invalides : `check` les refuse avec un message
qui demande le format TOML. Les 5 changesets `.md` en attente sur `develop` sont convertis
(et traduits) dans la tâche du script.

### Journal source : `changelog.toml`

```toml
[[versions]]
version = "0.5.1"
date = "2026-12-04"

[[versions.entries]]
type = "change"
pr = 323                 # ou commit = "0966d52…" quand le commit d'ajout n'a pas de PR
en = "When Graphene refuses its runtime folder…"
fr = "…"
es = "…"
de = "…"
it = "…"
```

- Versions de la plus récente à la plus ancienne, entrées dans l'ordre d'ajout des
  changesets (le tri de `renderSections`,
  [scripts/changeset.mjs:256](../../../scripts/changeset.mjs), est conservé).
- `pr`/`commit` remplacent le lien calculé par `origin`
  ([scripts/changeset.mjs:211](../../../scripts/changeset.mjs)) : le lien est reconstruit
  à la génération du Markdown, jamais affiché dans l'application.
- Fichier à la racine, comme `CHANGELOG.md`, pour que `include_str!("../changelog.toml")`
  le trouve sans configuration de build.

### Journaux Markdown générés

`CHANGELOG.md` (anglais) garde son nom : `release.yml` et les liens externes y pointent.
Les autres langues suivent la convention de `README.fr.md` : `CHANGELOG.fr.md`,
`CHANGELOG.es.md`, `CHANGELOG.de.md`, `CHANGELOG.it.md`. Chaque fichier porte en tête une
ligne disant qu'il est généré depuis `changelog.toml` et ne s'édite pas à la main.

Les titres de sections sont traduits par une table dans le script (8 types × 5 langues).
Ordre des sections dans le Markdown : `breaking`, `removed`, `feature`, `deprecated`,
`change`, `performance`, `security`, `fix` (les actions requises d'abord, comme
aujourd'hui).

## Script `scripts/changeset.mjs`

| Commande  | Changement                                                                                   |
|-----------|----------------------------------------------------------------------------------------------|
| `add`     | Écrit `.changeset/<nom>.toml`. Options `--type`, `--message` (anglais), `--fr`, `--es`, `--de`, `--it`, `--guide`. Demande en interactif ce qui manque. Le nom vient toujours du texte anglais (`fileName`, ligne 288). |
| `check`   | Lit les `.toml`, refuse les `.md`, vérifie type, 5 textes, sous-ensemble Markdown, `guide`. |
| `release` | Calcule la version, insère la version en tête de `changelog.toml`, régénère les 5 Markdown, met à jour `Cargo.toml`/`Cargo.lock`, supprime les changesets. Tout est calculé avant la première écriture (comportement actuel, ligne 428). |
| `notes`   | Lit `changelog.toml` (anglais), sans changement de sortie pour `release.yml:50` et `:191`. |
| `import`  | Nouvelle, à usage unique : convertit le `CHANGELOG.md` actuel en `changelog.toml` (voir [Migration](#migration-du-journal-existant)). Supprimée après la migration. |

Montée de version (`nextVersion`, [scripts/changeset.mjs:190](../../../scripts/changeset.mjs)) :

| Type le plus fort                              | Effet          |
|------------------------------------------------|----------------|
| `breaking`, `removed`                          | comme breaking |
| `feature`                                      | comme feature  |
| `deprecated`, `change`, `performance`, `security`, `fix` | comme fix |

### Lecture du TOML en Node

Le script reste sans dépendance (Node 22, bibliothèque standard). Il lit et écrit un
sous-ensemble fixe : chaînes simples et multilignes `"""`, entiers, tableaux de tables
`[[versions]]` / `[[versions.entries]]`. Un lecteur limité à ce sous-ensemble refuse tout
le reste avec la ligne fautive. L'application relit le fichier avec la crate `toml` déjà en
dépendance : un test Rust parse le `changelog.toml` du dépôt, et `tests/changeset_script.rs`
fait relire par `toml` (via un petit binaire de test ou un test qui lit la sortie) le
fichier produit par `release`, pour que les deux lecteurs ne divergent pas.

## Migration du journal existant

`CHANGELOG.md` compte 10 versions (164 lignes). `changeset.mjs import` :

1. lit chaque `## X.Y.Z - date`, chaque `### <Section>` (anglais : `Breaking changes`,
   `Features`, `Changes`, `Fixes`) et chaque élément de liste ;
2. extrait le lien final `([#N](…/pull/N))` ou `([sha](…/commit/sha))` en `pr`/`commit` ;
3. écrit `changelog.toml` avec le texte anglais seul.

Les textes `fr`, `es`, `de`, `it` sont ensuite écrits dans la même PR (traduction faite
par Claude, relue par le mainteneur), puis les 4 `CHANGELOG.<lang>.md` sont générés. Les
anciennes entrées au style « **mux:** multiplexing server… » gardent ce style, traduit
tel quel : pas de réécriture du passé.

Contrôle : régénérer `CHANGELOG.md` depuis `changelog.toml` doit redonner le fichier
actuel, à la ligne d'en-tête « généré » près (test de non-régression de la migration).

## Application

### Modules

| Module                         | Rôle                                                                                  |
|--------------------------------|---------------------------------------------------------------------------------------|
| `update::changelog` (nouveau)  | `changelog.toml` embarqué, parsé une fois (`LazyLock`) ; types `Version`, `Entry`, `ChangeType` ; `between(seen, current)` (pur) |
| `update::state`                | champ `seen` ajouté à `State` ([src/update/state.rs:17](../../../src/update/state.rs)) |
| `update` (`mod.rs`)            | `whats_new_due(state, current, config) -> Option<Range>` (pur), appelé au démarrage   |
| vue de la fenêtre d'aide       | page « Journal des versions » : `whats_new.rs` dans le module de la fenêtre d'aide créé par `in-app-help` |

`update` est déjà un module « partie de l'application » listé dans
[docs/dev/architecture.md](../../../docs/dev/architecture.md) (**Modules**) : pas de
nouvelle famille, la ligne `update/` de l'arbre gagne `changelog.rs`.

### Données embarquées

`update::changelog` fait `include_str!("../../changelog.toml")`, parse avec `toml` et
`serde` (déjà en dépendance). Un fichier qui ne parse pas fait échouer un test, comme les
`.ftl` (`bundle`, [src/i18n.rs:753](../../../src/i18n.rs)) : il ne peut pas être livré.

Texte d'une entrée pour une [`Lang`](../../../src/i18n.rs) : le texte de la langue de base
(`EnGb` → `en`, `FrCa` → `fr`, via `Lang::parent`), jamais vide puisque `check` impose les
5 textes.

### Version vue et déclenchement

`State` gagne `seen: Option<String>` (`#[serde(default)]`, donc un `update.json` existant
reste lisible). Décision au démarrage du premier processus de fenêtre :

| Cas                                             | Action                                                   |
|-------------------------------------------------|----------------------------------------------------------|
| `seen` absent (premier lancement)               | enregistre la version courante, n'ouvre rien             |
| `seen` < courante, `updates.whats_new = true`   | enregistre, ouvre la fenêtre d'aide sur `]seen, courante]` |
| `seen` < courante, `updates.whats_new = false`  | enregistre, n'ouvre rien                                 |
| `seen` ≥ courante (retour arrière, même version) | ne change rien, n'ouvre rien                            |

- Comparaison sur `major.minor.patch` seulement : une build de dev
  (`0.5.1-dev.<horodatage>`, [src/build_version.rs](../../../src/build_version.rs)) compte
  comme `0.5.1`. `seen` garde toujours la plus haute version vue, quelle que soit la build
  (les builds de dev ont leur propre dossier runtime, mais partagent le dossier d'état).
- Un `update.json` qui contient déjà `last_check` mais pas `seen` est celui d'un
  utilisateur existant qui met à jour vers la première version porteuse de la feature :
  traité comme un premier lancement (rien ne s'ouvre). Il n'y a pas de version précédente
  connue, et l'accueil de `in-app-help` présente déjà l'application.
- Enregistrer avant d'ouvrir : deux processus lancés en même temps peuvent tous deux voir
  l'ancienne valeur, d'où au pire deux fenêtres ouvertes une fois. Accepté (écriture
  atomique, `atomic_file::write_json`).
- Le premier lancement de la version tente l'ouverture une seule fois ; si la fenêtre est
  fermée sans lecture, elle ne revient pas.

### Vue « Journal des versions »

Une seule page de la fenêtre d'aide, deux modes :

- **Après mise à jour** : titre « Nouveautés depuis la version X », versions `]seen,
  courante]` dépliées, puis un lien « Voir tout l'historique » qui passe en mode complet.
- **À la demande** : toutes les versions ; la courante dépliée, les autres repliées
  (titre, date et compte par type visible sur la ligne repliée).

Dans une version, les groupes s'affichent dans l'ordre de lecture suivant (différent de
l'ordre du Markdown, décision « nouveautés en tête ») :

| Ordre | Type          | Pictogramme (formes egui) | Couleur (palette du thème)        |
|-------|---------------|---------------------------|-----------------------------------|
| 1     | `feature`     | étoile à 4 branches       | vert                              |
| 2     | `breaking`    | triangle avec `!`         | rouge, fond du groupe teinté rouge |
| 3     | `removed`     | cercle barré d'un trait   | rouge atténué                     |
| 4     | `deprecated`  | sablier                   | jaune                             |
| 5     | `change`      | deux flèches en boucle    | bleu                              |
| 6     | `performance` | éclair                    | cyan                              |
| 7     | `security`    | bouclier                  | magenta                           |
| 8     | `fix`         | coche                     | vert atténué                      |

- Chaque groupe : icône dans une pastille ronde de sa couleur, titre traduit, puis les
  entrées. Les nouveautés ont un texte de taille normale ; les autres groupes un texte
  légèrement plus petit, pour la hiérarchie.
- `breaking` : bandeau de groupe teinté (couleur d'alerte à faible opacité) et bord gauche
  plein : il ne se rate pas.
- `fix` : replié par défaut au-delà de 5 entrées, avec « 12 correctifs » et une flèche ;
  un clic le déplie.
- `guide` : lien « En savoir plus » en fin d'entrée, qui ouvre la page du guide dans la
  même fenêtre d'aide (navigation de `in-app-help`).
- Les icônes sont dessinées par une fonction pure `icon_shapes(type, rect, color) ->
  Vec<egui::Shape>`, testée sur les formes produites (consigne UI de `AGENTS.md`). Les
  couleurs viennent de la palette du thème actif, comme `settings::visuals`.
- Markdown en ligne des entrées : rendu par le moteur Markdown de la fenêtre d'aide
  (les pages du guide en ont besoin). Le sous-ensemble est garanti par `check`.

### Fenêtre d'aide

Attendus de `in-app-help` (à reprendre dans sa conception technique) :

1. une page hors guide, dessinée par du code (pas un fichier `docs/`), présente dans la
   navigation sous le nom « Journal des versions » ;
2. une ouverture programmatique sur une page donnée, avec un paramètre (ici le mode et la
   plage de versions) ;
3. le rendu Markdown en ligne d'un texte ;
4. la navigation vers une page du guide et une ancre.

### Accès

- **Palette** : nouvelle `Action::Changelog` (ajoutée à `Action::ALL`,
  [src/input/mod.rs:78](../../../src/input/mod.rs)), toujours disponible dans `available`
  ([src/renderer/chrome/command_palette.rs:169](../../../src/renderer/chrome/command_palette.rs)),
  sans raccourci par défaut ; ouvre la vue en mode complet.
- **Fenêtre d'aide** : l'entrée de navigation du point 1 ci-dessus.
- **Réglages** : section `Updates` ([src/i18n.rs:190](../../../src/i18n.rs)) : le nouveau
  réglage `updates.whats_new` (interrupteur, libellé à côté), et sous la grille un bouton
  « Journal des versions » qui ouvre la vue en mode complet.

### Réglage `updates.whats_new`

- `UpdatesConfig` ([src/config/values.rs:408](../../../src/config/values.rs)) gagne
  `whats_new: bool`, défaut `true`.
- `SettingsField::UpdatesWhatsNew` après `UpdatesInterval`
  ([src/i18n.rs:240](../../../src/i18n.rs)), identifiant Fluent `updates-whats-new`.
- `config.default.toml`, section `[updates]` :
  `## Open the list of changes after an update to a newer version (true or false).`
  `# whats_new = true`
- Indépendant de `updates.check` : il ne fait aucun appel réseau (le journal est dans le
  binaire), donc il fonctionne même avec `check = false`.

### Textes de l'interface

Nouvelles clés dans les 7 fichiers `i18n/*.ftl` (les variantes régionales seulement si
elles diffèrent) : titre de la page, titre « Nouveautés depuis la version { $version } »,
« Voir tout l'historique », les 8 titres de groupes, « { $count } correctifs » (pluriel
Fluent), « En savoir plus », libellé et aide du réglage, libellé de l'action de palette,
libellé du bouton des réglages. Date d'une version : `format_datetime`
([src/i18n.rs:911](../../../src/i18n.rs)) dans la langue de l'interface.

## Conséquences vérifiées

- `release.yml` lit `notes` (lignes 50 et 191) : sortie inchangée tant que `notes` produit
  le même Markdown anglais depuis `changelog.toml`.
- `ci.yml:39` (`check --base HEAD^1`) : inchangé en appel, plus strict en contenu. Une PR
  Dependabot n'est pas concernée (job déjà exclu).
- `tests/changeset_script.rs` (36 tests) écrit des changesets `.md` : tous sont réécrits
  pour le TOML, plus les nouveaux cas (5 langues, clé inconnue, `guide`, nouveaux types,
  montée de version, génération des 5 Markdown, `.md` refusé).
- `.changeset/README.md` décrit le format `.md` et 4 types : réécrit. `AGENTS.md`
  (section **Changesets**) aussi : 8 types, 5 textes, et la commande `add` avec ses
  nouvelles options.
- `update.json` existant : lu sans erreur grâce à `#[serde(default)]` sur `seen`.
- Taille du binaire : `changelog.toml` en 5 langues, quelques dizaines de Ko, négligeable.
- Les PR ouvertes pendant le changement de format doivent convertir leur changeset :
  `check` le dit dans son message d'erreur.

## Documentation

- `docs/en/` et `docs/fr/` (et `es`/`de`/`it` une fois créés par `in-app-help`) :
  `configuration.md` (clé `updates.whats_new`), la page de l'aide (vue « Journal des
  versions », ses trois accès), `keybindings.md` (action de palette sans raccourci).
- `README.md` / `README.fr.md` : liste **Features** (journal des nouveautés dans
  l'application, en 5 langues).
- `docs/dev/architecture.md` : `update/changelog.rs` dans l'arbre, champ `seen` de
  `state.rs`, section du flux changeset → `changelog.toml` → binaire.
- `docs/dev/decisions.md` : journal source en TOML et Markdown généré, changesets TOML,
  icônes en formes egui.
- `CONTRIBUTING.md` / `.changeset/README.md` : nouveau format de changeset.

## Ordre de livraison

1. Script et format (changesets TOML, 8 types, `changelog.toml`, Markdown générés) :
   livrable seul, ne dépend pas de `in-app-help`.
2. Migration du journal existant et traductions : après 1.
3. Données dans l'application (`update::changelog`, `seen`, réglage, décision au
   démarrage) : après 2 ; ne dépend pas de la fenêtre d'aide tant qu'il n'ouvre rien.
4. Vue, icônes et accès (palette, réglages, aide) : après la fenêtre d'aide de
   `in-app-help`.

## Découpage en tâches d'implémentation

| # | Tâche | Issue | Dépend de |
|---|-------|-------|-----------|
| 1 | Changesets : format TOML en 5 langues, 8 types et journal `changelog.toml` | [#409](https://github.com/marmotz/graphene-term/issues/409) | - |
| 2 | Journal : migrer `CHANGELOG.md` vers `changelog.toml` et le traduire en 4 langues | [#410](https://github.com/marmotz/graphene-term/issues/410) | #409 |
| 3 | Nouveautés : journal embarqué, version vue et réglage `updates.whats_new` | [#411](https://github.com/marmotz/graphene-term/issues/411) | #409, #410 |
| 4 | Nouveautés : vue Journal des versions avec icônes et ouverture après mise à jour | [#412](https://github.com/marmotz/graphene-term/issues/412) | #411, fenêtre d'aide de `in-app-help` |
| 5 | Nouveautés : accès au journal depuis la palette, l'aide et les réglages | [#413](https://github.com/marmotz/graphene-term/issues/413) | #412 |
