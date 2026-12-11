# Amélioration des paramètres

**Statut** : terminé, voir [technical.md](technical.md)

## Contexte

La fenêtre des paramètres a grossi (16 sections). La liste des sections est difficile à
parcourir, se distingue mal de la zone de réglage, et le clavier est réparti entre deux
sections (Clavier et Raccourcis clavier).

## Objectif

Des paramètres plus lisibles, plus faciles à parcourir et à l'apparence soignée.

## Décisions actées

- Les sections « Clavier » et « Raccourcis clavier » sont fusionnées en une seule section
  « Clavier », sur une page unique : les réglages du clavier en haut, la liste des
  raccourcis et son filtre en dessous.
- Chaque section de la liste a une icône.
- La liste des sections et la zone de réglage ont des couleurs de fond distinctes.
- L'amélioration globale porte sur la mise en page des réglages : titres de section,
  groupes encadrés, alignement et espacements homogènes, explications courtes sous
  chaque réglage.
- L'effet du curseur est aussi affiché dans « Curseur », l'effet de fenêtre et sa zone
  dans « Fenêtre », chacun dans un groupe « Effets ». La section « Effets » reste
  inchangée : même réglage, affiché à deux endroits.

## Hors périmètre

- La recherche d'un réglage dans toutes les sections.
- La réorganisation des sections en catégories.
- L'indication des réglages modifiés et le retour à la valeur par défaut.

- La refonte du paramétrage des snippets, traitée par
  [snippets-settings-ui](../../bugs/snippets-settings-ui/overview.md).
