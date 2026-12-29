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
joint avec `ssh`. Avec une version plus ancienne, Graphene quitte aussitôt le mode de contrôle, et
un encart en bas à droite des panneaux en donne la raison jusqu'à ce que vous cliquiez dessus.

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
- Divisez, fermez, déplacez, redimensionnez, zoomez, égalisez et renommez avec les
  [raccourcis et gestes habituels](tabs-and-panes.md) : Graphene le demande à tmux. Un nouvel
  onglet ouvert depuis un onglet tmux est une nouvelle fenêtre de la session. Ce qui change dans
  tmux se voit aussi aussitôt dans Graphene.
- Fermer un panneau ou un onglet tmux **arrête ses programmes**, après confirmation quand l'un
  d'eux tourne. Pour les laisser tourner, [quittez plutôt la session](#quitter-la-session).
- Glisser un panneau le déplace dans sa session : sur un autre panneau, sur un autre onglet de la
  session, ou sur `+` pour lui donner sa propre fenêtre. L'ordre des onglets n'est que celui de
  Graphene.
- Un nom laissé vide redevient le nom automatique de tmux.
- Changer la taille de police d'un panneau tmux la change pour toute la session, et tmux adapte
  ses fenêtres à la place disponible.
- La barre de titre d'un panneau tmux fait une ligne de haut.

## Quitter la session

- **Détacher**, sur la carte du panneau de contrôle, ferme les onglets de la session. tmux
  garde la session et ses programmes.
- Fermer le panneau de contrôle, ou la fenêtre avec **Tout arrêter**, fait de même.
- **Forcer la sortie** sert quand tmux ne répond plus, après une connexion `ssh` perdue par
  exemple.

`tmux -CC attach-session` ramène les onglets, avec leur historique.

Inutile de la taper quand le panneau de contrôle continue
[en arrière-plan](tabs-and-panes.md#fermeture-et-confirmation) : après un plantage, une fenêtre
fermée avec **Garder en arrière-plan** ou une mise à jour de Graphene, les onglets de la session
reviennent d'eux-mêmes, tels que tmux les a alors, avec la taille de police qu'ils avaient.

## Limites

- Un panneau ne passe pas d'une session à une autre, ni de tmux aux autres onglets ou
  l'inverse.
- Un nouvel onglet ouvert avec un profil ou une disposition, et les panneaux ouverts avec
  [`graphene ctl`](remote-control.md), sont hors de tmux. Un onglet tmux ne se divise pas avec un
  profil, et `graphene ctl` ne voit pas les onglets tmux.
- **Égaliser les panneaux** égalise le panneau actif et ses voisins directs, pas tout l'onglet.
- Les [blocs de commande](command-blocks.md) et l'[éditeur de saisie](input-editor.md) ne
  fonctionnent pas dans les panneaux tmux.
- `tmux -CC` lancé dans un panneau tmux est quitté aussitôt : utilisez-y `tmux` sans `-CC`.
- Une fois les programmes de la fenêtre arrêtés, une [session restaurée](configuration.md#window)
  ouvre un shell à la place du panneau de contrôle : rattachez-vous.
- Dans quelques dispositions imbriquées, tmux n'a pas de commande pour déplacer une bordure
  donnée : elle reste où elle est. Déplacez une autre bordure de la fenêtre, ou changez la
  disposition.
- Un panneau qui écrit plus vite que Graphene ne lit, avec plus de 10 secondes de retard, saute à
  ce qu'il affiche maintenant et à l'historique gardé par tmux.
- [`graphene ctl`](remote-control.md) ne tape rien dans un panneau de contrôle : utilisez
  `tmux send-keys`.
- Avec tmux 3.6 ou plus ancien, un programme qui attend déjà un collage quand vous vous
  attachez reçoit le texte collé comme s'il était tapé, jusqu'à ce qu'il réaffiche son invite.
