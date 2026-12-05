# Conception technique : publier le paquet AUR à chaque release

Voir [overview.md](overview.md).

## Existant

- `scripts/package.sh:91-103` remplit `packaging/aur/PKGBUILD.in` et `SRCINFO.in` dans
  `dist/aur/`, envoyé avec l'artefact Linux (`.github/workflows/release.yml:114`). Rien ne
  l'utilise : le job `publish` n'attache que les fichiers à la racine de `dist/`
  (`release.yml:198`).
- `scripts/build-arch-package.sh` remplit le même `PKGBUILD.in` à partir d'une release
  **publiée** (somme lue dans `SHA256SUMS`), puis lance `makepkg`. Il ne produit pas de
  `.SRCINFO`. Vérifié : il construit `graphene-term-bin-0.5.1-1` depuis v0.5.1.
- La révision est figée : `pkgrel=1` (`PKGBUILD.in:4`).
- `depends` ne contient que `gcc-libs` et `glibc` (`PKGBUILD.in:9`). Le binaire n'est lié
  qu'à `libgcc_s`, `libm` et `libc`, mais il charge à l'exécution `libxkbcommon`,
  `libxkbcommon-x11`, `libX11`, `libX11-xcb`, `libxcb`, `libXcursor`, `libXi`,
  `libwayland-client`, `libwayland-egl`, `libEGL` et `libvulkan`.

## Vue d'ensemble

```
release.yml : guard → linux, macos → publish → aur ─┐
                                                    ├→ aur.yml : package → push
lancement manuel (tag, révision) ───────────────────┘
```

`aur.yml` part toujours de la release publiée sur GitHub. Les deux déclenchements suivent
donc le même chemin.

## Workflow `.github/workflows/aur.yml`

Déclencheurs :

- `workflow_call` : entrée `tag`, secret `AUR_SSH_PRIVATE_KEY`.
- `workflow_dispatch` : entrées `tag` (obligatoire) et `revision` (défaut `1`).

`permissions: contents: read`. Les entrées passent par `env:`, jamais par interpolation
dans un script. L'appel ne fournit pas de révision : `${{ inputs.revision || '1' }}`.

### Job `package` (sans secret)

Sur `ubuntu-latest`, dans le conteneur `archlinux:base-devel`. L'image n'est pas figée :
le but est de tester sur l'Arch du moment.

1. Refuser un tag qui n'est pas `vX.Y.Z` : les versions `-dev` ne vont pas sur l'AUR.
2. `pacman -Syu --noconfirm --needed curl jq`.
3. Récupérer le dépôt (`actions/checkout`, figé par SHA).
4. Créer un utilisateur `builder` et un `dist/arch` qui lui appartient, car `makepkg`
   refuse de tourner en root. Lancer
   `runuser -u builder -- scripts/build-arch-package.sh "$TAG" "$REVISION"`.
5. `pacman -U --noconfirm <paquet>`, qui installe aussi les dépendances déclarées et
   échoue si l'une n'existe pas.
6. Vérifier que `graphene --version` affiche exactement `graphene X.Y.Z`.
7. Envoyer `dist/arch/aur/` dans l'artefact `aur-files`, avec :
   - `include-hidden-files: true`, sinon `.SRCINFO` est écarté ;
   - `retention-days: 30`, pour relancer `push` seul plus tard ;
   - `overwrite: true`, pour relancer tout le workflow.

### Job `push` (`needs: package`)

Sur `ubuntu-latest`, qui fournit `git` et `ssh`. `concurrency: aur`, sans annulation.

1. Échouer avec un message explicite si `AUR_SSH_PRIVATE_KEY` est vide.
2. Récupérer le dépôt et l'artefact `aur-files`.
3. Écrire la clé dans `$RUNNER_TEMP/aur-key` (mode 600) et lancer
   `scripts/publish-aur.sh <dossier>` avec ce `GIT_SSH_COMMAND` : `-i <clé>`,
   `IdentitiesOnly=yes`, `StrictHostKeyChecking=yes`,
   `UserKnownHostsFile=<dépôt>/packaging/aur/known_hosts`.

La clé d'hôte est versionnée dans `packaging/aur/known_hosts`, et non lue par
`ssh-keyscan` à chaque exécution comme dans l'ancien bloc. Clé Ed25519 relevée le
2026-12-04 : `SHA256:RFzBCUItH9LZS0cKB5UE6ceAYhBD5C8GeOBip8Z11+4`, identique à l'empreinte
affichée sur <https://aur.archlinux.org/>. Si l'AUR change de clé, le job échoue et le
fichier est à mettre à jour.

## Appel depuis `release.yml`

```yaml
  aur:
    needs: [guard, publish]
    uses: ./.github/workflows/aur.yml
    with:
      tag: ${{ needs.guard.outputs.release_tag }}
    secrets:
      AUR_SSH_PRIVATE_KEY: ${{ secrets.AUR_SSH_PRIVATE_KEY }}
```

- Le secret est déclaré facultatif dans `workflow_call` : c'est l'étape 1 de `push` qui
  signale son absence, de la même façon pour les deux déclenchements.
- « Re-run failed jobs » relance la partie AUR sans refaire les builds ni la release. Elle
  reprend le commit d'origine : si les fichiers d'empaquetage sont à corriger, il faut
  passer par le lancement manuel depuis `develop`.

## Scripts

### `scripts/build-arch-package.sh [version] [révision]`

- Nouvel argument `révision` (entier ≥ 1, défaut `1`), rendu par `@PKGREL@`.
- Écrit dans `$DIST_DIR/aur/` les fichiers à publier : `PKGBUILD`, `.SRCINFO` et `LICENSE`.
  Le `.SRCINFO` vient de `makepkg --printsrcinfo`.
