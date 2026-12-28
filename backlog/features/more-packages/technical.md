# Davantage de paquets et de plateformes : conception technique

Voir [overview.md](overview.md). Vérifications externes du 2026-12-27 : sauf mention
« testé », elles viennent de la documentation ou du code des outils, pas d'un essai.

## 1. Linux ARM64

**Build** : le job `linux` de
[release.yml](../../../.github/workflows/release.yml) (ligne 53) devient une matrice
`ubuntu-24.04` (x86_64) et `ubuntu-24.04-arm` (aarch64), avec la même glibc. Pas de
compilation croisée : les tests tournent aussi sur ARM.

- Artefacts `release-linux-<arch>` (ligne 108) ; `runner.arch` dans les clés de cache
  (lignes 67 et 84).
- `appimagetool-aarch64.AppImage` 1.9.1, sha256
  `f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158` (digest de l'API
  GitHub, à revérifier au téléchargement).

**Paquets** : [package.sh](../../../scripts/package.sh) fige `x86_64` (ligne 28) et
`amd64` (ligne 66). L'architecture est déduite de `uname -m`, surchargeable par
`GRAPHENE_ARCH` pour les tests. Noms : `graphene-term_<v>_arm64.deb`,
`graphene-term-<v>-1.aarch64.rpm`, `graphene-<tag>-aarch64.AppImage`,
`graphene-<tag>-aarch64-linux-gnu.tar.gz`.

**AUR** : `arch=('x86_64' 'aarch64')` dans
[PKGBUILD.in](../../../packaging/aur/PKGBUILD.in), avec `source_<arch>` et
`sha256sums_<arch>`. [build-arch-package.sh](../../../scripts/build-arch-package.sh)
lit les deux sommes dans `SHA256SUMS`. Une release sans archive aarch64 (≤ 0.9.0) reste
empaquetable en x86_64 seul. `aur.yml` ne teste que x86_64 (pas d'image Arch officielle
aarch64).

**Tests** : `tests/package_script.rs` et `tests/arch_package_script.rs` couvrent les deux
architectures ; `tests/release_workflow.rs` attend aujourd'hui un `runs-on` littéral
`ubuntu-24.04` pour `linux` et passe à la matrice.

## 2. Dépôts apt et dnf

**Montage retenu** : les index sur GitHub Pages, les paquets sur les GitHub Releases.

