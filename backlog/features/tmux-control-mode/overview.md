# Intégration tmux -CC

**Statut** : en discussion

## Contexte

tmux en « control mode » (`tmux -CC`) envoie un protocole texte au lieu de dessiner son écran. iTerm2 s'en sert pour afficher les fenêtres et panes tmux comme de vrais onglets et splits natifs, avec la souris, le scrollback et la recherche natifs, tout en gardant la persistance de tmux sur le serveur distant.

Graphene ne veut pas remplacer tmux (voir `docs/dev/vision.md`) : cette intégration s'appuie dessus. Son serveur de multiplexage garde les programmes en local, tmux -CC les garderait sur une machine distante.

## Objectif

Lancer `tmux -CC` (en local ou via SSH) et voir les fenêtres tmux comme des onglets Graphene et les panes tmux comme des panes Graphene. Créer, découper, fermer ou redimensionner dans Graphene agit sur tmux, et réciproquement. Se détacher puis se rattacher retrouve la disposition.

## Décisions actées

<À remplir au fil de la discussion.>

## Liens

- [Blocs et intégration shell via SSH](../ssh-shell-integration/overview.md) : nécessaire pour avoir des blocs dans les panes tmux distants.
