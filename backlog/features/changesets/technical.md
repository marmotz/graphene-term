# Changesets for release tracking : conception technique

Voir [overview.md](overview.md) pour les décisions produit.

## État actuel

- `scripts/release-notes.sh` classe les titres de commits entre deux tags en
  « Nouveautés », « Modifications » et « Correctifs ». Il est testé par
  `tests/release_notes_script.rs`.
- `.github/workflows/release.yml:188-195` l'appelle dans le job `publish`, puis
  `gh release create` (`:197-207`) publie le résultat avec `--notes-file`.
- Le job `guard` (`release.yml:19-50`) vérifie que le tag est sur `main` et correspond à la
  version de `Cargo.toml`.
- La version est écrite à deux endroits : `Cargo.toml:3` et le bloc `graphene` de
  `Cargo.lock:1259-1260`. Un commit `Bump to vX.Y.Z` change les deux à la main.
- Le dépôt n'accepte que le squash pour les PR. Le titre du commit squashé finit
  généralement par `(#N)`, ce qui donne le numéro de PR.
- Le ruleset `develop` exige `check-linux` et les deux `check-macos`. L'administrateur
  peut le contourner, ce qui permet le commit de bump direct.

## Conception

### 1. Format d'un changeset

Un fichier `.changeset/<slug>.md` :

```markdown
---
type: feature
---

Search the history of a pane with `Ctrl+Shift+F`.
```

| `type`     | Section            | Version en 0.x | Version à partir de 1.0 |
|------------|--------------------|----------------|-------------------------|
| `breaking` | `Breaking changes` | mineure        | majeure                 |
| `feature`  | `Features`         | mineure        | mineure                 |
| `change`   | `Changes`          | patch          | patch                   |
| `fix`      | `Fixes`            | patch          | patch                   |
| `none`     | aucune             | aucune         | aucune                  |

- L'auteur choisit seulement la nature : le niveau de version s'en déduit.
- L'en-tête ne contient que `type`. Une autre clé, un type inconnu ou un en-tête absent
  est une erreur.
- Le texte est obligatoire, sauf pour `none`, où il peut servir à donner la raison.
- Les titres Markdown sont refusés dans le texte, hors blocs de code : ils casseraient la
  structure du changelog.
- `.changeset/README.md` explique le format et n'est jamais lu comme un changeset.

### 2. Script `scripts/changeset.mjs`

Node.js, module ES, bibliothèque standard uniquement : ni `package.json`, ni lockfile, ni
`node_modules`. Version minimale : Node 22, la plus ancienne des images de CI utilisées
(22 sur `ubuntu-24.04` et `macos-15`, 24 sur `macos-26`, vérifié le 2026-12-02). Les
workflows utilisent le Node préinstallé, sans `actions/setup-node`.

Le script travaille sur le dépôt git du répertoire courant (`git rev-parse
--show-toplevel`), pour que les tests le lancent dans un bac à sable.

```text
node scripts/changeset.mjs add [--type <type>] [--message <text>]
node scripts/changeset.mjs check --base <ref>
node scripts/changeset.mjs release [--as <X.Y.Z>] [--dry-run]
node scripts/changeset.mjs notes <X.Y.Z>
```

Les arguments sont lus avec `parseArgs` de `node:util` en mode strict. Une erreur sort en
code 1, avec un message sur stderr qui nomme le fichier en cause.

**`add`** pose les questions manquantes avec `node:readline/promises`. Sans terminal
interactif, un argument manquant est une erreur. Le nom du fichier vient des premiers mots
du message (`none` si le message est vide), avec un suffixe numérique s'il est déjà pris.

**`check`** valide tous les changesets présents, puis exige l'un des deux cas suivants par
rapport au `git merge-base` de `HEAD` et de `<ref>` :

- au moins un changeset **ajouté**, en comptant les fichiers non commités et non suivis,
  pour pouvoir lancer la commande avant de commiter. Modifier un changeset existant ne
  suffit pas, et un renommage compte comme un ajout (`--no-renames`) ;
- une version différente dans `Cargo.toml` : c'est une préparation de release.

Le message d'échec donne la commande `add` à lancer, et celle du changeset vide.

**`release`** :

1. Lit et valide les changesets. S'il n'y en a aucun, ou seulement des `none`, la commande
   échoue sans rien modifier.
2. Calcule la version à partir du type le plus fort, ou prend celle de `--as`, qui doit
   être supérieure à la version actuelle. Le passage en 1.0.0 se fait avec `--as 1.0.0`.
