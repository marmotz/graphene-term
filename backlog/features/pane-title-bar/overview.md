# Barre de titre des panneaux plus discrète

**Statut** : terminé, voir [technical.md](technical.md)

## Contexte

La barre de titre du panneau actif, pleine à la couleur d'accent, est l'élément le plus
voyant de la fenêtre, et elle répète le titre de l'onglet et de la fenêtre quand le panneau
est seul.

## Objectif

Laisser l'attention au contenu, sans perdre le repérage du panneau actif ni les fonctions
de la barre.

## Décisions actées

- La barre reste toujours affichée, même avec un seul panneau : pas de changement de
  hauteur au découpage.
- Elle devient plus fine, avec un fond légèrement détaché de celui du terminal (teinte de
  10 % vers la couleur du texte), sans filet. Le fond de la barre d'onglets puis celui du
  terminal avec un filet ont été essayés et écartés : trop peu distincts.
- L'onglet actif de `graphene-night` est éclairci pour mieux se détacher de sa barre.
- Aucun liseré. Avec plusieurs panneaux, le panneau actif reste désigné par son cadre
  d'accent et un titre plus contrasté. Seul, il n'a aucun repère. Dans une fenêtre tmux, le
  titre contrasté et l'atténuation des autres suffisent.
- Les panneaux en diffusion (broadcast) gardent la barre pleine à la couleur dédiée, avec
  `»` et le nombre de panneaux : cet état doit rester très visible.
- Aucun nouveau réglage. L'ancien style ne reste pas disponible.
- Les fonctions de la barre (focus, zoom, fermeture, menu, déplacement) sont inchangées.
