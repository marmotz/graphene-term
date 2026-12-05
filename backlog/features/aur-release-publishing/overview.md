# Publish the AUR package on every release

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Le dépôt contient déjà de quoi construire un paquet Arch (`packaging/aur/`,
`scripts/build-arch-package.sh`, testé par `tests/arch_package_script.rs`), et chaque
release génère un PKGBUILD et un `.SRCINFO`. Rien n'est publié pour autant : aucun
paquet Graphene n'existe sur l'AUR (vérifié le 2026-12-04). Les utilisateurs d'Arch
Linux n'ont donc ni installation par `paru` ou `yay`, ni mises à jour avec leur système.

## Objectif

À chaque release publiée, mettre à jour automatiquement le paquet AUR de Graphene
(PKGBUILD et `.SRCINFO`) avec la nouvelle version et ses sommes de contrôle, sans
intervention manuelle.

## Décisions actées

- **Un seul paquet** : `graphene-term-bin`, qui installe le binaire de la release. Pas de
  paquet compilé depuis les sources (`graphene-term`) ni de paquet `-git`.
- **Publication automatique** : elle suit la publication de la release GitHub, dont le
  paquet télécharge l'archive.
- **Contrôle avant publication** : dans un environnement Arch, le paquet est construit,
  installé, et `graphene --version` est lancé. Un échec bloque la publication sur l'AUR.
- **Échec visible et relançable** : si la publication AUR échoue, la release GitHub reste
  en ligne, le workflow est en échec, et la partie AUR se relance seule.
- **Clé SSH absente** : échec explicite, jamais une étape ignorée en silence.
- **Lancement manuel** : une release déjà sortie peut être publiée sur l'AUR en donnant
  son tag, sans refaire de release. Sert à créer le paquet, à tester la clé et à rattraper
  un échec.
- **Révision du paquet** : le lancement manuel accepte un numéro de révision
  (`0.5.1-2`), pour corriger l'empaquetage sans nouvelle version de Graphene. Une
  publication automatique part toujours de la révision 1.
- **Dépendances** : les bibliothèques clavier, X11, Wayland et OpenGL deviennent
  obligatoires, pour que Graphene s'ouvre dès l'installation. Vulkan reste optionnel.
- **Licence des fichiers du paquet** : 0BSD, comme le recommande Arch. Celle de Graphene
  ne change pas.
- **Documentation** : l'installation par l'AUR est ajoutée aux README et aux guides
  d'installation (anglais et français), et la section AUR de `docs/dev/development.md`,
  qui décrit encore une étape commentée, est mise à jour.

## Prérequis manuels

Le compte AUR existe déjà. Avant la première publication, le mainteneur doit :

1. Créer une clé SSH dédiée et ajouter sa partie publique au compte AUR.
2. Enregistrer sa partie privée dans le secret `AUR_SSH_PRIVATE_KEY` du dépôt GitHub.

## Ordre des features

Aucune dépendance ouverte. Le bloc de publication commenté a déjà été retiré de
`.github/workflows/release.yml` (#321).
