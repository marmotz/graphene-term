# Contraste et information sans la couleur

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

- Le succès et l'échec d'un bloc ne diffèrent que par une bande verte ou rouge, la
  confusion la plus courante chez les daltoniens.
- Aucun thème intégré n'est conçu pour un fort contraste.
- Un programme peut afficher un texte presque illisible sur le fond du thème.

## Objectif

Comprendre l'écran sans distinguer les couleurs, et pouvoir augmenter le contraste.

## Décisions actées

### Blocs en échec

- La bande d'un bloc en échec est en tirets, et un symbole apparaît dans la marge.
- Deux réglages séparés, l'un pour la bande en tirets, l'autre pour le symbole. Les deux
  sont activés par défaut.
- Ils ne dépendent pas de la barre d'en-tête de
  [block-header-details](../block-header-details/overview.md), qui montre le code de sortie.

### Thèmes à fort contraste

- Deux thèmes intégrés, un clair et un sombre, sélectionnables dans la liste.
- Quand le thème suit le système et que le système demande plus de contraste, ils sont
  choisis automatiquement. Un thème choisi à la main l'emporte jusqu'au prochain
  changement d'apparence du système.

### Contraste minimal

- Il corrige à l'affichage la couleur d'un texte trop peu lisible.
- Trois niveaux : désactivé (par défaut), lisible (4,5:1), fort (7:1).

### Autres informations par la couleur

- Progression : l'erreur est en tirets, la pause a deux entailles.
- Triggers et diffusion : inchangés.
