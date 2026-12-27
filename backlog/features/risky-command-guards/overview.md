# Garde-fous contre les commandes risquées

**Statut** : à concevoir

## Contexte

Rien n'avertit avant une commande destructrice (`rm -rf`, `git push --force`,
`DROP TABLE`), et rien ne distingue assez un serveur de production d'une machine de test.
La diffusion envoie la saisie à tous les panneaux d'un onglet, hôtes distants compris.

## Objectif

Éviter les accidents, sans gêner ceux qui n'en veulent pas.

## Propositions (à valider)

- Un avertissement avant d'exécuter, au prompt, une commande reconnue comme destructrice,
  avec une liste modifiable.
- Un marquage « production » par profil : bandeau ou bordure bien visible, avec les règles
  de profil existantes (hôte, utilisateur, dossier).
- Une confirmation avant de diffuser une commande à plusieurs hôtes, plus stricte si l'un
  est marqué « production ».

## Questions ouvertes

- Activé par défaut, ou proposé au premier lancement ?
- Retenir `Entrée` suppose de connaître la commande tapée : limiter aux shells avec
  l'éditeur de saisie ?
