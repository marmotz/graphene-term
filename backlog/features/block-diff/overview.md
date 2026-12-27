# Comparer deux blocs

**Statut** : à concevoir

## Contexte

Pour savoir ce qui a changé entre deux exécutions (tests, `terraform plan`, liste de
paquets), il faut enregistrer les deux sorties dans des fichiers et lancer `diff`.

## Objectif

Voir la différence entre deux sorties en deux gestes.

## Propositions (à valider)

- Avec deux blocs sélectionnés : « Comparer les sorties », dans le menu et la palette.
- Avec un seul : « Comparer à l'exécution précédente » de la même commande.
- Une vue des lignes ajoutées, retirées et modifiées, les zones identiques repliées.
- Une option pour ignorer ce qui change toujours : dates, durées, identifiants.

Avec [block-history](../block-history/overview.md), la comparaison pourrait remonter aux
sessions passées.

## Questions ouvertes

- Où l'afficher : à la place d'un bloc, dans un panneau ou dans une fenêtre ?
