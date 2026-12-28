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
- Dessin hors écran : `renderer::export` (`src/renderer/export.rs`), avec ses propres
  `Layers` et `Glyphs::detached` (`src/renderer/glyphs.rs:354`).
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
  L'aperçu reste.
- Sans aucun réglage modifié, la page le dit en une ligne.

## Aperçu

Sections Thème, Police et Curseur : un bloc fixe entre le titre et la zone défilante
(`View::show`).

### Contenu

`src/settings/sample.rs` : un `Term` alimenté une fois par une suite d'octets fixe (invite,
16 couleurs ANSI, gras, italique, `-> => != >=` pour les ligatures, une ligne
sélectionnée, curseur). La `Frame` vient de `Frame::capture`
(`src/renderer/frame.rs:509`) avec un `Timeline` vide. Ce texte de terminal n'est pas
traduit.

### Dessin

`src/renderer/preview.rs`, à côté de `export.rs` (les `Layers` sont privées au module) :

- garde ses `Layers` et sa texture ; les reconstruit seulement si la police, la taille,
  la palette, le curseur, sa phase, l'échelle ou la largeur changent ;
- texture `Rgba8UnormSrgb` avec `view_formats: [Rgba8Unorm]` : dessin par la vue sRGB,
  enregistrement de la vue linéaire par `egui_wgpu::Renderer::register_native_texture`,
  qui exige `Rgba8Unorm` ;
- l'identifiant de texture est alloué avant la trame egui et reste le même
  (`update_egui_texture_from_wgpu_texture` après un redimensionnement). La vue réserve le
  rectangle, puis le dessin est soumis avant la trame de la fenêtre.

La hauteur vaut le nombre de lignes du contenu, plafonnée à un tiers de la page ; au-delà
(très grande police) le contenu est coupé.

### Ce qui est montré

- Police, taille et curseur de la configuration globale, sans profil ni zoom.
- Palette : le thème édité dans la section Thème, le thème actif ailleurs ; la couleur en
  cours de choix s'applique aussi.
- Clignotement calculé sur le temps egui, avec `request_repaint_after`. Aucun effet
  visuel (shader).

## Alternatives écartées

- Aperçu en texte egui : sans ligatures ni `font.features`.
- Réutiliser un vrai panneau : contenu variable, et lié à la disposition de la fenêtre.
- Écrire la valeur par défaut au lieu de retirer la clé : écarté au niveau produit.

## Risques

- Vues sRGB et linéaire d'une même texture : à vérifier sur le backend GL.
- La première construction des `Layers` coûte la création des pipelines, à l'ouverture
  d'une des trois sections.

## Tests

- `config/edit` : les commentaires au-dessus d'une clé retirée restent.
- `settings/model` : `is_modified` et `reset` pour chaque champ, apparence, section.
- `settings/view` : marque et bouton, confirmation, filtre, sur les formes dessinées.
- `settings/sample` : contenu de la `Frame` (sélection, curseur selon la phase).
- `renderer/preview` : reconstruction seulement quand la clé de cache change.

## Documentation

Page de configuration des cinq langues (marque, rétablissement, filtre, aperçu), liste
**Features** des deux README, `docs/dev/architecture/modules.md`. Changeset `feature`.
Aucune clé de configuration nouvelle.

## Découpage en tâches d'implémentation

- [#663](https://github.com/marmotz/graphene-term/issues/663) : les commentaires au-dessus d'une clé retirée sont conservés.
- [#664](https://github.com/marmotz/graphene-term/issues/664) : marque « modifié » et rétablissement par réglage (après #591 et #663).
- [#665](https://github.com/marmotz/graphene-term/issues/665) : rétablissement d'une section (après #664).
- [#666](https://github.com/marmotz/graphene-term/issues/666) : filtre « Modifiés seulement » (après #664).
- [#667](https://github.com/marmotz/graphene-term/issues/667) : aperçu d'un terminal factice.
