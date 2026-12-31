# Export sans la durée des commandes

**Statut** : terminée, voir [technical.md](technical.md)

## Contexte

L'export de blocs (Markdown, HTML, texte ANSI, image PNG) indique sous chaque commande son
statut et sa durée d'exécution. La durée n'est jamais utile dans un export.

## Objectif

Les blocs exportés ne contiennent plus la durée des commandes.

## Décisions actées

- La durée est retirée de l'export, sans réglage pour la réafficher.
- Le statut (succès, échec et code de sortie) reste exporté.