3. Construit la section :

   ```markdown
   ## 0.6.0 - 2026-12-15

   ### Features

   - Search the history of a pane with `Ctrl+Shift+F`. ([#278](https://github.com/marmotz/graphene-term/pull/278))
   ```

   Les sections suivent l'ordre du tableau, et les sections vides sont omises. Dans une
   section, les entrées suivent la date du commit qui a ajouté le fichier, puis le nom du
   fichier. Les lignes suivantes d'un texte long sont indentées de deux espaces, et le lien
   se place à la fin du premier paragraphe. La date est en UTC.
4. Prépare en mémoire `CHANGELOG.md` (section insérée avant le premier `## `),
   `Cargo.toml` (`version` de `[package]`) et `Cargo.lock` (bloc `name = "graphene"`).
   Chaque remplacement doit trouver exactement une occurrence.
5. Écrit les trois fichiers, puis supprime tous les changesets, `none` compris. Une erreur
   dans les étapes 1 à 4 ne laisse donc aucun fichier modifié.

La commande ne commite pas, ne crée pas de tag et ne pousse rien. `--dry-run` affiche la
version et la section, sans rien écrire.

**Lien d'une entrée** : `git log --diff-filter=A -1` sur le fichier donne le commit qui
l'a ajouté. Son titre finit par `(#N)` : lien vers la PR. Sinon : lien vers le commit,
comme dans `release-notes.sh`. Fichier non commité : pas de lien. L'adresse du dépôt est
lue dans `repository` de `Cargo.toml`.

**`notes`** affiche le contenu de la section demandée, sans son titre `## `, et avec les
titres `### ` remontés en `## ` (hors blocs de code). Une section absente ou vide est une
erreur.

### 3. Contrôle en CI

Nouveau job dans `.github/workflows/ci.yml` :

```yaml
  changeset:
    if: >-
      github.event_name == 'pull_request' &&
      github.event.pull_request.user.login != 'dependabot[bot]'
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          # The merge commit of the pull request and its parents.
          fetch-depth: 2

      - name: Require a changeset
        run: node scripts/changeset.mjs check --base HEAD^1
```

- Sur `pull_request`, le checkout est le commit de fusion : `HEAD^1` est la tête de
  `develop`.
- **Dependabot est exempté** : il ne peut pas écrire de changeset, et l'issue #290 prévoit
  des PR hebdomadaires pour les actions GitHub, sans effet pour l'utilisateur. Un job sauté
  par `if` compte comme réussi pour un contrôle obligatoire.
- Un job séparé, plutôt qu'une étape de `check-linux` : l'échec se lit directement dans la
  PR, et il ne masque pas le résultat des tests.
- **Action manuelle** : ajouter `changeset` aux contrôles obligatoires du ruleset
  `develop`, après la fusion du job. Sans cela, l'échec s'affiche mais ne bloque pas.
- Si l'issue #289 est fusionnée avant, `actions/checkout` doit être épinglé par SHA, comme
  l'exige son test.

### 4. Workflow de release

Dans `.github/workflows/release.yml` :

- `guard` : après la vérification de version, `node scripts/changeset.mjs notes "$version"
  > /dev/null`. Une section manquante arrête la release avant les builds.
- `publish` : l'étape « Generate categorized release notes » devient :

  ```yaml
      - name: Extract the release notes from the changelog
        env:
          TAG: ${{ needs.guard.outputs.release_tag }}
        run: node scripts/changeset.mjs notes "${TAG#v}" > "$RUNNER_TEMP/release-notes.md"
  ```

  Le `fetch-depth: 0` de ce job (`:166-168`) ne servait qu'à lire l'historique : il est
  retiré. Celui de `guard` reste, pour `git merge-base`.
- `scripts/release-notes.sh` et `tests/release_notes_script.rs` sont supprimés.

### 5. Historique

`CHANGELOG.md` est créé avec une courte introduction et les 9 releases publiées : 0.1.0 à
0.1.3, 0.2.0, 0.2.1, 0.3.0, 0.4.0 et 0.5.0. C'est une reprise ponctuelle, faite avec
`gh release view`, sans code conservé dans le dépôt.

- Date : celle de publication de la release.
- « Nouveautés », « Modifications » et « Correctifs » deviennent `Features`, `Changes` et
  `Fixes`. Les lignes sont déjà en anglais et gardent leur texte et leurs liens.
- Pas de section 0.4.1 : le tag existe, mais aucune release n'a été publiée.
- Les releases GitHub existantes ne sont pas modifiées.

Les PR fusionnées entre v0.5.0 et la mise en place n'ont pas de changeset. Ceux qui
concernent l'utilisateur sont ajoutés dans la même PR que le script. Au 2026-12-02, il n'y
a que #288, qui complète la documentation et `config.default.toml` sans changer le
comportement : aucun changeset à rattraper.

