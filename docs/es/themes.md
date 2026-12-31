[English](../en/themes.md) · [Français](../fr/themes.md) · [Deutsch](../de/themes.md) · [Italiano](../it/themes.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Temas

Un tema fija los colores del terminal (texto, fondo, cursor, selección, los 16 colores
ANSI) y de la interfaz de Graphene (barra de pestañas, bordes de los paneles, paleta de
comandos, avisos).

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

- [Elegir un tema](#elegir-un-tema)
- [Temas integrados](#temas-integrados)
- [Seguir el modo claro/oscuro del sistema](#seguir-el-modo-clarooscuro-del-sistema)
- [Contraste mínimo](#contraste-mínimo)
- [Temas personalizados](#temas-personalizados)
- [Importar un tema](#importar-un-tema)
- [Editor de temas](#editor-de-temas)
- [Formato de los archivos de tema](#formato-de-los-archivos-de-tema)
- [Fondo translúcido](#fondo-translúcido)

## Elegir un tema

Cualquiera de estos cambia el tema al instante:

- clic derecho en la ventana, luego **Temas**: señalar un tema (o llegar a él con las
  teclas de flecha) lo previsualiza en el terminal, y cerrar el menú sin elegir ninguno
  restaura los colores. Cuando los temas no caben todos en la altura de la ventana, la
  última fila, **Más...**, abre los siguientes;
- la sección **Tema** de la ventana de ajustes (`Ctrl+,`);
- `name` en la sección `[theme]` del [archivo de configuración](configuration.md):

  ```toml
  [theme]
  name = "gruvbox-dark"
  ```

El menú y la ventana de ajustes escriben el mismo ajuste en el archivo de configuración.

Un [perfil](profiles-and-layouts.md#colores-de-un-panel) puede dar a algunos paneles
un tema propio.

## Temas integrados

| Nombre                    | Tipo                   |
|---------------------------|------------------------|
| `graphene-night`          | oscuro (por defecto)   |
| `graphene-day`            | claro                  |
| `graphene-contrast-dark`  | oscuro, alto contraste |
| `graphene-contrast-light` | claro, alto contraste  |
| `solarized-dark`          | oscuro                 |
| `solarized-light`         | claro                  |
| `gruvbox-dark`            | oscuro                 |
| `gruvbox-light`           | claro                  |
| `catppuccin-mocha`        | oscuro                 |
| `catppuccin-latte`        | claro                  |
| `dracula`                 | oscuro                 |
| `nord`                    | oscuro                 |
| `tokyo-night`             | oscuro                 |
| `one-dark`                | oscuro                 |
| `rose-pine`               | oscuro                 |
| `rose-pine-dawn`          | claro                  |
| `everforest-dark`         | oscuro                 |
| `kanagawa`                | oscuro                 |
| `ayu-dark`                | oscuro                 |
| `nightfox`                | oscuro                 |

En los dos temas de alto contraste, el texto y los colores ANSI alcanzan al menos 7:1
sobre el fondo, salvo el negro en el oscuro y el blanco en el claro, que los programas
dibujan sobre todo como fondos.

Sus archivos están en la carpeta [themes/](../../themes/) del repositorio, un buen punto
de partida para los suyos.

## Seguir el modo claro/oscuro del sistema

Defina `light` y `dark` en la sección `[theme]`:

```toml
[theme]
light = "graphene-day"
dark = "graphene-night"
```

Graphene usa entonces el tema `light` mientras su sistema está en modo claro y el tema
`dark` en caso contrario, y cambia en cuanto cambia el modo del sistema. `name` no se
usa mientras ambos estén definidos; con solo uno de ellos definido, se usa `name`.

Graphene lee el modo del sistema del portal de ajustes del escritorio
(`xdg-desktop-portal`), que proporcionan la mayoría de escritorios Linux. Donde no está
disponible, se usa el tema `dark`.

Cuando su sistema pide además más contraste, Graphene usa `graphene-contrast-light` o
`graphene-contrast-dark` en lugar de sus dos temas, y vuelve a ellos en cuanto el sistema
deja de pedirlo. Un tema que elija en el menú **Temas** o en la ventana de ajustes para el
modo actual prevalece sobre el tema de alto contraste hasta el siguiente cambio de
apariencia del sistema (claro u oscuro, o contraste). Esta elección no se guarda: tras un
reinicio, vuelve el tema de alto contraste.

## Contraste mínimo

Un programa puede mostrar texto en colores difíciles de leer sobre el fondo de su tema.
`minimum_contrast` en la sección `[theme]`, o **Contraste mínimo** en la sección **Tema**
de la ventana de ajustes, corrige ese texto en pantalla:

```toml
[theme]
minimum_contrast = "readable"
```

| Valor        | Contraste mínimo                                             |
|--------------|--------------------------------------------------------------|
| `"off"`      | ninguno (por defecto): los colores se muestran tal cual      |
| `"readable"` | 4,5:1                                                        |
| `"strong"`   | 7:1                                                          |

El color del texto se acerca al blanco sobre un fondo oscuro, o al negro sobre uno claro,
hasta alcanzar la relación; el fondo no cambia nunca. Cuando ningún color la alcanza, se
usa blanco o negro. Un texto con contraste suficiente conserva su color.

Algunos colores no se tocan: un texto escrito del color de su fondo (ocultado por el
programa), los caracteres de recuadro, de bloques y los separadores Powerline, y las
imágenes. Los paneles inactivos siguen atenuados. La interfaz (pestañas, paleta de
comandos, ajustes) y las [exportaciones](command-blocks.md#exportar-bloques) conservan los
colores del tema. Sobre un [fondo translúcido](#fondo-translúcido), la relación se mide
con el color de fondo del tema.

## Temas personalizados

Un tema es un archivo `.toml` en la carpeta `themes` junto a su archivo de
configuración:

| Sistema | Carpeta de temas                                     |
|---------|------------------------------------------------------|
| Linux   | `~/.config/graphene/themes/`                         |
| macOS   | `~/Library/Application Support/graphene/themes/`     |

El nombre del archivo, sin `.toml`, es el nombre del tema: `themes/my-theme.toml` se usa
con `name = "my-theme"`, y aparece en el menú de temas y en la ventana de ajustes.

- Un archivo de tema con el nombre de un tema integrado lo sustituye.
- Un archivo de tema solo necesita los colores que cambia: cada color que falta viene de
  `graphene-night`.
- Guardar el archivo del tema en uso lo aplica al instante.
- Un color no válido o una clave desconocida se indica en el aviso y se
  ignora; un nombre que no corresponde a ningún tema vuelve a `graphene-night`.

Para crear o cambiar un tema sin editar su archivo a mano, use el
[editor de temas](#editor-de-temas).

## Importar un tema

Graphene lee los archivos de tema de iTerm2, Kitty, Alacritty y Ghostty, y guarda sus
colores como [un tema propio](#temas-personalizados), desde el
[editor de temas](#editor-de-temas) o desde la línea de comandos.

En la sección **Importación de temas**, encima del editor, **Importar un tema…** abre un selector de archivos. El tema
importado se muestra en el editor y los terminales toman sus colores, pero todavía no se
escribe nada:

- Cambie los colores que quiera y el **Nombre del tema** (al principio, el del archivo).
- **Guardar** escribe el tema y lo añade a la lista, sin seleccionarlo: los terminales
  vuelven al tema en uso. **Cancelar**, o cerrar la ventana de ajustes, lo descarta.
- Si un tema propio tiene ese nombre, **Reemplazar** lo sobrescribe, o escriba otro
  nombre. El nombre de un tema integrado no se puede usar.
- Lo que la importación ha omitido se enumera debajo del nombre.

En la línea de comandos:

```sh
graphene --import-theme ~/Downloads/Dracula.itermcolors
graphene --import-theme colors.toml --name my-theme
```

- Un archivo `.itermcolors` se lee como tema de iTerm2, un archivo `.toml` como tema de
  Alacritty, y cualquier otro como tema de Kitty o de Ghostty, según sus líneas.
- El tema toma el nombre del archivo, sin extensión ni puntos iniciales; `--name` le da
  otro nombre en la línea de comandos.
- No queda seleccionado: [elíjalo](#elegir-un-tema) como cualquier otro tema.
- Solo se leen los colores, ni las fuentes ni los atajos. Los colores que faltan en el
  archivo, y los de la interfaz de Graphene, se deducen de los demás; cámbielos en el
  [editor de temas](#editor-de-temas).
- Solo se leen los colores hexadecimales. Los demás (nombres de colores, OKLCH) se
  señalan y se sustituyen por colores deducidos, y los archivos incluidos (`include` de
  Kitty, `import` de Alacritty) no se leen.
- En la línea de comandos, un tema propio con el mismo nombre solo se sobrescribe con
  `--replace`. El nombre de un tema integrado se rechaza: use `--name`.
- El archivo debe definir un color de fondo o de texto, y no superar 1 MiB.

El comando muestra el archivo escrito. Cuando no se importa nada, muestra el motivo y
termina con el código 1.

## Editor de temas

El **Editor de temas** está al final de la sección **Tema** de la ventana de ajustes
(`Ctrl+,`). **Tema que editar** elige el tema que cambiar; se abre en el tema en uso,
pero cualquier tema se puede editar sin cambiar a él.

- **Los colores** se agrupan en **Colores del terminal**, **Colores ANSI normales**,
  **Colores ANSI brillantes** y **Colores de la interfaz**. Haga clic en una muestra para
  abrir un selector de color; el color se escribe en el archivo del tema cuando el
  selector se cierra. Mientras elige un color del tema en uso, el terminal lo muestra
  al instante; para otro tema, solo cambia la muestra.
- Junto a cada muestra, su **código `#rrggbb`** se puede seleccionar, copiar, o
  sustituir escribiendo o pegando un código (el `#` es opcional). El color se escribe
  cuando el campo pierde el foco (`Enter` o un clic en otro sitio); `Escape` descarta el
  código escrito.
- **Texto seleccionado** tiene una casilla **Conservar el color del texto**: marcada, el
  texto seleccionado conserva su propio color (`selection_foreground = ""`).
- **Los temas integrados no se pueden cambiar**: sus muestras, **Renombrar** y
  **Eliminar** están deshabilitados. Use primero **Duplicar**; la copia pasa a ser el
  tema en uso y el tema editado.
- **Duplicar** y **Renombrar** piden un **Nombre nuevo** (**Confirmar** o `Enter`,
  **Cancelar** o `Escape`). Renombrar actualiza `name`, `light` y `dark` en la sección
  `[theme]` donde nombraban el tema antiguo.
- **Eliminar** pide confirmación, y luego elimina el archivo del tema; `name`, `light` y
  `dark` que lo nombraban vuelven a `graphene-night`.
- Un nombre no debe estar vacío, contener `/` o `\`, empezar por un punto, ni ser el
  nombre de un tema existente (integrado o suyo).
- **Importar un tema…** lee un tema de otro terminal: consulte
  [importar un tema](#importar-un-tema).
- **Abrir la carpeta de temas** abre la carpeta `themes/` de su configuración en el
  gestor de archivos, creándola si falta.

El editor solo cambia las claves que toca: los comentarios y el resto de un archivo de
tema escrito a mano se conservan.

## Formato de los archivos de tema

Los colores se escriben `"#rrggbb"`. Un tema completo tiene estas claves:

```toml
[colors]
foreground = "#d7dae0"
background = "#14161b"
cursor = "#82aaff"
cursor_text = "#14161b"          # text under a block cursor
selection_background = "#33508a"
selection_foreground = ""        # empty: selected text keeps its own color

[colors.normal]                  # ANSI colors 0 to 7
black = "#1c1f26"
red = "#f0717b"
green = "#9ed072"
yellow = "#e7c664"
blue = "#6cb6ff"
magenta = "#c792ea"
cyan = "#5fd7d7"
white = "#c8ccd4"

[colors.bright]                  # ANSI colors 8 to 15
black = "#5c6370"
red = "#ff8b92"
green = "#b5e890"
yellow = "#ffd982"
blue = "#8ecaff"
magenta = "#dcb0ff"
cyan = "#82eaea"
white = "#f2f4f8"

[ui]
tab_bar_background = "#0f1115"
tab_active_background = "#2a2e38"
tab_active_text = "#d7dae0"
tab_inactive_text = "#7f8590"
pane_border = "#2a2e37"
pane_broadcast = "#5fd7d7"       # title bars of the broadcast panes
palette_background = "#1c1f26"
palette_text = "#d7dae0"
palette_match = "#82aaff"        # matched letters in the command palette
palette_selection_background = "#2e3440"
banner_background = "#5c2a30"
banner_text = "#f2f4f8"
search_match_background = "#4a3f1c"    # search matches: scrollback, settings
search_current_background = "#7a5400"  # current scrollback search match
hint_label_foreground = "#101010"      # hint labels, then their targets
hint_label_background = "#ffc82e"
hint_target_background = "#3e361e"
hint_checked_background = "#33508a"    # checked hint targets
```

Estos son los valores de `graphene-night`. Las dos claves `search_*` colorean el fondo
de las coincidencias de la [búsqueda en el historial](command-blocks.md#buscar-en-el-historial)
y de la coincidencia actual; el texto conserva su propio color.

Las cuatro claves `hint_*` colorean las etiquetas del modo de sugerencias, sus objetivos y
los objetivos marcados. Un tema que las omite tiene etiquetas oscuras sobre ámbar,
objetivos teñidos de ese ámbar sobre su `background`, y objetivos marcados en su
`selection_background`.

Un tema que solo cambia
el fondo:

```toml
[colors]
background = "#000000"
```

## Fondo translúcido

`background_opacity` en la sección `[window]` hace el fondo transparente, de `0.0`
(transparente) a `1.0` (opaco, el valor por defecto):

```toml
[window]
background_opacity = 0.9
```

Solo el fondo por defecto se vuelve translúcido: los fondos de color dibujados por los
programas, la selección y el cursor siguen opacos; las tarjetas de los bloques se tiñen
de forma translúcida, así que el escritorio se ve a través de ellas. En Linux, necesita
un compositor (integrado en la mayoría de escritorios).
