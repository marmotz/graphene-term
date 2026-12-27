# Aperçu et valeurs par défaut dans les réglages

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

- Changer de thème ou de police se juge en quittant l'onglet Réglages.
- Une aide indique parfois la valeur par défaut, mais rien ne la rétablit d'un clic, et
  rien ne montre ce qui a été modifié.

## Objectif

Essayer un réglage sans risque et revenir en arrière facilement.

## Décisions actées

- Aperçu : un terminal factice à contenu fixe (invite, couleurs ANSI, sélection,
  curseur), visible dans les réglages de thème, de police et de curseur.
- Un réglage est « modifié » quand sa valeur diffère du défaut. Une clé écrite avec la
  valeur par défaut n'est pas marquée.
- Sur chaque réglage modifié : une marque et un bouton « Rétablir la valeur par défaut ».
- Rétablir retire la clé du fichier : le réglage suit les défauts des versions suivantes.
- La même action existe pour une section entière, avec une confirmation.
- La recherche des réglages propose un filtre « Modifiés seulement ».
- Périmètre : les options simples (booléens, nombres, textes, choix). Les listes et
  tableaux (règles d'ouverture, déclencheurs, motifs, hôtes SSH) sont exclus. Les
  raccourcis gardent leur bouton « Restaurer ».

## Dépend de

[config-option-table](../config-option-table/overview.md) : la marque « modifié » et le
rétablissement lisent sa table, sans seconde liste de valeurs par défaut.
