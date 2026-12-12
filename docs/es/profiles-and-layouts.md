[English](../en/profiles-and-layouts.md) · [Français](../fr/profiles-and-layouts.md) · [Deutsch](../de/profiles-and-layouts.md) · [Italiano](../it/profiles-and-layouts.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Perfiles y disposiciones

Un **perfil** es un conjunto de ajustes con nombre para un panel: el programa que
inicia, su directorio, su entorno y sus colores.

- [Archivos de perfil](#archivos-de-perfil)
- [Claves de un perfil](#claves-de-un-perfil)
- [Colores de un panel](#colores-de-un-panel)
- [Fuente de un panel](#fuente-de-un-panel)
- [Perfil predeterminado](#perfil-predeterminado)
- [Sesiones guardadas](#sesiones-guardadas)

## Archivos de perfil

Cada perfil es un archivo de la carpeta `profiles`, junto a `config.toml`
(`~/.config/graphene/profiles/` en Linux). Su nombre es el del archivo sin `.toml`.
Todas las claves son opcionales:

```toml
# profiles/prod.toml
command = ["ssh", "prod"]
cwd = "~/work/api"
theme = "gruvbox-dark"

[env]
AWS_PROFILE = "prod"

[font]
family = "JetBrains Mono"
size = 14

[colors]
background = "#3b0000"
```

## Claves de un perfil

| Clave | Qué hace |
|-------|----------|
| `command` | Programa que se ejecuta en lugar de su shell, seguido de sus argumentos. Sin ella, su shell arranca con su integración. |
| `cwd` | Directorio inicial, `~` para su carpeta personal. Sin ella, el directorio del panel activo. Un directorio que ya no existe da su antecesor más cercano. |
| `[env]` | Variables añadidas al entorno del programa. |
| `theme` | Tema del panel, por su nombre: véase [colores de un panel](#colores-de-un-panel). |
| `[font]` | `family`, y `size`: puntos de 6 a 72, o `"+2"` / `"-1"` respecto a `font.size`. Véase [fuente de un panel](#fuente-de-un-panel). |
| `[colors]`, `[ui]` | Colores que sustituyen a los del tema, con las claves de un [archivo de tema](themes.md). |

Un archivo se lee clave por clave: un error se describe en el aviso de la parte
superior de la ventana, con el archivo, la línea y la clave, y el resto del perfil se
aplica. Al guardar un perfil se vuelve a leer: sus colores valen enseguida para
los paneles abiertos; su orden, directorio y variables, para los abiertos después.

## Colores de un panel

`theme` y `[colors]` / `[ui]` cambian la cuadrícula y la barra de título de los paneles
del perfil: un fondo rojo para producción, por ejemplo. La barra de pestañas, el aviso,
los menús, los diálogos y los ajustes conservan el tema de la ventana.

- `theme` nombra un tema incluido o [un tema propio](themes.md). Sin él, el perfil parte
  del tema de la ventana.
- `[colors]` y `[ui]` sustituyen algunos colores de ese tema, los demás se mantienen.
- Un tema inexistente se indica en el aviso, y el panel conserva el tema de la ventana.

Guardar el perfil, su archivo de tema o la configuración cambia enseguida los colores de
los paneles abiertos.

## Fuente de un panel

`[font]` cambia la fuente de la rejilla de los paneles del perfil. Las barras de título y
el resto de la interfaz conservan la suya.

- `family` nombra la fuente de la rejilla. Sin ella, el panel usa `font.family`.
- `size` es un número de puntos, de 6 a 72, o una cadena con signo como `"+2"` o `"-1"`
  que se suma a `font.size`. Sin ella, el panel usa `font.size`.
- El [zoom del panel](keybindings.md#desplazamiento-y-tamaño-de-fuente) se aplica encima, y
  restablecerlo vuelve al tamaño del perfil.
- Las ligaduras y `font.features` son los de `config.toml` en todos los paneles.

Guardar el perfil o la configuración cambia al momento la fuente de los paneles abiertos.

## Perfil predeterminado

`profiles.default` indica el perfil de los paneles abiertos sin ninguno: el primer
panel, las pestañas nuevas y las divisiones. Elíjalo en la sección **Perfiles** de la
[pestaña de ajustes](configuration.md#pestaña-de-ajustes), o en `config.toml`:

```toml
[profiles]
default = "work"
```

Con `graphene -e <programa>`, el programa se ejecuta en el primer panel en lugar de la
orden del perfil, en el directorio desde el que lo lanzó; las variables del perfil se
siguen aplicando.

## Sesiones guardadas

Un panel recuerda su perfil: la [restauración de sesión](configuration.md#window)
vuelve a iniciar su orden y sus variables, en el directorio en el que estaba el panel.
Una ventana recuperada con sus programas los conserva tal cual.
