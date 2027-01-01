# Réorganiser le menu du clic droit

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Le menu du clic droit d'un panneau a grossi au fil des fonctionnalités et n'a pas
d'organisation lisible. Il peut dépasser vingt entrées au même niveau : vue structurée,
bloc, sélection de blocs, assistant, copier-coller, panneaux, onglets, puis application.

- Copier et Coller, les actions les plus fréquentes, sont au milieu du menu, sous les
  actions de bloc.
- Des actions sans rapport avec l'endroit cliqué (réglages, thèmes, quitter) l'allongent.

## Objectif

Un menu court, où les actions fréquentes se trouvent immédiatement et où le reste est
groupé de façon prévisible.

## Décisions actées

Chaque groupe est séparé des autres par un séparateur.

### Menu d'un panneau

1. « Arrêter la surveillance », seulement quand une surveillance est active dans le
   panneau.
2. Copier, Coller.
3. Toujours : Diviser verticalement, Diviser horizontalement, Agrandir (ou réduire)
   le panneau, Fermer le panneau, Créer un déclencheur (quand il est proposé).
4. Sur un bloc seulement : Copier la commande, Copier la sortie.
5. Sur un bloc seulement : les sous-menus « Bloc » (relancer, relancer à chaque
   changement, copier la commande, copier la sortie, exporter, replier, vue structurée,
   filtre, signet, sélection), « Données » (copies et exports, en vue structurée) et
   « Assistant » (expliquer, corriger, demander).
6. Réglages, Thèmes, Quitter (et Quitter le terminal rapide quand il s'applique).

Nouvel onglet et Fermer l'onglet sortent du menu d'un panneau.

Dans le vide du panneau, s'il y a une sélection, « Assistant » et « Désélectionner tous
les blocs » prennent la place des entrées de bloc.

### Menu du bouton ⋯ d'un bloc

La partie bloc du menu d'un panneau (copies et sous-menus), sans les entrées du panneau ni
les Réglages.

### Menu d'un onglet

1. Nouvel onglet, Fermer l'onglet.
2. « Déplacer vers la fenêtre » : nouvelle fenêtre et fenêtres existantes.
3. Hors d'un groupe : « Ajouter à un groupe » (nouveau groupe et groupes existants).
   Dans un groupe : « Retirer du groupe » et « Déplacer vers le groupe » (nouveau groupe
   et groupes existants).
4. Renommer, Couleur, Icône.
5. Réglages, Thèmes, Quitter (et Quitter le terminal rapide quand il s'applique).

Le menu d'un groupe d'onglets ne change pas.

### Entrées indisponibles

Une entrée de [block-rerun](../block-rerun/overview.md) indisponible reste grisée et
explique pourquoi au survol, y compris dans un sous-menu.

## Dépend de

- [block-rerun](../block-rerun/overview.md) : à réorganiser après son intégration dans
  `develop`.
