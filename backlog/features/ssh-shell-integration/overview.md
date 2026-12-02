# Blocs et intégration shell via SSH

**Statut** : en discussion

## Contexte

L'intégration shell automatique (zsh, bash, fish) ne vaut que pour le shell lancé par Graphene. Dès qu'on lance `ssh` vers une autre machine, les commandes distantes ne forment plus de blocs : pas de statut, pas de repli, pas de copie de commande ou de sortie, pas de recherche par statut. Kitty (kitten `ssh`), WezTerm (SSH domains) et Warp gardent leur intégration shell sur l'hôte distant.

## Objectif

Retrouver les blocs de commande et l'éditeur de prompt dans une session SSH, sans avoir à installer quoi que ce soit à la main sur le serveur distant.

## Décisions actées

<À remplir au fil de la discussion.>
