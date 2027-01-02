[English](../en/tabs-and-panes.md) · [Français](../fr/tabs-and-panes.md) · [Deutsch](../de/tabs-and-panes.md) · [Italiano](../it/tabs-and-panes.md)

# Pestañas y paneles

Una ventana contiene pestañas, y cada pestaña se puede dividir en paneles, cada uno con
su propio shell.

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

- [Pestañas](#pestañas)
- [Ventanas](#ventanas)
- [Paneles](#paneles)
- [Barra de título del panel](#barra-de-título-del-panel)
- [Mover paneles con el ratón](#mover-paneles-con-el-ratón)
- [Zoom](#zoom)
- [Paleta de comandos](#paleta-de-comandos)
- [Cierre y confirmación](#cierre-y-confirmación)
- [Reabrir pestañas y paneles cerrados](#reabrir-pestañas-y-paneles-cerrados)

Todos los atajos de abajo son los de por defecto; consulte
[Atajos de teclado](keybindings.md) para cambiarlos.

## Pestañas

| Hacer esto                             | Con                                              |
|----------------------------------------|--------------------------------------------------|
| Abrir una pestaña                      | `Ctrl+Shift+T`, o clic en `+` en la barra de pestañas |
| Abrir una pestaña de un perfil, o una disposición | Clic en la flecha junto al `+` ([perfiles y disposiciones](profiles-and-layouts.md#atajos-paleta-y-menú)) |
| Cerrar la pestaña                      | `Ctrl+Alt+W`, clic central en la pestaña, o su `×` |
| Pestaña siguiente / anterior           | `Ctrl+PageDown` / `Ctrl+PageUp` |
| Ir a la pestaña 1 a 9                  | `Alt+1` ... `Alt+9`                              |
| Mostrar una pestaña                    | Hacer clic en ella                               |
| Reordenar las pestañas                 | Arrastrar una pestaña a lo largo de la barra     |
| Separar la pestaña en una ventana nueva | Arrastrar la pestaña fuera de la ventana         |
| Renombrar la pestaña                   | Doble clic en la pestaña, **Renombrar la pestaña** en su menú o en la paleta de comandos |
| Mover la pestaña a otra ventana        | **Mover a la ventana** en su menú, o la paleta de comandos ([ventanas](#ventanas)) |
| Menú de la pestaña (nueva pestaña, cerrar, mover, grupo, renombrar, color, icono, ajustes, temas, salir) | Clic derecho en una pestaña |

La barra de pestañas se muestra siempre. Su primer hueco, un icono de controles
deslizantes, no es una pestaña: abre la
[ventana de ajustes](configuration.md#ventana-de-ajustes).
El borde de la barra de pestañas lo fija `position` en la sección `[tabs]` de la
[configuración](configuration.md#tabs): `"top"` (por defecto), `"bottom"`, `"left"` o
`"right"`. A la izquierda o a la derecha, las pestañas se apilan.

Las [pestañas de comparación](command-blocks.md#comparar-bloques) van después de las demás.
Se pulsan, se cierran y se alcanzan con los atajos de pestañas como las otras, pero no se
pueden mover, renombrar ni agrupar, y no tienen menú de pestaña. Mientras se muestra una, los
paneles están ocultos y los atajos que actúan sobre ellos no hacen nada.

Una pestaña muestra el título de su panel con el foco. Renombrarla abre un cuadro con
ese título, todo seleccionado: escriba el nuevo y pulse `Enter`, o `Escape` para dejarlo
igual. El nombre se queda con la pestaña cuando se mueve, y el título de la ventana lo
sigue. Un nombre vacío vuelve al título automático. Las barras de título de los
paneles conservan sus propios títulos, y un panel movido a una pestaña nueva empieza
con el título automático. El cuadro se edita con las
[teclas de un campo de texto](keybindings.md#campos-de-texto).

### Colores de las pestañas

Dé un color a una pestaña para encontrarla entre las demás: clic derecho en la pestaña y
después **Color**.

- **Rojo**, **Verde**, **Amarillo**, **Azul**, **Magenta** y **Cian** son los del
  [tema](themes.md): la pestaña sigue un cambio de tema.
- **Otro...** pide un color libre, escrito `#rrggbb`. Un campo vacío quita el color.
- **Predeterminado** quita el color que dio: la pestaña toma el del
  [perfil de su panel activo](profiles-and-layouts.md#color-de-pestaña-de-un-perfil), si
  lo tiene.

El color tiñe el fondo de la pestaña, con más fuerza en la pestaña mostrada, y deja el
título como está: el tinte se atenúa cuando el título resultaría difícil de leer. El color
se queda con su pestaña cuando se mueve, también a otra ventana, y se restaura con la
sesión. Las [disposiciones](profiles-and-layouts.md#archivos-de-disposición) también lo conservan.

La [paleta de comandos](#paleta-de-comandos) colorea la pestaña activa, y a cada una de
estas acciones se le puede dar un [atajo](keybindings.md): ninguna lo tiene por defecto.

### Iconos de las pestañas

Cada pestaña muestra, antes de su título, un icono del programa que ejecuta su panel
activo: un shell en su prompt, un editor, `ssh`, contenedores (`docker`, `podman`),
Kubernetes, `git`, Python, Rust, JavaScript, Java, bases de datos, herramientas de
compilación, gestores de paquetes y de archivos, paginadores, monitores del sistema,
herramientas de red, asistentes de IA, o un engranaje para cualquier otro programa. El
icono sigue al foco de un panel a otro. Una sesión `ssh` en su prompt muestra el icono
`ssh` cuando el panel tiene [bloques de comandos](command-blocks.md) en el host.

Para dar a una pestaña su propio icono, haga clic derecho en ella y después en **Icono**.
Se mantiene sea cual sea el programa, acompaña a la pestaña a otra ventana y se restaura
con la sesión. Las [disposiciones](profiles-and-layouts.md#archivos-de-disposición) también lo conservan. **Automático**
vuelve al icono del programa. La [paleta de comandos](#paleta-de-comandos) hace lo mismo
con la pestaña activa, y cada una de estas acciones puede recibir un
[atajo](keybindings.md): ninguna lo tiene por defecto.

`icons = false` en la sección `[tabs]` de la
[configuración](configuration.md#tabs), o **Iconos de programas** en la ventana de
ajustes, desactiva los iconos automáticos: solo se muestran los que haya elegido.

Fuera de Linux, un panel que se ejecuta sin el
[proceso en segundo plano](#cierre-y-confirmación) no sabe qué programa ejecuta: su
pestaña conserva el icono del shell. Una pestaña de [tmux](tmux.md) conserva su propia
marca y solo muestra un segundo icono cuando ha elegido uno.

### Grupos de pestañas

Reúna en un grupo las pestañas que van juntas, con un nombre y un color: clic derecho en una
pestaña, luego **Añadir a un grupo**, **Nuevo grupo de pestañas**, y escriba el nombre. El
mismo submenú añade la pestaña a un grupo existente. En una pestaña de un grupo, **Mover al
grupo** la pasa a otro, nuevo o no, y **Quitar del grupo** la saca.

Las pestañas de un grupo siguen a su etiqueta y llevan su color en el borde inferior en una
barra arriba o abajo de la ventana, y en el borde exterior en una barra lateral. Cada pestaña
conserva su propio color y su propio icono.

| Para                           | Haga                                                  |
|--------------------------------|-------------------------------------------------------|
| Contraer o desplegar el grupo  | Clic en su etiqueta                                   |
| Mover el grupo entero          | Arrastre su etiqueta por la barra                     |
| Añadir una pestaña al grupo    | Arrástrela entre dos de sus pestañas, o sobre su etiqueta |
| Sacar una pestaña del grupo    | Arrástrela lejos de las otras pestañas del grupo      |
| Renombrar el grupo             | Doble clic en su etiqueta                             |
| Menú del grupo (renombrar, color, contraer, desagrupar) | Clic derecho en su etiqueta |

Un grupo contraído solo muestra su etiqueta, con el número de sus pestañas, las
[notificaciones](configuration.md#notifications) que no ha visto en ellas y la barra de un
[progreso](#progreso) con error. Ir a una de sus pestañas, desde la paleta de comandos o con
`Alt+1` ... `Alt+9`, despliega el grupo: las pestañas ocultas conservan su número. Contraer
el grupo de la pestaña mostrada pasa a la pestaña restante más cercana; el último grupo con
todas las pestañas no se puede contraer.

**Desagrupar las pestañas** elimina el grupo y deja sus pestañas donde están. Un grupo
desaparece con su última pestaña. Los grupos se restauran con la sesión, y una pestaña movida
a otra ventana se lleva su grupo. Las [disposiciones](profiles-and-layouts.md#archivos-de-disposición) también los
conservan; la sesión no lo hace en las pestañas de [tmux](tmux.md).

La [paleta de comandos](#paleta-de-comandos) actúa sobre el grupo de la pestaña activa: grupo
nuevo, renombrar, color, contraer, desagrupar y sacar la pestaña de él. Cada una de estas
acciones puede recibir un [atajo](keybindings.md): ninguna tiene uno por defecto.

## Ventanas

`Ctrl+Shift+N`, o **Ventana nueva** en la [paleta de comandos](#paleta-de-comandos), abre
otra ventana cuyo shell empieza en la carpeta del panel activo. Desde el
[quick terminal](quick-terminal.md), abre una ventana normal.

La ventana nueva tiene un solo panel: [`window.startup`](configuration.md#window) no se
aplica, las ventanas conservadas en segundo plano se quedan ahí y no se reabre ninguna
sesión guardada. Se guarda en la sesión como cualquier otra ventana.

`F11`, o **Activar o desactivar la pantalla completa** en la paleta de comandos, hace que la
ventana ocupe toda la pantalla, sin bordes, y le devuelve su tamaño la segunda vez. La
pantalla completa no se recuerda: en el siguiente inicio la ventana se abre como antes. En
macOS el atajo es `Ctrl+Cmd+F`.

Una pestaña puede pasar a otra ventana mientras sus programas siguen en marcha. Haz clic
derecho en la pestaña, abre **Mover a la ventana** y elige **Ventana nueva** o una de las otras
ventanas, nombradas según su pestaña activa y con su número de pestañas. En la paleta de
comandos, **Mover la pestaña a una ventana nueva** y **Mover la pestaña a una ventana…**, que
lista las ventanas, actúan sobre la pestaña activa. Ninguna tiene atajo por defecto.

También puedes arrastrar una pestaña fuera de la ventana. En X11, se convierte en ventana en cuanto
sale: el escritorio la mueve con el puntero y la coloca donde la sueltas, incluido el acoplamiento a
los bordes de la pantalla, y arrastrar la única pestaña de una ventana mueve la ventana. Suéltala
sobre la barra de pestañas de una ventana de Graphene para mover allí la pestaña, entre las pestañas donde la sueltas: la que dejó para
cancelar, u otra. La ventana arrastrada se vuelve translúcida sobre esa barra. Una marca en la barra muestra dónde quedará. En Wayland y macOS, la
pestaña obtiene su propia ventana cuando la sueltas fuera de la ventana (la barra de título cuenta
como fuera), y no se puede soltar sobre otra: usa **Mover a la ventana**.

La pestaña conserva sus divisiones, el historial, los bloques de comandos, los pliegues y los
marcadores, y la ventana que la recibe la muestra y pasa al frente, cuando el sistema lo
permite. Mover la única pestaña de una ventana a otra cierra la ventana que abandona, sin
preguntar. La conversación del [asistente](assistant.md), la difusión, las notificaciones no
vistas y la espera de una tecla de `-E` no la acompañan.

Algunas pestañas no se pueden mover, y entonces no se les ofrece nada: las pestañas de tmux y
la pestaña que controla una sesión de tmux, las del [quick terminal](quick-terminal.md) y las
de una ventana cuyos programas no se ejecutan en segundo plano. **Ventana nueva** se omite
para una pestaña sola en su ventana. Una ventana de una versión anterior de Graphene no
aparece en la lista. Si una pestaña no puede llegar a su destino después de salir, se conserva
en una [ventana en segundo plano](#cierre-y-confirmación).
Soltar una de estas pestañas fuera de su ventana no mueve nada.

## Modo presentación

**Activar o desactivar el modo presentación**, en la [paleta de comandos](#paleta-de-comandos)
o en el menú del botón derecho de un panel o de una pestaña, hace que la ventana se siga
mejor en un vídeo o al compartir pantalla; la misma entrada la deja como estaba. No tiene
atajo por defecto: puede dar [el suyo](keybindings.md) a `toggle_presentation_mode`.

Mientras está activo, el texto de los paneles se dibuja al 150 % de su tamaño, hasta 72
puntos. Ajuste el porcentaje con
[`presentation.text_size`](configuration.md#presentation), de 100, que mantiene el tamaño,
a 300. El zoom de un panel y las fuentes de los [perfiles](profiles-and-layouts.md) siguen
siendo proporcionales, mientras que la barra de pestañas, los paneles laterales y los menús
conservan su tamaño. Como al hacer zoom, los programas disponen de menos columnas y líneas.

Los atajos y las teclas especiales que pulsa se muestran en una tarjeta abajo en el centro
de los paneles, por encima de todo lo demás de la ventana: las combinaciones con `Ctrl`,
`Alt` (salvo en macOS) y `Super` (`Cmd`), teclas como `Intro`, `Escape`, `Tab`,
`Retroceso`, las flechas o `F1`, y las teclas que toma un atajo, una secuencia o un
[modo](keybindings.md#modos). La tarjeta conserva las cuatro últimas, dibuja cada una como una tecla de teclado, con su
símbolo en lugar de su nombre cuando los teclados llevan uno (flechas, `Intro`, `Tab`,
`Re Pág`, los modificadores de macOS), cuenta una tecla
repetida (`×3`) y quita cada una dos segundos después de su última pulsación. **Lo que
escribe nunca se muestra**, así que una contraseña no puede aparecer: ni letras, cifras,
puntuación o `Espacio`, ni los caracteres compuestos con `AltGr`, `Ctrl+Alt`, `Option` en
macOS o una tecla muerta. Ponga
[`presentation.show_keys`](configuration.md#presentation) en `false` para no mostrar
ninguna tecla.

La ventana tampoco envía ninguna
[notificación de escritorio](configuration.md#notifications), y la insignia de su icono no
aumenta. Las pestañas y los paneles siguen contando lo que no ha visto, las notificaciones
retenidas por el [límite de frecuencia](configuration.md#notificationsrate_limit) se
descartan al activar el modo y ninguna se envía después: salir del modo solo actualiza la
insignia. Las demás ventanas siguen notificando. Ponga
[`presentation.mute_notifications`](configuration.md#presentation) en `false` para conservar
las notificaciones.

Los secretos que Graphene reconoce, como claves, tokens y contraseñas, se dibujan como
viñetas (`•`) del mismo ancho: en los paneles (historial, salida en curso y la línea que
escribe), en los títulos de las pestañas, los paneles y la ventana, en la paleta de
comandos, los menús, las descripciones emergentes de los enlaces, los mensajes y las
comparaciones. Un valor reconocido una vez queda oculto dondequiera que vuelva a aparecer
en la ventana hasta que salga del modo. Las [reglas](configuration.md#secrets) son las
mismas que en el resto, incluidas las suyas. Solo cambia lo que se muestra: **copiar un
pasaje oculto da el texto real**. Ponga
[`presentation.mask_secrets`](configuration.md#presentation) en `false` para no ocultar nada.

**La detección no encuentra todos los secretos.** En particular:

- Un secreto solo se oculta una vez reconocido: los primeros caracteres de un token como
  `ghp_…` se ven mientras lo escribe. A partir de seis caracteres, ese comienzo se recuerda
  y queda oculto en todas partes hasta que salga del modo.
- Solo se lee lo que está en pantalla y las 100 líneas de encima (hasta 100 más para
  completar una línea ajustada): lo que empieza más arriba, o está en una salida plegada u
  oculta, no se lee.
- Un token cortado por una columna de una vista estructurada puede no reconocerse, y la
  explicación de un comando fallido se lee línea por línea.
- No se ocultan: las imágenes, su nombre de usuario, el de la máquina y su carpeta
  personal, los diálogos (como la vista previa de un pegado o de una copia pedida por un
  programa) ni los campos de texto (búsqueda, consulta de la paleta, cambio de nombre), el
  [asistente](assistant.md) y la ventana de exportación, que tienen su propio ocultado.

El modo solo afecta a la ventana donde lo activa, y un breve aviso lo indica,
recordando los límites de la detección cuando se ocultan los secretos. No cambia ningún
ajuste ni ningún zoom: al salir se restaura todo, y no se recuerda en el siguiente inicio.

## Paneles

| Hacer esto                             | Con                                              |
|----------------------------------------|--------------------------------------------------|
| Dividir, panel nuevo a la derecha      | `Ctrl+Shift+E`                                   |
| Dividir, panel nuevo debajo            | `Ctrl+Shift+O`                                   |
| Cerrar el panel                        | `Ctrl+Shift+W`, o `×` en su barra de título      |
| Dar el foco a un panel                 | Clic dentro, o `Ctrl+Shift+Flecha`               |
| Panel siguiente / anterior             | `Ctrl+Tab` / `Ctrl+Shift+Tab`                  |
| Cambiar el tamaño del panel            | Arrastrar el separador entre dos paneles, o `Ctrl+Shift+Alt+Flecha` |
| Dar a todos los paneles el mismo tamaño | **Igualar los paneles** en la paleta de comandos |
| Mover el panel a una pestaña nueva     | **Mover el panel a una pestaña nueva** en la paleta de comandos, o arrastrarlo (ver abajo) |

- Un panel nuevo empieza en el directorio actual del panel con el foco.
- Un panel necesita al menos 10 columnas y 3 filas: una división que lo haría más
  pequeño no hace nada.
- Los paneles que no tienen el foco se oscurecen ligeramente.
- En el prompt del shell, `Ctrl+Shift+Left` / `Right` seleccionan palabras en la línea
  de comandos (consulte [Editor de entrada](input-editor.md)); con varios paneles en la
  pestaña, mueven en cambio el foco.

Para moverse, dividir o redimensionar varias veces seguidas, o gestionar las pestañas, asigne un atajo al [modo](keybindings.md#modos) `panes`, `resize` o `tabs`.

Las ventanas de una sesión de tmux también pueden ser pestañas: véase [Sesiones de tmux](tmux.md).

## Barra de título del panel

Cada panel tiene arriba una barra de título que muestra su título (fijado por el shell o
el programa en ejecución, si no el directorio actual) y un botón `×`. La barra es fina, un poco más
clara que el terminal (más oscura con un tema claro). Con varios paneles, el panel con el foco tiene un marco en el color de acento y un
título con más contraste que los demás; un panel solo no necesita ninguna marca. En una
[ventana de tmux](tmux.md) no hay marco: el título y la atenuación de los otros paneles
señalan el panel con el foco. Los clics en la barra los gestiona Graphene y nunca llegan
al programa del panel.
En una [sesión SSH](command-blocks.md#sesiones-ssh), el directorio mostrado es el del
host, como `usuario@host:directorio`.

| En la barra de título | Hace                                  |
|-----------------------|---------------------------------------|
| Clic                  | Dar el foco al panel                  |
| Doble clic            | Ampliar el panel, o volver            |
| `×`                   | Cerrar el panel                       |
| Clic derecho          | Menú del panel                        |
| Arrastrar             | Mover el panel (ver abajo)            |

El menú del panel, que también abre un clic derecho dentro del panel, ofrece copiar y
pegar, después dividir, zoom y cerrar, y después ajustes, temas y salir (y, en el [quick
terminal](quick-terminal.md#salir-del-quick-terminal), salir de él). Nueva pestaña y
cerrar la pestaña están en el menú de la pestaña. Mientras un comando se [vuelve a
ejecutar con cada cambio](command-blocks.md#volver-a-ejecutar-con-cada-cambio), **Detener
la vigilancia** aparece primero. Con clic derecho en un [bloque de
comando](command-blocks.md) terminado, el menú también ofrece copiar su comando o su
salida, y reúne las demás acciones del bloque en los submenús **Bloque**, **Datos** y
**Asistente**; actúan sobre toda la selección de bloques cuando el bloque pulsado forma
parte de ella. Fuera de un bloque, una selección sigue ofreciendo **Asistente**, y los
bloques seleccionados **Deseleccionar todo**. Donde un programa usa el ratón (consulte
[Selección y portapapeles](selection-and-clipboard.md#cuando-un-programa-usa-el-ratón)),
mantenga `Shift` al hacer clic derecho dentro del panel.

Un candado en una barra de título señala un [panel privado](command-blocks.md#paneles-y-pestañas-privados), cuyos
comandos no se registran en el historial de bloques.

## Mover paneles con el ratón

Arrastre un panel por su barra de título y suéltelo:

- cerca de un borde de otro panel: se coloca en ese lado;
- en el centro de otro panel: los dos paneles intercambian su sitio;
- sobre una pestaña: se mueve a esa pestaña (manténgalo un segundo sobre una pestaña
  para mostrarla y soltarlo con precisión);
- sobre `+` o la parte vacía de la barra de pestañas: se mueve a una pestaña nueva.

Un resaltado translúcido muestra dónde quedará el panel. `Escape` cancela el arrastre.

## Zoom

`Ctrl+Shift+X`, o un doble clic en la barra de título, hace que el panel ocupe toda la
pestaña; lo mismo otra vez restaura la disposición. Los demás paneles siguen
ejecutándose mientras tanto.

## Difusión

`Ctrl+Shift+B` envía lo que escribe y pega a todos los paneles de la pestaña a la vez;
el mismo atajo otra vez la detiene. Cada panel trata las teclas según su propio estado
(prompt, programa en ejecución). Los atajos de Graphene nunca se difunden: solo actúan
sobre el panel activo. La difusión continúa mientras un panel está ampliado.

`Ctrl`+clic (`Cmd` en macOS) en un panel (o en su barra de título) lo añade al conjunto de difusión o lo
quita, sin darle el foco. El primer `Ctrl`+clic también añade el panel activo, así que la
difusión empieza entre los dos paneles; sobre un enlace, `Ctrl`+clic sigue abriendo el
enlace. `Ctrl`+arrastrar (`Option` en macOS) sigue haciendo una selección rectangular, salvo donde la
aplicación captura el ratón.
En una pestaña con un solo panel no hay a quién difundir: `Ctrl`+clic actúa como en cualquier otro sitio.

La barra de título de un panel del conjunto se dibuja en el color de tema
`ui.pane_broadcast` y empieza por `»` y el número de paneles del conjunto.

## Progreso

Los programas que comunican su progreso con la secuencia `OSC 9;4` (como hacen
`winget`, `systemd`, algunas herramientas de compilación y gestores de paquetes, o
cualquier script que imprima `\e]9;4;1;50\a`) obtienen una fina barra de progreso en el
borde inferior de la barra de título del panel y de su pestaña (la pestaña sigue a su
panel activo). La barra se dibuja en el color de acento, en rojo tras un error, en
amarillo en pausa; un progreso desconocido muestra un segmento que se desliza por la
barra. Desaparece cuando el programa la borra, cuando termina el comando, o tras 15
segundos sin novedades. `[window] progress = false` (consulte
[Configuración](configuration.md)) oculta todas las barras de progreso.

Un error y una pausa también se distinguen sin los colores: tras un error, la parte
rellena es discontinua, y en pausa dos muescas la cortan cerca de su final (una parte muy
corta queda entera).

En Linux, el progreso de la pestaña activa también aparece en el icono de Graphene de la
barra de tareas o del dock, donde el escritorio lo admite (KDE Plasma, Ubuntu Dock, Dash
to Dock, Plank, y Cinnamon en X11). Un error o una pausa muestran ahí su valor; un
progreso desconocido no muestra barra.

En macOS, aparece como una barra sobre el icono de Graphene en el Dock, con los mismos
colores que en la ventana; un progreso desconocido llena toda la barra, atenuada. El
contador de notificaciones no vistas sigue visible por encima.

## Paleta de comandos

`Ctrl+Shift+P` abre la paleta de comandos: todas las acciones con su atajo, «Insertar un
snippet», sus [snippets](snippets.md), las pestañas y paneles abiertos, para saltar a uno, y los [hosts SSH](command-blocks.md#hosts-en-la-paleta-de-comandos), para
conectarse a uno. También ofrece «Entrar en el modo …» para cada
[modo](keybindings.md#modos), con el primer atajo asignado a él.

- Escriba para filtrar. La búsqueda es aproximada (`dder` encuentra «Dividir a la
  derecha») e ignora las mayúsculas, salvo que escriba una letra mayúscula.
- `Up` / `Down` para elegir, `Enter` para ejecutar, `Escape` para cerrar.
- La ventana que queda detrás de la paleta, incluido el panel de ayuda, se oscurece; un
  clic en ella cierra la paleta.
- El texto escrito se corrige donde está el error: mueva el cursor, seleccione, copie y
  pegue con las [teclas de un campo de texto](keybindings.md#campos-de-texto).
- La acción seleccionada muestra lo que hace bajo su nombre. `F1`, o un clic en `F1` al
  pie de la paleta, abre su sección de esta guía en el
  [panel de ayuda](getting-started.md#el-panel-de-ayuda); en una pestaña o un panel,
  esta sección.
- En la paleta completa, mientras el campo está vacío, las entradas se muestran en grupos con título:
  **Recientes**, las cinco últimas acciones ejecutadas como máximo, y después
  **Pestañas** (con las pestañas y paneles abiertos), **Paneles**, **Portapapeles**,
  **Bloques**, **Desplazamiento y búsqueda**, **Fuente**, **Aplicación**, **Snippets**,
  **Perfiles y disposiciones**, **Hosts SSH** y **Modos**. Una acción reciente sigue también en su grupo,
  y un grupo vacío no se muestra.
- Al escribir, la lista es plana, con la mejor coincidencia primero, y las acciones
  recientes deciden los empates. Se recuerdan entre inicios.
- El icono a la izquierda de cada entrada indica su grupo.
- `Ctrl+Shift+S` abre la paleta solo con los [snippets](snippets.md), como la entrada
  «Insertar un snippet».

Las acciones sin atajo por defecto, como **Igualar los paneles** y
**Mover el panel a una pestaña nueva**, se ejecutan desde aquí (o se les asigna un
atajo, consulte [Atajos de teclado](keybindings.md#cambiar-los-atajos)).

## Cierre y confirmación

Cerrar un panel, una pestaña o la ventana mientras en ella se ejecuta un programa
distinto del shell (un editor, incluido el [abierto desde una ruta](images-and-links.md#rutas-de-archivos), `ssh`, una compilación...) pide confirmación y nombra el
programa. Cuando solo se ejecuta el shell, se cierra al instante. En macOS, el cierre
solo pregunta en una ventana sin el aviso descrito abajo; en una ventana con él, el
cierre nunca pregunta.

En macOS, la entrada **Quit** del menú de aplicación hace lo mismo que cerrar la ventana.
Salir desde el Dock, o al cerrar la sesión, no pregunta nada.

Cuando el shell de un panel termina (`exit`, `Ctrl+D`), el panel se cierra; cuando se
cierra el último panel de la ventana, Graphene se cierra.

Los programas de los paneles se ejecutan en un proceso de Graphene en segundo plano,
iniciado con la primera ventana, y no en la propia ventana. Cerrar la ventana mientras
uno de ellos se ejecuta pregunta qué hacer con ellos:

- **Mantener en segundo plano** (por defecto, `Enter`): la ventana se cierra, sus
  programas continúan.
- **Detener todo**: la ventana se cierra y sus programas se detienen.
- **Cancelar** (`Escape`): la ventana sigue abierta.

Marque **No volver a preguntar** (o pulse `Space`) para que la respuesta pase a ser el
ajuste [`window.on_close`](configuration.md#window): las ventanas siguientes lo harán
entonces sin preguntar. Vuelva a ponerlo en `"ask"` en la ventana de ajustes para
recuperar el diálogo. Cuando solo se ejecutan shells, la ventana se cierra y se
detienen, sea cual sea el ajuste. Cerrar un panel o una pestaña siempre detiene sus
programas. El quick terminal también los detiene siempre, ya que vuelve a empezar o se
cierra.

Si la ventana falla, o se cerró conservando sus programas, estos siguen ejecutándose. El
siguiente inicio de Graphene la vuelve a abrir tal como estaba: su tamaño, pestañas, paneles, nombres de pestañas, bloques plegados y marcadores con su nombre, y en cada panel
su pantalla, historial y bloques de comando, con su programa aún en ejecución. Los
programas a pantalla completa (un editor, `htop`) vuelven a dibujar su pantalla. Las
imágenes también vuelven, incluidas las mostradas desde un archivo temporal o memoria
compartida (`icat`); una impresa mientras no había ninguna ventana abierta solo vuelve
si su archivo sigue ahí. Cada ventana que falló se abre en una ventana propia, y un
panel cuyo programa terminó entretanto se deja fuera. Los programas conservados viven
tanto como su sesión de escritorio. La sesión
guardada (`window.startup = "session"`) no se restaura entonces. Un inicio con `-e` siempre
abre una ventana nueva.

Actualizar Graphene también los conserva: la primera ventana de la nueva versión pasa el
proceso en segundo plano a la nueva versión sin detener sus programas, y recupera las
ventanas conservadas en segundo plano. Las ventanas de la versión anterior aún abiertas
en ese momento se cierran y se vuelven a abrir con la nueva versión, con sus paneles y
sus programas aún en ejecución; la ventana que acaba de iniciar puede ser una de ellas.
Para moverlas sin iniciar otra ventana, haga clic en **Reiniciar** en el
[aviso](configuration.md#reinicio-tras-una-actualización) que cada una muestra una vez
instalada la nueva versión: las demás la siguen. Una ventana iniciada desde otro
archivo distinto del actualizado (una AppImage descargada con otro nombre) se cierra en
cambio, y vuelve en el siguiente inicio. Mientras el [quick terminal](quick-terminal.md) está en ejecución, las ventanas normales le dejan
sus pestañas; si falló, la siguiente ventana las recupera.

Para reiniciar Graphene a petición conservando sus programas, ejecute `graphene --restart` o **Reiniciar Graphene** en la paleta de comandos: cada ventana conectada al proceso en segundo plano se reabre con sus paneles y programas todavía en ejecución, y las ventanas mantenidas en segundo plano quedan como están (consulte [Reinicio tras una actualización](configuration.md#reinicio-tras-una-actualización)).

Mientras una ventana se conserva en segundo plano, un icono en el área de notificación
(la barra de menús en macOS) lo indica.
Haga clic en él, o elija **Reabrir** en su menú, para abrir Graphene, que recupera esas
ventanas; **Detener todo** detiene sus programas. El icono desaparece con la última de
ellas. En macOS, haga clic en él para abrir su menú. En Linux necesita un panel que
muestre iconos de estado (KDE, Cinnamon, Xfce, o GNOME con la extensión AppIndicator);
sin él, cada ventana conservada en segundo plano muestra en cambio una notificación con
un botón **Reabrir**.

Cuando
ese proceso no se puede iniciar, la ventana ejecuta ella misma sus programas y un aviso
arriba lo indica: *Los programas de esta ventana se detendrán al cerrarla*. Haga clic en
**×** para ocultarlo.

Cuando la causa es la carpeta que Graphene comparte con ese proceso, el aviso la nombra
y dice por qué se rechaza: *Los programas se detendrán con esta ventana, enlace
simbólico rechazado: /run/user/1000/graphene*. Esta carpeta debe ser una carpeta real
que le pertenezca:

- **enlace simbólico rechazado** o **no es una carpeta**: elimine el enlace o el archivo
  de esa ruta;
- **carpeta de otro usuario rechazada**: pida a ese usuario o a un administrador que la
  elimine, o inicie Graphene con `TMPDIR` apuntando a una carpeta suya cuando la ruta
  esté en la carpeta temporal.

Luego cierre todas las ventanas de Graphene y vuelva a abrirlo: crea la carpeta él
mismo.

## Reabrir pestañas y paneles cerrados

`Ctrl+Alt+U`, o **Reabrir la pestaña o el panel cerrado** en la
[paleta de comandos](#paleta-de-comandos), recupera lo último que se cerró. En macOS el atajo es
`Cmd+Shift+T`. Funciona sea cual sea la forma en que desapareció la pestaña o el panel: un botón o
atajo de cierre, `exit`, `Ctrl+D` o `graphene ctl close`.

Vuelve con su disposición, sus directorios, sus perfiles, sus tamaños de fuente y su nombre, con
shells nuevos: el cierre detuvo sus programas.

Con el [historial de bloques](command-blocks.md#historial-de-bloques) activado, lo que mostraba
cada panel vuelve encima de su nuevo shell, como bloques de verdad que se pueden copiar, plegar
y exportar: los comandos terminados y después el que se estaba ejecutando al cerrar, seguidos de
una línea separadora. Es lo que contiene el historial: los comandos de un panel privado, los
excluidos y los de un host SSH no incluido no vuelven, los secretos siguen ocultos y se muestran
los bloques más recientes hasta el límite del [scrollback](configuration.md#scrollback). Los
plegados y los marcadores no se restauran. Mientras el llavero está bloqueado no se muestra ni
se pide nada.

La salida recuperada permanece en un panel cuyo programa sigue en marcha: después de [desacoplar](#cierre-y-confirmación)
su ventana y recuperarla, de mover su pestaña a otra ventana o de [reiniciar](configuration.md#reinicio-tras-una-actualización) Graphene. En ese
caso se vuelve a leer del historial, en las mismas condiciones: lo que se haya borrado o purgado
entretanto no vuelve.

Con el historial desactivado, como de forma predeterminada, el panel empieza vacío, con una
línea que dice que activarlo conservaría la salida.

- Una pestaña recupera su lugar en la barra de pestañas.
- Un panel recupera su lugar en su pestaña. Se abre en una pestaña nueva cuando esa pestaña o
  todos sus vecinos han desaparecido, o cuando la ventana es ahora demasiado pequeña para él.
- Un shell que había terminado vuelve a empezar en el último directorio en que Graphene lo vio.

Se guardan los 10 últimos cierres de cada ventana, y se olvidan al cerrar la ventana: cerrar la
última pestaña los pierde. Las pestañas y paneles de las [sesiones tmux](tmux.md) no se guardan.
