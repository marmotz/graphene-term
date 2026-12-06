[English](../en/images-and-links.md) · [Français](../fr/images-and-links.md) · [Deutsch](../de/images-and-links.md) · [Italiano](../it/images-and-links.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Imágenes y enlaces

- [Imágenes en el terminal](#imágenes-en-el-terminal)
- [Enlaces clicables](#enlaces-clicables)

## Imágenes en el terminal

Los programas pueden dibujar imágenes directamente en el terminal. Graphene admite los
dos formatos habituales:

- el **kitty graphics protocol**, imágenes fijas y animaciones, incluido el modo de
  marcadores de posición que usan `tmux` y algunos editores;
- las imágenes **sixel**.

Para probarlo, use un programa que admita uno de los dos formatos, como `chafa` o
`img2sixel` (libsixel):

```bash
chafa picture.png
img2sixel picture.png
```

Cómo se comportan las imágenes:

- Una imagen se sitúa en el texto como un bloque de caracteres: se desplaza con la
  salida, se queda en el historial, y se borra cuando el programa limpia esa parte de
  la pantalla.
- El texto escrito sobre una imagen sustituye esa parte de ella.
- Ampliar la fuente (`Ctrl+=` / `Ctrl+-`) cambia el tamaño de las imágenes con el
  texto.
- Estrechar la ventana puede cortar una imagen; volver a ensancharla la restaura.
- Cada panel conserva hasta 256 MiB de datos de imagen. Una imagen o animación muy
  grande por encima de ese límite se rechaza.
- Seleccionar y copiar una parte de la pantalla que contiene una imagen también copia la
  imagen (consulte [Selección y portapapeles](selection-and-clipboard.md#qué-se-copia)).

## Enlaces clicables

Graphene hace clicables dos tipos de enlaces:

- los **enlaces definidos por los programas**, que marcan un trozo de texto como enlace
  (la secuencia de escape OSC 8; `ls --hyperlink`, `gcc`, las herramientas de `systemd`
  y otros pueden emitirlos);
- las **URL detectadas en el texto**, que empiezan por `http://`, `https://`, `file:` o
  `mailto:`. La puntuación justo después de una URL (un punto final, unas comillas o un
  paréntesis de cierre) queda fuera de ella.

Un enlace bajo el puntero del ratón aparece subrayado.

| Hacer esto                                 | Con                                         |
|--------------------------------------------|---------------------------------------------|
| Abrir un enlace                            | Hacer clic en él (sin mover el ratón)       |
| Abrir un enlace donde un programa usa el ratón | `Ctrl` + clic                           |
| Seleccionar texto dentro de un enlace      | Arrastrar, doble o triple clic, o `Shift` + clic |

Los enlaces se abren con la aplicación por defecto de su escritorio: su navegador para
los enlaces web, su programa de correo para `mailto:`, su gestor de archivos o la
aplicación correspondiente para `file:`.

Por seguridad, un enlace `file://` que nombra otra máquina (`file://other-host/...`) no
se abre: solo se abren los archivos de su propia máquina. Los enlaces definidos por los
programas pueden usar cualquier otro esquema (`ssh:`, `vscode:`...), siempre que su
escritorio sepa abrirlo; las URL detectadas se limitan a los cuatro esquemas de arriba.
