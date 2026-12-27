# Déclarer chaque option de configuration une seule fois

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Refactoring interne.

- Une option simple se déclare à une dizaine d'endroits, entre le lecteur de
  configuration, la fenêtre de réglages, les textes et la documentation. Un oubli est
  facile.
- Du code est dupliqué autour de la configuration : début de l'analyse TOML, lecture des
  tableaux de tables, création et renommage des fichiers de profils et de dispositions.

## Objectif

Ajouter une option en la décrivant à un seul endroit.

## Décisions actées

- Périmètre : les nettoyages du code dupliqué d'abord, en petits tickets, puis la table
  unique des options.
- La table couvre les options simples (booléens, nombres, textes, choix). Les listes et
  tableaux (règles, déclencheurs, liens) gardent leur propre code.
- La documentation et `config.default.toml` restent écrits à la main. Des tests de
  cohérence échouent si une option y manque ou si sa valeur par défaut diffère.
- Aucun effet visible : mêmes messages, mêmes réglages. Les incohérences trouvées en
  chemin deviennent des bugs séparés.
- La migration se fait section par section.

## Ordre des features

[unknown-config-keys](../unknown-config-keys/overview.md) touche les mêmes lecteurs et
est terminée : plus rien ne bloque.

[settings-preview-and-reset](../settings-preview-and-reset/overview.md) dépend de
cette table.

## Forme retenue

Table écrite à la main ; détails dans [technical.md](technical.md).
