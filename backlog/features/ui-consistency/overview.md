# Interface cohérente et palette plus lisible

**Statut** : à concevoir

## Contexte

- Deux systèmes d'interface cohabitent : egui (réglages, aide, assistant) et un rendu
  maison (palette, menus, dialogues). Les champs de texte et les styles existent en double.
- La palette et l'aide n'utilisent pas la même police d'interface.
- La palette recouvre l'aide sans assombrir le fond : les deux se confondent.
- La palette est une longue liste de texte, sans icône ni groupe.
- Trois mises en page proches sont calculées à part (`snippet_popup.rs:236`,
  `command_palette.rs:1021`, `name_box.rs:151`).
- Dans les réglages, le champ de texte avec renommage est en double
  (`settings/view/{layouts,profiles}.rs`) et le formulaire de l'assistant tient en une
  fonction de 235 lignes (`settings/view/assistant.rs:238`).

## Objectif

Une seule apparence, et une seule façon d'écrire chaque composant.

## Propositions (à valider)

- Écrire dans `docs/dev/decisions.md` quel système sert à quoi, puis migrer peu à peu.
- Une même police d'interface partout.
- Une boîte modale commune, avec un fond assombri.
- Dans la palette : une icône par action et des groupes (onglets, panneaux, blocs,
  snippets, profils).
- Des composants partagés dans les réglages : champ de texte, renommage, sous-formulaires.

## Questions ouvertes

- egui à terme pour toute l'interface, ou une frontière stable entre les deux ?
