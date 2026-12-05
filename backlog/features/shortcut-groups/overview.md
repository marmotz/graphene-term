# Raccourcis regroupés par catégorie

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

La section **Raccourcis** de l'onglet paramètres (`src/settings/view/shortcuts.rs`) affiche
tous les raccourcis dans une seule liste, avec une barre de filtre. Le nombre d'actions
grandit à chaque version et la liste devient longue à parcourir.

## Objectif

Rendre la section **Raccourcis** lisible malgré le nombre d'actions : les raccourcis sont
rangés par groupe, et chaque groupe peut être déplié ou replié.

## Décisions actées

- **Liste des groupes** : fixée au moment de l'implémentation, d'après les raccourcis
  existants à ce moment-là (d'autres features vont en ajouter d'ici là). La liste proposée
  est soumise à validation avant d'être codée.
- **État de départ** : tous les groupes sont repliés à l'ouverture de la section.
- **Filtre** : quand une recherche est saisie, les groupes qui contiennent un résultat se
  déplient d'eux-mêmes. Les groupes sans résultat restent affichés, repliés, avec (0).
- **Tout déplier / tout replier** : deux boutons, à droite de la barre de filtre, déplient
  ou replient tous les groupes d'un coup.
- **En-tête de groupe** : il affiche le nom du groupe et le nombre de raccourcis qu'il
  contient (ex. « Onglets (8) »), ou le nombre de résultats quand un filtre est actif.
- **Pas de marque de conflit** : un raccourci ne peut être lié qu'à une action ; le seul
  conflit est celui, temporaire, d'une capture (« Remplacer / Annuler »). Aucune marque
  n'est donc ajoutée sur les en-têtes.
- **Groupes partagés** : l'aide-mémoire des raccourcis de `in-app-help` reprend les mêmes
  groupes. La liste des groupes est définie une seule fois pour les deux vues.

## Ordre des features

- [`in-app-help`](../in-app-help/overview.md) : son aide-mémoire des raccourcis utilise
  les groupes définis ici. La première des deux features livrée définit la liste des
  groupes, l'autre la reprend.
