# Gestion des fenêtres et des onglets

**Statut** : terminé — voir [technical.md](technical.md)

## Contexte

Quatre gestes courants manquent :

- ouvrir une nouvelle fenêtre par un raccourci ou la palette (possible aujourd'hui en
  relançant `graphene` ou par `graphene ctl`) ;
- passer en plein écran ;
- déplacer un onglet vers une autre fenêtre ;
- rouvrir un onglet ou un panneau fermé par erreur.

## Objectif

Retrouver les gestes habituels d'un terminal ou d'un navigateur.

## Dépend de

[macos-shortcuts](../macos-shortcuts/overview.md), à livrer avant cette feature.

## Décisions actées

### Nouvelle fenêtre

- Action dans la palette, raccourci `Ctrl+Shift+N`.
- Elle s'ouvre dans le dossier du panneau actif.

### Plein écran

- Action dans la palette, raccourci `F11`.
- Non retrouvé au lancement suivant.

### Déplacer un onglet

- L'onglet garde ses programmes en marche.
- Le glisser hors de la fenêtre crée une nouvelle fenêtre.
- Vers une fenêtre existante : par la palette, le menu de l'onglet ou, sous X11, en lâchant
  l'onglet sur sa barre d'onglets, entre les onglets visés (un trait montre où).
- Sous X11, l'onglet sorti devient une fenêtre que le bureau déplace et ancre ; la lâcher
  sur la barre d'origine annule. Wayland et macOS : la fenêtre s'ouvre au lâcher, sans dépôt
  sur une autre fenêtre.
- Les onglets tmux et le quick terminal sont exclus du déplacement.

### Rouvrir un onglet ou un panneau fermé

- Action dans la palette, raccourci `Ctrl+Alt+U` (`Ctrl+Shift+U` est pris par la saisie Unicode d'IBus).
- Couvre les onglets et les panneaux ; un panneau revient à sa place dans son onglet
  quand c'est possible.
- Toute disparition est annulable : geste de fermeture, `exit`, `Ctrl+D`,
  `graphene ctl close`.
- Retrouve la disposition, les dossiers et le nom, avec des shells neufs : les programmes
  s'arrêtent à la fermeture, comme aujourd'hui.
- Plusieurs niveaux (les 10 dernières fermetures), propres à chaque fenêtre et oubliés à
  sa fermeture.

### Raccourcis macOS

- `Cmd+N`, `Ctrl+Cmd+F`, `Cmd+Shift+T`.

### Quick terminal

- Nouvelle fenêtre, plein écran et réouverture disponibles.
