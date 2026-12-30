# Conception technique

Suite de [overview.md](overview.md). Implémentation après
[config-option-table](../config-option-table/technical.md).

## État actuel

- Champs et sections : `section_groups` et `section_fields`
  (`src/settings/model.rs:308`, `:445`), clé par champ `path` (`:533`).
- Modification du fichier : `Change::Set` et `Change::Remove` (`src/settings/model.rs:254`).
  `SettingsModel::edit` n'émet rien si la valeur ne change pas.
- Affichage d'un champ : `field_rows` (grille) et `switch` (interrupteurs hors grille),
  `src/settings/view/mod.rs:969`, `:1004`.
- Recherche : `search::matches` (`src/settings/search.rs:115`).
- L'onglet Réglages est dessiné par egui ; `widgets::show_widgets` précède
  `submit::submit` (`src/app/redraw.rs`, `draw`).

## Valeurs par défaut

`SettingsModel` :

- `is_modified(field)` : `spec(field).get(config) != spec(field).get(&Config::default())`.
- `reset(field) -> Vec<Change>` : `Change::Remove(path(field))`, vide si non modifié.
- `modified_fields(section)` : les champs modifiés de `section_fields`, masqués compris.

La comparaison porte sur la configuration lue : une valeur refusée retombe sur le défaut
et n'est pas marquée (l'erreur du champ reste affichée).

Apparence : `ThemeFollow` porte la marque quand `theme.light` ou `theme.dark` est présent
et son rétablissement retire les deux (comme `follow_appearance(false)`). `ThemeLight` et
`ThemeDark` n'ont pas de marque propre : retirer une seule des deux clés n'a pas de sens.

### Conserver les commentaires

`remove` (`src/config/edit/mod.rs:332`) ne garde que les commentaires d'une **table**
retirée. Ceux placés au-dessus d'une clé sont perdus avec elle. Dans un fichier issu de
`config.default.toml`, ce sont les lignes commentées des clés voisines. `remove` doit
donc reporter le préfixe de la clé retirée sur la clé suivante, ou à la fin de la table.
Ce correctif vient avant le bouton.

## Interface

- **Marque** : un point en couleur d'accent devant le libellé.
- **Bouton** : une icône de retour après le contrôle, infobulle « Rétablir la valeur par
  défaut (`<valeur>`) ». Le glyphe est ajouté à `scripts/subset-icon-font.py`.
- Les deux passent par `field_rows`, `switch` et `effect_field` ; la largeur du point est
  réservée pour que les libellés ne bougent pas.
- Après un rétablissement, `editing`, `input_errors`, `sliding` et `shader_fields` du champ
  sont vidés.
- **Section** : bouton à droite du titre, présent seulement si `modified_fields` n'est pas
  vide. Il ouvre une confirmation en place (comme la suppression d'un thème) qui nomme les
  réglages concernés. Il ne touche ni les listes, ni les fichiers de thème, ni les
  raccourcis. La section Effets partage des champs avec Curseur et Fenêtre : ils sont
  rétablis aussi.

## Filtre « Modifiés seulement »

- Une case sous le champ de recherche ; son état est gardé dans `ViewMemory`.
- Actif, `search::matches` ne retient que les champs modifiés et visibles, et ceux qui
  répondent aussi à la recherche s'il y en a une.
- Les sections sans résultat disparaissent de la barre latérale. Dans une section, seuls
  les champs modifiés sont dessinés : ni listes, ni éditeur de thème, ni raccourcis.
- Sans aucun réglage modifié, la page le dit en une ligne.

## Alternatives écartées

- Écrire la valeur par défaut au lieu de retirer la clé : écarté au niveau produit.

## Tests

- `config/edit` : les commentaires au-dessus d'une clé retirée restent.
- `settings/model` : `is_modified` et `reset` pour chaque champ, apparence, section.
- `settings/view` : marque et bouton, confirmation, filtre, sur les formes dessinées.

## Documentation

Page de configuration des cinq langues (marque, rétablissement, filtre), liste
**Features** des deux README, `docs/dev/architecture/modules.md`. Changeset `feature`.
Aucune clé de configuration nouvelle.

## Découpage en tâches d'implémentation

- [#663](https://github.com/marmotz/graphene-term/issues/663) : les commentaires au-dessus d'une clé retirée sont conservés.
- [#664](https://github.com/marmotz/graphene-term/issues/664) : marque « modifié » et rétablissement par réglage (après #591 et #663).
- [#665](https://github.com/marmotz/graphene-term/issues/665) : rétablissement d'une section (après #664).
- [#666](https://github.com/marmotz/graphene-term/issues/666) : filtre « Modifiés seulement » (après #664).
