[English](../en/installation.md) · [Español](../es/installation.md) · [Deutsch](../de/installation.md) · [Italiano](../it/installation.md)

# Installation

Graphene Term fonctionne sous Linux (x86_64 et ARM64) et macOS (Apple Silicon et Intel).
Installez un paquet publié avec une version, ou compilez-le depuis les sources.

- [Arch Linux (AUR)](#arch-linux-aur)
- [Paquets](#paquets)
  - [Debian, Ubuntu (.deb)](#debian-ubuntu-deb)
  - [Fedora, openSUSE, RHEL (.rpm)](#fedora-opensuse-rhel-rpm)
  - [AppImage](#appimage)
  - [Archive Linux (.tar.gz)](#archive-linux-targz)
  - [macOS (Homebrew)](#macos-homebrew)
  - [macOS (.dmg)](#macos-dmg)
  - [Archive macOS (.tar.gz)](#archive-macos-targz)
  - [Vérifier un téléchargement](#vérifier-un-téléchargement)
- [Compiler depuis les sources](#compiler-depuis-les-sources)
- [Prérequis](#prérequis)
- [Désinstaller](#désinstaller)

## Arch Linux (AUR)

Sur Arch Linux et ses dérivées, installez le paquet
[`graphene-term-bin`](https://aur.archlinux.org/packages/graphene-term-bin) de l'AUR avec
un assistant AUR :

```bash
paru -S graphene-term-bin   # ou : yay -S graphene-term-bin
```

Il installe le programme de la dernière version publiée, la commande `graphene` et une
entrée de menu, avec les bibliothèques dont Graphene a besoin. Les nouvelles versions
arrivent avec les mises à jour du système (`paru -Syu`). Pour le rendu Vulkan, installez
aussi `vulkan-icd-loader`.

## Paquets

Chaque version publiée sur la [page des versions](https://github.com/marmotz/graphene-term/releases)
fournit ces fichiers (`<version>` est le numéro de version, par exemple `0.1.3`) :

| Système                | Fichier                                               |
|------------------------|-------------------------------------------------------|
| Debian, Ubuntu         | `graphene-term_<version>_amd64.deb`                   |
| Fedora, openSUSE, RHEL | `graphene-term-<version>-1.x86_64.rpm`                |
| Tout Linux             | `graphene-v<version>-x86_64.AppImage`                 |
| Tout Linux             | `graphene-v<version>-x86_64-linux-gnu.tar.gz` |
| macOS, Apple Silicon   | `graphene-v<version>-aarch64-apple-darwin.dmg`        |
| macOS, Intel           | `graphene-v<version>-x86_64-apple-darwin.dmg`         |
| macOS, ligne de commande | `graphene-v<version>-<arch>-apple-darwin.tar.gz`    |

Les fichiers Linux ci-dessus sont ceux des ordinateurs x86_64. Sur ARM64 (`uname -m`
affiche `aarch64`), prenez à la place les fichiers nommés `arm64` (`.deb`) ou `aarch64`
(les autres), et utilisez ces noms dans les commandes ci-dessous.

Les paquets Linux sont compilés sur Ubuntu 24.04. Une distribution dont la bibliothèque
C (glibc) est plus ancienne peut ne pas les faire fonctionner :
[compilez depuis les sources](#compiler-depuis-les-sources) à la place.

### Debian, Ubuntu (.deb)

Ajoutez le dépôt apt de Graphene Term : les nouvelles versions arrivent ensuite avec les
mises à jour du système (`sudo apt update && sudo apt upgrade`).

```bash
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL https://graphene.marmotz.dev/graphene-term.asc -o /etc/apt/keyrings/graphene-term.asc
echo "deb [signed-by=/etc/apt/keyrings/graphene-term.asc] mirror+https://graphene.marmotz.dev/apt/mirrors.txt ./" \
  | sudo tee /etc/apt/sources.list.d/graphene-term.list
sudo apt update
sudo apt install graphene-term
```

Le dépôt contient les paquets des dernières releases, pour x86_64 et ARM64. apt le
vérifie avec la clé du dépôt, dont l'empreinte est
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13` : contrôlez-la avec
`gpg --show-keys /etc/apt/keyrings/graphene-term.asc`. La commande nécessite `curl`.

Pour retirer le dépôt : `sudo rm /etc/apt/sources.list.d/graphene-term.list /etc/apt/keyrings/graphene-term.asc`.

Pour installer une seule version sans le dépôt, téléchargez son `.deb` :

```bash
sudo apt install ./graphene-term_<version>_amd64.deb
```

Cela installe la commande `graphene` et une entrée « Graphene Term » dans le menu des
applications.

### Fedora, openSUSE, RHEL (.rpm)

Ajoutez le dépôt dnf de Graphene Term : les nouvelles versions arrivent alors avec les
mises à jour du système (`sudo dnf upgrade`).

```bash
sudo curl -fsSL https://graphene.marmotz.dev/rpm/graphene-term.repo -o /etc/yum.repos.d/graphene-term.repo
sudo dnf install graphene-term
```

Le dépôt contient les paquets des dernières releases, pour x86_64 et ARM64. À la
première utilisation, dnf propose d'importer la clé du dépôt : acceptez-la si son
empreinte est `B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13`.
dnf vérifie ensuite avec elle les paquets et l'index du dépôt.

Pour retirer le dépôt : `sudo rm /etc/yum.repos.d/graphene-term.repo`.

Pour installer une seule version sans le dépôt, téléchargez son `.rpm` :

```bash
sudo dnf install ./graphene-term-<version>-1.x86_64.rpm
```

openSUSE n'a pas de dépôt : téléchargez le `.rpm` et installez-le avec `zypper`.

```bash
sudo zypper install ./graphene-term-<version>-1.x86_64.rpm
```

Comme le `.deb`, il installe la commande `graphene` et une entrée de menu.

### AppImage

L'AppImage est un fichier unique qui se lance sans installation :

```bash
chmod +x graphene-v<version>-x86_64.AppImage
./graphene-v<version>-x86_64.AppImage
```

Placez-le où vous voulez, par exemple `~/.local/bin/graphene`.

### Archive Linux (.tar.gz)

L'archive contient le programme `graphene`, une entrée de menu (`graphene.desktop`) et
une icône (`graphene.svg`). Pour les installer pour votre utilisateur :

```bash
tar -xzf graphene-v<version>-x86_64-linux-gnu.tar.gz
cd graphene-v<version>-x86_64-linux-gnu
install -Dm755 graphene ~/.local/bin/graphene
install -Dm644 graphene.desktop ~/.local/share/applications/graphene.desktop
install -Dm644 graphene.svg ~/.local/share/icons/hicolor/scalable/apps/graphene.svg
```

`~/.local/bin` doit être dans votre `PATH` pour que l'entrée de menu trouve `graphene`.

### macOS (Homebrew)

Avec [Homebrew](https://brew.sh), installez le cask du tap du projet. Il choisit la version de votre Mac, Apple Silicon ou Intel :

```bash
brew install --cask marmotz/tap/graphene-term
```

Il place **Graphene.app** dans Applications et ajoute la commande `graphene`. Les nouvelles versions arrivent ensuite avec `brew upgrade`.

L'application n'est pas notariée : macOS bloque donc son premier lancement, à nouveau après chaque mise à jour. Autorisez-la comme décrit pour le [.dmg](#macos-dmg).

### macOS (.dmg)

1. Téléchargez le `.dmg` correspondant à votre Mac : `aarch64` pour Apple Silicon (M1
   et suivants), `x86_64` pour Intel.
2. Ouvrez-le et faites glisser **Graphene.app** dans **Applications**.
3. Lancez Graphene depuis Applications.

L'application est signée mais pas notariée par Apple : macOS bloque donc son premier
lancement. Pour l'autoriser, au choix :

- ouvrez **Réglages Système → Confidentialité et sécurité** et cliquez sur
  **Ouvrir quand même** à côté du message concernant Graphene, puis confirmez ;
- ou lancez dans un terminal :

  ```bash
  xattr -dr com.apple.quarantine /Applications/Graphene.app
  ```

Il suffit de le faire une fois par version installée.

### Archive macOS (.tar.gz)

Pour lancer `graphene` depuis un autre terminal ou un script, l'archive contient le
programme seul :

```bash
tar -xzf graphene-v<version>-aarch64-apple-darwin.tar.gz
install -m755 graphene-v<version>-aarch64-apple-darwin/graphene /usr/local/bin/graphene
```

Prenez l'archive `x86_64` sur un Mac Intel. Si macOS refuse de lancer le programme
téléchargé, retirez-lui l'attribut de quarantaine avec `xattr -d com.apple.quarantine`.

### Vérifier un téléchargement

Chaque version fournit aussi un fichier `SHA256SUMS`. Dans le dossier qui contient
votre téléchargement :

```bash
sha256sum --ignore-missing -c SHA256SUMS     # Linux
shasum -a 256 --ignore-missing -c SHA256SUMS # macOS
```

Les fichiers d'une version ont aussi une attestation de provenance, qui montre qu'ils ont
été construits par le workflow de publication de ce dépôt. Vérifiez-la avec la
[CLI GitHub](https://cli.github.com), connectée à un compte GitHub (les versions jusqu'à la
v0.9.0 n'ont pas d'attestation) :

```bash
gh attestation verify <file> --repo marmotz/graphene-term
```

Les fichiers `.rpm` des versions postérieures à la v0.9.0 sont aussi signés avec la
[clé de dépôt de Graphene Term](https://raw.githubusercontent.com/marmotz/graphene-term/main/packaging/repo/graphene-term.asc), dont l'empreinte est
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13`. Importez-la une fois, puis
vérifiez le paquet : le résultat doit indiquer `signatures OK`.

```bash
sudo rpm --import https://raw.githubusercontent.com/marmotz/graphene-term/main/packaging/repo/graphene-term.asc
rpm --checksig graphene-term-<version>-1.x86_64.rpm
```

## Compiler depuis les sources

Il vous faut :

- **Rust** (stable), installé avec [rustup](https://rustup.rs). Le dépôt fixe la
  chaîne d'outils stable, rustup la choisit donc tout seul.
- **Git** et un **compilateur C** : `build-essential` sur Debian et Ubuntu, `gcc` sur
  Fedora, les Xcode Command Line Tools sur macOS (`xcode-select --install`).
- **Perl** et **make**, sur Linux seulement, pour compiler l'OpenSSL intégré à Graphene :
  `perl` sur Debian et Ubuntu (`build-essential` apporte `make`), `perl-core` et `make`
  sur Fedora.

Puis :

```bash
git clone https://github.com/marmotz/graphene-term.git
cd graphene-term
cargo build --release
```

Le programme est `target/release/graphene`. Copiez-le dans votre `PATH`, par exemple :

```bash
install -Dm755 target/release/graphene ~/.local/bin/graphene
```

Sous Linux, l'entrée de menu et l'icône sont dans `packaging/` (`graphene.desktop`,
`graphene.svg`) ; installez-les comme pour l'[archive Linux](#archive-linux-targz).

Une version compilée ainsi fonctionne à côté d'une version publiée installée : chacune a
son propre processus en arrière-plan et ne reprend que ses propres fenêtres.

Pour travailler sur Graphene lui-même, voir le
[guide de développement](../dev/development.md) (en anglais).

## Prérequis

- Une carte graphique avec des pilotes Vulkan ou OpenGL sous Linux (Metal sous macOS).
- Sous Linux, un bureau Wayland ou X11. Graphene charge les bibliothèques Wayland, X11
  et clavier (`libxkbcommon`) déjà fournies par votre bureau.
- Un fond translucide (`background_opacity`) nécessite un compositeur sous Linux.
- Sous Linux, l'enregistrement de blocs exportés dans un fichier ouvre la boîte de
  dialogue du portail de bureau XDG, ou de `zenity` sans portail ; sans l'un ni l'autre,
  rien ne s'ouvre.

## Désinstaller

| Installé avec   | Supprimer avec                                                  |
|-----------------|-----------------------------------------------------------------|
| AUR             | `sudo pacman -R graphene-term-bin`                              |
| `.deb`          | `sudo apt remove graphene-term`                                 |
| `.rpm`          | `sudo dnf remove graphene-term` ou `sudo zypper remove graphene-term` |
| AppImage        | supprimez le fichier                                            |
| `.tar.gz`       | supprimez les fichiers copiés                                   |
| Homebrew        | `brew uninstall --cask graphene-term`                           |
| `.dmg`          | mettez **Graphene.app** à la corbeille                          |

Vos paramètres restent dans le dossier de configuration (voir
[Configuration](configuration.md#emplacement-des-fichiers)) ; supprimez-le pour les
effacer aussi.
