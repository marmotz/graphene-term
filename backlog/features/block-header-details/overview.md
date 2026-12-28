# Durée, code de sortie et actions sur les blocs

**Statut** : terminé — voir [technical.md](technical.md)

## Contexte

- La durée d'une commande est mesurée et figure dans les exports, mais pas à l'écran.
- Le code de sortie n'apparaît que dans la liste des signets et les exports.
- L'heure d'une commande n'est pas montrée.
- Copier la commande ou la sortie d'un bloc passe par un raccourci ou le clic droit, peu
  visibles pour un débutant.

## Objectif

Lire d'un coup d'œil ce qu'une commande a donné, et agir sans connaître les raccourcis.

## Décisions actées

### Barre d'en-tête

- Chaque bloc de commande a une ligne d'en-tête dédiée, au-dessus de la commande. Le
  prompt vide n'en a pas.
- Elle affiche la durée (à partir de 1 s), le code de sortie en cas d'échec et l'heure de
  lancement.
- L'heure s'affiche seule (14:32) pour aujourd'hui, avec la date sinon. Elle survit à la
  reprise d'une fenêtre : le shell la transmet.
- Pendant l'exécution, la durée avance comme un chrono à partir de 1 s.
- Elle regroupe aussi ce qui est aujourd'hui en haut à droite : chevron, signet et son
  nom, hôte SSH.

### Actions

- Au survol du bloc : copier la commande, copier la sortie, menu « ... » (les seules
  actions du bloc, sans celles du panneau). Ce sont des icônes avec infobulle.

### Réglages

- Un interrupteur par élément ajouté (durée, code de sortie, heure, chaque bouton).
- Si tous les éléments sont masqués, la ligne disparaît et le chevron, le signet et l'hôte
  SSH reviennent à leur place actuelle.

### Défilement

- L'en-tête épinglé d'un bloc plus haut que la fenêtre montre la barre et la commande.

## Features qui en dépendent

- [block-rerun](../block-rerun/overview.md) : il ajoutera le bouton « Relancer » à la
  barre.
- [block-history](../block-history/overview.md) : il utilise l'heure de lancement des
  commandes.
