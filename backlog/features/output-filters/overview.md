# Filtrer une sortie sans relancer la commande

**Statut** : à concevoir

## Contexte

Pour affiner une longue sortie, on relance la commande suivie de `| grep` ou `| jq`, parfois
plusieurs minutes. La vue structurée affiche déjà JSON, YAML, TOML, CSV et tableaux.

## Objectif

Affiner la sortie déjà affichée, étape par étape.

## Propositions (à valider)

- Une barre de filtre sur un bloc fini : texte ou regex, garder ou exclure, lignes autour.
- Sur une vue structurée : choisir des champs, filtrer et trier.
- Des filtres enchaînés, chacun modifiable ou retirable.
- Copier le résultat, ou la commande équivalente avec ses `grep` et `jq`.
- La sortie d'origine reste intacte.

## Questions ouvertes

- Accepter la syntaxe de `jq`, ou s'en tenir à des filtres visuels ?
- Le filtre existant de l'historique peut-il servir de base ?