### 6. Tests

`tests/changeset_script.rs`, sur le modèle de `tests/release_notes_script.rs` (dépôt git
temporaire) et de `tests/benchmark_script.rs` (tests sautés avec un message si `node` est
absent) :

- `add` : fichier écrit, collision de nom, type inconnu, argument manquant sans terminal.
- `check` : sans changeset, ajouté et commité, non suivi, `none`, simple modification,
  changeset invalide, version changée.
- `release` : niveau de chaque type en 0.x et à partir de 1.0, type le plus fort, ordre des
  sections, lien vers la PR et vers le commit, texte sur plusieurs lignes, `--as`,
  `--dry-run`, `none` supprimés sans être listés. En cas d'erreur, aucun fichier modifié.
- `notes` : extraction d'une section entre deux autres, titres remontés, version absente.
- Sur le vrai dépôt : `notes` réussit pour la version actuelle de `Cargo.toml`.

`tests/ci_workflow.rs` vérifie le job `changeset` (condition et commande), et
`tests/release_workflow.rs` l'appel à `notes` dans `guard` et `publish`.

### 7. Documentation

- `CONTRIBUTING.md:59-62` : ajouter un changeset à chaque PR. Les commits conventionnels
  restent demandés, mais ne produisent plus les notes.
- `docs/dev/development.md` : section « Releases » (`:269-287`) avec la nouvelle procédure,
  liste des tests d'intégration (`:109-114`), et Node.js 22 comme prérequis pour les
  changesets seulement.
- `docs/dev/decisions.md` : le choix du script maison et ses raisons.
- `AGENTS.md` : toute PR ajoute un changeset, rédigé en anglais pour l'utilisateur.
- `docs/en`, `docs/fr` et les README ne changent pas : le terminal n'a pas de nouvelle
  fonctionnalité.

## Procédure de release obtenue

1. Sur `develop` : `node scripts/changeset.mjs release`.
2. Relire le diff, corriger le texte du changelog si besoin, commiter `Bump to vX.Y.Z`.
3. Fusionner `develop` dans `main`, créer et pousser le tag, lancer le workflow Release.

## Alternatives écartées

- **[changesets](https://github.com/changesets/changesets) pour Node.js** : sections Major,
  Minor et Patch écrites en dur, faux `package.json` et synchronisation de la version à
  ajouter, dépendances npm dans un dépôt Rust.
- **[Sampo](https://github.com/bruits/sampo)** : sections personnalisables, mais affichées
  dans l'ordre d'apparition. Le niveau de version est à choisir à la main, les changesets
  vides ne sont pas supprimés, et le contrôle de PR passe par une application GitHub.
- **[Knope](https://github.com/knope-dev/knope)** : en 0.x, une nouveauté donne un patch, ce
  qui contredit la règle retenue.
- **[cargo-changeset](https://github.com/lukidoescode/cargo-changeset)** : catégories
  limitées à celles de Keep a Changelog, et très peu utilisé (259 téléchargements au
  2026-12-02).
- **Script en Python** : écarté au profit de Node.js (décision utilisateur).
- **`cargo update --workspace` pour `Cargo.lock`** : demande `cargo` et un projet complet
  dans les tests, pour changer une seule ligne. `--locked` en CI détecte déjà un fichier
  incohérent.

## Conséquences

- Les PR ouvertes au moment de la mise en place devront ajouter un changeset.
- Node.js devient nécessaire pour préparer une release et pour `add`. Un contributeur sans
  Node peut écrire le fichier à la main : compiler et tester Graphene n'en dépend pas.
- Les notes GitHub passent du français à l'anglais à partir de la prochaine release.
- `release.yml` est aussi modifié par l'issue #303 (bloc AUR commenté) et par #289
  (épinglage) : lignes différentes, conflits mineurs possibles.

## Découpage en tâches d'implémentation

1. [#314](https://github.com/marmotz/graphene-term/issues/314) : script `scripts/changeset.mjs`, format et commandes `add` et `check` (§1, §2).
2. [#315](https://github.com/marmotz/graphene-term/issues/315) : commandes `release` et `notes` (§2). Dépend de #314.
3. [#316](https://github.com/marmotz/graphene-term/issues/316) : `CHANGELOG.md` avec l'historique, notes de release tirées du changelog, suppression de `release-notes.sh` (§4, §5). Dépend de #315.
4. [#317](https://github.com/marmotz/graphene-term/issues/317) : contrôle en CI et règle pour les contributeurs (§3). Dépend de #316.
