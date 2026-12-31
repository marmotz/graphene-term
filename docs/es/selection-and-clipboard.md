[English](../en/selection-and-clipboard.md) · [Français](../fr/selection-and-clipboard.md) · [Deutsch](../de/selection-and-clipboard.md) · [Italiano](../it/selection-and-clipboard.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Selección y portapapeles

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

- [Seleccionar con el ratón](#seleccionar-con-el-ratón)
- [Copiar](#copiar)
- [Qué se copia](#qué-se-copia)
- [Modo copia](#modo-copia)
- [Pegar](#pegar)
- [Soltar archivos](#soltar-archivos)
- [Cuando un programa usa el ratón](#cuando-un-programa-usa-el-ratón)

## Seleccionar con el ratón

| Hacer esto                           | Con                                                           |
|--------------------------------------|---------------------------------------------------------------|
| Seleccionar texto                    | Arrastrar con el botón izquierdo                              |
| Seleccionar una palabra              | Doble clic                                                    |
| Seleccionar una línea entera         | Triple clic                                                   |
| Seleccionar un rectángulo (columnas) | `Ctrl` + arrastrar con el botón izquierdo (`Option` en macOS) |
| Ampliar la selección                 | `Shift` + clic izquierdo                                      |

- Arrastrar más allá del borde superior o inferior de un panel lo desplaza.
- Lo que cuenta como palabra para un doble clic lo fija `word_separators` en la
  [configuración](configuration.md#selection). Por defecto una URL o un `host:port` es
  una sola palabra.
- Para seleccionar un [bloque de comando](command-blocks.md#seleccionar-un-bloque)
  entero, haga clic en su encabezado o barra de estado; `Shift` o `Ctrl` + clic (`Cmd` en macOS) selecciona varios.
- La selección se mantiene mientras el programa vuelve a dibujar el mismo texto; se
  borra cuando escribe, cuando pega, o cuando cambia el texto seleccionado.

En el prompt, también puede seleccionar su línea de comandos con el teclado: consulte
[Editor de entrada](input-editor.md).

## Copiar

| Copiar en                        | Cómo                                         |
|----------------------------------|----------------------------------------------|
| El portapapeles                  | `Ctrl+Shift+C` (o la tecla `Copy`), o **Copiar** en el menú del clic derecho |
| La selección primaria (Linux)    | Automático: soltar el ratón tras una selección la copia ahí |

`Ctrl+Shift+C` nunca envía `Ctrl+C` al programa, ni siquiera sin nada seleccionado, así
que no puede interrumpir un comando por error.

Algunos escritorios Wayland no admiten la selección primaria; el portapapeles sigue
funcionando.

Para pegar un bloque de comando entero con sus colores, o como imagen, use la
[ventana de exportación](command-blocks.md#exportar-bloques).

Con texto seleccionado, **Crear un disparador**, bajo **Copiar** en el menú del clic
derecho, crea un [disparador](triggers.md#crear-un-disparador-desde-una-selección) que
busca su primera línea.

### Programas que copian texto

Un programa puede escribir en el portapapeles (OSC 52): así copian Neovim o tmux, también
por SSH. Solo puede hacerlo el programa del panel activo de una ventana que tiene el foco:
en cualquier otro caso no se escribe nada. La lectura del portapapeles por esta vía se
rechaza siempre.

**Escritura en el portapapeles por programas**, en la sección **Selección** de los ajustes
(`clipboard.program_write` en la [configuración](configuration.md#clipboard)), decide lo
que ocurre:

| Valor                      | Efecto |
|----------------------------|--------|
| **Permitir** (por defecto) | El texto se copia |
| **Preguntar**              | Un cuadro de diálogo muestra el texto y espera su conformidad |
| **Rechazar**               | No se copia nada, sin ningún aviso |

Una pequeña nota en la esquina inferior derecha de los paneles indica cada texto copiado y
cada escritura rechazada, salvo con **Rechazar**. El cuadro de diálogo funciona como el que
precede al [pegado de varias líneas](#pegar-varias-líneas): **Cancelar** tiene el foco al
abrirse. Muestra las ocho primeras líneas, con los caracteres de control e invisibles
escritos como `<U+001B>`. Mientras haya un cuadro o un menú abierto, una escritura que
habría que confirmar se rechaza.

Estos avisos se apilan, tres como máximo, el más reciente abajo: un cuarto ocupa el lugar
del más antiguo, y un mismo mensaje no se muestra dos veces. Cada uno lleva el icono de su
nivel. Una información, como un texto copiado, se cierra a los 5 segundos; un error, como
una escritura rechazada, toma los colores de error del tema y se cierra a los 10 segundos.
Un aviso bajo el ratón permanece, y su tiempo sigue cuando el ratón se va. Un clic solo
cierra ese aviso.

Los fallos se indican con los mismos avisos de error: una copia que el sistema rechaza, un
pegado o una dirección abandonados porque hay un cuadro abierto sobre la ventana, una
dirección que Graphene no abre, una ruta soltada que no se inserta, un shell o un editor que
no arranca, las entradas recientes de la paleta de comandos sin guardar, y una orden del
[asistente](assistant.md) no insertada o no ejecutada.

## Qué se copia

El texto copiado se limpia para que se pegue bien:

- se eliminan los espacios al final de cada línea;
- se elimina la sangría común a todas las líneas;
- no hay salto de línea al final, así que pegar un comando copiado nunca lo ejecuta por
  sí solo.

Una selección que contiene una imagen (consulte [Imágenes y enlaces](images-and-links.md))
también pone la imagen en el portapapeles, junto al texto: pegar en un editor de
imágenes o en un chat da la imagen.

## Modo copia

Pulse `Ctrl+Shift+Y` (`Cmd+Shift+Y` en macOS), o elija **Modo copia** en la paleta de
comandos, para mover un cursor por la salida con el teclado. El cursor empieza en la
última línea visible, o en la primera línea del [bloque](command-blocks.md#seleccionar-un-bloque) seleccionado.

| Teclas                                 | Mover el cursor                     |
|----------------------------------------|-------------------------------------|
| Flechas, o `H` `J` `K` `L`             | Una celda o una línea               |
| `W` / `B` / `E`                        | Palabra siguiente / anterior / final de palabra |
| `0` o `Home`, `$` o `End`, `^`         | Principio / final de la línea, primer carácter |
| `PageUp` / `PageDown`                  | Una página                          |
| `G` / `Shift+G`                        | Principio / final del bloque        |
| `[` / `]`                              | Bloque anterior / siguiente, en su primera línea |
| `/` o `Ctrl+Shift+F`                   | [Buscar](command-blocks.md#buscar-en-el-historial), para saltar a un resultado |

| Teclas                  | Seleccionar y copiar                                   |
|-------------------------|--------------------------------------------------------|
| `V`                     | Seleccionar caracteres desde el cursor, o dejar de hacerlo |
| `Shift+V`               | Seleccionar líneas enteras                             |
| `Ctrl+V`                | Seleccionar un rectángulo                              |
| `Shift` + flechas       | Seleccionar al moverse                                 |
| `Y` o `Enter`           | Copiar la selección y salir                            |

- Una selección va desde donde empezó hasta el cursor, ambos incluidos, y se queda en el
  bloque. Los demás movimientos la amplían. `Shift+V` o `Ctrl+V` cambia el tipo de una
  selección ya empezada.
- La línea de resumen de un bloque plegado representa toda su salida oculta.
- El texto copiado va al portapapeles, [limpiado](#qué-se-copia) como una selección con el
  ratón, y el panel vuelve al final. Sin selección, `Y` y `Enter` salen sin copiar nada.

- El cursor se queda en su bloque: su línea de comando y después su salida. `[` y `]`
  saltan al bloque anterior o siguiente, lo que descarta la selección.
- `Z` [pliega](command-blocks.md#plegado) o despliega el bloque del cursor y conserva la
  selección. Un bloque plegado es su línea de comando y su línea de resumen.
- `/`, `Ctrl+Shift+F` (`Cmd+F` en macOS) abren la
  [barra de búsqueda](command-blocks.md#buscar-en-el-historial), que pasa a tener el teclado.
  Busca en lo que contiene la pantalla congelada, y el cursor va al resultado actual:
  `Enter` y `Shift+Enter` lo llevan de uno a otro. Un resultado en otro bloque descarta la
  selección, un resultado en una salida plegada queda en su línea de resumen. `Esc` cierra
  la barra y deja el cursor en el resultado, aún en el modo copia. Si ya hay una búsqueda
  abierta al entrar en el modo, el cursor parte de su resultado actual. No hay búsqueda en
  un programa a pantalla completa.
- La pantalla queda congelada: lo que el programa escribe mientras tanto aparece al salir.
- En un programa a pantalla completa (`vim`, `less`...), el cursor solo recorre la
  pantalla visible: no hay bloque al que saltar ni que plegar. Tampoco lo hay sin la
  integración del shell, donde todo el historial es un solo bloque.
- La rueda desplaza sin salir; el siguiente movimiento vuelve al cursor.
- Para salir: `Esc`, un clic, otro panel u otra pestaña, redimensionar el panel, un menú,
  un diálogo u otra ventana. El panel vuelve al final.

La selección con el ratón se borra al entrar en el modo. Las teclas se cambian, como las
de los demás [modos](keybindings.md#modos), en el modo `copy`.

## Pegar

| Pegar                            | Con                                          |
|----------------------------------|----------------------------------------------|
| El portapapeles                  | `Ctrl+Shift+V`, `Shift+Insert` (o la tecla `Paste`), o **Pegar** en el menú del clic derecho |
| La selección primaria (Linux)    | Clic central                                 |

Cuando el programa lo pide (la mayoría de shells y editores lo hacen), el texto pegado
se marca como pegado ("bracketed paste"), para que el programa no ejecute las líneas
pegadas una por una.

Los caracteres de control se eliminan del texto pegado, excepto las tabulaciones y los
saltos de línea, para que el programa nunca tome una parte por una pulsación de tecla. Cuando se
eliminan algunos, un pequeño aviso en la esquina inferior derecha de los paneles lo indica;
se cierra a los 5 segundos, o al hacer clic en él.

### Pegar varias líneas

Un programa que no protege el pegado ejecuta cada línea pegada en cuanto llega. Cuando el
texto que se va a pegar contiene un salto de línea, aunque sea solo uno al final, y un
programa así lo recibiría, Graphene pregunta antes: el diálogo muestra las ocho primeras
líneas y cuenta las demás. Esto incluye el portapapeles, la selección primaria e
**Insertar** de los [hints](hints.md#el-menú-de-acciones); los snippets y los comandos del
[asistente](assistant.md) no se ven afectados.

| Tecla                          | En el diálogo                       |
|--------------------------------|-------------------------------------|
| `Intro`                        | Pulsa el botón resaltado            |
| `Tab`, `Mayús+Tab`, flechas    | Mueven el resaltado                 |
| `Esc`                          | Cancela                             |
| `Espacio`                      | Marca **No volver a preguntar**     |

**Cancelar** está resaltado al abrirse el diálogo, así que `Intro` por sí solo no pega
nada: haz clic en **Pegar** o ve primero hasta él. Con la
[difusión](tabs-and-panes.md#difusión), un solo diálogo vale para todos los paneles. **No
volver a preguntar** surte efecto al pegar; **Confirmar el pegado de varias líneas**, en la
sección **Selección** de los ajustes (`clipboard.confirm_paste` en la
[configuración](configuration.md#clipboard)), recupera la pregunta.

## Soltar archivos

Suelte un archivo o una carpeta en la ventana para insertar su ruta donde está
escribiendo. La ruta se pega, entrecomillada para el shell cuando hace falta y seguida de
un espacio: no se ejecuta nada hasta que pulse `Enter`. Varios archivos dan sus rutas una
tras otra.

- La ruta va a los mismos paneles que un pegado: el panel activo, o todos los paneles de
  la pestaña mientras la escritura está en [difusión](tabs-and-panes.md#difusión).
- En una sesión `ssh`, la ruta sigue siendo la de su ordenador, que `scp` puede usar.
- Cuando el [panel del asistente](assistant.md#imágenes) tiene el teclado, el archivo se
  adjunta a la pregunta.
- Se ignora lo que se suelta mientras un diálogo, un menú, la paleta de comandos, los
  ajustes, la ventana de exportación, la barra de búsqueda o el filtro de una vista tiene
  el teclado.
- Un archivo cuyo nombre contiene un carácter de control (un salto de línea, por ejemplo)
  o no es UTF-8 válido no se inserta; los demás sí.

## Cuando un programa usa el ratón

Algunos programas (`vim`, `htop`, `tmux`, `mc`...) usan el ratón ellos mismos. En su
pantalla, los clics, los arrastres y la rueda van al programa, no a Graphene.

- Mantenga `Shift` para seleccionar, ampliar o hacer clic derecho como de costumbre de
  todos modos.
- Para abrir ahí un [enlace](images-and-links.md#enlaces-clicables), haga `Ctrl` + clic (`Cmd` en macOS)
  en él.
- `Ctrl` + rueda (`Cmd` en macOS) siempre cambia el tamaño de fuente del panel, nunca va al programa.
- En un programa a pantalla completa que no usa el ratón (`less`, `man`...), la rueda
  desplaza el programa enviándole teclas de flecha.
- Los clics en la barra de título de un panel, en el encabezado, la barra de estado o el chevron de un
  bloque, y en los bloques de comando anteriores son siempre de Graphene.
