# Raccourcis modaux et enchaînés

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Les raccourcis de Graphene sont des combinaisons simples (`Ctrl+Shift+...`). Ghostty 1.3 (key tables, raccourcis enchaînés) et WezTerm (key tables, leader) permettent des séquences et des modes, à la manière de tmux ou de vim. Les combinaisons libres se font rares à mesure que les actions s'ajoutent.

## Objectif

- **Raccourcis enchaînés** : une séquence de touches déclenche une action (`Ctrl+A` puis `V` pour découper verticalement).
- **Modes** : une touche active un mode où d'autres touches prennent un autre sens (un mode « resize » où les flèches redimensionnent le pane), jusqu'à `Esc` ou une action de sortie.

L'état en cours (séquence entamée, mode actif) est visible à l'écran.

## Décisions actées

### Périmètre

- La v1 livre les **raccourcis enchaînés et les modes** ensemble : une séquence peut aboutir à une action ou faire entrer dans un mode.
- **Opt-in** : aucun préfixe ni séquence par défaut (aucune touche n'est retirée au shell).
- **Modes intégrés**, prêts à l'emploi, que l'utilisateur lie à une touche ou une séquence de son choix :
  - **Resize** : redimensionner le pane actif.
  - **Panes** : déplacer le focus, découper, fermer, zoomer.
  - **Onglets** : naviguer, créer, fermer, déplacer.
  - **Défilement** : parcourir l'historique et les blocs.
- **Modes libres** : l'utilisateur crée ses propres modes (un nom, des touches associées à des actions), et peut modifier les touches des modes intégrés.

### Comportement

- **Délai** : une séquence entamée est abandonnée après un délai réglable (0 = jamais). `Esc` annule toujours.
- **Touche inconnue** : avalée, jamais transmise au programme. Dans une séquence, elle annule la séquence ; dans un mode, elle est ignorée et le mode reste actif.
- **Sortie d'un mode** : par défaut le mode reste actif après une action (répéter un resize) ; une liaison peut être marquée « sortir après ». `Esc` sort toujours.
- **Portée** : un mode est lié à la fenêtre, pas au pane ; il reste actif quand le focus change de pane.

### Affichage

- Un **badge** discret montre le mode actif ou les touches déjà tapées.
- Après un court instant, une **aide des touches** liste les suites possibles et leur action.

### Configuration et intégration

- Séquences et modes se configurent dans `keybindings.toml` **et** dans la section **Raccourcis** de l'onglet paramètres (saisie d'une séquence, gestion des modes).
- Une touche ne peut pas être à la fois un raccourci simple et le début d'une séquence : la séquence est refusée tant que le raccourci simple existe.
- Une action `exit_mode` permet de lier une touche de sortie, en plus d'`Esc`.
- La **palette de commandes** propose « Entrer dans le mode X » et affiche les séquences comme raccourci des actions.

## Liens

- [Hints / quick select](../hints-quick-select/overview.md) : le mode hints peut être un mode parmi d'autres.
