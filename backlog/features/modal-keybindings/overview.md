# Raccourcis modaux et enchaînés

**Statut** : en discussion

## Contexte

Les raccourcis de Graphene sont des combinaisons simples (`Ctrl+Shift+...`). Ghostty 1.3 (key tables, raccourcis enchaînés) et WezTerm (key tables, leader) permettent des séquences et des modes, à la manière de tmux ou de vim. Les combinaisons libres se font rares à mesure que les actions s'ajoutent.

## Objectif

- **Raccourcis enchaînés** : une séquence de touches déclenche une action (`Ctrl+A` puis `V` pour découper verticalement).
- **Modes** : une touche active un mode où d'autres touches prennent un autre sens (un mode « resize » où les flèches redimensionnent le pane), jusqu'à `Esc` ou une action de sortie.

L'état en cours (séquence entamée, mode actif) est visible à l'écran.

## Décisions actées

<À remplir au fil de la discussion.>

## Liens

- [Hints / quick select](../hints-quick-select/overview.md) : le mode hints peut être un mode parmi d'autres.
