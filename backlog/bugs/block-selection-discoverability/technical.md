# Sélection de blocs visible : conception technique

Décisions produit : [overview.md](overview.md).

## Existant

- Modèle : `BlockSelection` ([block_selection.rs](../../../src/timeline/block_selection.rs))
  sait sélectionner seul, étendre (`Shift`) et basculer (`Ctrl`). Il reste la seule source
  de vérité.
- Unique entrée à la souris : `Hit::Margin`, traité par `Pane::margin_press`
  (`src/terminal/pane.rs:1497`). La zone cliquable couvre déjà tout ce qui est à gauche de
  la grille (padding, marge, padding de carte), soit plus que la barre dessinée.
- Le texte de l'en-tête est une ligne `RowSource::Bar` : un appui y démarre aujourd'hui une
  sélection de texte (`Pane::left_press`, `pane.rs:2006`).
- Le menu du clic droit et celui du bouton d'en-tête partagent `block_entries`
  (`src/renderer/chrome/context_menu.rs:526`).
- L'en-tête n'existe que si `BlocksConfig::has_bar` (`src/config/values.rs`).

## Conception

### Clics

- Nouvelle méthode commune à la marge et à l'en-tête, extraite de `margin_press`.
- Sur une ligne `RowSource::Bar` (hors boutons), l'appui est mémorisé et le bloc est
  sélectionné **au relâchement sans glissement** (même principe que `Drag::BroadcastClick`).
  Au-delà du seuil de glissement, la sélection de texte démarre comme aujourd'hui.
- `broadcast_press` (`src/app/pointer.rs`) ignore les lignes `RowSource::Bar` : sur un
  en-tête, `Ctrl` + clic bascule le bloc, pas la diffusion.
- La marge est inchangée.

### Case à cocher

- Nouveau `Hit::Checkbox { row, block }` dans `src/terminal/layout.rs`.
- Avec en-tête : 3 colonnes réservées en permanence à droite des boutons, avant le chevron (comme
  `HeaderBar::button_columns`, `src/renderer/frame.rs`), pour que rien ne bouge au survol.
  Elles sont abandonnées si elles ne tiennent pas à côté du code de sortie.
- Sans en-tête : dessinée seulement quand une sélection existe, à la fin de la première
  ligne de la carte, par-dessus la grille, sans boutons ni menu.
- Visible au survol de la carte, et sur toutes les cartes dès qu'un bloc est sélectionné.
- Un clic bascule le bloc ; `Shift` + clic étend depuis l'ancre.
- Pas de case sur le bloc au prompt ni en écran alternatif.

### Barre d'état

- Au survol de la marge : barre élargie (dessinée aussi sur les cartes neutres, qui n'en
  ont pas), curseur main et infobulle (`src/app/hover.rs`, `src/renderer/scene.rs`).
- La zone cliquable ne change pas : l'élargir obligerait à réduire la grille.

### Barre de sélection

- Nouveau module `src/renderer/chrome/selection_bar.rs` (famille à mettre à jour dans
  `docs/dev/architecture/modules.md`), flottante en bas du panneau, sans reflux.
- « N blocs sélectionnés », **Copier** (texte de la sélection), **Exporter**
  (`open_export(BlockTarget::Selection)`, désactivé sans bloc exportable), **Annuler**.
- Ses appuis sont pris avant ceux du terminal et ne sont jamais transmis à l'application.

### Menus et palette

- `block_entries` : « Sélectionner le bloc » (l'ajoute à la sélection ; « Désélectionner le
  bloc » s'il y est déjà), « Sélectionner jusqu'ici » (depuis l'ancre, désactivé sans
  ancre), « Tout désélectionner » (si une sélection existe).
- Nouvelles actions `select_all_blocks` et `clear_block_selection` (`src/input/mod.rs`),
  sans raccourci par défaut, dans la palette (`PaneContext`), l'aide et l'i18n.
- « Tout sélectionner » prend les blocs terminés et la commande en cours.

## Alternatives écartées

- Case dans la marge : trop étroite (une demi-cellule de marge).
- Case à gauche du texte de l'en-tête : décale le code de sortie et la durée.
- Insérer un en-tête pendant la sélection quand il est désactivé : le contenu sauterait.
- Sélection à l'appui sur l'en-tête : supprimerait la sélection de texte qui y commence.

## Conséquences

- L'en-tête perd 3 colonnes à droite : l'heure de début puis la durée disparaissent un peu
  plus tôt dans les panneaux étroits.
- Sans en-tête, la case masque jusqu'à 3 cellules de la première ligne pendant la sélection.
- Aucune clé de configuration nouvelle.
- Documentation : `command-blocks.md` (sélection) et `keybindings.md` (actions) dans les
  5 langues ; changeset `change`.

## Tests

- `timeline/block_selection` : tout sélectionner.
- `terminal/layout` : `Hit::Checkbox`, avec et sans en-tête, panneau étroit.
- `terminal/pane` : clic et glissement sur l'en-tête.
- `renderer` : case et barre de sélection (formes dessinées).
- `context_menu`, `command_palette` : nouvelles entrées et leurs états.

## Découpage en tâches d'implémentation

- [#810](https://github.com/marmotz/graphene-term/issues/810) : Sélection par clic sur l'en-tête
- [#811](https://github.com/marmotz/graphene-term/issues/811) : Surbrillance de la barre d'état
- [#812](https://github.com/marmotz/graphene-term/issues/812) : Menu contextuel et palette
- [#813](https://github.com/marmotz/graphene-term/issues/813) : Cases à cocher (dépend de #810)
- [#814](https://github.com/marmotz/graphene-term/issues/814) : Barre de sélection
