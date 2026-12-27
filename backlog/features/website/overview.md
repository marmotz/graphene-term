# Site web de Graphene Term

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

La présentation de Graphene repose sur le dépôt GitHub (README en anglais et français) et
sur la page des releases. Il n'existe pas de site dans les 5 langues de l'application, ni
de page qui oriente vers le bon fichier à télécharger.

## Objectif

Un site internet qui :

- met en avant les fonctionnalités de Graphene ;
- propose le téléchargement adapté au système du visiteur ;
- affiche des captures générées automatiquement au lancement de la release ;
- donne accès à la documentation déjà affichée dans Graphene ;
- existe dans les 5 langues (en, fr, es, de, it), avec un sélecteur de langue ;
- propose un thème clair et un thème sombre.

## Décisions actées

- Le site est mis à jour à chaque ajout, modification ou suppression de fonctionnalité,
  au même titre que la documentation et l'i18n (règle à inscrire dans `AGENTS.md`).
- **Version présentée** : la dernière release, pas `develop`.
- **Documentation** : disponible dans Graphene et sur le site ; `docs/<lang>/` est la
  source de vérité des deux. Le site ne publie que celle de la dernière release, sans
  les versions passées.
- **Hébergement** : GitHub Pages sur `graphene.marmotz.dev`. Le site est à la racine, les
  index des dépôts de paquets ([more-packages](../more-packages/overview.md)) dans des
  sous-répertoires.
- **Release** : un script `release.mjs` prépare la version, le changelog et les captures.
  Le commit et les étapes suivantes restent manuels.
- **Générateur** : Astro Starlight.
- **Stockage des captures** : commitées dans le dépôt.
- **Présentation des fonctionnalités** : contenu propre au site, dans les 5 langues.
- **Langues des captures** : les 5 langues. Si la capture est trop longue, captures en
  anglais seulement, affichées sur les 5 versions du site.
- **Scènes capturées**, chacune en clair et en sombre (le site affiche celle de son
  thème) :
  1. vue d'ensemble : blocs de commandes, panneaux, onglets ;
  2. vue structurée d'une sortie JSON ;
  3. palette de commandes ou recherche dans l'historique ;
  4. fenêtre de réglages avec le choix des thèmes.

## Contraintes

- Un dépôt n'a qu'un site Pages et chaque déploiement le remplace en entier : le site et
  les index de paquets sont publiés par un même déploiement (`pages.yml`, prévu par
  `more-packages`, issues #653 et #654).
