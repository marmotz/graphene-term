[English](../en/configuration.md) · [Français](../fr/configuration.md) · [Deutsch](../de/configuration.md) · [Italiano](../it/configuration.md)

# Configuración

Graphene funciona sin ninguna configuración. Para cambiarla, use la
[ventana de ajustes](#ventana-de-ajustes) (`Ctrl+,`) o edite el archivo de
configuración a mano: ambos escriben el mismo archivo, y cada cambio se aplica al
instante a la ventana abierta.

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

- [Ubicación de los archivos](#ubicación-de-los-archivos)
- [El archivo de configuración](#el-archivo-de-configuración)
- [Recarga en vivo y errores](#recarga-en-vivo-y-errores)
- [Ventana de ajustes](#ventana-de-ajustes)
- [Eliminar los ajustes desconocidos](#eliminar-los-ajustes-desconocidos)
- [Referencia de los ajustes](#referencia-de-los-ajustes)
- [Comprobación de actualizaciones](#comprobación-de-actualizaciones)
- [Reinicio tras una actualización](#reinicio-tras-una-actualización)
- [Estado guardado](#estado-guardado)
- [Registros](#registros)

## Ubicación de los archivos

| Sistema | Archivo de configuración                                   | Archivo de atajos de teclado                                  |
|---------|------------------------------------------------------------|---------------------------------------------------------------|
| Linux   | `~/.config/graphene/config.toml`                           | `~/.config/graphene/keybindings.toml`                         |
| macOS   | `~/Library/Application Support/graphene/config.toml`       | `~/Library/Application Support/graphene/keybindings.toml`     |

Cuando `XDG_CONFIG_HOME` está definido, se usan en su lugar
`$XDG_CONFIG_HOME/graphene/config.toml` y `$XDG_CONFIG_HOME/graphene/keybindings.toml`,
en ambos sistemas. Sus propios [temas](themes.md#temas-personalizados) van en una
carpeta `themes` junto a `config.toml`.

`triggers.toml`, en la misma carpeta, contiene sus [disparadores](triggers.md); Graphene no lo
crea.

## El archivo de configuración

El archivo usa el formato [TOML](https://toml.io). Graphene lo crea en el primer inicio,
con todos los ajustes comentados y en su valor por defecto, cada uno con una breve
explicación (en inglés):

```toml
# [font]
## Size in points, from 6 to 72.
# size = 14.0
```

Para cambiar un ajuste, quite el `#` delante de él y de su encabezado de sección, y
luego cambie el valor:

```toml
[font]
size = 12.0
```

Cuando una nueva versión de Graphene añade ajustes, los añade, comentados, a su archivo
existente al iniciar. Sus valores, sus comentarios y los ajustes que no conoce se
conservan tal cual.

## Recarga en vivo y errores

Los cambios guardados en `config.toml`, `keybindings.toml`, `triggers.toml` y sus archivos de tema se
aplican a las ventanas abiertas sin reiniciar, con algunas excepciones:

- un panel cuya fuente se amplió con `Ctrl+=` / `Ctrl+-` conserva su diferencia con el
  nuevo `font.size`;
- `window.width`, `window.height` y `window.startup_mode` solo afectan a las ventanas
  abiertas después.

Estos archivos pueden ser enlaces simbólicos, por ejemplo a un repositorio de dotfiles:
Graphene escribe en el destino del enlace, que sigue siendo un enlace, y recarga el
archivo cuando el destino cambia. Lo mismo ocurre con los archivos de tema, shader,
perfil, disposición y snippets.

Un error en el archivo no detiene Graphene. Un aviso arriba de la ventana describe cada
problema (haga clic en él para ocultarlo; véase más abajo cuando los únicos problemas son
ajustes desconocidos):

- un ajuste con un valor no válido conserva su valor por defecto, o su valor anterior
  cuando el archivo se recarga;
- un número fuera de rango se devuelve al rango;
- un ajuste desconocido se ignora;
- un error de sintaxis TOML hace ignorar todo el archivo hasta que se corrija.

Cuando los únicos problemas son ajustes desconocidos, el aviso toma en su lugar los
colores neutros de la paleta de comandos: indica que el ajuste se ignora y ofrece
**Ver**, que abre la [ventana de ajustes](#ventana-de-ajustes), donde puede
[eliminarlo](#eliminar-los-ajustes-desconocidos), y **×**, que oculta el aviso. Un clic
en otra parte del aviso no hace nada. Vuelve en cada arranque mientras el ajuste siga en
su archivo. Un ajuste desconocido en un archivo de disposición conserva el aviso de error.

El aviso y la ventana de ajustes escriben estos errores en el idioma de la interfaz
(`language`). El detalle de un error de sintaxis TOML y el texto de un error del sistema
(un archivo que no se puede leer o escribir) se quedan en inglés, tras un prefijo
traducido.

## Ventana de ajustes

Los ajustes tienen su propia ventana, que puede colocar junto al terminal o en otra
pantalla. Ábrala con `Ctrl+,`, el icono de controles deslizantes al principio de la barra
de pestañas, **Ajustes** en la [paleta de comandos](tabs-and-panes.md#paleta-de-comandos)
o en el menú del clic derecho. Cada cambio se escribe al instante en `config.toml`, o en
`keybindings.toml` para los atajos de teclado, conservando los comentarios de los
archivos, y luego se aplica como una edición a mano: todas las ventanas de terminal lo
muestran mientras los ajustes siguen abiertos.

Hay una sola ventana de ajustes para todas las ventanas de terminal: volver a abrir los
ajustes la trae al frente. Se vuelve a abrir con su último tamaño y posición (en Wayland,
solo el tamaño). Se cierra con `Escape`, con el atajo que cierra una pestaña o con su
botón de cierre, y con su última ventana de terminal visible: una ventana minimizada
cuenta, un [quick terminal](quick-terminal.md) oculto no. Al cerrarla se olvidan la
sección, la búsqueda y lo desplegado: vuelve a abrirse en la sección **Tema**.

Lo que necesita un terminal va al último que haya usado: la disposición guardada desde los
ajustes (allí se pide confirmación antes de reemplazar una), el panel de ayuda que abre
**Más información**, la vista previa en directo de un disparador y las carpetas de
proyecto de los snippets. Los colores que se están eligiendo y el tema elegido se muestran
en todas las ventanas de terminal.

Los demás atajos del terminal no hacen nada en esta ventana. Mientras un campo de texto
tiene el teclado, las teclas que escriben o editan su texto se quedan en él, aunque sean
el atajo que cierra una pestaña: las teclas sin `Ctrl`, `Alt` ni `Super` salvo las teclas
de función, `Ctrl` o `Super` con `A`, `C`, `X`, `V`, `Z` o `Y`, y `Ctrl`, `Alt` o `Super`
con las flechas, `Home`, `End`, `Retroceso` o `Supr`. Mientras se captura un atajo, todas
las teclas van a la captura.

La barra lateral presenta las secciones por grupos:

| Grupo | Secciones |
|---|---|
| Apariencia | **Tema**, **Fuente**, **Cursor**, **Efectos**, **Ventana**, **Pestañas**, **Presentación** |
| Terminal | **Historial**, **Bloques**, **Historial de bloques**, **Selección**, **Enlaces**, **Hints**, **Secretos**, **Notificaciones** |
| Teclado y automatización | **Teclado**, **Snippets**, **Disparadores**, **Quick terminal** |
| Sesiones | **Perfiles**, **Diseños**, **SSH** |
| Aplicación | **Idioma**, **Actualizaciones**, **Ayuda** |

El campo situado sobre las secciones busca en los ajustes: escriba una parte del nombre de
una sección o de un grupo, del título de un recuadro, de la etiqueta o de la línea corta de
un ajuste, o de su clave en el archivo (`font.size`), sin tener en cuenta mayúsculas ni
acentos. La barra lateral solo presenta entonces las secciones que la contienen, y se abre
la primera si la sección mostrada no está entre ellas. Lo encontrado se resalta en la
página, que se desplaza hasta la primera coincidencia; se resalta la etiqueta entera cuando
solo la clave del ajuste contiene el texto. Los demás ajustes siguen en su sitio. El campo
tiene el teclado al abrir la ventana, y `Ctrl+Shift+F` se lo devuelve. La cruz del campo o
`Escape` borra la búsqueda; con el campo vacío, `Escape` cierra la ventana.

**Solo modificados**, bajo el campo de búsqueda, reduce la ventana a los ajustes cuyo valor
difiere del predeterminado. La barra lateral solo muestra las secciones que contienen alguno,
y una página solo muestra esos ajustes: ni listas, ni editor de temas, ni atajos. Con una
búsqueda además, solo quedan los ajustes modificados que encuentra. Un ajuste restablecido
con el filtro activo desaparece de la página. Cuando no hay ninguno modificado, la página lo
indica.

La búsqueda abarca también la sección **Teclado**: los nombres de las acciones, de sus
grupos y de los [modos](keybindings.md#modos), las teclas de los modos y lo que ejecutan,
pero no los atajos de las acciones. Cuando encuentra acciones, la lista de atajos solo
conserva esas, como si hubiera escrito el texto en su filtro; los modos encontrados se
despliegan. Borrar la búsqueda devuelve el filtro y los grupos y modos desplegados antes.

También encuentra los nombres de sus perfiles, diseños, snippets y disparadores, pero no su
contenido (comandos, patrones), y los textos del editor de temas, con el nombre de cada color,
de los disparadores integrados, de las reglas de apertura, de los patrones de hints, de los
hosts SSH y de las reglas de perfil. En cuanto tiene un perfil o un diseño, también se
encuentran las etiquetas de sus campos (**Comando**, **Variables de entorno**...). Un snippet
encontrado se muestra en su ubicación, con sus carpetas abiertas; borrar la búsqueda devuelve
la ubicación y las carpetas plegadas antes.

- Los ajustes se muestran en recuadros. **Ventana**, **Cursor**, **Notificaciones** y
  **Quick terminal** tienen varios, con títulos, igual que **Selección**.
- El efecto del cursor está también en **Cursor**, y el efecto de ventana y su zona
  también en **Ventana**: son los mismos ajustes que en **Efectos**.
- Bajo cada ajuste, una línea corta dice qué hace y da su valor predeterminado. **Más
  información** abre el [panel de ayuda](getting-started.md#el-panel-de-ayuda) del último terminal
  usado, en el ajuste de la [referencia](#referencia-de-los-ajustes) más abajo.
- **Teclado**: los ajustes del teclado y, bajo **Atajos de teclado**, todas las
  acciones con sus atajos. Haga clic en **+**
  tras los atajos de una acción y pulse el nuevo para añadirlo (`Escape` cancela), o
  quite uno.
- **Perfiles**: el perfil predeterminado, la lista de perfiles con sus campos y las reglas
  que los cambian. Consulte [Editar en los ajustes](profiles-and-layouts.md#editar-en-los-ajustes).
- **Diseños**: la disposición predeterminada, la lista de disposiciones y una vista previa
  para editar sus pestañas y paneles. Consulte [Editar las disposiciones en los ajustes](profiles-and-layouts.md#editar-las-disposiciones-en-los-ajustes).
- **Disparadores**: los [disparadores](triggers.md#en-los-ajustes) incluidos que activar, y los
  suyos, que añadir, editar con una vista previa en directo, activar,
  desactivar o eliminar.
- **Snippets**: el interruptor de las carpetas de proyecto, las carpetas que añade y un
  editor de los archivos de snippets. Consulte [Editar los snippets](snippets.md#editar-los-snippets).
- Un ajuste cuyo valor difiere del predeterminado lleva un punto delante de su etiqueta y,
  después de su control, un botón **Restablecer el valor predeterminado**, cuya descripción
  emergente indica ese valor. El botón quita la clave del archivo, conservando los
  comentarios que la rodean, de modo que el ajuste sigue los valores predeterminados de las
  versiones siguientes. Una clave escrita con el valor predeterminado no se marca. **Seguir
  la apariencia del sistema** quita a la vez el tema claro y el oscuro. Un ajuste atenuado
  porque no se aplica no se puede restablecer hasta que se aplique. Las listas (reglas de
  apertura, patrones de hints, triggers, hosts SSH) no tienen marca, y los atajos de teclado
  conservan su propio botón **Restablecer**.
- Cuando una sección contiene ajustes modificados, un botón **Restablecer la sección…**, a
  la derecha de su título, los restablece todos, tras una confirmación que los nombra. Los
  ajustes ocultos en ese momento también se restablecen, y **Efectos** abarca además los
  efectos que se muestran en **Cursor** y **Ventana**. Las listas, sus archivos de tema y
  los atajos de teclado quedan como están.
- Los números se muestran en el formato del idioma de la interfaz (`1,280` en inglés,
  `1 280` en francés). Escríbalos con su separador decimal o con un punto; los
  separadores de miles se ignoran, y el archivo siempre conserva el punto.
- Las listas muestran sus valores por nombre en el idioma de la interfaz (**Barra** para
  `beam`, **Cada 2 días** para `2d`); el archivo conserva el valor. Los idiomas se
  nombran en su propio idioma (**Français (Canada)**), sea cual sea el idioma de la
  interfaz.
- Los problemas del archivo se muestran bajo el ajuste afectado; los ajustes
  desconocidos se listan arriba, cada uno con su archivo, su línea y un botón
  **Eliminar** (consulte [Eliminar los ajustes desconocidos](#eliminar-los-ajustes-desconocidos)).
- Mientras un archivo tiene un error de sintaxis, la ventana lo muestra y bloquea lo que
  depende de ese archivo (la lista de atajos de teclado para `keybindings.toml`, los demás
  ajustes, incluidos los de la sección **Teclado**, para `config.toml`) hasta que corrija el archivo a mano.

## Eliminar los ajustes desconocidos

Los ajustes que Graphene no conoce (una errata, o un ajuste de una versión antigua) se
ignoran y se conservan en el archivo hasta que los elimine.

La [ventana de ajustes](#ventana-de-ajustes) lista los de `config.toml`,
`keybindings.toml`, `triggers.toml`, el tema en uso y sus perfiles. **Eliminar** quita
uno de su archivo al instante, conservando los comentarios y el formato del resto.

La línea de comandos los elimina todos a la vez de `config.toml` y `keybindings.toml`:

```bash
graphene --prune-config
```

Lista los ajustes desconocidos de ambos archivos y pide confirmación. Fuera de un
terminal interactivo no cambia nada salvo que añada `--yes`:

```bash
graphene --prune-config --yes
```

Los ajustes conocidos se conservan siempre, incluso con un valor no válido, y un
archivo con un error de sintaxis TOML nunca se modifica. Un `keybindings.toml` que
falta se crea a partir de su plantilla.

## Referencia de los ajustes

Esta es la lista completa. Los valores mostrados son los de por defecto.

### General

| Ajuste     | Por defecto | Valores                                                             |
|------------|-------------|---------------------------------------------------------------------|
| `language` | `"auto"` | `"auto"`, `"en-US"`, `"en-GB"`, `"fr"`, `"fr-CA"`, `"es"`, `"de"`, `"it"`: idioma de la interfaz (menús, paleta, ajustes, avisos). `"en"` se sigue aceptando para `"en-US"`, y se ignoran las mayúsculas. `"auto"` sigue el idioma y la región del sistema: `fr_CA` da francés (Canadá), `fr_BE` francés, `en_GB` inglés (Reino Unido), `es_*`, `de_*` e `it_*` español, alemán e italiano sea cual sea la región (`es_MX` da español), cualquier otro idioma inglés (Estados Unidos). Para corregir una traducción, consulte [Traducir Graphene](../../i18n/CONTRIBUTING.md) (en inglés). Una variante regional muestra el texto de su idioma base donde no tiene uno propio. Los números y las duraciones también siguen el idioma (`1,280` en inglés, `1 280` en francés), al igual que los errores de configuración. |

`language` está al principio del archivo, antes de cualquier sección.

### `[font]`

| Ajuste   | Por defecto | Valores                                                                                 |
|----------|-------------|-----------------------------------------------------------------------------------------|
| `family` | `""`    | Nombre de la familia tipográfica. Vacío usa la fuente monoespaciada del sistema. En Linux, `fc-list : family` lista las fuentes instaladas. |
| `size`   | `14.0`  | Tamaño en puntos, de 6 a 72.                                                            |
| `line_height` | `1.3` | Altura de una línea, como múltiplo del tamaño, de 1,0 a 2,0. |
| `letter_spacing` | `0.0` | Píxeles lógicos añadidos entre caracteres, de -2 a 10; un valor negativo los acerca. |
| `bold_family` | `""` | Familia de la fuente del texto en negrita. Vacío: `family`. |
| `bold_style` | `""` | Estilo del texto en negrita: un grosor (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), seguido o no de `Italic` u `Oblique`. Vacío: `Bold`. |
| `italic_family` | `""` | Familia de la fuente del texto en cursiva. Vacío: `family`. |
| `italic_style` | `""` | Estilo del texto en cursiva: un grosor (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), seguido o no de `Italic` u `Oblique`. Vacío: `Italic`. |
| `bold_italic_family` | `""` | Familia de la fuente del texto en negrita cursiva. Vacío: `family`. |
| `bold_italic_style` | `""` | Estilo del texto en negrita cursiva: un grosor (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), seguido o no de `Italic` u `Oblique`. Vacío: `Bold Italic`. |
| `fallback` | `[]` | Familias que se prueban, en este orden, para los caracteres que no tiene `family`, por ejemplo `["Symbols Nerd Font", "Noto Color Emoji"]`. Un carácter que ninguna tiene pasa a las fuentes del sistema, como sin lista. Una familia no instalada se omite. Estos caracteres no forman parte de las ligaduras. |
| `ligatures` | `true` | Muestra las ligaduras de las fuentes que las tienen (Fira Code, JetBrains Mono...): `->`, `===` y similares se dibujan como un solo símbolo. |
| `features` | `""`   | Características OpenType del texto del terminal, separadas por espacios o comas: `"ss01"` o `"+ss01"` activa una característica, `"-calt"` la desactiva, `"cv05=2"` fija un valor. Una etiqueta tiene 4 caracteres; cuando una etiqueta se repite, gana la última. Ejemplo: `"zero ss01"`. |

Los caracteres de recuadro y los elementos de bloque (U+2500 a U+259F) y los
separadores Powerline (U+E0B0 a U+E0B3) no vienen de la fuente: Graphene los dibuja al
tamaño de la celda, para que los marcos y los separadores del prompt queden unidos con
cualquier tamaño, interlineado y espaciado entre caracteres. La negrita, la cursiva y los
ajustes de fuente anteriores no cambian su forma. El braille, los sextantes y los demás
mosaicos siguen viniendo de la fuente.

### `[window]`

| Ajuste               | Por defecto | Valores                                                                                 |
|----------------------|-------------|-----------------------------------------------------------------------------------------|
| `startup_mode`       | `"default"` | `"default"`: abrir con `width` × `height`. `"maximized"`: abrir maximizada. `"remember"`: abrir con el tamaño y el estado maximizado de la última ventana cerrada. |
| `width`              | `960`       | Anchura de una ventana nueva, en píxeles lógicos (mayor que cero).                      |
| `height`             | `600`       | Altura de una ventana nueva, en píxeles lógicos (mayor que cero).                       |
| `padding`            | `8`         | Espacio mínimo alrededor del texto, en píxeles lógicos (cero o más).                    |
| `background_opacity` | `1.0`       | De `0.0` (transparente) a `1.0` (opaco). Consulte [Temas](themes.md#fondo-translúcido). |
| `progress`           | `true`      | Muestra el progreso comunicado por los programas (OSC 9;4) en las pestañas, las barras de los paneles, los bloques y la barra de tareas. `false` lo oculta en todas partes. |
| `startup`            | `"fresh"`   | `"fresh"`: una ventana con un solo panel. `"session"`: la última sesión (a continuación). `"layout"`: la disposición `layouts.default`. `"picker"`: una lista pregunta qué abrir. Consulte [Apertura al iniciar](profiles-and-layouts.md#apertura-al-iniciar). Todos los valores guardan las ventanas, para que al pasar a `"session"` se recupere la última. Con `"session"`, Graphene guarda la ventana abierta mientras se ejecuta (sus pestañas, sus nombres, la disposición de los paneles, el directorio de cada shell y el tamaño de fuente de cada panel) y la vuelve a abrir en el siguiente inicio, con su tamaño y, en la misma pantalla, su posición. Las ventanas que se cerraron juntas, en los 15 segundos anteriores a la última (cierre de sesión, apagado, fallo), vuelven todas, cada una en su propia ventana; una ventana cerrada mucho antes que las demás no. Un inicio mientras hay otra ventana abierta abre una ventana nueva. Cada panel inicia un shell nuevo, en su directorio guardado o, si ya no existe, en su padre más cercano que siga existiendo. Solo se lee al iniciar. Las ventanas iniciadas con `-e`, `--columns`, `--lines` o `--no-restore` quedan fuera. El [quick terminal](quick-terminal.md#restauración-de-la-sesión) se restaura aparte. Las ventanas cuyos programas sobrevivieron a un fallo o se conservaron en segundo plano vuelven en su lugar, con esos programas (consulte [Cierre](tabs-and-panes.md#cierre-y-confirmación)). |
| `on_close`           | `"ask"`     | Lo que hace cerrar una ventana con los programas que aún se ejecutan en ella: `"ask"` muestra un diálogo, `"keep"` los conserva en segundo plano para que el siguiente inicio los recupere, `"stop"` los detiene. Marcar **No volver a preguntar** en el diálogo escribe aquí la respuesta. Cuando solo se ejecutan shells, la ventana se cierra y se detienen, sea cual sea el valor. Una ventana que ejecuta ella misma sus programas (consulte el aviso en [Cierre](tabs-and-panes.md#cierre-y-confirmación)) y el quick terminal no pueden conservarlos: `"keep"` pregunta en ese caso. |
| `remote_control`     | `true`      | Si `graphene ctl` puede listar las ventanas, pestañas y paneles desde la línea de comandos o un script (consulte [Control remoto](remote-control.md)). `false` lo rechaza, desde el comando siguiente. |

### `[scrollback]`

| Ajuste  | Por defecto | Valores                                         |
|---------|-------------|-------------------------------------------------|
| `lines` | `10000` | Número de líneas de historial que se conservan, hasta 100000. Los bloques marcados tienen un segundo límite del mismo tamaño (vea [Marcadores](command-blocks.md#marcadores)). |
| `standard_marks` | `true` | `true` o `false`. Separa [bloques de comandos](command-blocks.md#shells-sin-la-integración) en las marcas OSC 133 de un shell sin la integración, como nushell o un shell al que se accede con `kubectl`. Lee también el [directorio actual](command-blocks.md#directorio-actual) que envían con OSC 7. |
| `subshell_integration` | `true` | `true` o `false`. Un `bash`, `zsh` o `fish` [escrito en un shell integrado](command-blocks.md#shells-escritos-en-un-shell-integrado), o un shell abierto con [`sudo`](command-blocks.md#shells-abiertos-con-sudo), [`su`](command-blocks.md#shells-abiertos-con-su) o [`docker` y `podman`](command-blocks.md#shells-abiertos-en-un-contenedor), también está integrado, con bloques de comandos completos. |

### `[blocks]`

| Ajuste           | Por defecto | Valores                                                     |
|------------------|-------------|-------------------------------------------------------------|
| `show_duration`  | `true`      | `true` o `false`. Muestra cuánto duró o cuánto lleva un comando, desde 1 s, en la [línea de cabecera](command-blocks.md#línea-de-cabecera) de su bloque. |
| `show_exit_code` | `true`      | `true` o `false`. Muestra allí el código de salida de un comando fallido. |
| `show_start_time` | `true`      | `true` o `false`. Muestra allí cuándo empezó un comando, con la fecha si no fue hoy. |
| `rerun_button` | `true` | `true` o `false`. Muestra en la línea de cabecera del bloque bajo el puntero un botón que [vuelve a ejecutar el comando](command-blocks.md#volver-a-ejecutar-un-comando). |
| `copy_command_button` | `true` | `true` o `false`. Muestra en la línea de cabecera del bloque bajo el puntero un botón que copia el comando. |
| `copy_output_button` | `true` | `true` o `false`. Muestra allí un botón que copia la salida; no aparece mientras el comando se ejecuta. |
| `menu_button` | `true` | `true` o `false`. Muestra allí un botón que abre el menú del bloque. Con los siete desactivados, los bloques no tienen línea de cabecera. |
| `failure_dashes` | `true` | `true` o `false`. Dibuja discontinua la barra de estado de un [comando fallido](command-blocks.md#bloques). |

### `[history]`

El [historial de los bloques terminados](command-blocks.md#historial-de-bloques), desactivado de forma predeterminada.

| Clave | Por defecto | Significado |
| --- | --- | --- |
| `enabled` | `false` | Guarda los comandos terminados y su salida en una base de datos cifrada, con su clave en el llavero del sistema. |
| `max_size_mb` | `500` | Tamaño en MiB a partir del cual se eliminan los bloques más antiguos, al menos 1. |
| `max_age_days` | `90` | Antigüedad en días a partir de la cual se elimina un bloque, al menos 1. |
| `hosts` | `[]` | Hosts remotos cuyos bloques también se guardan, cada uno como `user@host`. |
| `exclude_commands` | `[]` | Líneas de comandos que no se guardan, donde `*` sustituye cualquier texto. |
| `exclude_directories` | `[]` | Carpetas cuyos comandos, incluidas las subcarpetas, no se guardan: rutas completas, o que empiecen por `~`. |

### `[cursor]`

| Ajuste     | Por defecto | Valores                                                                             |
|------------|-------------|-------------------------------------------------------------------------------------|
| `shape`    | `"block"` | `"block"`, `"beam"` o `"underline"`.                                                  |
| `blinking` | `false`   | `true` o `false`. Los programas pueden seguir cambiando ellos mismos la forma y el parpadeo del cursor. |

### `[effects]`

| Ajuste           | Por defecto  | Valores |
|------------------|--------------|---------|
| `cursor`         | `"off"`      | `"off"`, `"glide"`, `"fade"` o la ruta de un shader `.wgsl`: efecto del cursor. |
| `window`         | `"off"`      | `"off"`, `"crt"` o la ruta de un shader `.wgsl`: efecto de la ventana. |
| `window_scope`   | `"terminal"` | `"terminal"` (el texto del terminal), `"interface"` (también los paneles y las barras, no los diálogos) o `"window"` (todo): zona del efecto de ventana. |
| `animated`       | `false`      | `true` o `false`. Redibuja continuamente para sus propios shaders. Los efectos integrados lo ignoran. |
| `reduced_motion` | `false`      | `true` o `false`. Desactiva todas las animaciones. |

La ruta de un shader es relativa a la carpeta de configuración, y `~` representa su carpeta
personal. Un nombre que no es un valor de la lista ni una ruta terminada en `.wgsl` se señala y
el efecto conserva su valor anterior.

Consulte [Efectos visuales](effects.md).

### `[keyboard]`

| Ajuste  | Por defecto | Valores                                                                                                             |
|---------|-------------|---------------------------------------------------------------------------------------------------------------------|
| `ime`   | `true`  | `true` o `false`. Escribe el texto a través del método de entrada del sistema (IME) en la ventana del terminal: texto CJK, emoji, caracteres compuestos. |
| `sequence_timeout_ms` | `5000` | `0` a `60000`. Tiempo para pulsar la siguiente tecla de una secuencia de atajos, en milisegundos; `0` espera sin límite. |
| `key_hints_delay_ms` | `500` | `0` a `10000`. Espera antes de mostrar las teclas siguientes de una secuencia o de un modo, en milisegundos; `0` las muestra al momento. |

En macOS, `ime = false` también impide que las teclas muertas se combinen (`^` y luego
`e` ya no da `ê`).

### `[selection]`

| Ajuste            | Por defecto  | Valores                                          |
|-------------------|--------------|--------------------------------------------------|
| `word_separators` | (ver abajo)  | Caracteres que terminan una palabra al hacer doble clic. |

El valor por defecto es:

```toml
word_separators = ",│`|\"' ()[]{}<>\t"
```

`:` no está en la lista, así que una URL o un `host:port` se selecciona entero con un
doble clic.

### `[clipboard]`

| Ajuste | Por defecto | Valores |
|---|---|---|
| `program_write` | `"allow"` | `"allow"`, `"ask"` o `"deny"`: permitir, preguntar o rechazar que un programa copie texto. Véase [Programas que copian texto](selection-and-clipboard.md#programas-que-copian-texto). |
| `confirm_paste` | `true` | `true` o `false`: preguntar antes de pegar varias líneas en un programa que ejecutaría cada una al momento. Véase [Pegar varias líneas](selection-and-clipboard.md#pegar-varias-líneas). |

### `[tabs]`

| Ajuste     | Por defecto | Valores                                                                  |
|------------|-------------|--------------------------------------------------------------------------|
| `position` | `"top"` | Borde de la barra de pestañas: `"top"`, `"bottom"`, `"left"` o `"right"`. Consulte [Pestañas y paneles](tabs-and-panes.md#pestañas). |
| `icons`    | `true`  | Muestra en cada pestaña el icono del programa de su panel activo. Consulte [Iconos de las pestañas](tabs-and-panes.md#iconos-de-las-pestañas). |

### `[presentation]`

| Ajuste               | Por defecto | Valores                                                                                                                                                 |
|----------------------|-------------|---------------------------------------------------------------------------------------------------------------------------------------------------------|
| `text_size`          | `150`       | Porcentaje de 100 a 300: tamaño del texto de los paneles en [modo presentación](tabs-and-panes.md#modo-presentación). `100` mantiene el tamaño.         |
| `show_keys`          | `true`      | `true` o `false`. Muestra los atajos y teclas especiales pulsados, nunca el texto escrito, en [modo presentación](tabs-and-panes.md#modo-presentación). |
| `mute_notifications` | `true`      | `true` o `false`. Sin notificaciones de escritorio ni insignia en [modo presentación](tabs-and-panes.md#modo-presentación).                             |
| `mask_secrets`       | `true`      | `true` o `false`. Dibuja como viñetas los secretos reconocidos en [modo presentación](tabs-and-panes.md#modo-presentación); la detección no los encuentra todos. |

### `[theme]`

| Ajuste  | Por defecto        | Valores                                                                       |
|---------|--------------------|-------------------------------------------------------------------------------|
| `name`  | `"graphene-night"` | Nombre del tema: un tema integrado o uno de sus archivos de tema.             |
| `light` | sin definir        | Tema usado cuando el sistema está en modo claro. Necesita también `dark`.     |
| `dark`  | sin definir        | Tema usado cuando el sistema está en modo oscuro. Necesita también `light`.   |
| `minimum_contrast` | `"off"` | Contraste al que se corrige en pantalla un texto poco legible: `"off"`, `"readable"` (4,5:1) o `"strong"` (7:1). Consulta [Temas](themes.md#contraste-mínimo). |

Con `light` y `dark` definidos, Graphene sigue la apariencia del sistema y `name` no se
usa. Cuando el sistema pide más contraste, los temas de alto contraste integrados los
sustituyen. Consulte [Temas](themes.md#seguir-el-modo-clarooscuro-del-sistema).

### `[layouts]`

| Ajuste | Predeterminado | Valores |
|---|---|---|
| `default` | sin definir | Disposición abierta cuando `window.startup` vale `"layout"`: el nombre de un archivo de la carpeta `layouts` sin `.toml`. Consulte [Apertura al iniciar](profiles-and-layouts.md#apertura-al-iniciar). |

### `[profiles]`

| Ajuste | Predeterminado | Valores |
|---|---|---|
| `default` | sin definir | Perfil de los paneles abiertos sin ninguno: el nombre de un archivo de la carpeta `profiles` sin `.toml`. Vea [Perfiles y disposiciones](profiles-and-layouts.md#perfil-predeterminado). |
| `rules` | ninguna | Tablas `[[profiles.rules]]` que cambian el aspecto de un panel según lo que se ejecuta en él. Vea [Cambio automático](profiles-and-layouts.md#cambio-automático). |

### Atajos de teclado

Los atajos no se definen en `config.toml`: tienen su propio archivo,
`keybindings.toml` (una sección `[keybindings]`, mismo formato). Consulte la página
[Atajos de teclado](keybindings.md#cambiar-los-atajos) para la sintaxis, los nombres de
las acciones y los atajos por defecto. Una sección `[keybindings]` encontrada en
`config.toml` se mueve a `keybindings.toml` al iniciar.

### `[updates]`

| Ajuste     | Por defecto | Valores                                                                                      |
|------------|-------------|----------------------------------------------------------------------------------------------|
| `check`    | `true`   | `true` o `false`. Comprobar en GitHub si hay una versión más reciente; `false` no hace ninguna llamada de red. |
| `interval` | `"auto"` | `"auto"`, `"6h"`, `"12h"`, `"24h"`, `"2d"`, `"3d"` o `"1w"`. `"auto"` es 24 horas para una versión publicada, 6 horas para una compilación de desarrollo. |
| `whats_new` | `true`   | `true` o `false`. Abrir el [registro de versiones](getting-started.md#el-registro-de-versiones) con los cambios al iniciar por primera vez una versión más reciente. No hace ninguna llamada de red, así que funciona con `check = false`. |

El botón **Registro de versiones** bajo estos ajustes abre el registro de versiones, todo el historial.

### `[notifications]`

| Ajuste              | Por defecto | Valores                                                                                 |
|---------------------|-------------|-----------------------------------------------------------------------------------------|
| `program`           | `true`  | `true` o `false`. Mostrar las notificaciones pedidas por los programas (OSC 9, OSC 777).    |
| `command_finished`  | `true`  | `true` o `false`. Notificar cuando termina un comando que se ejecutó al menos `command_threshold` segundos. |
| `command_threshold` | `10`    | Número entero de segundos, al menos 1. Un valor por debajo de 1 se rechaza y se conserva el anterior. |
| `bell`              | `false` | `true` o `false`. Convertir la campana del terminal en una notificación.                     |

Un cambio se aplica a la siguiente notificación.

Las notificaciones de los [triggers](triggers.md#notificaciones) se piden en
`triggers.toml`: estos ajustes no las desactivan.

#### `[notifications.rate_limit]`

Evita que un programa en bucle inunde el escritorio: unas cuantas notificaciones
seguidas se muestran todas, y luego se espacian.

| Ajuste        | Por defecto | Valores                                                                                 |
|---------------|-------------|-----------------------------------------------------------------------------------------|
| `burst_count` | `5`     | Número entero, al menos 1. Notificaciones que un panel puede enviar de golpe antes de ser limitado. |
| `per_second`  | `1.0`   | Número, cero o mayor. Notificaciones por segundo una vez agotada la ráfaga: `0.2` es una cada 5 segundos. `0` desactiva el límite. |

Ambos están también en la sección **Notificaciones** de la
[ventana de ajustes](#ventana-de-ajustes). Un valor no válido se rechaza y se conserva
el anterior. Por ejemplo, para permitir 3 notificaciones seguidas, y luego una cada 5
segundos:

```toml
[notifications.rate_limit]
burst_count = 3
per_second = 0.2
```

- Cada panel tiene su propio límite, compartido por sus programas, sus comandos y su
  campana.
- Pasado el límite, solo se conserva la última notificación del panel. Se muestra en
  cuanto el límite lo permite, salvo que antes mire el panel o lo cierre.
- Los contadores de las pestañas y de las barras de los paneles cuentan cada
  notificación al instante, mostrada o no.
- El recuento de no vistas en el icono de la ventana y las peticiones de atención de la
  ventana (la campana) siguen los mismos ajustes, cada uno por su cuenta. El recuento
  alcanza el total exacto, y baja al instante; las peticiones de más se ignoran.

#### Soporte del escritorio

En Linux, las notificaciones van al servidor de notificaciones del escritorio por D-Bus:
cada panel muestra como mucho una, hacer clic en ella devuelve al panel, y el recuento
de no vistas de la ventana se muestra en el icono de la barra de tareas en los docks que
lo admiten (KDE Plasma, el dock de Ubuntu, Dash to Dock). Sin servidor de
notificaciones, solo se muestran los contadores de las pestañas y de las barras de los
paneles. En Wayland, que hacer clic en una notificación traiga la ventana al frente
depende del compositor.

En macOS, las notificaciones van al Centro de notificaciones, que pide permiso con la
primera: cada panel muestra como mucho una, hacer clic en ella devuelve al panel, y el
recuento de no vistas de la ventana se muestra en el icono del Dock. Las notificaciones
necesitan que Graphene se ejecute desde `Graphene.app`; ejecutado de otra forma, solo se
muestran la insignia del Dock y los contadores de las pestañas y de las barras de los
paneles.

### `[quick_terminal]`

Un terminal que se desliza desde un borde de la pantalla y permanece residente entre dos
usos. Disponible en macOS y en Linux, con X11 y, a través de XWayland, con Wayland; sin
XWayland no se inicia y su sección de ajustes está deshabilitada. Consulte [Quick terminal](quick-terminal.md) para el comando
que lo muestra.

| Ajuste               | Por defecto | Valores                                                                                 |
|----------------------|-------------|-----------------------------------------------------------------------------------------|
| `enabled`            | `false`    | `true` o `false`. Permitir que Graphene inicie el quick terminal. Mientras es `false`, nunca se inicia y `graphene --quick-toggle` falla. Se aplica la próxima vez que Graphene se inicie. |
| `hotkey`             | `""`       | Atajo global nativo que muestra u oculta el quick terminal, escrito como un [atajo de teclado](#atajos-de-teclado) (`"Ctrl+F12"`). Vacío: ninguno. En Wayland, el escritorio pide confirmarlo y puede usar otra tecla: vea [Atajo global](quick-terminal.md#atajo-global). |
| `edge`               | `"top"`    | Borde de la pantalla desde el que se desliza: `"top"`, `"bottom"`, `"left"` o `"right"`. |
| `size`               | `40`       | Porcentaje de la pantalla, de 10 a 100: la altura para `top` y `bottom`, la anchura para `left` y `right`. La otra dimensión ocupa toda la pantalla. |
| `screen`             | `"active"` | `"active"` (la pantalla bajo el cursor del ratón), `"primary"`, o el nombre de una pantalla. Un nombre que no corresponde a ninguna pantalla vuelve a `"active"`. |
| `animation_ms`       | `150`      | Duración del deslizamiento en milisegundos, `0` para ninguno, como mucho 1000.          |
| `hide_on_focus_loss` | `true`     | `true` o `false`. Ocultar el quick terminal cuando pierde el foco.                      |
| `autostart`          | `false`    | `true` o `false`. Iniciar el quick terminal oculto al iniciar sesión. Consulte [Iniciar con la sesión](quick-terminal.md#iniciar-con-la-sesión). |

`edge`, `size`, `screen` y `animation_ms` se aplican la próxima vez que se muestra el
quick terminal.

### `[help]`

| Ajuste | Por defecto | Valores                                                                                   |
|--------|-------------|-------------------------------------------------------------------------------------------|
| `tips` | `true`      | `true` o `false`. Mostrar cada [consejo](getting-started.md#consejos) una vez, cuando su función se vuelve útil, y las [explicaciones de los comandos fallidos](command-blocks.md#comandos-fallidos). `false` desactiva ambos. La [ventana de primeros pasos](getting-started.md#la-ventana-de-primeros-pasos) se abre una vez en cualquier caso. |

### `[snippets]`

| Ajuste    | Por defecto | Valores |
|-----------|-------------|---------|
| `project` | `true`      | `true` o `false`. Cargar la carpeta `.graphene/snippets/` del directorio actual y de cada una de sus carpetas padre. |
| `folders` | `[]`        | Lista de rutas. Carpetas de snippets adicionales, o de proyectos, cuyos snippets están disponibles cuando el directorio actual está dentro. `~` es tu carpeta personal. Escrito por los ajustes. |

Los snippets globales son los archivos `*.toml` de la carpeta `snippets` del directorio de configuración.

### `[ssh]`

| Ajuste        | Por defecto | Valores |
|---------------|-------------|---------|
| `integration` | `"cache"` | `"cache"`, `"ephemeral"`, `"ask"` u `"off"`: integración de shell de los hosts a los que se accede con `ssh`. `"cache"` copia los scripts una vez en el host, `"ephemeral"` los envía en cada conexión sin dejar ningún archivo, `"ask"` pregunta en la primera conexión, `"off"` es un `ssh` sin más. |

`[ssh.hosts]` contiene las excepciones: una clave `"usuario@host"` o `"host"` por host, con uno de esos mismos valores. Primero se busca `usuario@host`, luego `host` y después `integration`. Un valor desconocido se señala: `integration` conserva entonces su valor anterior, y una entrada de host se ignora. Consulte [Sesiones SSH](command-blocks.md#sesiones-ssh).

```toml
[ssh]
integration = "cache"

[ssh.hosts]
"deploy@prod.example.com" = "ephemeral"
"backup.example.com" = "off" # todos los usuarios de este host
```

### `[links]`

| Ajuste       | Por defecto | Valores |
|--------------|-------------|---------|
| `file_paths` | `true`      | `true` o `false`: las [rutas de archivos](images-and-links.md#rutas-de-archivos) mostradas en la salida son clicables. Los enlaces `file:` no se ven afectados. |
| `open`       | `[]`        | Reglas que eligen cómo se abren los archivos según su extensión. Gana la primera que coincide. |

Una regla tiene `extensions` (una lista, sin el punto, sin distinguir mayúsculas),
`command` y un `mode` opcional: `"auto"` (por defecto: un panel para los editores de
terminal, si no, aparte), `"pane"` o `"external"`. En `command`, `{file}`, `{line}` y
`{column}` se sustituyen (línea y columna valen 1 si se desconocen). El comando no se
ejecuta mediante un shell. Sin `{file}`, el archivo se añade al final, con la línea para
los editores que Graphene conoce. Una regla no válida se señala y se ignora.

Ambas claves también se editan en la sección **Enlaces** de los ajustes: el interruptor y después una tabla con una fila por regla. Una fila se guarda en cuanto tiene una extensión y un comando. Al modificar la tabla se reescribe la lista: se eliminan sus comentarios y las reglas ignoradas por no ser válidas.

```toml
[links]
open = [
  { extensions = ["png", "jpg"], command = "gimp {file}", mode = "external" },
  { extensions = ["md"], command = "nvim +{line} {file}" },
]
```

### `[hints]`

| Ajuste     | Predeterminado | Valores |
|------------|----------------|---------|
| `patterns` | `[]` | Sus propios objetivos, como tablas con un `name` y una `regex`. |

`regex` usa la sintaxis de la búsqueda con expresiones regulares. Un patrón con el nombre vacío, una expresión no válida o que acepte un texto vacío se señala y se ignora; los demás se conservan. Los cambios se aplican la próxima vez que se muestren las etiquetas.

```toml
[hints]
patterns = [
  { name = "ticket", regex = "[A-Z]+-[0-9]+" },
]
```

Los patrones también se pueden editar en la sección **Hints** de los ajustes, en una tabla con una fila por patrón. Una fila se escribe en cuanto tiene un nombre y una expresión válida. Editar la tabla reescribe la lista: se eliminan los comentarios que contiene y los patrones ignorados por no ser válidos.

### `[secrets]`

`rules` modifica y completa las reglas que reconocen secretos, usadas por la [ventana de exportación](command-blocks.md#ocultar-secretos), el [historial de bloques](command-blocks.md#historial-de-bloques) y el [asistente](assistant.md#qué-se-envía). Las reglas integradas se distribuyen con Graphene, así que una actualización trae las nuevas: su archivo solo contiene sus cambios.

| Clave | Valores |
|---|---|
| `name` | Obligatoria. El nombre de una regla integrada la modifica; otro nombre añade una regla. |
| `regex` | La expresión, obligatoria en sus reglas. El secreto es el grupo llamado `v`, `d`, `s`, `od` u `os`; si no, toda la coincidencia. |
| `ignore` | Una expresión: un secreto que encuentre queda visible. `""` no ignora ninguno. Las reglas integradas ignoran las referencias y los marcadores como `$NAME`, `<name>` o `***`. |
| `enabled` | `false` desactiva la regla. |

```toml
[secrets]
rules = [
  { name = "jwt", enabled = false },
  { name = "my-token", regex = "MYT-[0-9a-f]{32}" },
]
```

Las reglas integradas son `private-key`, `github-token`, `github-fine-grained-token`, `gitlab-token`, `aws-access-key`, `slack-token`, `stripe-key`, `openai-anthropic-key`, `google-api-key`, `npm-token`, `hugging-face-token`, `jwt`, `authorization-header`, `url-password`, `assignment`, `pass-assignment`, `secret-option` y `curl-user`. La sección **Secretos** de los ajustes las muestra todas, a la izquierda, cada una con una casilla para desactivarla; la regla elegida se muestra a la derecha, con su expresión completa y los valores que ignora, y un botón para restablecerla si se modificó. **Añadir regla** añade las suyas. Una regla no válida se notifica y se ignora.

### `[ai]`

| Ajuste | Predeterminado | Valores |
|---|---|---|
| `enabled` | `false` | `true` o `false`: el asistente de IA. |
| `provider` | `""` | Proveedor predeterminado: el nombre de una tabla `[ai.providers.<nombre>]`. Vacío para el primero en orden alfabético. `"@last-used"` para el de la última petición enviada. Con `"@last-used"`, también se recuerda el modelo elegido. |

Cada tabla `[ai.providers.<nombre>]` describe un proveedor. Su nombre solo admite letras sin acento, cifras, `-` y `_`.

| Clave | Tipos | Valores |
|---|---|---|
| `type` | todos | `"claude-code"` o `"codex"` para el comando de ese nombre y su propia cuenta, `"openai"` o `"anthropic"` para una API con ese formato. Obligatorio. |
| `model` | todos | Nombre del modelo. Obligatorio para una API; un comando tiene el suyo por defecto. |
| `models` | todos | Modelos propuestos en el panel además de `model`: una tabla `[[ai.providers.<nombre>.models]]` cada uno, con `name` e `images` (`true` cuando el modelo lee imágenes, `false` de forma predeterminada). Ningún nombre repetido. |
| `base_url` | API | Dirección de la API, en `https`. `http` solo se acepta hacia este equipo (`localhost`, `127.0.0.0/8`, `::1`). Sin ella, la API pública de OpenAI o de Anthropic. |
| `api_key_env` | API | Nombre de la variable de entorno que contiene la clave de API. Sin ella, la clave viene del llavero del sistema. |
| `auth` | API | Cabecera que lleva la clave: `"bearer"` (`Authorization: Bearer`) o `"x-api-key"`. Sin ella, `bearer` para `openai` y `x-api-key` para `anthropic`. |
| `headers` | API | Tabla de cabeceras HTTP adicionales, enviadas en claro con cada petición. Una con el mismo nombre que una cabecera de Graphene la sustituye. `{session_id}` en un valor se sustituye por un identificador de la conversación. Se rechazan `content-type`, `content-length`, `host`, `connection` y `transfer-encoding`, así como `authorization`, `x-api-key`, `api-key` y `cookie`, cuyo valor es secreto y va en `secret_headers`. |
| `secret_headers` | API | Nombres de las cabeceras HTTP cuyo valor es secreto, como `["authorization"]`. Los valores están en el llavero del sistema, escritos en los ajustes, nunca en este archivo. Una petición se detiene cuando falta uno. Con `authorization`, `x-api-key` o `api-key`, la clave de API es opcional. |
| `command` | comando | Ruta del comando, cuando no está en el `PATH` de Graphene. |
| `preview` | todos | `"auto"` (predeterminado) muestra el contenido antes de enviarlo a un proveedor remoto, `"always"` también a uno local. |

Una clave de API nunca se escribe en este archivo: una clave `api_key` se señala y se ignora. Un proveedor con un valor no válido o sin una clave obligatoria se ignora por completo, o queda como estaba cuando se recarga el archivo.

Estas claves también tienen sus controles en la sección **Asistente de IA** de los ajustes, que guarda una clave de API en el llavero del sistema y prueba un proveedor.

En una API, la configuración también puede cargar la lista de modelos del servidor (`GET <base_url>/models`, o `<base_url>/v1/models` para `anthropic`), con la clave y las cabeceras de una solicitud.

```toml
[ai]
enabled = true
provider = "claude"

[ai.providers.claude]
type = "claude-code"

[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "<model>"

[ai.providers.work]
type = "anthropic"
model = "<model>"
api_key_env = "ANTHROPIC_API_KEY"

[[ai.providers.work.models]]
name = "<model>"
images = true

[ai.providers.work.headers]
x-session = "{session_id}"
```

## Comprobación de actualizaciones

Mientras `updates.check` es `true`, Graphene pregunta a GitHub en segundo plano si
existe una versión más reciente, como mucho una vez por `updates.interval`. Es la única
petición de red que hace Graphene. Cuando existe una versión más reciente, un aviso
arriba de la ventana ofrece:

- **Ver la versión**: abre la página de la versión en su navegador;
- **Ignorar esta versión**: oculta el aviso definitivamente, hasta una versión aún más
  reciente;
- **×**: lo oculta hasta el siguiente inicio.

Una última comprobación fechada en el futuro, resto de un reloj del sistema equivocado, ya
no aplaza la siguiente: Graphene la trata como si no hubiera ocurrido y vuelve a comprobar
en el próximo inicio.

## Reinicio tras una actualización

Cuando se instala una versión más reciente de Graphene mientras se ejecuta una ventana o
el [quick terminal](quick-terminal.md), un aviso arriba lo indica en menos de un minuto,
o en cuanto vuelva a él: *Graphene 0.6.0 está instalado*. Ofrece:

- **Reiniciar**: vuelve a abrir esta ventana con la nueva versión, con su tamaño,
  pestañas y paneles; las demás ventanas y el quick terminal la siguen;
- **×**: oculta el aviso hasta que se instale una versión aún más reciente.

Pueden mostrarse varios avisos a la vez, apilados desde la parte superior de la ventana: los errores de configuración, luego los programas que se detienen con la ventana, luego este, luego la comprobación de actualizaciones anterior, que omite una versión ya instalada. Cerrar uno deja los demás.

Los programas siguen ejecutándose durante el reinicio, ya que se ejecutan en el
[proceso en segundo plano](tabs-and-panes.md#cierre-y-confirmación). En una ventana que
indica *Los programas de esta ventana se detendrán al cerrarla* (el aviso se muestra una
vez cerrado ese), se detienen en cambio, y la ventana solo se reinicia desde su propio aviso: se pide una confirmación cuando alguno aún se ejecuta, como al cerrar la
ventana ([`window.on_close`](#window) en `"stop"` la omite), y luego las pestañas se
vuelven a abrir con shells nuevos en sus directorios, diga lo que
diga `window.startup`.

También puede reiniciar a petición, sin esperar una versión más reciente: ejecute `graphene --restart` desde cualquier terminal, o la acción **Reiniciar Graphene** de la paleta de comandos (sin atajo por defecto; asigne uno a la acción `restart` en los atajos). El proceso en segundo plano pasa al ejecutable actual, y cada ventana conectada a él se reabre con sus pestañas, paneles y programas todavía en ejecución; las ventanas mantenidas en segundo plano quedan como están. `graphene --restart` no abre ninguna ventana y no admite otra opción, salvo `--help`: con otra, muestra un error y sale con el código 2. Sin proceso en segundo plano, abre una ventana, como `graphene` solo; si el traspaso falla, muestra el motivo y sale con el código 1. Desde la paleta, una ventana cuyo traspaso falla se reabre sola sobre el proceso existente y las demás siguen abiertas. Una ventana cuyos programas se ejecutan en su propio proceso se reinicia sola, con la confirmación descrita arriba, y `graphene --restart` no la toca.

Esto no hace ninguna petición de red y no depende de `updates.check`. Graphene mira el
ejecutable desde el que se inició: una AppImage descargada con otro nombre no se detecta,
ni tampoco una versión más antigua que se vuelva a poner.

## Estado guardado

Graphene conserva algunos archivos entre inicios: el último tamaño de ventana (para
`startup_mode = "remember"`), el resultado de la última comprobación de
actualizaciones, las acciones ejecutadas recientemente desde la paleta de comandos, la
anchura del [panel de ayuda](getting-started.md#el-panel-de-ayuda) y si la ventana de
primeros pasos ya se mostró. La
subcarpeta `sessions/` contiene un archivo por
ventana abierta, reescrito mientras se ejecuta y conservado tras cerrarse para el
siguiente inicio.

| Sistema | Carpeta de estado                           |
|---------|---------------------------------------------|
| Linux   | `~/.local/state/graphene/`                  |
| macOS   | `~/Library/Application Support/graphene/`   |

Cuando `XDG_STATE_HOME` está definido, se usa en su lugar `$XDG_STATE_HOME/graphene/`.
Borrar la carpeta no tiene consecuencias.

## Registros

Graphene escribe las advertencias y los errores en su salida de error estándar. La
variable de entorno `RUST_LOG` fija el nivel (por defecto `warn`), por ejemplo:

```bash
RUST_LOG=info graphene
```

Inicie Graphene desde otro terminal para verlos.
