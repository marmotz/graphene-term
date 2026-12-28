# Écritures de droite à gauche

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

L'arabe et l'hébreu s'écrivent de droite à gauche. Graphene ne traite pas ce sens de
lecture dans la grille, et l'interface n'a pas de langue concernée.

## Objectif

Lire et taper correctement l'arabe et l'hébreu dans le terminal.

## Décisions actées

- Première livraison : réordonnancement de droite à gauche **et** liaison des lettres
  arabes, dans la grille.
- Actif par défaut, partout, y compris dans les applications plein écran. Un réglage
  permet de le couper.
- Direction détectée automatiquement par paragraphe : un paragraphe qui commence en
  arabe ou en hébreu s'aligne à droite.
- Modes de base de la proposition
  [BiDi in Terminal Emulators](https://terminal-wg.pages.freedesktop.org/bidi/) : un
  programme peut couper notre réordonnancement (`CSI 8 l`) et forcer la direction.
- La sélection et la copie suivent l'ordre du texte ; la surbrillance d'une ligne mixte
  peut être en plusieurs morceaux.

- Lettres arabes : une forme par case, pour garder curseur et sélection exacts.
- La ligne de saisie du prompt reste de gauche à droite ; la détection vaut pour les
  sorties.
- L'affichage des signes combinés (voyelles, accents décomposés) fait partie de la
  feature.

## Contraintes

- Coût nul ou presque pour les lignes sans texte de ce type.

## Hors périmètre

- Extensions expérimentales de la proposition : miroir des cadres, inversion des flèches.
- L'interface en arabe ou en hébreu : une feature à part.

## Risque connu

- Un éditeur ou un multiplexeur plein écran qui place lui-même les caractères, sans
  couper notre mode, peut afficher un tableau ou un panneau mélangé. Le réglage est le
  recours.