Alternatives écartées : tout sur Pages (site limité à 1 Go) ; dépôt « flat » entièrement
en assets de release (`latest` change à chaque version, pas de sous-dossiers, pas de
`repodata/` pour dnf) ; `Filename:` en URL absolue (apt le concatène à l'URL du dépôt).

### apt

- `apt/mirrors.txt` (apt ≥ 1.6, `apt-transport-mirror`, champs séparés par une
  tabulation) : `https://graphene.marmotz.dev/apt/` avec `type:index`,
  `https://github.com/marmotz/graphene-term/releases/download/` avec `type:deb`.
- `apt/Packages`, `Release`, `InRelease`, `Release.gpg`, générés par `apt-ftparchive` ;
  `Filename: vX.Y.Z/<paquet>.deb` ; `amd64` et `arm64` dans le même index.
- Source : `deb [signed-by=/etc/apt/keyrings/graphene-term.asc]
  mirror+https://graphene.marmotz.dev/apt/mirrors.txt ./`.
- La forme `./` avec mirrorlist est testée (apt 2.8.4, serveur HTTPS local avec
  redirections) : pas besoin du repli `stable main`.
- Le site est servi sur `graphene.marmotz.dev` (domaine personnalisé ; `github.io` y
  redirige) : les dépôts sont sous `https://graphene.marmotz.dev/`, clé publique à la
  racine (`graphene-term.asc`).

### dnf et zypper

- `createrepo_c --baseurl https://github.com/marmotz/graphene-term/releases/download/`
  sur une arborescence `vX.Y.Z/*.rpm` ; seul `repodata/` est publié, avec
  `repomd.xml.asc`.
- `rpm/graphene-term.repo` publié sur Pages : `gpgcheck=1`, `repo_gpgcheck=1`,
  `gpgkey=`.
- zypper ignore `xml:base`. Contournement à tester : `mirrorlist=` dans le `.repo`
  (repli fichier par fichier). S'il échoue, openSUSE garde le `.rpm` à télécharger.
- Non testé à l'implémentation de #654 (aucune image openSUSE locale) : pas de
  `mirrorlist=` publié, openSUSE garde le `.rpm` à télécharger.

### Signature

- Une clé GPG dédiée, sans passphrase, créée par le mainteneur. Privée : secret
  `REPO_GPG_PRIVATE_KEY`. Publique : `packaging/repo/graphene-term.asc`, copiée sur
  Pages. Sa sauvegarde et sa rotation sont décrites dans `docs/dev/development.md`.
- Les `.rpm` sont signés par `rpmsign` dans le job `publish`, avant `SHA256SUMS`, et non
  par `cargo generate-rpm --signing-key` : la clé n'entre ainsi pas dans le job qui
  compile et teste.

### Publication

- `scripts/build-repos.sh` télécharge les paquets des 5 dernières releases, les vérifie
  contre `SHA256SUMS`, et produit `dist/pages/`. Pour apt, les releases sans `.deb` ou
  sans `SHA256SUMS` sont ignorées ; pour dnf, les releases sans `.rpm` signés.
- `pages.yml`, appelé par `release.yml` après `publish` (comme `aur.yml`, ligne 205) et
  lançable à la main : `upload-pages-artifact` puis `deploy-pages`, actions épinglées
  par SHA. Les dépôts sont construits dans un job à part de celui du site : la clé
  n'entre pas dans le job qui exécute les paquets npm.
- Prérequis manuels (faits) : Pages activé (source « GitHub Actions »), tags `v*` et
  `develop` autorisés dans l'environnement `github-pages`, secret défini.

## 3. Homebrew

- Dépôt `marmotz/homebrew-tap` (à créer par le mainteneur), fichier
  `Casks/graphene-term.rb`.
- Cask plutôt que formule : il installe `Graphene.app` depuis le `.dmg`, avec
  `on_arm` / `on_intel`, et une ligne `binary` pour la commande `graphene`. `caveats`
  explique le premier lancement (app non notariée, Homebrew applique la quarantaine).
- Modèle `packaging/homebrew/graphene-term.rb.in`, rendu et poussé par
  `scripts/publish-cask.sh` depuis un job de `release.yml` (secret
  `HOMEBREW_TAP_SSH_KEY`, clé de déploiement du tap), sur le modèle de
  [publish-aur.sh](../../../scripts/publish-aur.sh).
- Installation : `brew install --cask marmotz/tap/graphene-term` (le nom complet vaut
  confiance dans le tap).

## 4. Flake Nix (Linux seul)

- `flake.nix` et `flake.lock` à la racine, `x86_64-linux` et `aarch64-linux`,
  `rustPlatform.buildRustPackage` avec `cargoLock.lockFile`, `GRAPHENE_CHANNEL=stable`,
  `doCheck = false`, fichier `.desktop` et icône.
- Les bibliothèques chargées à l'exécution (libGL, Vulkan, Wayland, xkbcommon, X11) sont
  ajoutées au rpath (`patchelf`, `dontPatchELF`, `addDriverRunpath`). Pas de
  `LD_LIBRARY_PATH` : le shell lancé en hériterait.
- Un job de `ci.yml` exécute `nix build` puis `graphene --version`. La liste des
  bibliothèques se valide à la main sous X11 et Wayland.
- `nix run github:marmotz/graphene-term` construit depuis les sources.

## 5. Documentation

- `installation.md` (cinq langues), `README.md` et `README.fr.md` : nouvelles commandes
  d'installation, de mise à jour et de désinstallation.
- `docs/dev/development.md` et `vision.md` : assets, dépôts, clés, tap, flake.
- Changesets de type `feature` ; aucune clé de configuration.

## Découpage en tâches d'implémentation

- [#650](https://github.com/marmotz/graphene-term/issues/650) : Release Linux ARM64 packages
- [#651](https://github.com/marmotz/graphene-term/issues/651) : Publish the AUR package for aarch64
- [#652](https://github.com/marmotz/graphene-term/issues/652) : Sign the release RPM packages with a repository key
- [#653](https://github.com/marmotz/graphene-term/issues/653) : Publish a signed apt repository on GitHub Pages
- [#654](https://github.com/marmotz/graphene-term/issues/654) : Publish a signed dnf repository on GitHub Pages
- [#655](https://github.com/marmotz/graphene-term/issues/655) : Publish a Homebrew cask in marmotz/homebrew-tap
- [#656](https://github.com/marmotz/graphene-term/issues/656) : Add a Nix flake for Linux
