# Chemins de fichiers cliquables

**Statut** : en discussion

## Contexte

Les sorties de compilateurs, de linters, de tests et de `grep -n` affichent des chemins sous la forme `fichier:ligne` ou `fichier:ligne:colonne`. Graphene rend cliquables les liens OSC 8 et les URL détectées, mais pas ces chemins. iTerm2 (semantic history) et Kitty (hints) les ouvrent dans l'éditeur, à la bonne ligne.

## Objectif

Ouvrir un chemin de fichier affiché dans une sortie, à la bonne ligne quand elle est donnée, d'un clic, dans l'éditeur choisi par l'utilisateur. Les chemins relatifs sont résolus depuis le répertoire de la commande qui les a affichés.

## Décisions actées

<À remplir au fil de la discussion.>

## Liens

- [Hints / quick select](../hints-quick-select/overview.md) : les mêmes chemins peuvent être une cible des hints au clavier.
