# Message d'erreur faux quand un tableau de tables est attendu

**Statut** : terminé, voir [technical.md](technical.md)

## Contexte

Quand `links.open` ou `profiles.rules` n'a pas le bon type, l'erreur demande « a table »,
alors que le fichier attend un tableau de tables (`[[links.open]]`). Suivre le message
conduit à une autre erreur.

Le même message sert aussi pour `hints.patterns` et `trigger`.

## Objectif

Un message qui dit exactement quoi écrire.

## Décisions actées

- Quand un tableau de tables est attendu (`links.open`, `profiles.rules`,
  `hints.patterns`, `trigger`), le message le dit et cite la syntaxe :
  « `links.open` doit être une liste de tables : écrivez `[[links.open]]` ».
- Une seule syntaxe citée (`[[...]]`) ; la forme en ligne reste acceptée.
- Les messages « doit être une table » qui sont corrects (`window = 3`) ne changent pas.

Lié à [config-option-table](../../features/config-option-table/overview.md), qui regroupe
la lecture de ces tableaux.
