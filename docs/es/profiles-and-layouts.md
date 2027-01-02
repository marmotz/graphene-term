[English](../en/profiles-and-layouts.md) · [Français](../fr/profiles-and-layouts.md) · [Deutsch](../de/profiles-and-layouts.md) · [Italiano](../it/profiles-and-layouts.md)

# Perfiles y disposiciones

Un **perfil** es un conjunto de ajustes con nombre para un panel: el programa que
inicia, su directorio, su entorno y sus colores.

Una **disposición** es una organización con nombre de pestañas y divisiones, con lo que inicia cada uno de sus paneles.

- [Archivos de perfil](#archivos-de-perfil)
- [Claves de un perfil](#claves-de-un-perfil)
- [Colores de un panel](#colores-de-un-panel)
- [Fuente de un panel](#fuente-de-un-panel)
- [Color de pestaña de un perfil](#color-de-pestaña-de-un-perfil)
- [Perfil predeterminado](#perfil-predeterminado)
- [Cambio automático](#cambio-automático)
- [Editar en los ajustes](#editar-en-los-ajustes)
- [Sesiones guardadas](#sesiones-guardadas)
- [Archivos de disposición](#archivos-de-disposición)
- [Abrir una disposición](#abrir-una-disposición)
- [Apertura al iniciar](#apertura-al-iniciar)
- [Atajos, paleta y menú](#atajos-paleta-y-menú)
- [Guardar la ventana como disposición](#guardar-la-ventana-como-disposición)
- [Editar las disposiciones en los ajustes](#editar-las-disposiciones-en-los-ajustes)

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
| `tab_color` | Color de las pestañas cuyo panel activo tiene este perfil: `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` o `#rrggbb`. Véase [color de pestaña de un perfil](#color-de-pestaña-de-un-perfil). |
| `[font]` | `family`, `size` (puntos de 6 a 72, o `"+2"` / `"-1"` respecto a `font.size`), `line_height`, `letter_spacing`, `fallback`, y la familia y el estilo `bold_*`, `italic_*` y `bold_italic_*`. Véase [fuente de un panel](#fuente-de-un-panel). |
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
- `line_height` (1,0 a 2,0) y `letter_spacing` (-2 a 10 píxeles lógicos) fijan el espacio entre
  líneas y entre caracteres. Sin ellas, el panel usa las de
  [`[font]`](configuration.md#font).
- `fallback` enumera las familias que se prueban para los caracteres que no tiene la
  fuente. Sustituye a `font.fallback`, no se añade a ella; `[]` quita la lista en el panel.
- `bold_family`, `bold_style`, `italic_family`, `italic_style`, `bold_italic_family` y
  `bold_italic_style` eligen las fuentes de la negrita y la cursiva. Cada clave sustituye
  por sí sola la de [`[font]`](configuration.md#font); una clave ausente o vacía la conserva.
- El [zoom del panel](keybindings.md#desplazamiento-y-tamaño-de-fuente) se aplica encima, y
  restablecerlo vuelve al tamaño del perfil.
- Las ligaduras y `font.features` son los de `config.toml` en todos los paneles.

Guardar el perfil o la configuración cambia al momento la fuente de los paneles abiertos.

## Color de pestaña de un perfil

`tab_color` colorea la pestaña mientras un panel del perfil es su panel activo: la pestaña
de su shell de producción se pone roja y recupera su aspecto normal al pasar a otro panel.

- Los colores con nombre son los del tema de la ventana, no los del perfil.
- Un [color dado a la pestaña](tabs-and-panes.md#colores-de-las-pestañas) tiene prioridad
  sobre el del perfil.
- Las reglas de [cambio automático](#cambio-automático) lo cambian como el resto del
  aspecto.

## Perfil predeterminado

`profiles.default` indica el perfil de los paneles abiertos sin ninguno: el primer
panel, las pestañas nuevas y las divisiones. Elíjalo en la sección **Perfiles** de la
[ventana de ajustes](configuration.md#ventana-de-ajustes) (la disposición predeterminada en
su sección **Diseños**), o en `config.toml`:

```toml
[profiles]
default = "work"
```

Con `graphene -e <programa>`, el programa se ejecuta en el primer panel en lugar de la
orden del perfil, en el directorio desde el que lo lanzó; las variables del perfil se
siguen aplicando.

## Cambio automático

Las reglas cambian el aspecto de un panel según lo que se ejecuta en él: un fondo rojo
mientras es `root` o está en un host de producción, una fuente más grande en la carpeta de
sus presentaciones. Se escriben en `config.toml`, cada una con un `profile` y una
condición `when`:

```toml
# config.toml
[[profiles.rules]]
profile = "danger"
when = 'user == "root" || host ~ "prod*"'

[[profiles.rules]]
profile = "big"
when = 'dir ~ "~/slides/**" && !(command == "vim")'
```

| Campo | Qué contiene |
|-------|--------------|
| `user` | El usuario del programa en primer plano, `root` bajo `sudo`. En una sesión ssh, aquel con el que se conectó. |
| `host` | El host de una [sesión ssh](command-blocks.md), sin el usuario: tanto su `HostName` como el nombre que escribió para él, como un alias de `~/.ssh/config`. Solo se rellena ahí. |
| `dir` | El directorio actual, el del host en una sesión ssh. `~` al principio representa el directorio personal de ese lugar. |
| `command` | El programa en primer plano, su shell cuando espera una orden. En una sesión ssh, solo mientras se ejecuta una orden. |

- `==` y `!=` comparan el valor entero. `~` y `!~` lo comparan con un patrón: `*` es
  cualquier texto, `?` un carácter. En `dir`, `*` y `?` no salen de un directorio y `**`
  los atraviesa: `~/slides/**` es ese directorio y todo lo que contiene.
- `&&`, `||`, `!` y los paréntesis combinan las pruebas; `&&` tiene prioridad sobre `||`.
  Las cadenas van entre comillas dobles, `\"` y `\\` representan una comilla y una barra
  invertida.
- Una prueba sobre un valor que el panel no tiene es falsa, incluidas `!=` y `!~`:
  `host != "prod"` es falsa en su máquina, `!(host == "prod")` es verdadera.
- Una prueba `host` con `==` o `~` es verdadera cuando coincide alguno de los dos nombres:
  tras `ssh prod`, con `HostName 10.0.0.1`, se aplican tanto `host ~ "prod*"` como
  `host ~ "10.*"`. `!=` y `!~` son lo contrario, verdaderas cuando no coincide ninguno. Los
  nombres solo se conocen con la [integración con el shell](command-blocks.md#sesiones-ssh)
  activa en el host, es decir, no en el modo `off`.
- Solo se aplica el aspecto del perfil: tema, colores, fuente y color de pestaña. Un programa ya iniciado
  conserva su orden, su directorio y sus variables.
- Cuando varias reglas coinciden, se suman en el orden del archivo: la primera que fija un
  valor lo conserva, las siguientes fijan el resto, y el perfil del panel va al final.
- Cuando ya no coincide ninguna regla, el panel recupera su aspecto.

Una condición mal escrita se señala en el aviso superior con su columna, y la regla se
ignora. Los paneles se examinan poco después de mostrar salida, como mucho una vez por
segundo. En macOS, un panel que no pasa por el servidor en segundo plano da su shell como
`command`.

## Editar en los ajustes

La sección **Perfiles** de la [ventana de ajustes](configuration.md#ventana-de-ajustes) edita todo lo
anterior sin abrir ningún archivo:

- **Perfil predeterminado**, arriba.
- **Perfiles**: la lista a la izquierda, con **Perfil nuevo**, **Duplicar**, **Renombrar** y
  **Eliminar**; los campos del perfil seleccionado a la derecha. Una orden se escribe en una
  línea, con comillas alrededor de una palabra que contenga espacios; un campo vacío quita
  su clave. Renombrar un perfil actualiza el perfil predeterminado, las reglas, las
  disposiciones y los atajos que lo nombran.
- **Reglas**: una fila cada una, con su perfil y su condición, comprobada mientras escribe.
  Las flechas cambian su prioridad. Una regla nueva se añade cuando su condición es válida.

Los cambios se escriben enseguida en los archivos y conservan sus comentarios.

## Sesiones guardadas

Un panel recuerda su perfil: la [restauración de sesión](configuration.md#window)
vuelve a iniciar su orden y sus variables, en el directorio en el que estaba el panel.
Una ventana recuperada con sus programas los conserva tal cual.

## Archivos de disposición

Cada disposición es un archivo de la carpeta `layouts`, junto a `config.toml`
(`~/.config/graphene/layouts/` en Linux). Su nombre es el del archivo sin `.toml`.
Enumera las pestañas en tablas `[[tab]]`:

```toml
# layouts/dev.toml
[[tab]]
title = "api"
active = true

[tab.split]
direction = "right"
ratio = 0.6

[tab.split.first]
profile = "server"

[tab.split.second.split]
direction = "down"

[tab.split.second.split.first]
command = ["npm", "run", "dev"]
cwd = "~/work/api/front"

[tab.split.second.split.second]
profile = "prod"
focus = true

[[tab]]
title = "notes"
[tab.pane]
cwd = "~/notes"
```

Una pestaña contiene un panel, `[tab.pane]`, o una división, `[tab.split]`. Una
división tiene un lado `first` y un lado `second`, y cada uno es un panel o a su vez
una `split`.

| Clave | Efecto |
|-----|--------------|
| `title` | Título de la pestaña. Sin ella, el título automático. |
| `active` | La pestaña que se muestra al abrir la disposición; si no, la primera. |
| `direction` | `"right"` pone `first` a la izquierda, `"down"` lo pone arriba. |
| `ratio` | Parte de `first`, entre 0 y 1, 0.5 de forma predeterminada. Un panel nunca es menor de 10 columnas por 3 líneas. |
| `profile` | [Perfil](#archivos-de-perfil) del panel; si no, el predeterminado. |
| `command`, `cwd`, `[env]` | Lo que inicia el panel, en lugar de lo que dice su perfil. `command` se escribe en su shell, que sigue abierto cuando termina. Sin `cwd` aquí ni en el perfil, el directorio del panel activo; un directorio que ya no existe da su ancestro más cercano. |
| `focus` | El panel con el teclado en su pestaña; si no, el primero. |
| `color` | [Color](tabs-and-panes.md#colores-de-las-pestañas) de la pestaña: `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` o `#rrggbb`. Sin él, el del perfil. |
| `icon` | [Icono](tabs-and-panes.md#iconos-de-las-pestañas) de la pestaña: `shell`, `editor`, `ssh`, `docker`, `kubernetes`, `git`, `python`, `rust`, `javascript`, `java`, `database`, `build`, `packages`, `files`, `pager`, `monitor`, `network`, `assistant` o `program`. Sin él, el icono automático. |
| `group` | `name` del `[[group]]` de la pestaña. Las pestañas de un grupo se juntan. |
| `name`, `color`, `collapsed` | De un `[[group]]`: el nombre del [grupo](tabs-and-panes.md#grupos-de-pestañas), único en el archivo, su color (escrito como el de una pestaña; sin él se elige uno) y si se abre contraído. El grupo de la pestaña mostrada se abre desplegado. |

Las pestañas también pueden tener un color, un icono y un grupo. Un grupo es una tabla
`[[group]]`, que sus pestañas nombran:

```toml
[[group]]
name = "api"
color = "green"
collapsed = false

[[tab]]
group = "api"
color = "#aa3355"
icon = "docker"
[tab.pane]
```

Un error se describe en el aviso al abrir la disposición, y el resto del archivo se
aplica.

## Abrir una disposición

Sus pestañas se añaden después de la última de la ventana, que muestra la activa. No
se cierra nada ni se detiene ningún programa. Un panel que no puede iniciarse se omite.

## Apertura al iniciar

`window.startup` indica qué abre un inicio. Elíjalo en la sección **Ventana** de la
[ventana de ajustes](configuration.md#ventana-de-ajustes), o en `config.toml`:

```toml
[window]
startup = "layout"

[layouts]
default = "dev"
```

- `"fresh"` (predeterminado): una ventana con un solo panel.
- `"session"`: las ventanas de la última sesión, consulte la
  [restauración de la sesión](configuration.md#window).
- `"layout"`: la disposición nombrada en `layouts.default`. Si no está definida o no se
  puede leer, la ventana se abre con un solo panel y el aviso explica por qué.
- `"picker"`: una lista pregunta qué abrir: la última sesión si la hay, una disposición
  o una ventana vacía. Se busca como en la paleta de comandos; `Esc` conserva la ventana
  vacía. Sin sesión ni disposición, no se pregunta nada.

`graphene --layout <nombre>` abre la disposición `<nombre>`, diga lo que diga
`window.startup`. No se puede combinar con `-e`, `-E`, `--quick` ni `--restore-session`.

Una disposición abierta al iniciar ocupa el lugar del panel vacío de la ventana. El
[quick terminal](quick-terminal.md), `-e`, `-E` y `--no-restore` no abren ninguna
disposición ni preguntan nada.

## Atajos, paleta y menú

Una vez creados los perfiles y las disposiciones, ejecútelos desde:

- la flecha junto al `+` de la barra de pestañas (debajo cuando la barra está en un lado):
  una pestaña nueva de cada perfil, el predeterminado primero y señalado, cada
  disposición y **Guardar como disposición**;
- la [paleta de comandos](tabs-and-panes.md#paleta-de-comandos): **Abrir la disposición**,
  **Nueva pestaña**, **Dividir a la derecha** y **Dividir abajo** para cada perfil, y
  **Guardar como disposición**;
- un script, con [`graphene ctl`](remote-control.md#abrir-ventanas-pestañas-y-paneles):
  `new-tab --profile prod` u `open-layout dev`;
- un atajo propio, definido en el grupo **Disposiciones y perfiles** de la sección
  **Teclado** de la [ventana de ajustes](configuration.md#ventana-de-ajustes), o en
  [`keybindings.toml`](keybindings.md#nombres-de-las-acciones):

```toml
[keybindings]
"Ctrl+Alt+P" = "new_tab_profile:prod"
"Ctrl+Alt+D" = "open_layout:dev"
```

Un atajo que nombra un perfil o una disposición sin archivo se conserva: al pulsarlo se
indica en el aviso superior.

## Guardar la ventana como disposición

La ventana se guarda tal como está: pestañas, divisiones y sus tamaños, títulos,
colores e iconos que haya elegido, grupos, pestaña y paneles activos, directorio y perfil de cada panel. Los programas en
ejecución no se guardan: un panel vuelve a iniciar su shell, o la orden de su perfil.
Un nombre ya usado pide confirmación antes de reemplazar el archivo.

## Editar las disposiciones en los ajustes

La sección **Diseños** de la [ventana de ajustes](configuration.md#ventana-de-ajustes)
edita las disposiciones sin abrir ningún archivo:

- **Disposición predeterminada**, arriba: la que se abre al iniciar con
  `window.startup = "layout"`.
- La lista a la izquierda, con **Nuevo diseño**, **Guardar la ventana…**, **Renombrar** y
  **Eliminar**. Renombrar una disposición actualiza la predeterminada y los atajos que la abren.
- A la derecha, las pestañas de la disposición: añádalas, cámbieles el nombre, muévalas,
  quítelas y elija la que se muestra al abrirla.
- Encima de la vista previa, el color, el icono y el grupo de la pestaña. Escriba un nombre
  para crear un grupo y después cámbiele el nombre, coloréelo, haga que se abra contraído o
  desagrupe sus pestañas.
- Debajo, una vista previa a escala de la pestaña. Haga clic en un panel para editar su
  perfil, su comando, su carpeta, sus variables y si es el activo; divídalo a la derecha o
  abajo, o quítelo; arrastre un borde para cambiar su tamaño.

Los cambios se escriben enseguida en el archivo y se conservan sus comentarios. Un archivo
con un error se muestra con sus errores y no se modifica hasta que lo corrija a mano.
