# Changesets for release tracking

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Les notes de release sont aujourd'hui générées par `scripts/release-notes.sh` à partir
des titres de commits conventionnels depuis le tag précédent, puis publiées sur la
release GitHub. Le dépôt n'a pas de `CHANGELOG.md`, et le numéro de version est changé à
la main (commits `Bump to vX.Y.Z`).

Les notes reprennent donc des titres de commits, écrits pour les développeurs. Des
changements sans intérêt pour l'utilisateur (documentation interne, `AGENTS.md`)
apparaissent dans « Modifications », et une PR ne peut produire qu'une seule ligne.

## Objectif

Mieux suivre les nouveautés, modifications et correctifs, avec un équivalent pour Rust de
[changesets](https://github.com/changesets/changesets), utilisé d'habitude dans
l'écosystème Node.js : chaque changement est décrit dans un fichier ajouté avec lui, et
ces fichiers servent à préparer la release suivante.

## Décisions actées

- **Un changeset par changement** : un fichier ajouté dans la PR, qui indique la nature du
  changement et le décrit pour l'utilisateur. Une PR peut en contenir plusieurs.
- **Sortie** : un `CHANGELOG.md` versionné. La section de la version sert aussi de notes
  de la release GitHub, à la place des titres de commits.
- **Sections par nature** : Breaking changes, Features, Changes, Fixes.
- **Version calculée** à partir de la nature des changesets, et reportée dans `Cargo.toml`
  et `Cargo.lock`. Tant que Graphene est en 0.x, un changement cassant ou une nouveauté
  donne une version mineure, une modification (« Changes ») ou un correctif une version de
  patch. Le passage en 1.0.0 reste une décision explicite.
- **Préparation par une commande locale**, lancée sur `develop` : elle consomme les
  changesets, calcule la version et écrit le changelog. Le résultat est relu puis commité
  à la main. La suite ne change pas : fusion dans `main`, tag, workflow Release.
- **Contrôle en CI** : une PR vers `develop` sans changeset est bloquée. Une PR sans
  effet pour l'utilisateur (documentation interne, CI, refactoring) ajoute un changeset
  vide, supprimé à la release sans apparaître dans le changelog.
- **Langue** : anglais uniquement, titres de section compris.
- **Historique** : les notes des releases déjà publiées (jusqu'à v0.5.0) sont reprises
  dans le `CHANGELOG.md` et traduites en anglais.
- **Outil** : un script maison en Node.js, sans dépendance npm. Aucun outil existant ne
  couvre toutes les décisions ci-dessus.
