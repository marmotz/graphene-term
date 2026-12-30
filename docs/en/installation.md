[Français](../fr/installation.md) · [Español](../es/installation.md) · [Deutsch](../de/installation.md) · [Italiano](../it/installation.md)

# Installation

Graphene Term runs on Linux (x86_64 and ARM64) and macOS (Apple Silicon and Intel). Install a
package from a release, or build it from source.

- [Arch Linux (AUR)](#arch-linux-aur)
- [Packages](#packages)
  - [Debian, Ubuntu (.deb)](#debian-ubuntu-deb)
  - [Fedora, openSUSE, RHEL (.rpm)](#fedora-opensuse-rhel-rpm)
  - [AppImage](#appimage)
  - [Linux archive (.tar.gz)](#linux-archive-targz)
  - [macOS (Homebrew)](#macos-homebrew)
  - [macOS (.dmg)](#macos-dmg)
  - [macOS archive (.tar.gz)](#macos-archive-targz)
  - [Check a download](#check-a-download)
- [Build from source](#build-from-source)
- [Requirements](#requirements)
- [Uninstall](#uninstall)

## Arch Linux (AUR)

On Arch Linux and its derivatives, install the
[`graphene-term-bin`](https://aur.archlinux.org/packages/graphene-term-bin) package from
the AUR with an AUR helper:

```bash
paru -S graphene-term-bin   # or: yay -S graphene-term-bin
```

It installs the binary of the latest release, the `graphene` command and a menu entry,
along with the libraries Graphene needs. New versions arrive with your system updates
(`paru -Syu`). For Vulkan rendering, also install `vulkan-icd-loader`.

## Packages

Every release on the [releases page](https://github.com/marmotz/graphene-term/releases)
ships these files (`<version>` is the release number, such as `0.1.3`):

| System                 | File                                                  |
|------------------------|-------------------------------------------------------|
| Debian, Ubuntu         | `graphene-term_<version>_amd64.deb`                   |
| Fedora, openSUSE, RHEL | `graphene-term-<version>-1.x86_64.rpm`                |
| Any Linux              | `graphene-v<version>-x86_64.AppImage`                 |
| Any Linux              | `graphene-v<version>-x86_64-linux-gnu.tar.gz` |
| macOS, Apple Silicon   | `graphene-v<version>-aarch64-apple-darwin.dmg`        |
| macOS, Intel           | `graphene-v<version>-x86_64-apple-darwin.dmg`         |
| macOS, command line    | `graphene-v<version>-<arch>-apple-darwin.tar.gz`      |

The Linux files above are those for x86_64 computers. On ARM64 (`uname -m` prints
`aarch64`), take the files named `arm64` (`.deb`) or `aarch64` (the others) instead, and
use these names in the commands below.

The Linux packages are built on Ubuntu 24.04. A distribution with an older C library
(glibc) may not run them: [build from source](#build-from-source) instead.

### Debian, Ubuntu (.deb)

Add the apt repository of Graphene Term: new versions then arrive with your system
updates (`sudo apt update && sudo apt upgrade`).

```bash
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL https://graphene.marmotz.dev/graphene-term.asc -o /etc/apt/keyrings/graphene-term.asc
echo "deb [signed-by=/etc/apt/keyrings/graphene-term.asc] mirror+https://graphene.marmotz.dev/apt/mirrors.txt ./" \
  | sudo tee /etc/apt/sources.list.d/graphene-term.list
sudo apt update
sudo apt install graphene-term
```

The repository holds the packages of the latest releases, for x86_64 and ARM64. apt
checks it with the repository key, whose fingerprint is
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13`: check it with
`gpg --show-keys /etc/apt/keyrings/graphene-term.asc`. The command needs `curl`.

To remove the repository: `sudo rm /etc/apt/sources.list.d/graphene-term.list /etc/apt/keyrings/graphene-term.asc`.

To install a single version without the repository, download its `.deb`:

```bash
sudo apt install ./graphene-term_<version>_amd64.deb
```

This installs the `graphene` command and a "Graphene Term" entry in your applications
menu.

### Fedora, openSUSE, RHEL (.rpm)

Add the dnf repository of Graphene Term: new versions then arrive with your system
updates (`sudo dnf upgrade`).

```bash
sudo curl -fsSL https://graphene.marmotz.dev/rpm/graphene-term.repo -o /etc/yum.repos.d/graphene-term.repo
sudo dnf install graphene-term
```

The repository holds the packages of the latest releases, for x86_64 and ARM64. On
first use, dnf asks to import the repository key: accept it if its fingerprint is
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13`.
dnf then checks the packages and the index of the repository with it.

To remove the repository: `sudo rm /etc/yum.repos.d/graphene-term.repo`.

To install a single version without the repository, download its `.rpm`:

```bash
sudo dnf install ./graphene-term-<version>-1.x86_64.rpm
```

openSUSE has no repository: download the `.rpm` and install it with `zypper`.

```bash
sudo zypper install ./graphene-term-<version>-1.x86_64.rpm
```

Like the `.deb`, it installs the `graphene` command and a menu entry.

### AppImage

The AppImage is a single file that runs without installation:

```bash
chmod +x graphene-v<version>-x86_64.AppImage
./graphene-v<version>-x86_64.AppImage
```

Move it anywhere you like, for example `~/.local/bin/graphene`.

### Linux archive (.tar.gz)

The archive holds the `graphene` program, a menu entry (`graphene.desktop`) and an icon
(`graphene.svg`). To install them for your user:

```bash
tar -xzf graphene-v<version>-x86_64-linux-gnu.tar.gz
cd graphene-v<version>-x86_64-linux-gnu
install -Dm755 graphene ~/.local/bin/graphene
install -Dm644 graphene.desktop ~/.local/share/applications/graphene.desktop
install -Dm644 graphene.svg ~/.local/share/icons/hicolor/scalable/apps/graphene.svg
```

`~/.local/bin` must be in your `PATH` for the menu entry to find `graphene`.

### macOS (Homebrew)

With [Homebrew](https://brew.sh), install the cask of the project's tap. It picks the build of your Mac, Apple Silicon or Intel:

```bash
brew install --cask marmotz/tap/graphene-term
```

It puts **Graphene.app** in Applications and adds the `graphene` command. New versions then arrive with `brew upgrade`.

The app is not notarized, so macOS blocks its first launch, again after each upgrade: allow it as described for the [.dmg](#macos-dmg).

### macOS (.dmg)

1. Download the `.dmg` for your Mac: `aarch64` for Apple Silicon (M1 and later),
   `x86_64` for Intel.
2. Open it and drag **Graphene.app** to **Applications**.
3. Start Graphene from Applications.

The app is signed but not notarized by Apple, so macOS blocks its first launch. To
allow it, either:

- open **System Settings → Privacy & Security** and click **Open Anyway** next to the
  message about Graphene, then confirm; or
- run in a terminal:

  ```bash
  xattr -dr com.apple.quarantine /Applications/Graphene.app
  ```

You only need to do this once per installed version.

### macOS archive (.tar.gz)

For running `graphene` from another terminal or a script, the archive holds the bare
program:

```bash
tar -xzf graphene-v<version>-aarch64-apple-darwin.tar.gz
install -m755 graphene-v<version>-aarch64-apple-darwin/graphene /usr/local/bin/graphene
```

Use the `x86_64` archive on an Intel Mac. If macOS refuses to run the downloaded
program, remove the quarantine flag with `xattr -d com.apple.quarantine` on it.

### Check a download

Each release also has a `SHA256SUMS` file. In the folder holding your download:

```bash
sha256sum --ignore-missing -c SHA256SUMS     # Linux
shasum -a 256 --ignore-missing -c SHA256SUMS # macOS
```

Release files also have a provenance attestation, which shows that they were built by the
release workflow of this repository. Verify it with the [GitHub CLI](https://cli.github.com),
signed in to a GitHub account (releases up to v0.9.0 have no attestation):

```bash
gh attestation verify <file> --repo marmotz/graphene-term
```

The `.rpm` files of the releases after v0.9.0 are also signed with the
[repository key of Graphene Term](https://raw.githubusercontent.com/marmotz/graphene-term/main/packaging/repo/graphene-term.asc), whose fingerprint is
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13`. Import it once, then check the
package: the result must say `signatures OK`.

```bash
sudo rpm --import https://raw.githubusercontent.com/marmotz/graphene-term/main/packaging/repo/graphene-term.asc
rpm --checksig graphene-term-<version>-1.x86_64.rpm
```

## Build from source

You need:

- **Rust** (stable), installed with [rustup](https://rustup.rs). The repository pins
  the stable toolchain, so rustup picks it automatically.
- **Git** and a **C compiler**: `build-essential` on Debian and Ubuntu, `gcc` on
  Fedora, the Xcode Command Line Tools on macOS (`xcode-select --install`).
- **Perl** and **make**, on Linux only, to build the OpenSSL compiled into Graphene:
  `perl` on Debian and Ubuntu (`build-essential` brings `make`), `perl-core` and `make`
  on Fedora.

Then:

```bash
git clone https://github.com/marmotz/graphene-term.git
cd graphene-term
cargo build --release
```

The program is `target/release/graphene`. Copy it into your `PATH`, for example:

```bash
install -Dm755 target/release/graphene ~/.local/bin/graphene
```

On Linux, the menu entry and icon are in `packaging/` (`graphene.desktop`,
`graphene.svg`); install them as shown for the [Linux archive](#linux-archive-targz).

A version built this way runs beside an installed release: each has its own background
process, and takes back only its own windows.

To work on Graphene itself, see the [development guide](../dev/development.md).

## Requirements

- A graphics card with Vulkan or OpenGL drivers on Linux (Metal on macOS).
- On Linux, a Wayland or X11 desktop. Graphene loads the Wayland, X11 and keyboard
  (`libxkbcommon`) libraries your desktop already provides.
- A translucent background (`background_opacity`) needs a compositor on Linux.
- On Linux, saving exported blocks to a file opens the file dialog of the XDG desktop
  portal, or of `zenity` without a portal; with neither, no dialog opens.

## Uninstall

| Installed with  | Remove with                                                     |
|-----------------|-----------------------------------------------------------------|
| AUR             | `sudo pacman -R graphene-term-bin`                              |
| `.deb`          | `sudo apt remove graphene-term`                                 |
| `.rpm`          | `sudo dnf remove graphene-term` or `sudo zypper remove graphene-term` |
| AppImage        | delete the file                                                 |
| `.tar.gz`       | delete the files you copied                                     |
| Homebrew        | `brew uninstall --cask graphene-term`                           |
| `.dmg`          | move **Graphene.app** to the Trash                              |

Your settings stay in the configuration folder (see
[Configuration](configuration.md#file-locations)); delete it to remove them too.
