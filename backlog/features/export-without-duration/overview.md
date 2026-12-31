# Export sans la durée des commandes

**Statut** : terminée, voir [technical.md](technical.md)

## Contexte

L'export de blocs (Markdown, HTML, texte ANSI, image PNG) indique sous chaque commande son
statut et sa durée d'exécution. La durée n'est jamais utile dans un export.

## Objectif

Les blocs exportés ne contiennent plus la durée des commandes.

## Décisions actées

- La durée est retirée de l'export, sans réglage pour la réafficher.
- Le statut (succès, échec et code de sortie) est retiré aussi : un bloc exporté ne contient
  que la commande et sa sortie (décision du 2026-12-31, à la place de le garder). L'image PNG
  garde la barre de couleur du statut.
