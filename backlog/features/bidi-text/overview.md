# Écritures de droite à gauche

**Statut** : à concevoir

## Contexte

L'arabe et l'hébreu s'écrivent de droite à gauche. Graphene ne traite pas ce sens de
lecture dans la grille, et l'interface n'a pas de langue concernée.

## Objectif

Lire et taper correctement l'arabe et l'hébreu dans le terminal.

## Propositions (à valider)

- Dans la grille : réordonner chaque ligne à l'affichage et lier les lettres arabes.
- Curseur, sélection et copie suivent l'ordre logique du texte.
- Les programmes qui gèrent eux-mêmes ce sens peuvent désactiver le nôtre.
- L'interface dans ces langues : plus tard, dans une feature à part.

## Questions ouvertes

- Suivre la proposition « BiDi in Terminal Emulators » déjà appliquée par VTE ?
- Coût pour les lignes sans texte de ce type : il doit rester nul ou presque.
