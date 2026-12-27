# Alléger et fiabiliser les traductions : conception technique

Voir [overview.md](overview.md).

## 1. Script `scripts/translations.mjs`

Node 22, bibliothèque standard seule, comme
[`scripts/changeset.mjs`](../../../scripts/changeset.mjs).

```
node scripts/translations.mjs list  [--base <ref>]
node scripts/translations.mjs check [--base <ref>] [--skip <unité>]...
```

- `--base` vaut `develop` par défaut. La comparaison porte sur
  `git merge-base <base> HEAD` contre l'**arbre de travail** (modifications non commitées
  et fichiers non suivis compris), car la vérification a lieu avant le commit.
- `list` affiche, pour chaque unité anglaise modifiée : le diff anglais, puis le fichier et
  la ligne à modifier dans chaque langue. L'agent du ticket traduit à partir de cette
  sortie. Le script n'appelle aucune IA.
- `check` échoue (code 1) s'il reste une unité non mise à jour dans une langue, et les
  nomme.

### Unités comparées

| Source anglaise | Unité | Cibles |
|---|---|---|
| `docs/en/*.md` | section (du titre au titre suivant) | `fr`, `es`, `de`, `it` |
| `i18n/en-US.ftl` | message (identifiant, valeur et attributs) | `fr`, `es`, `de`, `it` ; `en-GB` et `fr-CA` seulement si le message y existe |
| `README.md` | section | `README.fr.md` |

- Les sections sont appariées par leur rang dans la page : la structure des cinq langues
  est identique, ce que teste déjà `help::guide`. Le rang est celui utilisé par
  `translated_anchor` (`src/help/guide.rs:339`). Les `#` dans les blocs de code ne sont
  pas des titres.
- « Mise à jour » : le texte de l'unité cible diffère de sa version à la base. Le script
  ne juge pas la qualité de la traduction.
- Unité anglaise ajoutée : elle doit exister dans la cible. Unité supprimée : elle doit
  avoir disparu de la cible.
- Un changement qui ne porte que sur les commentaires Fluent est ignoré.
- Les changesets sont hors périmètre : `changeset.mjs` exige déjà les cinq langues.

### Exception

Une correction anglaise sans effet sur les autres langues (faute de frappe) se déclare par
`--skip`, avec l'identifiant affiché par `check` (`docs/en/themes.md#choose-a-theme`,
`en-US.ftl:<id>`). Rien n'est enregistré dans le dépôt.

### Alternatives écartées

- Empreintes du texte anglais stockées dans chaque traduction : détecte aussi les retards
  anciens, mais impose de maintenir des métadonnées dans chaque fichier.
- Appel d'une API d'IA par le script : clé et coût, alors que l'agent du ticket sait
  traduire.
- Job CI : écarté, la vérification reste locale.

## 2. Procédure de ticket

[`AGENTS.md`](../../../AGENTS.md), section « Ticket workflow », dernière étape :

1. `translations.mjs list`, puis traduction des unités listées ;
2. changeset ;
3. `translations.mjs check`, puis les contrôles complets.

## 3. Suppression du statut « non relu »

- `i18n/*.ftl` : retirer la ligne `## Status:` des sept fichiers (`reviewed` compris) et
  les phrases « Translated by AI ... to review it » des commentaires d'en-tête.
- `src/i18n/tests.rs:1744` : supprimer `every_file_starts_with_its_review_status`.
- `i18n/CONTRIBUTING.md` : supprimer « Review status » et « Review a language » ; garder
  « Fix a translation » et y reprendre la façon d'essayer une langue
  (`language = "<tag>"`). Un test de lien utilise l'ancre `#review`
  (`src/help/guide/tests.rs:305`) : il ne vérifie pas le fichier, mais prendre une ancre
  qui existe.
- `docs/es/`, `docs/de/`, `docs/it/` : retirer la citation « traduit par IA, non relu » en
  tête de chaque page.
- `getting-started.md` (cinq langues) et `docs/README.md:11` : retirer la mention.
- `README.md:168` et `:309`, `README.fr.md:184` et `:331` : retirer la mention.
- `docs/dev/decisions.md:920` et `:929` : retirer le statut et noter la nouvelle décision.
- `AGENTS.md:41` : retirer « and keep their "not reviewed" note ».
- `CHANGELOG*.md` et `changelog.toml` : historique, inchangés.

## 4. Tests

- `tests/translations_script.rs`, sur le modèle de `tests/changeset_script.rs` (dépôt git
  temporaire, sauté sans `node`) : section et message modifiés, ajoutés, supprimés ;
  variante avec et sans le message ; `#` dans un bloc de code ; fichiers non commités ;
  `--skip` ; codes de sortie.

## 5. Documentation

- `docs/dev/decisions.md` : le choix du script et du contrôle local.
- Changeset : `--type none` pour le script ; `change` pour le retrait des mentions, visible
  dans le guide.

## Découpage en tâches d'implémentation

- [#622](https://github.com/marmotz/graphene-term/issues/622) : script de liste et de vérification des traductions.
- [#624](https://github.com/marmotz/graphene-term/issues/624) : suppression du statut « non relu ».
