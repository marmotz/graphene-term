[English](../en/hints.md) · [Français](../fr/hints.md) · [Deutsch](../de/hints.md) · [Italiano](../it/hints.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Hints

El modo de etiquetas marca las URL, rutas de archivos, identificadores y números que se ven en pantalla,
para copiar, abrir o insertar uno sin el ratón.

## Entrar en el modo

Pulsa `Ctrl+Shift+Space`, o elige **Etiquetar los objetivos en pantalla** en la
[paleta de comandos](tabs-and-panes.md#paleta-de-comandos). La pantalla del panel activo
queda congelada durante el modo: los programas siguen y su salida aparece al salir.
Mientras tanto, ninguna tecla llega al programa ni activa un atajo.

`Escape` sale del modo. Un clic, un cambio de panel o de pestaña, un cambio de tamaño o
la pérdida del foco de la ventana también. No ocurre nada si no hay nada que etiquetar,
ni en la pestaña de ajustes.

## Elegir un objetivo

Cada etiqueta se escribe delante de su objetivo, nunca encima: el final de la línea se
desplaza a la derecha durante el modo. El resto de la pantalla se atenúa, y una línea en
la parte inferior del panel (arriba cuando hay objetivos abajo) recuerda las teclas.

Escribe las letras de una etiqueta. Las etiquetas que ya no coinciden desaparecen y
`Backspace` borra una letra. Los objetivos más bajos de la pantalla reciben las etiquetas
más cortas. Con la etiqueta completa, el menú de acciones se abre bajo su objetivo.

Las letras de las etiquetas se ajustan con `alphabet` en la
[sección `[hints]`](configuration.md#hints), y sus colores con el [tema](themes.md).

## El menú de acciones

| Tecla    | Entrada  | Qué hace                                                                  |
|----------|----------|---------------------------------------------------------------------------|
| `c`      | Copiar   | Copia el texto al portapapeles y a la selección primaria                  |
| `o`      | Abrir    | Abre enlaces, URL y archivos; solo aparece si todo se puede abrir         |
| `i`      | Insertar | Pega el texto solo en el panel activo, incluso con la entrada difundida   |

`Enter` copia. Las flechas recorren el menú y `Escape` vuelve a las etiquetas.

## Seleccionar varios objetivos

Escribe una etiqueta y después `Espacio` en el menú: el menú se cierra y el objetivo
queda marcado. `Espacio` después de la misma etiqueta lo desmarca. `Enter` abre el menú
para todos los objetivos marcados; una etiqueta escrita entera añade también su objetivo.
Los textos se copian o insertan separados por un espacio.

## Qué se detecta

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
que se está escribiendo, y **Abrir** los abre como un clic, en su línea. Las etiquetas
esperan al disco como máximo 150 ms: pasado ese plazo, aparecen sin las rutas aún no
comprobadas.
