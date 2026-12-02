# Commented-out AUR publishing block in the release workflow : conception technique

Voir [overview.md](overview.md) pour les décisions produit.

## État actuel

- [`.github/workflows/release.yml:209-227`](../../../.github/workflows/release.yml) : étape
  `Publish to AUR` entièrement commentée, à la fin du fichier, après l'étape
  `Publish release` (lignes 197-207) du job `publish`. La ligne 208 est vide.
- C'est le seul code commenté des deux workflows. Les autres commentaires de `ci.yml` et
  `release.yml` sont des explications et restent en place.
- Le bloc est la seule référence au secret `AUR_SSH_PRIVATE_KEY` dans le dépôt, hormis
  `docs/dev/development.md:328`. Ce secret n'est pas configuré.

## Conception

Supprimer les lignes 208 à 227 de `release.yml`. Le fichier se termine alors par
`--notes-file "$RUNNER_TEMP/release-notes.md"` suivi d'un unique saut de ligne.

Rien d'autre ne change, conformément à l'overview :

- `scripts/package.sh:91-103` continue de générer `dist/aur/PKGBUILD` et `.SRCINFO`.
- `release.yml:112` continue d'envoyer `dist/aur/` dans l'artefact `release-linux`.
- `docs/dev/development.md:324-331` reste en l'état.

### Tests

Aucun nouveau test (décision utilisateur) : seuls des commentaires sont supprimés, aucun
comportement ne change. Vérification à l'implémentation :

- `git diff` ne montre que des lignes supprimées, toutes vides ou commençant par `#` ;
- `cargo test --locked --test release_workflow --test package_script` passe.

### Alternatives écartées

- **Décommenter l'étape** : le paquet et le secret n'existent pas. La publication réelle
  relève de [`aur-release-publishing`](../../features/aur-release-publishing/overview.md).
- **Garder un commentaire `TODO` à la place** : la feature du backlog joue déjà ce rôle.
- **Test refusant les étapes commentées dans les workflows** : écarté par l'utilisateur.

## Conséquences

- Aucun effet sur la release : GitHub Actions ignore les commentaires YAML. Les fichiers
  publiés sont inchangés, car `Publish release` ne prend que les fichiers à la racine de
  `dist/` (`-maxdepth 1 -type f`), donc jamais `dist/aur/`.
- `docs/dev/development.md:327-329` décrira une étape commentée qui n'existe plus, jusqu'à
  la livraison de la feature (écart assumé dans l'overview).
- L'ancien bloc reste consultable dans l'historique git (introduit par `b7a5297`).
- Le bug `ci-actions-pinned-by-sha` modifie aussi `release.yml`, mais sur d'autres lignes
  (`uses:`, toutes avant la ligne 171) : pas de conflit, ordre indifférent.

## Découpage en tâches d'implémentation

1. [#303](https://github.com/marmotz/graphene-term/issues/303) : supprimer le bloc commenté de `release.yml`.
