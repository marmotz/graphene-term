# Enregistrement de session

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Rien n'enregistre une session pour la rejouer. Sujet séparé du
[mode présentation](../presentation-mode/overview.md).

## Objectif

Enregistrer son terminal sans préparation, pour partager une démo.

## Décisions actées

- Enregistrement lancé volontairement, par la palette ou un raccourci configurable, avec le
  choix du périmètre : un panneau, un onglet ou la fenêtre. Un indicateur visible montre la
  durée. L'arrêt passe par le même chemin.
- Seule la sortie est enregistrée, jamais la saisie.
- Deux formats : asciinema (`.cast`) et GIF.
- Le rejeu d'un onglet montre ses panneaux côte à côte avec leurs séparateurs ; celui d'une
  fenêtre ajoute la barre d'onglets et suit les changements d'onglet. Un seul fichier.
- Le GIF reprend la police, le thème et les couleurs de Graphene, sans les effets visuels.
- L'interface de Graphene (palette, assistant, dialogues, toasts) est visible dans le GIF
  d'une fenêtre ; la fenêtre de réglages, séparée, ne l'est pas. Le `.cast` ne contient que le texte du terminal.
- Un panneau ou un onglet enregistré reste suivi quand il n'est plus affiché.
- La fermeture de la cible arrête l'enregistrement et ouvre l'export ; fermer la fenêtre de
  Graphene demande d'abord confirmation.
- Un panneau privé garde sa place, vide, avec la mention « privé ».
- À l'arrêt, une fenêtre d'export : aperçu rejouable, rognage du début et de la fin,
  raccourcissement des pauses, masquage des secrets, choix du format.
- Secrets du terminal : masqués à l'export. Secrets affichés par l'interface : masqués au
  dessin, à l'écran aussi, pendant l'enregistrement d'une fenêtre.

## Dépend de

- [redacted-export](../redacted-export/overview.md) : détection et masquage des secrets.
- [presentation-mode](../presentation-mode/overview.md) : masquage des secrets à l'écran
  ([#743](https://github.com/marmotz/graphene-term/issues/743)).
