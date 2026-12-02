# Commented-out AUR publishing block in the release workflow

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

`.github/workflows/release.yml` (vers la ligne 209) contient une étape de publication AUR
entièrement commentée, qui manipule une clé SSH privée issue des secrets. Ce code mort
n'est ni testé ni maintenu et peut induire en erreur sur ce que fait réellement la
release.

L'étape n'est pas activable telle quelle : au 2026-12-02, le paquet `graphene-term-bin`
n'existe pas sur l'AUR et le secret `AUR_SSH_PRIVATE_KEY` n'est pas configuré dans le
dépôt.

## Objectif

Ne plus garder de code commenté dans le workflow de release.

## Décisions actées

- Le bloc commenté est supprimé, sans remplacement dans ce bug. La publication AUR réelle
  relève de la feature `aur-release-publishing`.
- La génération de `dist/aur/` (PKGBUILD et `.SRCINFO`), ses tests et son envoi en
  artefact de la release sont conservés : la feature s'appuiera dessus.
- La section AUR de `docs/dev/development.md` n'est pas modifiée par ce bug. Elle
  mentionnera donc une étape commentée qui n'existe plus, jusqu'à sa mise à jour par la
  feature.

## Ordre des features

Ce bug ne dépend de rien et peut être traité immédiatement. La feature
[`aur-release-publishing`](../../features/aur-release-publishing/overview.md) vient
ensuite.
