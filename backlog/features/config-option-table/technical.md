# Conception technique

Suite de [overview.md](overview.md). Refactoring : aucun effet visible.

## État actuel

### Une option simple, par exemple `scrollback.lines`

| Endroit | Rôle |
|---|---|
| `src/config/mod.rs:114`, `:163` | champ de `Config` et valeur par défaut |
| `src/config/mod.rs` | borne (`MAX_SCROLLBACK_LINES`) |
| `src/config/reader.rs:167` (`read_section_key`) | lecture et validation |
| `config.default.toml` | documentation commentée |
| `src/i18n.rs:492`, `:557`, `:3712`, `:3757` | variante `SettingsField`, `ALL`, défaut de l'aide, clé Fluent |
| `src/settings/model.rs:334`, `:445` | placement dans une section |
| `src/settings/model.rs:534`, `:619`, `:1456`, `:1688` | chemin, contrôle, valeur, choix |
| `i18n/*.ftl`, `docs/*/configuration.md` | textes et référence |

### Code dupliqué

- Analyse TOML avec la même erreur `Syntax`, six fois : `src/config/mod.rs:251` et `:330`,
  `src/config/profiles.rs:185`, `src/config/triggers.rs:100`,
  `src/config/layouts.rs:326`, `src/theme/mod.rs:536` (ce dernier a son propre `Reader`).
- Lecture d'une liste de tables : `read_rules`, `read_open_rules`, `read_hint_patterns`
  (`src/config/reader.rs:471`, `:561`, `:644`) et `src/config/triggers.rs:127`.
- `create` identique et `rename` au début identique dans
  `src/config/edit/layouts.rs:234` et `src/config/edit/profiles.rs:190`.

### Vérifications déjà présentes

- `config.default.toml` décommenté égale `Config::default()` (`src/config/tests.rs`,
  `uncommented_default_file_is_the_default`).
- Chaque réglage a sa ligne dans `config.default.toml`
  (`src/settings/model/tests.rs`, `every_key_of_a_field_is_documented_in_the_default_file`).
- Chaque réglage a un titre dans la page de configuration des cinq langues
  (`src/help/tests.rs:84`).

Il manque la comparaison des valeurs par défaut écrites dans `docs/*/configuration.md`.
Elles concordent aujourd'hui, sauf trois cellules en texte libre
(`selection.word_separators`, `layouts.default`, `profiles.default`).

## Nettoyages

1. **`parse_root`** : fonction libre qui retourne la table racine, ou la position et le
   `ConfigMsg::Syntax`. Chaque appelant garde son repli (`previous`, `base`, vide). Utilisée
   par les six sites.
2. **Listes de tables** : une méthode de `Reader` qui signale `MustBeTableList` et
   `MustBeTable(path[i])`, puis appelle une fermeture par table. Elle indique si la valeur
   était un tableau ; l'appelant restaure `previous` sinon. Utilisée par les quatre sites.
3. **Fichiers** : `create` et le renommage sans écrasement vont dans
   `src/config/edit/mod.rs`. Les mises à jour de références propres aux dispositions et
   aux profils restent où elles sont.

## La table des options

Nouveau module `src/config/options.rs` (famille `config`), sans dépendance à `settings`.

```rust
pub struct OptionSpec {
    pub path: &'static [&'static str],   // ["scrollback", "lines"]
    pub control: Control,                // toggle, number, slider, choice, text, shortcut
    pub get: fn(&Config) -> Scalar,      // bool, integer, float, text
    pub read: ReadFn,                    // validation and clamping, via Reader::set
}

pub fn spec(field: SettingsField) -> &'static OptionSpec; // Option for ThemeFollow
```

- `spec` est un `match` exhaustif sur `SettingsField` : un oubli ne compile pas.
- `Control::Choice` porte la liste fixe des valeurs, ou indique une liste dynamique
  (polices, profils, dispositions, thèmes, écrans, fournisseurs) que
  `SettingsModel::choices` continue de construire.
- `read` garde la politique de chaque option (refus, écrêtage, message), avec les mêmes
  constantes de bornes que `control`.
- La valeur par défaut reste dans `Config::default()` : la table la lit avec `get`.

Ce qui en découle :

| Code | Après |
|---|---|
| `read_section_key` | cherche l'option par chemin ; ne garde que les listes et `[keybindings]` |
| `model::path`, `widget`, `value`, choix fixes | lisent la table |
| `i18n::field_default` | supprimée : défaut lu dans la table pour `Number` et `Slider` |

Restent hors de la table : `field_key` (identifiant Fluent, déjà exhaustif), le placement
dans les sections (`section_groups`, mise en page), et les listes (`profiles.rules`,
`links.open`, `hints.patterns`, `ssh.hosts`, `ai.providers`, `snippets.folders`,
`theme.unlocked`).

Ajouter une option demande donc, en Rust : le champ de `Config`, la variante
`SettingsField`, une entrée de la table et son placement. Puis les textes et les docs,
contrôlés par les tests.

## Alternatives écartées

- `macro_rules` : plus compact, mais plus dur à lire et à déboguer.
- `derive` : une caisse de macros procédurales à maintenir.
- Valeur par défaut dans la table : `Config::default()` serait dupliqué ou reconstruit.
- Générer la documentation : écarté au niveau produit.
- Déplacer le placement et les clés Fluent dans la table : mêle la mise en page à la
  configuration, sans gain de sûreté.

## Migration et risques

- `spec` retourne `Option` pendant la migration, avec `_ => None` ; l'ancien code sert de
  repli. La dernière tâche retire les deux, et le `match` devient exhaustif.
- Risque principal : un message, une borne ou un écrêtage qui change. Avant de migrer, un
  test fixe pour chaque option le résultat d'une valeur refusée ou hors bornes.
- Aucun fichier utilisateur ne change.

## Tests

- `parse_root`, listes de tables, fichiers : les tests existants de lecture et d'édition
  suffisent, complétés par un test direct de chaque fonction commune.
- `src/config/options/tests.rs` :
  - chemins uniques, et lus par le lecteur ;
  - chaque option a sa ligne dans les cinq `docs/*/configuration.md`, avec la même valeur
    par défaut ; les trois cellules en texte libre sont des exceptions nommées.

## Documentation

`docs/dev/architecture.md` (section **Modules**) pour `config/options.rs`. Pas de
changement dans `docs/<lang>/`. Changeset `--type none` à chaque tâche.

## Découpage en tâches d'implémentation

- [#586](https://github.com/marmotz/graphene-term/issues/586) : lecture de la racine TOML en un seul endroit.
- [#587](https://github.com/marmotz/graphene-term/issues/587) : lecture commune des listes de tables.
- [#588](https://github.com/marmotz/graphene-term/issues/588) : création et renommage communs des fichiers de profils et de dispositions.
- [#589](https://github.com/marmotz/graphene-term/issues/589) : tests de référence des options et de leurs défauts documentés (après #586 et #587).
- [#590](https://github.com/marmotz/graphene-term/issues/590) : table des options, premières sections (après #589).
- [#591](https://github.com/marmotz/graphene-term/issues/591) : toutes les options simples dans la table (après #590).
