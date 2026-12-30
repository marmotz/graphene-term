[English](../en/installation.md) · [Français](../fr/installation.md) · [Español](../es/installation.md) · [Italiano](../it/installation.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Installation

Graphene Term läuft unter Linux (x86_64 und ARM64) und macOS (Apple Silicon und Intel).
Installieren Sie ein Paket aus einer Veröffentlichung, oder bauen Sie es aus dem
Quellcode.

- [Arch Linux (AUR)](#arch-linux-aur)
- [Pakete](#pakete)
  - [Debian, Ubuntu (.deb)](#debian-ubuntu-deb)
  - [Fedora, openSUSE, RHEL (.rpm)](#fedora-opensuse-rhel-rpm)
  - [AppImage](#appimage)
  - [Linux-Archiv (.tar.gz)](#linux-archiv-targz)
  - [macOS (Homebrew)](#macos-homebrew)
  - [macOS (.dmg)](#macos-dmg)
  - [macOS-Archiv (.tar.gz)](#macos-archiv-targz)
  - [Einen Download prüfen](#einen-download-prüfen)
- [Aus dem Quellcode bauen](#aus-dem-quellcode-bauen)
- [Voraussetzungen](#voraussetzungen)
- [Deinstallieren](#deinstallieren)

## Arch Linux (AUR)

Unter Arch Linux und seinen Derivaten installieren Sie das Paket
[`graphene-term-bin`](https://aur.archlinux.org/packages/graphene-term-bin) aus dem AUR
mit einem AUR-Helfer:

```bash
paru -S graphene-term-bin   # or: yay -S graphene-term-bin
```

Es installiert das Binärprogramm der neuesten Version, den Befehl `graphene` und einen
Menüeintrag, zusammen mit den Bibliotheken, die Graphene braucht. Neue Versionen kommen
mit Ihren Systemaktualisierungen (`paru -Syu`). Für das Rendern mit Vulkan installieren
Sie auch `vulkan-icd-loader`.

## Pakete

Jede Veröffentlichung auf der
[Seite der Veröffentlichungen](https://github.com/marmotz/graphene-term/releases)
enthält diese Dateien (`<version>` ist die Versionsnummer, etwa `0.1.3`):

| System                 | Datei                                                 |
|------------------------|-------------------------------------------------------|
| Debian, Ubuntu         | `graphene-term_<version>_amd64.deb`                   |
| Fedora, openSUSE, RHEL | `graphene-term-<version>-1.x86_64.rpm`                |
| Jedes Linux            | `graphene-v<version>-x86_64.AppImage`                 |
| Jedes Linux            | `graphene-v<version>-x86_64-linux-gnu.tar.gz` |
| macOS, Apple Silicon   | `graphene-v<version>-aarch64-apple-darwin.dmg`        |
| macOS, Intel           | `graphene-v<version>-x86_64-apple-darwin.dmg`         |
| macOS, Befehlszeile    | `graphene-v<version>-<arch>-apple-darwin.tar.gz`      |

Die Linux-Dateien oben sind die für x86_64-Rechner. Unter ARM64 (`uname -m` gibt
`aarch64` aus) nehmen Sie stattdessen die Dateien mit `arm64` (`.deb`) bzw. `aarch64`
(die anderen) im Namen und verwenden diese Namen in den Befehlen unten.

Die Linux-Pakete werden unter Ubuntu 24.04 gebaut. Eine Distribution mit einer älteren
C-Bibliothek (glibc) führt sie möglicherweise nicht aus:
[Bauen Sie sie dann aus dem Quellcode](#aus-dem-quellcode-bauen).

### Debian, Ubuntu (.deb)

Fügen Sie das apt-Repository von Graphene Term hinzu: Neue Versionen kommen dann mit den
Systemaktualisierungen (`sudo apt update && sudo apt upgrade`).

```bash
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL https://graphene.marmotz.dev/graphene-term.asc -o /etc/apt/keyrings/graphene-term.asc
echo "deb [signed-by=/etc/apt/keyrings/graphene-term.asc] mirror+https://graphene.marmotz.dev/apt/mirrors.txt ./" \
  | sudo tee /etc/apt/sources.list.d/graphene-term.list
sudo apt update
sudo apt install graphene-term
```

Das Repository enthält die Pakete der neuesten Releases, für x86_64 und ARM64. apt prüft
es mit dem Repository-Schlüssel, dessen Fingerabdruck
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13` lautet: Kontrollieren Sie ihn mit
`gpg --show-keys /etc/apt/keyrings/graphene-term.asc`. Der Befehl benötigt `curl`.

So entfernen Sie das Repository: `sudo rm /etc/apt/sources.list.d/graphene-term.list /etc/apt/keyrings/graphene-term.asc`.

Um eine einzelne Version ohne das Repository zu installieren, laden Sie ihr `.deb`
herunter:

```bash
sudo apt install ./graphene-term_<version>_amd64.deb
```

Das installiert den Befehl `graphene` und einen Eintrag "Graphene Term" in Ihrem
Anwendungsmenü.

### Fedora, openSUSE, RHEL (.rpm)

Fügen Sie das dnf-Repository von Graphene Term hinzu: Neue Versionen kommen dann mit den
Systemaktualisierungen (`sudo dnf upgrade`).

```bash
sudo curl -fsSL https://graphene.marmotz.dev/rpm/graphene-term.repo -o /etc/yum.repos.d/graphene-term.repo
sudo dnf install graphene-term
```

Das Repository enthält die Pakete der neuesten Releases für x86_64 und ARM64. Bei der
ersten Nutzung bietet dnf an, den Schlüssel des Repositorys zu importieren: Stimmen Sie
zu, wenn sein Fingerabdruck
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13` lautet.
dnf prüft damit anschließend die Pakete und den Index des Repositorys.

So entfernen Sie das Repository: `sudo rm /etc/yum.repos.d/graphene-term.repo`.

Um eine einzelne Version ohne das Repository zu installieren, laden Sie deren `.rpm` herunter:

```bash
sudo dnf install ./graphene-term-<version>-1.x86_64.rpm
```

Für openSUSE gibt es kein Repository: Laden Sie das `.rpm` herunter und installieren Sie es mit `zypper`.

```bash
sudo zypper install ./graphene-term-<version>-1.x86_64.rpm
```

Wie das `.deb` installiert es den Befehl `graphene` und einen Menüeintrag.

### AppImage

Das AppImage ist eine einzelne Datei, die ohne Installation läuft:

```bash
chmod +x graphene-v<version>-x86_64.AppImage
./graphene-v<version>-x86_64.AppImage
```

Verschieben Sie es, wohin Sie möchten, zum Beispiel nach `~/.local/bin/graphene`.

### Linux-Archiv (.tar.gz)

Das Archiv enthält das Programm `graphene`, einen Menüeintrag (`graphene.desktop`) und
ein Symbol (`graphene.svg`). Um sie für Ihren Benutzer zu installieren:

```bash
tar -xzf graphene-v<version>-x86_64-linux-gnu.tar.gz
cd graphene-v<version>-x86_64-linux-gnu
install -Dm755 graphene ~/.local/bin/graphene
install -Dm644 graphene.desktop ~/.local/share/applications/graphene.desktop
install -Dm644 graphene.svg ~/.local/share/icons/hicolor/scalable/apps/graphene.svg
```

`~/.local/bin` muss in Ihrem `PATH` liegen, damit der Menüeintrag `graphene` findet.

### macOS (Homebrew)

Mit [Homebrew](https://brew.sh) installieren Sie den Cask aus dem Tap des Projekts. Er wählt die Version für Ihren Mac, Apple Silicon oder Intel:

```bash
brew install --cask marmotz/tap/graphene-term
```

Er legt **Graphene.app** im Ordner „Programme“ ab und fügt den Befehl `graphene` hinzu. Neue Versionen kommen danach mit `brew upgrade`.

Die App ist nicht notarisiert, daher blockiert macOS ihren ersten Start, nach jedem Upgrade erneut: Erlauben Sie ihn wie beim [.dmg](#macos-dmg) beschrieben.

### macOS (.dmg)

1. Laden Sie das `.dmg` für Ihren Mac herunter: `aarch64` für Apple Silicon (M1 und
   neuer), `x86_64` für Intel.
2. Öffnen Sie es und ziehen Sie **Graphene.app** nach **Programme**.
3. Starten Sie Graphene aus Programme.

Die App ist signiert, aber nicht von Apple notarisiert, daher blockiert macOS ihren
ersten Start. Um ihn zu erlauben, können Sie entweder:

- **Systemeinstellungen → Datenschutz & Sicherheit** öffnen und neben der Meldung zu
  Graphene auf **Dennoch öffnen** klicken, dann bestätigen; oder
- in einem Terminal ausführen:

  ```bash
  xattr -dr com.apple.quarantine /Applications/Graphene.app
  ```

Das ist nur einmal pro installierter Version nötig.

### macOS-Archiv (.tar.gz)

Um `graphene` aus einem anderen Terminal oder einem Skript auszuführen, enthält das
Archiv das reine Programm:

```bash
tar -xzf graphene-v<version>-aarch64-apple-darwin.tar.gz
install -m755 graphene-v<version>-aarch64-apple-darwin/graphene /usr/local/bin/graphene
```

Verwenden Sie auf einem Intel-Mac das Archiv `x86_64`. Wenn macOS sich weigert, das
heruntergeladene Programm auszuführen, entfernen Sie mit `xattr -d com.apple.quarantine`
die Quarantäne-Markierung.

### Einen Download prüfen

Jede Veröffentlichung hat auch eine Datei `SHA256SUMS`. Im Ordner mit Ihrem Download:

```bash
sha256sum --ignore-missing -c SHA256SUMS     # Linux
shasum -a 256 --ignore-missing -c SHA256SUMS # macOS
```

Die Dateien einer Veröffentlichung haben außerdem einen Herkunftsnachweis (Attestation). Er
zeigt, dass sie vom Veröffentlichungs-Workflow dieses Repositorys gebaut wurden. Prüfen Sie
ihn mit der [GitHub CLI](https://cli.github.com), angemeldet mit einem GitHub-Konto
(Veröffentlichungen bis v0.9.0 haben keinen Nachweis):

```bash
gh attestation verify <file> --repo marmotz/graphene-term
```

Die `.rpm`-Dateien der Veröffentlichungen nach v0.9.0 sind außerdem mit dem
[Repository-Schlüssel von Graphene Term](https://raw.githubusercontent.com/marmotz/graphene-term/main/packaging/repo/graphene-term.asc) signiert, dessen Fingerabdruck
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13` lautet. Importieren Sie ihn
einmal und prüfen Sie dann das Paket: Das Ergebnis muss `signatures OK` enthalten.

```bash
sudo rpm --import https://raw.githubusercontent.com/marmotz/graphene-term/main/packaging/repo/graphene-term.asc
rpm --checksig graphene-term-<version>-1.x86_64.rpm
```

## Aus dem Quellcode bauen

Sie brauchen:

- **Rust** (stable), installiert mit [rustup](https://rustup.rs). Das Repository legt
  die stabile Toolchain fest, daher wählt rustup sie automatisch.
- **Git** und einen **C-Compiler**: `build-essential` unter Debian und Ubuntu, `gcc`
  unter Fedora, die Xcode Command Line Tools unter macOS (`xcode-select --install`).
- **Perl** und **make**, nur unter Linux, um das in Graphene eingebaute OpenSSL zu
  übersetzen: `perl` unter Debian und Ubuntu (`make` kommt mit `build-essential`),
  `perl-core` und `make` unter Fedora.

Dann:

```bash
git clone https://github.com/marmotz/graphene-term.git
cd graphene-term
cargo build --release
```

Das Programm ist `target/release/graphene`. Kopieren Sie es in Ihren `PATH`, zum
Beispiel:

```bash
install -Dm755 target/release/graphene ~/.local/bin/graphene
```

Unter Linux liegen der Menüeintrag und das Symbol in `packaging/` (`graphene.desktop`,
`graphene.svg`); installieren Sie sie wie für das [Linux-Archiv](#linux-archiv-targz)
gezeigt.

Eine so gebaute Version läuft neben einer installierten Veröffentlichung: Jede hat ihren
eigenen Hintergrundprozess und übernimmt nur ihre eigenen Fenster.

Um an Graphene selbst zu arbeiten, siehe den
[Entwicklungsleitfaden](../dev/development.md) (auf Englisch).

## Voraussetzungen

- Eine Grafikkarte mit Vulkan- oder OpenGL-Treibern unter Linux (Metal unter macOS).
- Unter Linux ein Wayland- oder X11-Desktop. Graphene lädt die Bibliotheken für
  Wayland, X11 und Tastatur (`libxkbcommon`), die Ihr Desktop bereits mitbringt.
- Ein durchscheinender Hintergrund (`background_opacity`) braucht unter Linux einen
  Compositor.
- Unter Linux öffnet das Speichern exportierter Blöcke den Dateidialog des
  XDG-Desktop-Portals oder ohne Portal den von `zenity`; fehlt beides, öffnet sich nichts.

## Deinstallieren

| Installiert mit | Entfernen mit                                                   |
|-----------------|-----------------------------------------------------------------|
| AUR             | `sudo pacman -R graphene-term-bin`                              |
| `.deb`          | `sudo apt remove graphene-term`                                 |
| `.rpm`          | `sudo dnf remove graphene-term` oder `sudo zypper remove graphene-term` |
| AppImage        | die Datei löschen                                               |
| `.tar.gz`       | die kopierten Dateien löschen                                   |
| Homebrew        | `brew uninstall --cask graphene-term`                           |
| `.dmg`          | **Graphene.app** in den Papierkorb legen                        |

Ihre Einstellungen bleiben im Konfigurationsordner (siehe
[Konfiguration](configuration.md#speicherorte-der-dateien)); löschen Sie ihn, um auch
sie zu entfernen.
