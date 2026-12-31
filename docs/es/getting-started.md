[English](../en/getting-started.md) · [Français](../fr/getting-started.md) · [Deutsch](../de/getting-started.md) · [Italiano](../it/getting-started.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Primeros pasos

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

## Primer inicio

Inicie **Graphene Term** desde el menú de aplicaciones, o ejecute `graphene` desde otro
terminal.

Se abre una ventana con su shell habitual (el de `$SHELL`). En el primer inicio,
Graphene también escribe su archivo de configuración con todos los ajustes comentados
(consulte [Configuración](configuration.md)); no hace falta editarlo para empezar.

Si su shell es zsh, bash o fish, Graphene configura por sí mismo su
[integración con el shell](command-blocks.md#integración-con-el-shell): sus dotfiles no
se modifican.

## Cinco cosas que probar

1. **Bloques de comando.** Ejecute algunos comandos, por ejemplo `ls` y luego `false`.
   Cada comando y su salida forman un bloque con una barra de color a la izquierda:
   verde si tiene éxito, rojo si falla, amarillo mientras se ejecuta. Haga clic en la
   barra para seleccionar el bloque y pulse `Ctrl+Shift+Alt+O` para copiar su salida, o
   `Ctrl+Shift+Z` para plegarlo. Consulte [Bloques de comando](command-blocks.md).
2. **La paleta de comandos.** Pulse `Ctrl+Shift+P`, escriba algunas letras (`dividir`,
   `tema`, `pestaña`...) y pulse `Enter`. Todas las acciones están ahí, con su atajo.
   Consulte [Pestañas y paneles](tabs-and-panes.md#paleta-de-comandos).
3. **Dividir la ventana.** Pulse `Ctrl+Shift+E` para dividir a la derecha,
   `Ctrl+Shift+O` para dividir hacia abajo. Haga clic en un panel o use
   `Ctrl+Shift+Flecha` para moverse entre ellos, y arrastre la barra de título de un
   panel para moverlo. Consulte [Pestañas y paneles](tabs-and-panes.md).
4. **La ventana de ajustes.** Pulse `Ctrl+,` para cambiar la fuente, el cursor, los
   atajos de teclado y más. Los cambios se aplican al instante. Consulte
   [Configuración](configuration.md#ventana-de-ajustes).
5. **Un tema.** Haga clic derecho en la ventana, abra **Temas** y elija uno; o
   elíjalo en la ventana de ajustes. Consulte [Temas](themes.md).

En el prompt, también puede hacer clic en la línea de comandos para mover el cursor, y
seleccionar texto con `Shift+Flecha` como en un editor: consulte
[Editor de entrada](input-editor.md).

## El panel de ayuda

Esta guía está integrada en Graphene. Pulse `Ctrl+Shift+F1`, o ejecute **Ayuda** desde
la paleta de comandos, para abrirla en un panel a la derecha de la ventana; púlselo de
nuevo para cerrarla. El panel se abre en la última página que leyó, el índice la
primera vez.

- La barra de pestañas y los paneles le hacen sitio a su izquierda, como con una
  ventana más estrecha. Arrastre su borde izquierdo para cambiar su anchura: entre 280
  puntos y el 60 % de la ventana, dejando siempre 20 columnas al terminal. La anchura
  se recuerda para la próxima vez.
- Las flechas de arriba van hacia atrás y hacia delante por las páginas leídas; el menú
  junto a ellas lista todas las páginas, tras la
  [hoja de referencia de los atajos](keybindings.md#hoja-de-referencia) (`Ctrl+Shift+?`)
  y el [registro de versiones](#el-registro-de-versiones). El enlace de abajo abre la
  página en GitHub.
- El botón de sol o de luna junto al menú cambia el panel entre un tema claro y uno
  oscuro, solo para el panel. Sigue el tema del terminal hasta que elija uno; su
  elección se recuerda.
- El campo de debajo busca en todas las páginas de la guía mientras escribe, sin
  distinguir mayúsculas ni acentos (`ecran` encuentra `écran`), código incluido. Las
  secciones encontradas sustituyen a la página, cada una bajo el título de su página:
  haga clic en una para abrirla en su título, con las coincidencias resaltadas. Haga
  clic de nuevo en el campo para recuperar la lista; vacíelo para ver la página.
  La cruz al final del campo lo vacía.
- Los enlaces a otra página de la guía se abren en el panel. Los enlaces a cualquier
  otra cosa (la guía en otro idioma, la documentación para colaboradores, un sitio web)
  se abren en su navegador.
- El panel solo toma el teclado cuando hace clic en él: hasta entonces lo conserva el
  terminal. Tras el clic, `Escape` lo cierra y devuelve el teclado al panel del
  terminal; un clic en un panel del terminal también se lo devuelve. Los atajos de
  Graphene siguen funcionando.
- **Más información** en la [ventana de ajustes](configuration.md#ventana-de-ajustes) lo
  abre en el último terminal usado. También funciona en el
  [quick terminal](quick-terminal.md).
- En la [paleta de comandos](tabs-and-panes.md#paleta-de-comandos), `F1` lo abre en la
  sección de la acción seleccionada.

La guía sigue el idioma de la interfaz: inglés, francés, español, alemán o italiano
(francés para `fr-CA`). Las guías en español, alemán e italiano están traducidas por IA
y aún no se han revisado.

## La ventana de primeros pasos

En el primer inicio, una ventana **Primeros pasos** se abre sobre el terminal, en cuatro
pasos:

- **Tema**: seguir o no la apariencia del sistema, y elegir el tema, o los temas claro y
  oscuro.
- **Fuente**: la familia de fuente y su tamaño.
- **Consejos y asistente**: conservar o no los [consejos](#consejos) y las
  [explicaciones de los comandos fallidos](command-blocks.md#comandos-fallidos) y, si
  quiere el [asistente](assistant.md), configurar un proveedor con el mismo formulario que
  en la sección **Asistente de IA** de los ajustes. Pulse **Probar** y después **Guardar**:
  guardar un proveedor activa el asistente, y lo que se escribe sin guardar se pierde al
  cerrar la ventana.
- **Atajos clave**: las teclas que conviene conocer, tal como están configuradas en su
  equipo: la paleta de comandos, la división, una pestaña nueva, la búsqueda en el
  historial y la ayuda.

Los pasos del tema y de la fuente son los mismos ajustes que en la ventana de ajustes.
Cada cambio se escribe enseguida en `config.toml` y se aplica al terminal que hay detrás
de la ventana, y unas líneas de ejemplo muestran los colores y la fuente. Omitir la
ventana conserva lo que ha cambiado.

- **Anterior** y **Siguiente** recorren los pasos, y **Finalizar** cierra la ventana en
  el último. **Omitir** o `Escape` la cierran en cualquier paso.
- **Abrir la ayuda**, en el último paso, cierra la ventana y abre la
  [página de bienvenida](welcome.md) en el panel de ayuda.

Se abre una sola vez, en la primera ventana o la primera vez que aparece el
[quick terminal](quick-terminal.md), no cuando el quick terminal arranca oculto. Si ya
hay un cuadro abierto, como la elección de una disposición al inicio, espera a que se
cierre. Tras la actualización que la incorpora, también se abre una vez para usted.

Todos pasan por ella una vez, y ningún ajuste la desactiva. Vuelva a abrirla con
**Primeros pasos** en la paleta de comandos.

## La página de bienvenida

La [página de bienvenida](welcome.md) resume en pocas líneas las funciones clave de
Graphene, cada una con su atajo y su página. Ábrala desde la
[ventana de primeros pasos](#la-ventana-de-primeros-pasos), desde el menú de páginas del
panel de ayuda, o con **Página de bienvenida** en la paleta de comandos.

## El registro de versiones

Tras una actualización, el panel de ayuda se abre solo en el **Registro de versiones**,
titulado «Novedades desde la versión X»: lo que trae la nueva versión desde la última
que ejecutó. Se abre una vez por actualización, en la primera ventana (o la primera vez
que se muestra el [quick terminal](quick-terminal.md)), y no en el primer inicio, cuando
no hay una versión anterior con la que comparar. No usa la red. Desactívelo con
`updates.whats_new = false`, o con **Mostrar las novedades tras una actualización** en la
sección **Actualizaciones** de los ajustes (consulte
[Configuración](configuration.md#updates)).

Cada versión muestra un resumen de lo que ha cambiado: los cambios relacionados se reúnen
en una línea y los menores se omiten. **Todos los cambios en GitHub ›**, bajo una versión,
abre la página de su release, que los enumera todos (en inglés).

Los cambios se agrupan por tipo, las novedades primero, cada grupo con su icono y su
color: novedades, cambios incompatibles, eliminaciones, obsolescencias, cambios,
rendimiento, seguridad y correcciones. Los cambios incompatibles van en una franja
teñida con un borde rojo, para que los lea antes de seguir. Más de cinco correcciones se
pliegan a su número: haga clic en la línea para desplegarlas. **Más información ›** bajo
una entrada abre la página de la guía que la explica.

**Ver todo el historial**, bajo los cambios, muestra todas las versiones: la actual
desplegada, las demás plegadas en una línea con su fecha y el número de cambios de cada
tipo; haga clic en una línea para desplegarla. Vuelva a abrir el registro de versiones,
completo, desde el menú de páginas del panel de ayuda, con **Registro de versiones** en la
paleta de comandos (la acción `changelog`, sin atajo por defecto), o con el botón
**Registro de versiones** bajo los ajustes de **Actualizaciones**. Su enlace de abajo abre
el registro completo, en inglés, en GitHub.

## Consejos

De vez en cuando, un breve consejo aparece en la esquina inferior derecha de los paneles
cuando una función se vuelve útil: lo que hace, sus atajos tal como están configurados, y
**Más información ›**, que abre su página en el panel de ayuda. Cada consejo aparece una
sola vez, para todas las ventanas y el quick terminal; se queda hasta que lo cierre con
**×** o siga su enlace.

| Consejo                             | Aparece cuando                                                                 |
|-------------------------------------|--------------------------------------------------------------------------------|
| Dos programas lado a lado           | cada pestaña sigue con un solo panel cinco minutos después de abrir la ventana |
| Organiza tus paneles                | divide un panel por primera vez                                                |
| Cada comando es un bloque           | un comando dura más que `notifications.command_threshold`                      |
| Ve directamente a una pestaña       | abre una tercera pestaña                                                       |
| Busca en lugar de desplazarte       | se desplaza hacia arriba más de tres páginas seguidas                          |
| Todas las acciones en un solo lugar | usa diez atajos sin abrir la paleta de comandos                                |
| Modo de etiquetas                   | entra en el [modo de etiquetas](hints.md) por primera vez                      |

Un consejo espera mientras la paleta de comandos, un diálogo, la ventana de primeros
pasos o la página de bienvenida está abierta, y aparece al
cerrarla. Desactive los consejos con `help.tips = false` (consulte
[Configuración](configuration.md#help)), lo que también oculta las
[explicaciones de los comandos fallidos](command-blocks.md#comandos-fallidos).

## Opciones de la línea de comandos

| Comando                            | Qué hace                                                             |
|------------------------------------|----------------------------------------------------------------------|
| `graphene`                         | Abre una ventana con su shell                                        |
| `graphene -e <programa> [args...]` | Abre una ventana cuyo primer panel ejecuta `<programa>` en lugar del shell |
| `graphene -E <programa> [args...]` | Como `-e`, pero la ventana sigue abierta cuando `<programa>` termina, hasta que se pulse una tecla |
| `graphene --columns <n> --lines <n>` | Abre la ventana con el tamaño justo para mostrar una cuadrícula de `<n>` columnas y `<n>` líneas |
| `graphene --layout <nombre>`       | Abre una ventana con la disposición `<nombre>` (consulte [Apertura al iniciar](profiles-and-layouts.md#apertura-al-iniciar)) |
| `graphene --import-theme <archivo> [--name <nombre>] [--replace]` | Guarda los colores de un archivo de tema de otro terminal como un tema propio, sin abrir ninguna ventana (consulte [Importar un tema](themes.md#importar-un-tema)) |
| `graphene --no-restore`            | Abre una ventana nueva sin restaurar la sesión guardada, y la deja fuera de la sesión (consulte `window.startup` en [Configuración](configuration.md#window)) |
| `graphene --restore-session <archivo>` | Abre la ventana guardada en `<archivo>`. Graphene la usa él mismo para reabrir cada ventana de una sesión restaurada, o para reiniciarse tras una actualización; no necesita usarla a mano |
| `graphene --quick-toggle`          | Muestra u oculta el quick terminal, iniciándolo si hace falta (consulte [Quick terminal](quick-terminal.md#mostrarlo-y-ocultarlo)) |
| `graphene --quick-quit`            | Cierra el quick terminal si está en ejecución (consulte [Quick terminal](quick-terminal.md#salir-del-quick-terminal)) |
| `graphene --quick [--hidden]`      | Ejecuta el quick terminal, oculto al inicio con `--hidden` (consulte [Quick terminal](quick-terminal.md#iniciar-con-la-sesión)) |
| `graphene --restart`               | Reinicia Graphene sin detener sus programas: el proceso en segundo plano pasa al ejecutable actual y las ventanas conectadas se reabren. No admite otra opción (consulte [Reinicio tras una actualización](configuration.md#reinicio-tras-una-actualización)) |
| `graphene --version`               | Muestra la versión y sale                                            |
| `graphene --help`                  | Muestra las opciones de la línea de comandos y sale                  |
| `graphene --prune-config [--yes]`  | Elimina del archivo de configuración los ajustes que esta versión no conoce (consulte [Configuración](configuration.md#eliminar-los-ajustes-desconocidos)) |

Un argumento antes de `-e` o `-E` que no sea una de estas opciones es un error: Graphene muestra un mensaje y sale con el código 2 en lugar de abrir una ventana.

### Ejecutar un programa con `-e`

`-e` toma todo lo que va detrás como el programa y sus argumentos:

```bash
graphene -e htop
graphene -e ssh my-server
graphene -e vim --clean notes.txt
```

- El programa se ejecuta directamente, sin shell, así que no tiene bloques de comando.
- Cuando termina, su panel se cierra; si era el último panel, Graphene se cierra.
- Los paneles y pestañas que se abran después inician su shell como de costumbre.
- Las opciones situadas tras `-e` pertenecen al programa: `graphene -e less --version`
  ejecuta `less --version`. `graphene -e` sin nada detrás es un error.

### Mantener la ventana abierta con `-E`

`-E` funciona como `-e`, salvo que la ventana no se cierra cuando el programa termina,
para que su salida se pueda seguir leyendo:

```bash
graphene -E ls -la
```

- Cuando el programa termina, el panel muestra `Programa terminado (código 0). Pulse una
  tecla para cerrar.` bajo su salida, con el código de salida (o la señal que lo
  terminó).
- Cualquier tecla cierra el panel, atajos incluidos; una tecla modificadora sola
  (`Shift`, `Ctrl`, `Alt`, `Super`) no. El desplazamiento y la selección con el ratón
  siguen funcionando.
- Use `-e` para programas interactivos y para herramientas que esperan que la ventana
  se cierre (lanzadores de aplicaciones, `$TERMINAL -e`); use `-E` para leer lo que
  mostró un comando.
- Como `-e`, `-E` va al final. Si se dan los dos, gana el primero y el otro se pasa al
  programa.

### Tamaño de la ventana en celdas

`--columns` y `--lines` dimensionan la primera ventana para que quepa esa cuadrícula,
sean cuales sean la fuente y los ajustes de `window`:
`graphene --columns 120 --lines 40 -e htop`.

- Se puede dar uno solo; la otra dimensión conserva el tamaño configurado.
- La ventana se abre sin maximizar, y su tamaño no se recuerda para el siguiente inicio
  (`window.startup_mode = "remember"`).
- El gestor de ventanas puede rechazar el tamaño, uno de tipo mosaico por ejemplo.

## Cómo reconocen los programas a Graphene

Algunos programas se adaptan al terminal en el que se ejecutan. Graphene define estas
variables en el entorno de los programas de cada panel:

| Variable               | Valor                                                |
|------------------------|------------------------------------------------------|
| `TERM_PROGRAM`         | `graphene`                                           |
| `TERM_PROGRAM_VERSION` | La versión, tal como la muestra `graphene --version` |
| `TERM`                 | `xterm-256color`                                     |
| `COLORTERM`            | `truecolor`                                          |

Un programa que no recibe estas variables, por ejemplo en una máquina remota a la que se
accede por SSH, puede preguntar al propio terminal con la consulta XTVERSION (`CSI > q`).
Graphene responde con su nombre y su versión, `graphene(<version>)`. En un panel de tmux,
responde tmux.

## Siguientes pasos

- [Atajos de teclado](keybindings.md): la lista completa, y cómo cambiarlos.
- [Configuración](configuration.md): todos los ajustes.
- [Selección y portapapeles](selection-and-clipboard.md) e
  [Imágenes y enlaces](images-and-links.md).
