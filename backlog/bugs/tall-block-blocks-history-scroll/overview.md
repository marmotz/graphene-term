# Impossible de remonter aux commandes précédentes avec un bloc pleine hauteur

**Statut** : terminé — voir [technical.md](technical.md)

## Contexte

Une commande dont la sortie occupe toute la hauteur visible, ou davantage (le bloc
a alors son propre défilement), empêche de faire défiler vers les commandes
précédentes. L'utilisateur perd l'accès à son historique à l'écran.

Le problème se produit alors que la commande est terminée. À la molette, le bloc
défile jusqu'à son début, puis le défilement s'arrête sans passer à l'historique.

## Objectif

Pouvoir toujours remonter aux commandes précédentes, quelle que soit la hauteur du
bloc d'une commande.

## Décisions actées

- Quand le bloc est arrivé à son début, la molette poursuit le défilement sur les
  commandes précédentes.
- Le même enchaînement s'applique en redescendant vers le bas.
- `Shift+PageUp` / `Shift+PageDown` sur le bloc sélectionné suivent la même règle.
