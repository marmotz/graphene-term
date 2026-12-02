# Publish the AUR package on every release

**Statut** : en discussion

## Contexte

Le dépôt contient déjà de quoi construire un paquet Arch (`packaging/aur/`,
`scripts/build-arch-package.sh`, testé par `tests/arch_package_script.rs`), mais la
publication sur l'AUR n'est pas automatisée : le job correspondant de
`.github/workflows/release.yml` est entièrement commenté. Les utilisateurs d'Arch
Linux dépendent donc d'une mise à jour manuelle du paquet AUR après chaque release.

## Objectif

À chaque release publiée, mettre à jour automatiquement le paquet AUR de Graphene
(PKGBUILD et `.SRCINFO`) avec la nouvelle version et ses sommes de contrôle, sans
intervention manuelle.

## Décisions actées

À définir.

## Ordre des features

Le bug
[`release-workflow-commented-aur-block`](../../bugs/release-workflow-commented-aur-block/overview.md)
supprime d'abord le bloc commenté, sans toucher à la génération de `dist/aur/`. Cette
feature ajoute ensuite la publication réelle et met à jour la section AUR de
`docs/dev/development.md`, que le bug laisse en l'état.
