[English](../en/profiles-and-layouts.md) · [Français](../fr/profiles-and-layouts.md) · [Deutsch](../de/profiles-and-layouts.md) · [Italiano](../it/profiles-and-layouts.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Perfiles y disposiciones

Un **perfil** es un conjunto de ajustes con nombre para un panel: el programa que
inicia, su directorio y su entorno.

- [Archivos de perfil](#archivos-de-perfil)
- [Claves de un perfil](#claves-de-un-perfil)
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
| `theme` | Nombre de un tema. Se comprueba, aún no se aplica. |
| `[font]` | `family`, y `size`: puntos de 6 a 72, o `"+2"` / `"-1"` respecto a `font.size`. Se comprueba, aún no se aplica. |
| `[colors]`, `[ui]` | Colores que sustituyen a los del tema, con las claves de un [archivo de tema](themes.md). Se comprueban, aún no se aplican. |

Un archivo se lee clave por clave: un error se describe en el aviso de la parte
superior de la ventana, con el archivo, la línea y la clave, y el resto del perfil se
aplica. Al guardar un perfil se vuelve a leer: vale para los paneles abiertos después.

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
