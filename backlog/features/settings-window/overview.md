# Fenêtre de réglages indépendante

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Les réglages s'affichent dans la fenêtre du terminal et la recouvrent. Pour juger l'effet
d'un changement, il faut quitter les réglages puis y revenir.

## Objectif

Régler le terminal en voyant le résultat en temps réel, avec les réglages placés à côté de
la fenêtre ou sur un autre écran.

## Décisions actées

- Tous les réglages passent dans une fenêtre indépendante, déplaçable en dehors de la
  fenêtre du terminal.
- La fenêtre remplace l'onglet Réglages actuel, qui disparaît.
- Une seule fenêtre de réglages pour toute l'application ; rouvrir les réglages la remet
  au premier plan.
- La fenêtre rouvre à sa dernière taille et à sa dernière position. Sous Wayland, où une
  application ne place en général pas ses fenêtres, seule la taille est garantie.
- Elle se ferme avec la dernière fenêtre de terminal.
- Chaque modification s'applique en direct au terminal, visible pendant que la fenêtre de
  réglages reste ouverte.

## Abandonné

Le terminal factice d'aperçu prévu dans
[settings-preview-and-reset](../settings-preview-and-reset/overview.md)
([#667](https://github.com/marmotz/graphene-term/issues/667)) : le terminal réel, visible à
côté des réglages, couvre le besoin.
