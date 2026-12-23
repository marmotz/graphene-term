# Impossible de se déplacer dans le texte saisi dans la palette

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Dans la palette, quand du texte est saisi, `Ctrl+A`, `PageUp` et les flèches ne
permettent pas de se déplacer dans ce texte ni de le sélectionner. Pour corriger une
faute de frappe, il faut effacer caractère par caractère jusqu'à l'erreur.

## Objectif

Pouvoir se déplacer dans le texte saisi dans la palette et le sélectionner, pour le
corriger sans avoir à tout effacer depuis la fin.

## Décisions actées

- Le correctif couvre la palette de commandes, la boîte de nommage (onglet, signet), la
  barre de recherche et les valeurs d'un snippet, qui se comportent de la même façon.
- Ces champs sont des éditeurs complets sur une ligne : curseur, `←`/`→`, `Home`/`End`,
  `Backspace`, `Delete`, `Ctrl+Backspace`, `Ctrl+Delete`, `Ctrl+A`.
- Sélection partielle (`Shift` avec les touches de déplacement) et déplacement par mot
  (`Ctrl+←`/`→`).
- Copier, couper, coller : `Ctrl+C`/`X`/`V` et les raccourcis configurés de copie et de
  collage.
- `PageUp` et `PageDown` placent le curseur au début et à la fin du texte, comme `Home`
  et `End`. Dans la palette, `↑`/`↓` continuent de parcourir la liste.
- Un clic place le curseur. Pas de sélection à la souris.