- Passe `--nodeps` à `makepkg` : rien n'est compilé, et les bibliothèques graphiques
  n'ont pas à être présentes pour empaqueter. `pacman -U` les installe ensuite.

### `scripts/publish-aur.sh <dossier>` (nouveau)

Clone `ssh://aur@aur.archlinux.org/graphene-term-bin.git` (remplaçable par
`$GRAPHENE_AUR_URL` pour les tests), compare avec la version publiée, puis décide :

| Sur l'AUR                                | Résultat                                  |
|------------------------------------------|-------------------------------------------|
| Dépôt vide                               | publie (le premier push crée le paquet)   |
| Fichiers identiques                      | succès, rien à pousser                    |
| Version plus ancienne                    | publie                                    |
| Même version-révision, contenu différent | échec : augmenter la révision             |
| Version plus récente                     | échec : jamais de retour en arrière       |

La comparaison porte sur `pkgver-pkgrel` lus dans les `.SRCINFO`, avec `sort -V` (seules
des versions `X.Y.Z-N` arrivent ici). Le commit `Update to X.Y.Z-N` a pour auteur
`Marmotz <contact@marmotz.dev>`, comme le mainteneur du PKGBUILD, et poussé sur `master`,
seule branche acceptée par l'AUR.

### `scripts/package.sh`

Le rendu AUR (lignes 91-103) est supprimé, ainsi que `dist/aur/` dans `release.yml:114`
et `packaging/aur/SRCINFO.in`. Il reste un seul rendu du PKGBUILD.

## Fichiers du paquet (`packaging/aur/`)

- `PKGBUILD.in` :
  - `pkgrel=@PKGREL@` ;
  - `depends=('glibc' 'libgcc' 'libglvnd' 'libx11' 'libxcursor' 'libxi' 'libxkbcommon'
    'libxkbcommon-x11' 'wayland')`. `libgcc` remplace `gcc-libs`, devenu un paquet qui
    regroupe toutes les bibliothèques de GCC. `libxcb` vient avec `libxkbcommon-x11` ;
  - `optdepends` ne garde que `vulkan-icd-loader`.
- `LICENSE` : texte 0BSD, pour les fichiers d'empaquetage seulement. Graphene reste sous
  `MIT OR Apache-2.0`.
- `known_hosts` : clé d'hôte de l'AUR.

## Alternatives écartées

- **Publier le `dist/aur/` du job `linux`** : il n'existe plus pour une release passée
  (artefact gardé un jour), et un second rendu resterait à maintenir.
- **Étape dans le job `publish`** : la relancer relancerait `gh release create`, qui échoue
  quand la release existe.
- **Un workflow déclenché par `release: published`** : une release créée avec
  `GITHUB_TOKEN`, comme ici, ne déclenche pas d'autre workflow.
- **Un seul job** : la clé SSH serait présente là où le paquet est construit et lancé.
- **Une action tierce de publication AUR** : elle recevrait la clé SSH, pour une poignée
  de commandes `git`.

## Tests

- `tests/arch_package_script.rs` : le faux `makepkg` gère `--printsrcinfo`. Cas ajoutés :
  révision par défaut, révision donnée, révision invalide, contenu de `dist/aur/`.
- `tests/publish_aur_script.rs` (nouveau, Linux seulement) : un dépôt git nu local remplace
  l'AUR, avec un test par ligne du tableau ci-dessus.
- `tests/package_script.rs` : `aur` disparaît des fichiers attendus (lignes 124 et 158) et
  l'assertion sur `aur/PKGBUILD` (ligne 139) est retirée. Le format de `pkgver` des
  versions `-dev` reste couvert par `arch_package_script.rs:139`.
- `tests/release_workflow.rs` : `aur` dépend de `publish` ; dans `aur.yml`, le secret
  n'apparaît pas dans le job `package`, et l'artefact inclut les fichiers cachés.
- `tests/workflow_actions.rs` couvre déjà `aur.yml` (actions figées par SHA) et accepte
  l'appel local `./`.

## Documentation

- `README.md`, `README.fr.md` : Arch Linux dans la liste d'installation.
- `docs/en/installation.md`, `docs/fr/installation.md` : section « Arch Linux (AUR) » avec
  `paru -S graphene-term-bin` (ou `yay`), sommaire et tableau de désinstallation
  (`sudo pacman -R graphene-term-bin`).
- `docs/dev/development.md`, section AUR (lignes 393-408) : déroulement, lancement manuel,
  révision, mise en place de la clé, changement de clé d'hôte.
- Un changeset `feature`.

## Mise en service

1. Avant la fusion, le mainteneur ajoute une clé SSH dédiée à son compte AUR et
   enregistre sa partie privée dans le secret `AUR_SSH_PRIVATE_KEY`.
2. Dès la fusion dans `develop` (branche par défaut, donc lancement manuel disponible),
   lancer `aur.yml` sur la dernière release : le paquet est créé et la documentation
   devient vraie.
3. La release suivante publie seule.

Le conteneur Arch et le push réel n'ont pas été essayés pendant la conception : l'étape 2
est leur premier essai complet.

## Découpage en tâches d'implémentation

- [#338](https://github.com/marmotz/graphene-term/issues/338) : Rendu unique des fichiers AUR depuis la release publiée, révision et dépendances
- [#339](https://github.com/marmotz/graphene-term/issues/339) : Script de publication sur l'AUR
- [#340](https://github.com/marmotz/graphene-term/issues/340) : Workflow `aur.yml`, appel depuis `release.yml` et documentation (dépend des deux autres)
