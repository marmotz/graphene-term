# Intégration tmux -CC

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

tmux en « control mode » (`tmux -CC`) envoie un protocole texte au lieu de dessiner son écran. iTerm2 s'en sert pour afficher les fenêtres et panes tmux comme de vrais onglets et splits natifs, avec la souris, le scrollback et la recherche natifs, tout en gardant la persistance de tmux sur le serveur distant.

Graphene ne veut pas remplacer tmux (voir `docs/dev/vision.md`) : cette intégration s'appuie dessus. Son serveur de multiplexage garde les programmes en local, tmux -CC les garderait sur une machine distante.

## Objectif

Lancer `tmux -CC` (en local ou via SSH) et voir les fenêtres tmux comme des onglets Graphene et les panes tmux comme des panes Graphene. Créer, découper, fermer ou redimensionner dans Graphene agit sur tmux, et réciproquement. Se détacher puis se rattacher retrouve la disposition.

## Décisions actées

### Activation

- Détection automatique : taper `tmux -CC` (ou `tmux -CC attach`), en local ou dans une session SSH, suffit. Aucun réglage, aucune commande Graphene à lancer.

### Placement

- Les fenêtres tmux deviennent des onglets ajoutés à la fenêtre Graphene courante, à côté des onglets locaux. Une icône dédiée signale les onglets tmux.
- Les panes d'une fenêtre tmux deviennent les panes de l'onglet correspondant.
- Une même fenêtre Graphene peut porter plusieurs sessions tmux -CC à la fois (par exemple deux serveurs SSH) ; l'onglet indique à quelle session il appartient.

### Pane de contrôle

- Le pane où `tmux -CC` a été lancé reste visible pendant la session et affiche son état, avec des actions : détacher, forcer la sortie.
- Fermer ce pane détache la session.

### Créer, découper, fermer

- Depuis un onglet tmux, les raccourcis habituels agissent dans tmux : nouvel onglet = nouvelle fenêtre tmux, découpe = split tmux. Depuis un onglet local, tout reste local.
- Fermer un pane ou un onglet tmux tue le pane ou la fenêtre tmux correspondant.
- Fermer la fenêtre Graphene détache la session : elle survit sur le serveur.
- Un onglet tmux ne contient que des panes de la même fenêtre tmux : impossible d'y glisser un pane local ou de sortir un pane tmux vers un onglet local.

### Historique

- À l'attachement, chaque pane récupère son écran visible et l'historique tmux dans son scrollback Graphene.

### Persistance

- Plantage, fenêtre fermée en gardant ses programmes, passage à une nouvelle version : au retour, les onglets tmux réapparaissent déjà attachés, sans retaper `tmux -CC`.

### Hors scope (v1)

- Blocs de commande et éditeur de prompt dans les panes tmux : les panes tmux sont des terminaux classiques (scrollback, recherche, sélection natifs). Les blocs viendront avec [Blocs et intégration shell via SSH](../ssh-shell-integration/overview.md).

## Ordre des features

- Indépendante pour la v1.
- Les blocs dans les panes tmux dépendent de [Blocs et intégration shell via SSH](../ssh-shell-integration/overview.md), à faire après elle.
