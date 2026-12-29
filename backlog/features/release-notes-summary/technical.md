# Résumé des notes de version : conception technique

Voir [overview.md](overview.md).

## Données : `changelog.toml`

Chaque version reçoit un second tableau, `[[versions.summary]]`, à côté de
`[[versions.entries]]` :

```toml
[[versions]]
version = "0.11.0"
date = "2027-01-15"

[[versions.summary]]
type = "feature"
guide = "tmux.md"          # facultatif
en = "..."
fr = "..."
es = "..."
de = "..."
it = "..."

[[versions.entries]]
type = "feature"
pr = 527
en = "..."
```

- `summary` : `type`, `guide` facultatif, les cinq langues. Ni `pr` ni `commit`, un point
  fusionne plusieurs changements.
- `entries` : `type`, `pr` ou `commit`, `guide`, et `en` seul.

Écarté : une liste libre de points marquants, sans types. Le groupement par type garde la
page actuelle et ses pastilles.

## `scripts/changeset.mjs`

- `LANGUAGES` (l. 41) ne sert plus qu'au résumé. `CHANGESET_KEYS` (l. 126) devient `type`,
  `guide`, `en`. `add` (l. 778) perd `--fr`, `--es`, `--de`, `--it` (`TEXT_OPTIONS`,
  l. 729).
- `parseToml` (l. 319) accepte l'en-tête `versions.summary`. `readJournal` (l. 617) et
  `serializeJournal` (l. 681) le lisent et l'écrivent.
- Contrôles d'un résumé non vide, faits à la lecture du journal :
  - les cinq langues de chaque point sont présentes et passent `checkText` (l. 174) ;
  - chaque type `breaking`, `removed` et `security` présent dans `entries` est présent
    dans `summary` ;
  - chaque `guide` passe `checkGuide` (l. 232) pour la version en cours de release. Pas
    pour les anciennes : une page renommée ne doit pas bloquer la release.
- `release` (l. 849) écrit la version sans résumé. `render` l'accepte aussi et ne montre
  alors que le détail.
- `notes` (l. 922) échoue si la version n'a pas de résumé. La garde de
  [release.yml](../../../.github/workflows/release.yml) l'appelle déjà avant les builds
  (l. 49) : l'oubli de la skill bloque la release sans changer le workflow.
- `notes` et `render` écrivent le résumé puis le détail dans
  `<details><summary>All changes</summary>`, avec une ligne vide après l'en-tête pour que
  GitHub interprète le Markdown. Ce HTML est généré : l'interdiction d'HTML dans les
  descriptions reste.
- `MARKDOWN`, `NOTICES` et `SECTIONS` ne gardent que l'anglais.
- `release --dry-run` montre le détail seul.

## Skill `.claude/skills/release-notes/SKILL.md`

Lancée à la main après `release.mjs`, avant le commit. Elle est versionnée dans le dépôt
(`.gitignore` n'exclut pas `.claude/`, qui ne contient aujourd'hui que des worktrees non
suivis).

1. Lire la version visée dans `changelog.toml` (par défaut la première).
2. Écrire `[[versions.summary]]` : fusionner par sujet, retirer ce qui est mineur, viser
   quelques points par type.
3. Incompatibilités, suppressions et sécurité : fusion permise, mais chaque action
   demandée à l'utilisateur reste écrite et la gravité d'une faille n'est pas affaiblie.
4. Ne rien affirmer qui ne soit dans les entrées.
5. Lancer `node scripts/changeset.mjs render` puis `notes <version>`, et montrer le
   résumé pour relecture.

Écarté : une skill qui lance aussi `release.mjs`, et un appel d'API en CI (clé secrète,
pas de relecture).

`release.mjs` (`remainingCommands`, l. 98) et
[docs/Release.md](../../../docs/Release.md) ajoutent cette étape.

## Application

- [changelog.rs](../../../src/update/changelog.rs) : `Version` expose `summary` à la place
  de `entries` (l. 81) et `of_type` (l. 91) la parcourt. Serde ignore `entries`, le
  binaire ne la relit pas.
- [whats_new.rs](../../../src/help/whats_new.rs) : la page ne change pas de forme. Sous
  chaque version dépliée, un lien « Tous les changements sur GitHub » vers
  `releases/tag/v<version>`. Chaque version du journal a son tag.
- Nouveau message dans les fichiers `i18n/*.ftl`.
- Le lien en pied de panneau d'aide (`changelog_online`,
  [guide.rs](../../../src/help/guide.rs) l. 197) pointe vers `CHANGELOG.md` dans toutes les
  langues.

## Reprise de l'existant

- Résumer les 16 versions avec la skill, en relisant les cinq langues.
- Retirer `fr`, `es`, `de`, `it` des anciennes `entries` (après les résumés, la skill peut
  s'aider des textes existants).
- Retirer ces mêmes clés des changesets en attente dans `.changeset/`, sinon ils sont
  refusés. Les branches ouvertes devront faire de même.
- Supprimer `CHANGELOG.fr.md`, `.es`, `.de`, `.it`.
- Les pages des releases GitHub déjà publiées ne sont pas réécrites.

## Tests

- `tests/changeset_script.rs` : changesets en anglais, lecture et écriture de `summary`,
  contrôles des types obligatoires, `notes` sans résumé, rendu avec `<details>`.
- `tests/release_script.rs` : commandes restantes.
- `src/update/changelog/tests.rs` : chaque version du journal embarqué a un résumé en cinq
  langues. Ce test échoue entre `release.mjs` et la skill, ce qui est voulu.
- `src/help/guide/tests.rs` (l. 8 à 17) : une seule adresse de changelog.
- `src/help/whats_new/tests.rs` : lien vers la release.

## Documentation

`AGENTS.md` (section Changesets), `.changeset/README.md`, `docs/Release.md`,
`docs/dev/development.md`, `docs/dev/decisions.md` (l. 1370),
`docs/dev/architecture/threads.md` et `ui.md`. Les pages du guide qui décrivent le journal
(`getting-started.md`) sont à vérifier dans les cinq langues.

## Découpage en tâches d'implémentation

- [#765](https://github.com/marmotz/graphene-term/issues/765) : Release script: per-version summary in changelog.toml
- [#766](https://github.com/marmotz/graphene-term/issues/766) : Release-notes skill and summaries of the published versions
- [#767](https://github.com/marmotz/graphene-term/issues/767) : What's new: show the version summary and a link to GitHub
- [#768](https://github.com/marmotz/graphene-term/issues/768) : Changesets and full changelog in English only
