# Blocs avec les marques standard OSC 133 et OSC 7

**Statut** : à concevoir

## Contexte

Les blocs demandent l'intégration de Graphene (zsh, bash, fish). Avec nushell,
`docker exec`, `sudo -i` ou un shell lancé à la main, il n'y a ni blocs ni dossier courant.
Beaucoup de shells savent pourtant émettre OSC 133 (début et fin d'une commande) et OSC 7
(dossier).

`docs/dev/decisions.md` (« One terminal per block ») écarte ces marques volontairement :
les thèmes de prompt les réécrivent, ce qui cassait les blocs.

## Objectif

Avoir des blocs, même réduits, là où l'intégration ne s'installe pas.

## Propositions (à valider)

- Ne lire ces marques que si l'intégration de Graphene n'est pas active dans le shell.
- Les traiter comme non authentifiées : elles découpent la sortie en blocs, rien de plus.
- Le dossier reçu par OSC 7 n'est pris en compte que s'il nomme cette machine.
- Documenter la configuration de nushell et des shells dans un conteneur.

## Questions ouvertes

- Comment éviter le problème d'origine avec powerlevel10k et les thèmes proches ?
- Vaut-il mieux étendre l'intégration existante à `sudo` et `docker exec`, comme pour
  `ssh` ?
