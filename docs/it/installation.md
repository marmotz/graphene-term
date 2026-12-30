[English](../en/installation.md) · [Français](../fr/installation.md) · [Español](../es/installation.md) · [Deutsch](../de/installation.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Installazione

Graphene Term funziona su Linux (x86_64 e ARM64) e macOS (Apple Silicon e Intel). Installa un
pacchetto da una versione pubblicata, o compilalo dai sorgenti.

- [Arch Linux (AUR)](#arch-linux-aur)
- [Pacchetti](#pacchetti)
  - [Debian, Ubuntu (.deb)](#debian-ubuntu-deb)
  - [Fedora, openSUSE, RHEL (.rpm)](#fedora-opensuse-rhel-rpm)
  - [AppImage](#appimage)
  - [Archivio Linux (.tar.gz)](#archivio-linux-targz)
  - [macOS (Homebrew)](#macos-homebrew)
  - [macOS (.dmg)](#macos-dmg)
  - [Archivio macOS (.tar.gz)](#archivio-macos-targz)
  - [Verificare un download](#verificare-un-download)
- [Compilare dai sorgenti](#compilare-dai-sorgenti)
- [Requisiti](#requisiti)
- [Disinstallare](#disinstallare)

## Arch Linux (AUR)

Su Arch Linux e le sue derivate, installa il pacchetto
[`graphene-term-bin`](https://aur.archlinux.org/packages/graphene-term-bin) dall'AUR con
un helper AUR:

```bash
paru -S graphene-term-bin   # or: yay -S graphene-term-bin
```

Installa il binario dell'ultima versione, il comando `graphene` e una voce di menu,
insieme alle librerie di cui Graphene ha bisogno. Le nuove versioni arrivano con gli
aggiornamenti del sistema (`paru -Syu`). Per il rendering con Vulkan, installa anche
`vulkan-icd-loader`.

## Pacchetti

Ogni versione sulla [pagina delle versioni](https://github.com/marmotz/graphene-term/releases)
include questi file (`<version>` è il numero di versione, come `0.1.3`):

| Sistema                | File                                                  |
|------------------------|-------------------------------------------------------|
| Debian, Ubuntu         | `graphene-term_<version>_amd64.deb`                   |
| Fedora, openSUSE, RHEL | `graphene-term-<version>-1.x86_64.rpm`                |
| Qualsiasi Linux        | `graphene-v<version>-x86_64.AppImage`                 |
| Qualsiasi Linux        | `graphene-v<version>-x86_64-linux-gnu.tar.gz` |
| macOS, Apple Silicon   | `graphene-v<version>-aarch64-apple-darwin.dmg`        |
| macOS, Intel           | `graphene-v<version>-x86_64-apple-darwin.dmg`         |
| macOS, riga di comando | `graphene-v<version>-<arch>-apple-darwin.tar.gz`      |

I file Linux qui sopra sono quelli per i computer x86_64. Su ARM64 (`uname -m` mostra
`aarch64`), prendi invece i file con `arm64` (`.deb`) o `aarch64` (gli altri) nel nome,
e usa questi nomi nei comandi seguenti.

I pacchetti Linux sono compilati su Ubuntu 24.04. Una distribuzione con una libreria C
(glibc) più vecchia potrebbe non eseguirli: in tal caso
[compila dai sorgenti](#compilare-dai-sorgenti).

### Debian, Ubuntu (.deb)

Aggiungi il repository apt di Graphene Term: le nuove versioni arrivano poi con gli
aggiornamenti del sistema (`sudo apt update && sudo apt upgrade`).

```bash
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL https://graphene.marmotz.dev/graphene-term.asc -o /etc/apt/keyrings/graphene-term.asc
echo "deb [signed-by=/etc/apt/keyrings/graphene-term.asc] mirror+https://graphene.marmotz.dev/apt/mirrors.txt ./" \
  | sudo tee /etc/apt/sources.list.d/graphene-term.list
sudo apt update
sudo apt install graphene-term
```

Il repository contiene i pacchetti delle ultime release, per x86_64 e ARM64. apt lo
verifica con la chiave del repository, la cui impronta è
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13`: controllala con
`gpg --show-keys /etc/apt/keyrings/graphene-term.asc`. Il comando richiede `curl`.

Per rimuovere il repository: `sudo rm /etc/apt/sources.list.d/graphene-term.list /etc/apt/keyrings/graphene-term.asc`.

Per installare una sola versione senza il repository, scarica il suo `.deb`:

```bash
sudo apt install ./graphene-term_<version>_amd64.deb
```

Questo installa il comando `graphene` e una voce "Graphene Term" nel menu delle
applicazioni.

### Fedora, openSUSE, RHEL (.rpm)

Aggiungi il repository dnf di Graphene Term: le nuove versioni arrivano allora con gli
aggiornamenti del sistema (`sudo dnf upgrade`).

```bash
sudo curl -fsSL https://graphene.marmotz.dev/rpm/graphene-term.repo -o /etc/yum.repos.d/graphene-term.repo
sudo dnf install graphene-term
```

Il repository contiene i pacchetti delle ultime release, per x86_64 e ARM64. Al primo
utilizzo, dnf chiede di importare la chiave del repository: accettala se la sua impronta è
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13`.
dnf controlla poi con essa i pacchetti e l'indice del repository.

Per rimuovere il repository: `sudo rm /etc/yum.repos.d/graphene-term.repo`.

Per installare una sola versione senza il repository, scarica il suo `.rpm`:

```bash
sudo dnf install ./graphene-term-<version>-1.x86_64.rpm
```

openSUSE non ha un repository: scarica il `.rpm` e installalo con `zypper`.

```bash
sudo zypper install ./graphene-term-<version>-1.x86_64.rpm
```

Come il `.deb`, installa il comando `graphene` e una voce di menu.

### AppImage

L'AppImage è un unico file che si esegue senza installazione:

```bash
chmod +x graphene-v<version>-x86_64.AppImage
./graphene-v<version>-x86_64.AppImage
```

Spostalo dove vuoi, per esempio in `~/.local/bin/graphene`.

### Archivio Linux (.tar.gz)

L'archivio contiene il programma `graphene`, una voce di menu (`graphene.desktop`) e
un'icona (`graphene.svg`). Per installarli per il tuo utente:

```bash
tar -xzf graphene-v<version>-x86_64-linux-gnu.tar.gz
cd graphene-v<version>-x86_64-linux-gnu
install -Dm755 graphene ~/.local/bin/graphene
install -Dm644 graphene.desktop ~/.local/share/applications/graphene.desktop
install -Dm644 graphene.svg ~/.local/share/icons/hicolor/scalable/apps/graphene.svg
```

`~/.local/bin` deve essere nel tuo `PATH` perché la voce di menu trovi `graphene`.

### macOS (Homebrew)

Con [Homebrew](https://brew.sh), installa il cask del tap del progetto. Sceglie la versione per il tuo Mac, Apple Silicon o Intel:

```bash
brew install --cask marmotz/tap/graphene-term
```

Mette **Graphene.app** in Applicazioni e aggiunge il comando `graphene`. Le nuove versioni arrivano poi con `brew upgrade`.

L'app non è autenticata da Apple, quindi macOS ne blocca il primo avvio, di nuovo dopo ogni aggiornamento: consentilo come descritto per il [.dmg](#macos-dmg).

### macOS (.dmg)

1. Scarica il `.dmg` per il tuo Mac: `aarch64` per Apple Silicon (M1 e successivi),
   `x86_64` per Intel.
2. Aprilo e trascina **Graphene.app** in **Applicazioni**.
3. Avvia Graphene da Applicazioni.

L'app è firmata ma non autenticata da Apple, quindi macOS ne blocca il primo avvio. Per
consentirlo, puoi:

- aprire **Impostazioni di Sistema → Privacy e sicurezza** e fare clic su
  **Apri comunque** accanto al messaggio su Graphene, poi confermare; oppure
- eseguire in un terminale:

  ```bash
  xattr -dr com.apple.quarantine /Applications/Graphene.app
  ```

Va fatto solo una volta per versione installata.

### Archivio macOS (.tar.gz)

Per eseguire `graphene` da un altro terminale o da uno script, l'archivio contiene il
solo programma:

```bash
tar -xzf graphene-v<version>-aarch64-apple-darwin.tar.gz
install -m755 graphene-v<version>-aarch64-apple-darwin/graphene /usr/local/bin/graphene
```

Usa l'archivio `x86_64` su un Mac Intel. Se macOS si rifiuta di eseguire il programma
scaricato, rimuovi il contrassegno di quarantena con `xattr -d com.apple.quarantine`.

### Verificare un download

Ogni versione ha anche un file `SHA256SUMS`. Nella cartella che contiene il download:

```bash
sha256sum --ignore-missing -c SHA256SUMS     # Linux
shasum -a 256 --ignore-missing -c SHA256SUMS # macOS
```

I file di ogni versione hanno anche un'attestazione di provenienza, che dimostra che sono
stati compilati dal workflow di pubblicazione di questo repository. Verificala con la
[CLI di GitHub](https://cli.github.com), con l'accesso effettuato a un account GitHub (le
versioni fino alla v0.9.0 non hanno attestazione):

```bash
gh attestation verify <file> --repo marmotz/graphene-term
```

I file `.rpm` delle versioni successive alla v0.9.0 sono anche firmati con la
[chiave di repository di Graphene Term](https://raw.githubusercontent.com/marmotz/graphene-term/main/packaging/repo/graphene-term.asc), la cui impronta è
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13`. Importala una volta, poi
verifica il pacchetto: il risultato deve indicare `signatures OK`.

```bash
sudo rpm --import https://raw.githubusercontent.com/marmotz/graphene-term/main/packaging/repo/graphene-term.asc
rpm --checksig graphene-term-<version>-1.x86_64.rpm
```

## Compilare dai sorgenti

Ti servono:

- **Rust** (stable), installato con [rustup](https://rustup.rs). Il repository fissa
  la toolchain stabile, quindi rustup la sceglie automaticamente.
- **Git** e un **compilatore C**: `build-essential` su Debian e Ubuntu, `gcc` su
  Fedora, gli Xcode Command Line Tools su macOS (`xcode-select --install`).
- **Perl** e **make**, solo su Linux, per compilare l'OpenSSL incluso in Graphene:
  `perl` su Debian e Ubuntu (`build-essential` include `make`), `perl-core` e `make` su
  Fedora.

Poi:

```bash
git clone https://github.com/marmotz/graphene-term.git
cd graphene-term
cargo build --release
```

Il programma è `target/release/graphene`. Copialo nel tuo `PATH`, per esempio:

```bash
install -Dm755 target/release/graphene ~/.local/bin/graphene
```

Su Linux, la voce di menu e l'icona sono in `packaging/` (`graphene.desktop`,
`graphene.svg`); installale come mostrato per l'[archivio Linux](#archivio-linux-targz).

Una versione compilata così funziona accanto a una versione installata: ognuna ha il
proprio processo in background, e riprende solo le proprie finestre.

Per lavorare su Graphene stesso, vedi la
[guida allo sviluppo](../dev/development.md) (in inglese).

## Requisiti

- Una scheda grafica con driver Vulkan o OpenGL su Linux (Metal su macOS).
- Su Linux, un desktop Wayland o X11. Graphene carica le librerie di Wayland, X11 e
  tastiera (`libxkbcommon`) che il tuo desktop già fornisce.
- Uno sfondo traslucido (`background_opacity`) richiede un compositor su Linux.
- Su Linux, il salvataggio in un file dei blocchi esportati apre la finestra di dialogo
  del portale desktop XDG, o di `zenity` senza portale; senza nessuno dei due non si apre
  nulla.

## Disinstallare

| Installato con  | Rimuovere con                                                   |
|-----------------|-----------------------------------------------------------------|
| AUR             | `sudo pacman -R graphene-term-bin`                              |
| `.deb`          | `sudo apt remove graphene-term`                                 |
| `.rpm`          | `sudo dnf remove graphene-term` o `sudo zypper remove graphene-term` |
| AppImage        | eliminare il file                                               |
| `.tar.gz`       | eliminare i file copiati                                        |
| Homebrew        | `brew uninstall --cask graphene-term`                           |
| `.dmg`          | spostare **Graphene.app** nel Cestino                           |

Le tue impostazioni restano nella cartella di configurazione (vedi
[Configurazione](configuration.md#posizione-dei-file)); eliminala per rimuovere anche
quelle.
