# Ctrl+A au prompt sélectionne plus que la commande saisie

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Au prompt du shell, une commande étant saisie, `Ctrl+A` sélectionne aussi le texte du
prompt, pas seulement la commande. C'est aujourd'hui une limite documentée de l'éditeur
de saisie. `Home` puis `Shift+End` donne en revanche le résultat attendu.

## Objectif

Au prompt, `Ctrl+A` sélectionne uniquement la commande saisie, sans le texte du prompt.

## Décisions actées

- `Ctrl+A` se comporte comme « aller au début de la commande, puis étendre la sélection
  jusqu'à la fin » : le résultat de `Home` puis `Shift+End`.
- Pour une commande sur plusieurs lignes, toute la commande est sélectionnée, du début
  de la première ligne à la fin de la dernière.
- Les invites de continuation (par exemple `>` devant la deuxième ligne) sont exclues de
  la sélection et de la copie.
- À une invite `>` de zsh ou bash, les lignes déjà validées ne sont plus modifiables :
  `Ctrl+A` sélectionne la seule ligne en cours.
- La correction vaut pour zsh, bash et fish.
- La limite correspondante est retirée du guide utilisateur (cinq langues).
