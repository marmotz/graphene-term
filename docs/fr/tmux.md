[English](../en/tmux.md) · [Español](../es/tmux.md) · [Deutsch](../de/tmux.md) · [Italiano](../it/tmux.md)

# Sessions tmux

Lancez `tmux -CC` et chaque fenêtre de la session tmux devient un onglet de Graphene, chaque
pane tmux un panneau, avec son historique, ses couleurs et la souris. La session continue
dans tmux quand vous la quittez.

- [Ouvrir une session](#ouvrir-une-session)
- [Onglets et panneaux tmux](#onglets-et-panneaux-tmux)
- [Quitter la session](#quitter-la-session)
- [Limites](#limites)

## Ouvrir une session

tmux 3.2 ou plus récent est nécessaire, sur la machine où il tourne : la vôtre, ou un hôte
joint avec `ssh`.

```bash
tmux -CC new-session -s work
```

```bash
tmux -CC attach-session -t work
```

```bash
ssh -t host tmux -CC attach-session -t work
```

Le panneau où vous tapez la commande devient le **panneau de contrôle** : il affiche une carte
avec le nom de la session, son hôte et son nombre de fenêtres. Gardez-le ouvert, c'est le lien
avec tmux. Les onglets de la session s'ouvrent après le sien.

## Onglets et panneaux tmux

- Une icône dans l'onglet distingue un onglet tmux des autres. Survolez l'onglet pour voir sa
  session et son hôte. Son titre est le nom de la fenêtre tmux.
- Chaque panneau s'ouvre avec l'historique gardé par tmux, dans la limite de
  l'[historique](configuration.md#scrollback) de Graphene.
- Tapez, collez, sélectionnez, cherchez et [diffusez](tabs-and-panes.md#diffusion) comme dans
  tout autre panneau. Un clic dans un panneau lui donne aussi le focus dans tmux.
- tmux décide des panneaux et de leurs tailles : ce qui est divisé, fermé, renommé ou zoomé
  dans tmux se voit aussitôt dans Graphene. tmux adapte ses fenêtres à celle de Graphene.
- La barre de titre d'un panneau tmux fait une ligne de haut.

## Quitter la session

- **Détacher**, sur la carte du panneau de contrôle, ferme les onglets de la session. tmux
  garde la session et ses programmes.
- Fermer le panneau de contrôle fait de même.
- **Forcer la sortie** sert quand tmux ne répond plus.

`tmux -CC attach-session` ramène les onglets, avec leur historique.

## Limites

- Divisez, fermez, renommez, déplacez, redimensionnez et zoomez un panneau ou un onglet tmux
  depuis tmux : Graphene ignore ces actions sur eux pour l'instant. Un nouvel onglet s'ouvre
  hors de tmux.
- La taille de police d'un panneau tmux est celle de la fenêtre.
- Les [blocs de commande](command-blocks.md) et l'[éditeur de saisie](input-editor.md) ne
  fonctionnent pas dans les panneaux tmux.
- `tmux -CC` lancé dans un panneau tmux est quitté aussitôt : utilisez-y `tmux` sans `-CC`.
- Les onglets tmux ne font pas partie de la session restaurée : rattachez-vous.
- Avec tmux 3.6 ou plus ancien, un programme qui attend déjà un collage quand vous vous
  attachez reçoit le texte collé comme s'il était tapé, jusqu'à ce qu'il réaffiche son invite.
