[English](../en/hints.md) · [Français](../fr/hints.md) · [Deutsch](../de/hints.md) · [Italiano](../it/hints.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Hints

El modo de etiquetas marca las URL, rutas de archivos, identificadores y números que se ven en pantalla,
para copiar, abrir o insertar uno sin el ratón.

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

## Entrar en el modo

Pulsa `Ctrl+Shift+Space`, o elige **Etiquetar los objetivos en pantalla** en la
[paleta de comandos](tabs-and-panes.md#paleta-de-comandos). La pantalla del panel activo
queda congelada durante el modo: los programas siguen y su salida aparece al salir.
Mientras tanto, ninguna tecla llega al programa ni activa un atajo.

`Escape` sale del modo. Un clic, un cambio de panel o de pestaña, un cambio de tamaño o
la pérdida del foco de la ventana también. No ocurre nada si no hay nada que etiquetar,
ni en la pestaña de ajustes.

## Elegir un objetivo

Las etiquetas son pequeñas marcas dibujadas sobre la pantalla, que no se mueve: cada una se
coloca en el espacio libre antes de su objetivo, o en el margen, y solo cubre los primeros
caracteres cuando hay texto pegado. El resto de la pantalla se atenúa. La primera vez, un
consejo explica el modo.

Escribe las letras de una etiqueta. Las etiquetas que ya no coinciden desaparecen y
`Backspace` borra una letra. Con la etiqueta completa, el menú de acciones se abre bajo su objetivo.

Las etiquetas siguen el alfabeto de arriba abajo (`a`, `b`, `c`...), con dos letras para las
últimas cuando hay más de 26 objetivos. Una línea sobre la barra de pestañas recuerda las teclas.

Los colores del modo se ajustan con el
[tema](themes.md).

## El menú de acciones

| Tecla    | Entrada  | Qué hace                                                                  |
|----------|----------|---------------------------------------------------------------------------|
| `c`      | Copiar   | Copia el texto al portapapeles y a la selección primaria                  |
| `o`      | Abrir    | Abre enlaces, URL y archivos; solo aparece si todo se puede abrir         |
| `i`      | Insertar | Pega el texto solo en el panel activo, incluso con la entrada difundida   |

`Enter` copia. Las flechas recorren el menú y `Escape` vuelve a las etiquetas.

**Insertar** no pega nada cuando el texto contiene [caracteres ocultos](snippets.md#caracteres-ocultos),
que un programa puede haber mostrado para que se lea de otro modo: un aviso en la esquina de los paneles lo
indica y muestra la parte afectada, y un clic lo cierra. **Copiar** no se ve afectado.
Un texto de varias líneas puede [confirmarse antes](selection-and-clipboard.md#pegar-varias-líneas).

## Seleccionar varios objetivos

Un objetivo escrito se vuelve verde al momento y su menú se abre debajo. Escribe una etiqueta y después `Espacio` en el menú (o su entrada **Marcar**): el menú se
cierra, el objetivo y su etiqueta reciben un ✓ y la línea sobre la barra de pestañas
cuenta los marcados. Escribe la etiqueta siguiente y `Espacio` otra vez. `Espacio` después de
una etiqueta marcada la desmarca. `Enter` abre el menú para todos los objetivos marcados; una
etiqueta escrita entera añade también su objetivo. Los textos se copian o insertan separados
por un espacio. Con un objetivo ya marcado, los siguientes reciben el ✓ al escribirlos.

## Qué se detecta

Nada se etiqueta en un prompt: de una orden ya ejecutada, solo lo que escribiste; del prompt
en edición, nada. Requiere la [integración con el shell](command-blocks.md).

| Objetivo    | Ejemplos                                                           |
|-------------|--------------------------------------------------------------------|
| Enlaces     | Hipervínculos de un programa (OSC 8) y URL del texto               |
| Rutas       | Archivos existentes, con o sin `:línea:columna`                    |
| UUID        | `123e4567-e89b-12d3-a456-426614174000`                             |
| Direcciones | IPv4, con o sin puerto, e IPv6                                     |
| Hashes git  | De 7 a 40 cifras hexadecimales con al menos una letra              |
| Números     | 4 cifras o más                                                     |
| Los tuyos   | Los `patterns` de [`[hints]`](configuration.md#hints)              |

Solo se recorren las líneas en pantalla, sin las salidas plegadas.

Las rutas se detectan como las [rutas clicables](images-and-links.md#rutas-de-archivos):
solo se etiquetan los archivos que existen, ninguno en una sesión remota ni en la orden
que se está escribiendo, y **Abrir** los abre como un clic, en su línea. Los enlaces que
[preguntan antes de abrirse](images-and-links.md#enlaces-clicables) se reúnen en un solo cuadro. Las etiquetas
esperan al disco como máximo 150 ms: pasado ese plazo, aparecen sin las rutas aún no
comprobadas.
