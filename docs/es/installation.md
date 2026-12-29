[English](../en/installation.md) · [Français](../fr/installation.md) · [Deutsch](../de/installation.md) · [Italiano](../it/installation.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Instalación

Graphene Term funciona en Linux (x86_64 y ARM64) y macOS (Apple Silicon e Intel). Instale un
paquete de una versión publicada, o compílelo desde el código fuente.

- [Arch Linux (AUR)](#arch-linux-aur)
- [Paquetes](#paquetes)
  - [Debian, Ubuntu (.deb)](#debian-ubuntu-deb)
  - [Fedora, openSUSE, RHEL (.rpm)](#fedora-opensuse-rhel-rpm)
  - [AppImage](#appimage)
  - [Archivo para Linux (.tar.gz)](#archivo-para-linux-targz)
  - [macOS (Homebrew)](#macos-homebrew)
  - [macOS (.dmg)](#macos-dmg)
  - [Archivo para macOS (.tar.gz)](#archivo-para-macos-targz)
  - [Verificar una descarga](#verificar-una-descarga)
- [Compilar desde el código fuente](#compilar-desde-el-código-fuente)
- [Requisitos](#requisitos)
- [Desinstalar](#desinstalar)

## Arch Linux (AUR)

En Arch Linux y sus derivadas, instale el paquete
[`graphene-term-bin`](https://aur.archlinux.org/packages/graphene-term-bin) del AUR con
un asistente de AUR:

```bash
paru -S graphene-term-bin   # or: yay -S graphene-term-bin
```

Instala el binario de la última versión, el comando `graphene` y una entrada de menú,
junto con las bibliotecas que Graphene necesita. Las nuevas versiones llegan con las
actualizaciones de su sistema (`paru -Syu`). Para el renderizado con Vulkan, instale
también `vulkan-icd-loader`.

## Paquetes

Cada versión de la [página de versiones](https://github.com/marmotz/graphene-term/releases)
incluye estos archivos (`<version>` es el número de versión, como `0.1.3`):

| Sistema                | Archivo                                               |
|------------------------|-------------------------------------------------------|
| Debian, Ubuntu         | `graphene-term_<version>_amd64.deb`                   |
| Fedora, openSUSE, RHEL | `graphene-term-<version>-1.x86_64.rpm`                |
| Cualquier Linux        | `graphene-v<version>-x86_64.AppImage`                 |
| Cualquier Linux        | `graphene-v<version>-x86_64-linux-gnu.tar.gz` |
| macOS, Apple Silicon   | `graphene-v<version>-aarch64-apple-darwin.dmg`        |
| macOS, Intel           | `graphene-v<version>-x86_64-apple-darwin.dmg`         |
| macOS, línea de comandos | `graphene-v<version>-<arch>-apple-darwin.tar.gz`    |

Los archivos para Linux de la tabla son los de los equipos x86_64. En ARM64 (`uname -m`
muestra `aarch64`), use en su lugar los archivos con `arm64` (`.deb`) o `aarch64` (los
demás) en el nombre, y esos nombres en los comandos siguientes.

Los paquetes para Linux se compilan en Ubuntu 24.04. Una distribución con una biblioteca
C (glibc) más antigua puede no ejecutarlos: en ese caso
[compile desde el código fuente](#compilar-desde-el-código-fuente).

### Debian, Ubuntu (.deb)

Añada el repositorio apt de Graphene Term: las nuevas versiones llegan después con las
actualizaciones del sistema (`sudo apt update && sudo apt upgrade`).

```bash
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL https://graphene.marmotz.dev/graphene-term.asc -o /etc/apt/keyrings/graphene-term.asc
echo "deb [signed-by=/etc/apt/keyrings/graphene-term.asc] mirror+https://graphene.marmotz.dev/apt/mirrors.txt ./" \
  | sudo tee /etc/apt/sources.list.d/graphene-term.list
sudo apt update
sudo apt install graphene-term
```

El repositorio contiene los paquetes de las últimas versiones, para x86_64 y ARM64. apt
lo verifica con la clave del repositorio, cuya huella es
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13`: compruébela con
`gpg --show-keys /etc/apt/keyrings/graphene-term.asc`. El comando necesita `curl`.

Para quitar el repositorio: `sudo rm /etc/apt/sources.list.d/graphene-term.list /etc/apt/keyrings/graphene-term.asc`.

Para instalar una sola versión sin el repositorio, descargue su `.deb`:

```bash
sudo apt install ./graphene-term_<version>_amd64.deb
```

Esto instala el comando `graphene` y una entrada "Graphene Term" en el menú de
aplicaciones.

### Fedora, openSUSE, RHEL (.rpm)

Añade el repositorio dnf de Graphene Term: las nuevas versiones llegan entonces con las
actualizaciones del sistema (`sudo dnf upgrade`).

```bash
sudo curl -fsSL https://graphene.marmotz.dev/rpm/graphene-term.repo -o /etc/yum.repos.d/graphene-term.repo
sudo dnf install graphene-term
```

El repositorio contiene los paquetes de las últimas versiones, para x86_64 y ARM64. En
el primer uso, dnf pide importar la clave del repositorio: acéptala si su huella es
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13`.
Después dnf comprueba con ella los paquetes y el índice del repositorio.

Para quitar el repositorio: `sudo rm /etc/yum.repos.d/graphene-term.repo`.

Para instalar una sola versión sin el repositorio, descarga su `.rpm`:

```bash
sudo dnf install ./graphene-term-<version>-1.x86_64.rpm
```

openSUSE no tiene repositorio: descarga el `.rpm` e instálalo con `zypper`.

```bash
sudo zypper install ./graphene-term-<version>-1.x86_64.rpm
```

Como el `.deb`, instala el comando `graphene` y una entrada de menú.

### AppImage

La AppImage es un único archivo que se ejecuta sin instalación:

```bash
chmod +x graphene-v<version>-x86_64.AppImage
./graphene-v<version>-x86_64.AppImage
```

Muévala donde quiera, por ejemplo a `~/.local/bin/graphene`.

### Archivo para Linux (.tar.gz)

El archivo contiene el programa `graphene`, una entrada de menú (`graphene.desktop`) y
un icono (`graphene.svg`). Para instalarlos para su usuario:

```bash
tar -xzf graphene-v<version>-x86_64-linux-gnu.tar.gz
cd graphene-v<version>-x86_64-linux-gnu
install -Dm755 graphene ~/.local/bin/graphene
install -Dm644 graphene.desktop ~/.local/share/applications/graphene.desktop
install -Dm644 graphene.svg ~/.local/share/icons/hicolor/scalable/apps/graphene.svg
```

`~/.local/bin` debe estar en su `PATH` para que la entrada de menú encuentre
`graphene`.

### macOS (Homebrew)

Con [Homebrew](https://brew.sh), instale el cask del tap del proyecto. Elige la versión de su Mac, Apple Silicon o Intel:

```bash
brew install --cask marmotz/tap/graphene-term
```

Coloca **Graphene.app** en Aplicaciones y añade el comando `graphene`. Las nuevas versiones llegan después con `brew upgrade`.

La aplicación no está notarizada, así que macOS bloquea su primer arranque, y de nuevo tras cada actualización: permítala como se describe para el [.dmg](#macos-dmg).

### macOS (.dmg)

1. Descargue el `.dmg` para su Mac: `aarch64` para Apple Silicon (M1 y posteriores),
   `x86_64` para Intel.
2. Ábralo y arrastre **Graphene.app** a **Aplicaciones**.
3. Inicie Graphene desde Aplicaciones.

La aplicación está firmada pero no notarizada por Apple, así que macOS bloquea su primer
inicio. Para permitirlo, puede:

- abrir **Ajustes del Sistema → Privacidad y seguridad** y hacer clic en
  **Abrir igualmente** junto al mensaje sobre Graphene, y luego confirmar; o
- ejecutar en un terminal:

  ```bash
  xattr -dr com.apple.quarantine /Applications/Graphene.app
  ```

Solo tiene que hacerlo una vez por versión instalada.

### Archivo para macOS (.tar.gz)

Para ejecutar `graphene` desde otro terminal o un script, el archivo contiene el
programa solo:

```bash
tar -xzf graphene-v<version>-aarch64-apple-darwin.tar.gz
install -m755 graphene-v<version>-aarch64-apple-darwin/graphene /usr/local/bin/graphene
```

Use el archivo `x86_64` en un Mac con Intel. Si macOS se niega a ejecutar el programa
descargado, quítele la marca de cuarentena con `xattr -d com.apple.quarantine`.

### Verificar una descarga

Cada versión tiene también un archivo `SHA256SUMS`. En la carpeta que contiene su
descarga:

```bash
sha256sum --ignore-missing -c SHA256SUMS     # Linux
shasum -a 256 --ignore-missing -c SHA256SUMS # macOS
```

Los archivos de cada versión tienen también una atestación de procedencia, que muestra que
los ha construido el flujo de publicación de este repositorio. Compruébela con la
[CLI de GitHub](https://cli.github.com), con la sesión iniciada en una cuenta de GitHub (las
versiones hasta la v0.9.0 no tienen atestación):

```bash
gh attestation verify <file> --repo marmotz/graphene-term
```

Los archivos `.rpm` de las versiones posteriores a la v0.9.0 también están firmados con la
[clave de repositorio de Graphene Term](https://raw.githubusercontent.com/marmotz/graphene-term/main/packaging/repo/graphene-term.asc), cuya huella es
`B039 97CF A60C FD6F B9B9  FA66 54D4 C861 48A9 3A13`. Impórtela una vez y después
compruebe el paquete: el resultado debe indicar `signatures OK`.

```bash
sudo rpm --import https://raw.githubusercontent.com/marmotz/graphene-term/main/packaging/repo/graphene-term.asc
rpm --checksig graphene-term-<version>-1.x86_64.rpm
```

## Compilar desde el código fuente

Necesita:

- **Rust** (estable), instalado con [rustup](https://rustup.rs). El repositorio fija la
  toolchain estable, así que rustup la elige automáticamente.
- **Git** y un **compilador de C**: `build-essential` en Debian y Ubuntu, `gcc` en
  Fedora, las Xcode Command Line Tools en macOS (`xcode-select --install`).
- **Perl** y **make**, solo en Linux, para compilar el OpenSSL incluido en Graphene:
  `perl` en Debian y Ubuntu (`build-essential` aporta `make`), `perl-core` y `make` en
  Fedora.

Después:

```bash
git clone https://github.com/marmotz/graphene-term.git
cd graphene-term
cargo build --release
```

El programa es `target/release/graphene`. Cópielo en su `PATH`, por ejemplo:

```bash
install -Dm755 target/release/graphene ~/.local/bin/graphene
```

En Linux, la entrada de menú y el icono están en `packaging/` (`graphene.desktop`,
`graphene.svg`); instálelos como se muestra para el
[archivo para Linux](#archivo-para-linux-targz).

Una versión compilada así se ejecuta junto a una versión instalada: cada una tiene su
propio proceso en segundo plano, y solo recupera sus propias ventanas.

Para trabajar en el propio Graphene, consulte la
[guía de desarrollo](../dev/development.md) (en inglés).

## Requisitos

- Una tarjeta gráfica con controladores Vulkan u OpenGL en Linux (Metal en macOS).
- En Linux, un escritorio Wayland o X11. Graphene carga las bibliotecas de Wayland, X11
  y teclado (`libxkbcommon`) que su escritorio ya proporciona.
- Un fondo translúcido (`background_opacity`) necesita un compositor en Linux.
- En Linux, guardar en un archivo los bloques exportados abre el cuadro de diálogo del
  portal de escritorio XDG, o de `zenity` si no hay portal; sin ninguno, no se abre nada.

## Desinstalar

| Instalado con   | Eliminar con                                                    |
|-----------------|-----------------------------------------------------------------|
| AUR             | `sudo pacman -R graphene-term-bin`                              |
| `.deb`          | `sudo apt remove graphene-term`                                 |
| `.rpm`          | `sudo dnf remove graphene-term` o `sudo zypper remove graphene-term` |
| AppImage        | borrar el archivo                                               |
| `.tar.gz`       | borrar los archivos que copió                                   |
| Homebrew        | `brew uninstall --cask graphene-term`                           |
| `.dmg`          | mover **Graphene.app** a la Papelera                            |

Sus ajustes se quedan en la carpeta de configuración (consulte
[Configuración](configuration.md#ubicación-de-los-archivos)); bórrela para eliminarlos
también.
