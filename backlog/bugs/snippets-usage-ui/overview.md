# Revoir l'UI de l'utilisation des snippets

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Les [snippets paramétrés](../../features/parameterized-snippets/overview.md) se
remplissent aujourd'hui dans un formulaire à part (un champ par paramètre, aperçu en bas),
loin de la commande que l'on construit. La palette complète liste les snippets mais n'a pas
d'entrée pour ouvrir la palette des snippets. Le paramétrage dans les réglages est traité à
part, dans [snippets-settings-ui](../snippets-settings-ui/overview.md).

## Objectif

Remplir un snippet directement dans sa commande, dans un seul popup, toujours de la même
manière, que l'on soit au prompt ou dans un programme.

## Décisions actées

Elles remplacent celles de la feature d'origine sur le formulaire.

### Accès

- La palette complète gagne une entrée « Insérer un snippet », qui ouvre la palette des
  snippets. Les snippets y restent aussi listés un par un.
- Un snippet sans paramètre reste inséré directement, sans popup.

### Popup

- Un seul popup, au prompt comme hors prompt, avec ou sans diffusion. Rien n'est affiché
  ni saisi dans le terminal avant la validation. Le formulaire à champs disparaît.
- Il montre la commande, remplie sur place. Les variables sont mises en avant (couleur) et
  se distinguent d'un coup d'œil du reste de la commande.
- Il reprend le thème du terminal et ses effets : effet fenêtre (quelle que soit sa
  portée) et effet de curseur sur le curseur de saisie.
- Il donne le nom du paramètre actif, son aide, sa position (2/3) et le rappel des touches.

### Saisie

- À l'ouverture, la première valeur est active, son défaut sélectionné : taper la
  remplace ; `Gauche` / `Droite` placent le curseur au début / à la fin pour la compléter.
- `Tab` va à la valeur suivante, `Shift+Tab` à la précédente, sans boucler.
- Un paramètre est obligatoire dès qu'il n'a pas de valeur par défaut. Il montre alors son
  nom en gris, remplacé à la saisie et jamais gardé dans la commande.
- Un nom répété dans la commande ne se saisit qu'une fois.
- Un clic sur une valeur la sélectionne.

### Sortie

- `Entrée` envoie la commande comme un collage, sans l'exécuter. S'il reste une valeur
  obligatoire vide, `Entrée` va sur la première d'entre elles.
- `Échap` ou un clic hors du popup ferme sans rien envoyer.
