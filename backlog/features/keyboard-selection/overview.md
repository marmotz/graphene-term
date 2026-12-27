# Sélection au clavier

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Le texte affiché ne se sélectionne librement qu'à la souris. Au clavier, il y a l'éditeur
de saisie au prompt, les hints pour des motifs connus et la copie d'un bloc entier, mais
rien pour prendre un passage quelconque.

## Objectif

Copier n'importe quel passage de l'historique sans la souris.

## Décisions actées

### Mode copie

- `Ctrl+Shift+Y` ouvre le mode copie.
- Le curseur démarre sur la dernière ligne visible, ou sur le bloc sélectionné s'il y en
  a un.
- L'écran est figé comme en mode hints : le programme continue, la sortie apparaît en
  quittant.
- Copier ferme le mode et ramène au prompt, en bas de l'écran. `Échap` le ferme sans
  copier.

### Déplacements et sélection

- Flèches et touches de vi, avec les déplacements par caractère, mot, ligne et page.
- Sélection par caractères, lignes ou rectangle.
- Le curseur et la sélection restent dans un bloc. Une touche de saut mène à la commande
  précédente ou suivante.

### Aussi dans la première version

- La recherche dans l'historique place le curseur sur le résultat.
- Les touches du mode se changent dans `keybindings.toml`.

### Hors des blocs

- Sans intégration du shell, le curseur parcourt tout l'historique.
- Dans un programme en plein écran, le mode couvre l'écran visible seul.
