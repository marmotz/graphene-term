# README périmé et sans image

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

- Aucune capture d'écran, alors que l'interface est le principal argument du projet :
  l'image est commentée et `docs/images/` n'existe pas.
- Le comparatif porte sur Graphene 0.5.0, la version actuelle est la 0.9.0.
- Ghostty n'est pas dans le comparatif.
- La ligne « Interface translated (en, fr) » oublie l'espagnol, l'allemand et l'italien.
- Les performances citées ont été mesurées sur la version 0.1.3.

## Objectif

Un README qui montre le produit et ne contient aucune information périmée.

## Décisions actées

- Deux captures fixes en haut de page, en thème clair et en thème sombre, affichées selon
  le thème du lecteur. Pas d'animation.
- La capture montre des onglets, deux panneaux et des blocs de commande, dont un en échec
  et un replié.
- Les captures sont produites par un script reproductible, relancé à chaque release.
- Ghostty entre dans le comparatif. Les versions et les cases des autres terminaux sont
  revérifiées, comme le demande `AGENTS.md`.
- La colonne « Graphene » ne porte plus de numéro de version.
- La ligne des langues de l'interface est corrigée.
- Les chiffres de performance sont supprimés, du README comme de
  `docs/dev/development.md`. Aucune nouvelle mesure dans ce bug.
- `README.fr.md` reçoit les mêmes changements.

- Le script est lancé par la commande locale `changeset.mjs release`. Le workflow GitHub
  de release est conservé.
