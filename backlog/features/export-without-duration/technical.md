# Export sans la durée : conception technique

## Point unique de rendu

`ExportBlock::status_line` (`src/timeline/export/mod.rs:190`) compose « statut · durée ».
Tous les rendus passent par elle :

- Markdown (`src/timeline/export/markdown.rs:23`) ;
- HTML (`src/timeline/export/html.rs:48`) et ANSI (`src/timeline/export/ansi.rs:22`) ;
- texte brut joint au HTML (`Document::plain_text`, `src/timeline/export/mod.rs:119`) ;
- PNG (`export_rows`, `src/renderer/frame.rs:1059`) ;
- aperçu de la fenêtre d'export (`src/app/export/mod.rs:180`).

L'export depuis l'historique construit ses blocs avec `ExportBlock::recorded`
(`src/app/history/mod.rs:399`) et passe par les mêmes rendus.

## Changement

Dans `src/timeline/export/mod.rs` :

1. `status_line` ne rend que le statut : `Some` pour `Success` et `Failure(code)`, `None`
   pour `Unknown`. La jointure ` · ` disparaît.
2. Le champ `ExportBlock::duration` n'a plus de lecteur : le supprimer, ainsi que le
   paramètre `duration` de `recorded` et de `new`.
3. Retirer l'import de `format_duration` (`Duration` reste utilisé par `finished_block`).

Appelants à adapter :

- `src/app/history/mod.rs:402` : ne plus passer `record.duration` ;
- le commentaire de module de `src/timeline/export/markdown.rs:1` ;
- les tests qui écrivent `block.duration` ou appellent `recorded`.

`Block::duration`, l'en-tête des blocs, l'historique (stockage et liste) et
l'événement `command-finished` ne changent pas.

## Alternative écartée

Retirer la durée dans `status_line` en gardant le champ : il resterait du code mort.

## Tests

- `src/timeline/export/tests.rs:67` (`status_line_leaves_out_what_is_unknown`) : réécrire
  pour le statut seul (succès, échec avec code, inconnu sans ligne).
- `src/timeline/export/tests.rs:95`, `markdown/tests.rs:12`, `ansi/tests.rs:14`,
  `src/renderer/export/tests.rs:55` et `:101` : supprimer les remises à `None` de la durée.
- Appels de `recorded` : `src/renderer/export/tests.rs:188`,
  `src/timeline/export/tests.rs:115` et `:120`.

## Documentation

- `docs/{en,fr,es,de,it}/command-blocks.md`, section sur l'export des blocs : retirer la
  durée du contenu d'un bloc exporté.
- `docs/dev/architecture/modules.md:688` : retirer « duration » de `Document::capture`.
- Changeset de type `change`.
- Ni `README`, ni `site/`, ni réglage.

## Découpage en tâches d'implémentation

Pas encore créées.
