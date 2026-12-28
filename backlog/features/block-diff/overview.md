# Comparer deux blocs

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Pour savoir ce qui a changé entre deux exécutions (tests, `terraform plan`, liste de
paquets), il faut enregistrer les deux sorties dans des fichiers et lancer `diff`.

## Objectif

Voir la différence entre deux sorties en deux gestes.

## Décisions actées

### Choisir les blocs

- « Comparer les sorties » avec deux blocs sélectionnés, dans le menu et la palette.
- « Comparer à l'exécution précédente » avec un seul : même texte de commande, même
  dossier et même hôte, dans le même panneau.
- « Marquer pour comparaison » sur un bloc, puis « Comparer avec le bloc marqué » sur un
  autre, y compris dans un autre panneau ou onglet.
- Les exécutions de sessions passées se comparent de deux façons : « Marquer » et
  « Comparer avec le bloc marqué » dans la fenêtre d'historique, et « Comparer à
  l'exécution précédente » qui cherche dans l'historique quand le panneau n'en a pas.
- La marque désigne le bloc : elle disparaît avec lui (panneau fermé, bloc évincé).
- Seuls les blocs terminés se comparent.

### Onglet de comparaison

- Un onglet dédié, un par paire : redemander la même paire revient à l'onglet existant.
- Vue unifiée ou côte à côte, avec une bascule. Le dernier choix est mémorisé.
- Lignes ajoutées, retirées et modifiées ; les zones identiques sont repliées.
- Surlignage des caractères modifiés à l'intérieur d'une ligne.
- Navigation d'un écart à l'autre, avec un compteur d'ajouts et de retraits.
- Copie au format diff unifié.
- Inversion des deux côtés.
- Seules les couleurs du diff sont affichées, pas celles de la sortie.
- Les onglets de comparaison ne reviennent pas à la reprise d'une fenêtre.

### Bruit

- Un interrupteur « Ignorer dates, durées, identifiants », avec une détection intégrée.
- Désactivé la première fois, puis le dernier choix est mémorisé.

## Dépend de

[block-history](../block-history/overview.md) : la comparaison avec les sessions passées.
block-diff se fait après.
