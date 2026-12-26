# Conception technique

Suite de [overview.md](overview.md).

## État actuel

`ConfigMsg::MustBeTable(path)` (`src/i18n.rs:641`, rendu `:3211`, texte
`config-must-be-table`) sert pour une table comme pour un tableau de tables.

Sites où un tableau de tables est attendu :

| Clé | Lecture | Édition |
|---|---|---|
| `profiles.rules` | `src/config/reader.rs:481` | `src/config/edit/profiles.rs:338` |
| `links.open` | `src/config/reader.rs:571` | - |
| `hints.patterns` | `src/config/reader.rs:654` | - |
| `trigger` | `src/config/triggers.rs:129` | `src/config/edit/triggers.rs:118` |

Les autres usages attendent une table, y compris les éléments d'un tableau
(`links.open[0]`, `reader.rs:584`) : ils sont corrects et ne changent pas.

`[[tab]]` a déjà son message (`ValueError::TabTables`, `src/config/layouts.rs:390`).

## Conception

- Nouvelle variante `ConfigMsg::MustBeTableList(String)`, à côté de `MustBeTable`,
  rendue par `config-must-be-table-list` :

  ```
  config-must-be-table-list = `{ $path }` must be a list of tables: write `[[{ $path }]]`
  ```

  La syntaxe est construite à partir du chemin : les quatre chemins sont des noms simples,
  valides tels quels dans un en-tête TOML.
- Utiliser la variante aux six sites du tableau.
- `with_rules` (`src/config/edit/profiles.rs:332`) utilise `not_a_table` pour deux cas :
  - `profiles` n'est pas une table (`:353`) : `MustBeTable("profiles")`, clé `profiles`.
    Demander `[[profiles.rules]]` ici serait faux tant que `profiles` a une valeur.
  - `rules` n'est pas un tableau de tables (`:367`) : `MustBeTableList("profiles.rules")`.
- `ConfigErrorKind`, clé, ligne et valeurs conservées ne changent pas.

## Alternatives écartées

- Un booléen ou une énumération dans `MustBeTable` : modifie tous les appels existants.
- Passer la syntaxe en paramètre : redondant avec le chemin.
- Attendre [config-option-table](../../features/config-option-table/overview.md) : le bug
  est indépendant, et la variante y sera réutilisée par la fonction commune de lecture.

## Traductions

`i18n/en-US.ftl` pendant le ticket, puis `fr`, `es`, `de`, `it` à la dernière étape.
`en-GB.ftl` et `fr-CA.ftl` ne redéfinissent pas `config-must-be-table` : rien à y ajouter.

## Tests

- `src/i18n/tests.rs` : `config_index` (`:476`, nouvel index 39), `CONFIG_COUNT` (`:520`,
  40) et la liste des messages (`:647`).
- `src/config/tests.rs` : une valeur non tableau pour `profiles.rules`, `links.open` et
  `hints.patterns` donne le nouveau message.
- `src/config/triggers/tests.rs:185` : vérifier le message pour `trigger = 1`.
- `src/config/edit/tests.rs` ou les tests de `edit/profiles` et `edit/triggers` : les deux
  erreurs d'écriture, et `profiles = 1`.

## Documentation

Aucune page ne cite ce message. Changeset de type `fix` à la dernière étape.

## Découpage en tâches d'implémentation

- [#541](https://github.com/marmotz/graphene-term/issues/541) : message dédié pour les tableaux de tables (tout le bug).
