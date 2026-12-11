# Revoir l'UI du paramétrage des snippets

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

L'interface de paramétrage des snippets, dans la fenêtre des réglages, n'est ni claire ni
simple à utiliser. Elle reproduit l'organisation technique (dossiers, fichiers, snippets),
que l'utilisateur ne comprend pas bien.

## Objectif

Un paramétrage des snippets simple pour l'utilisateur, centré sur ses snippets et non sur
leur stockage.

## Décisions actées

- L'UI n'a pas à être fidèle à l'organisation technique des fichiers.
- L'UI montre des **catégories** contenant des **snippets** ; une catégorie est un dossier.
- Les fichiers ne sont pas visibles : un snippet créé dans l'UI a son propre fichier.
- Un fichier à plusieurs snippets reste pris en charge, pour ceux qui écrivent et
  distribuent des snippets.
- Les emplacements (global, projet, dossiers ajoutés) sont choisis par un **sélecteur en
  haut** : un seul est affiché à la fois.
- Les catégories peuvent contenir des **sous-catégories** (dossiers imbriqués).
- Le formulaire d'un snippet présente le nom, la catégorie, la commande, la description et
  les paramètres ; étiquettes, auteur, URL et e-mail sont dans des options avancées
  repliées.
- La catégorie de **n'importe quel snippet** se change depuis le formulaire, y compris
  pour un snippet issu d'un fichier multiple : il est alors déplacé dans un autre fichier.
- La réorganisation reste **à l'intérieur de l'emplacement** du snippet : on le déplace
  entre ses catégories et sous-catégories, jamais vers un autre emplacement (par exemple
  du dossier global vers un `.graphene/snippets/` de projet, ou l'inverse).
- Une **catégorie entière** peut aussi être déplacée dans une autre, dans le même
  emplacement.
- Un nom de snippet est **unique dans son emplacement**, quelle que soit la catégorie.
- Un **champ de recherche** filtre les snippets de l'emplacement affiché.
