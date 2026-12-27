[English](../en/images-and-links.md) · [Français](../fr/images-and-links.md) · [Deutsch](../de/images-and-links.md) · [Italiano](../it/images-and-links.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Imágenes y enlaces

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

- [Imágenes en el terminal](#imágenes-en-el-terminal)
- [Enlaces clicables](#enlaces-clicables)
- [Rutas de archivos](#rutas-de-archivos)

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

| Hacer esto                                     | Con                                              |
|------------------------------------------------|--------------------------------------------------|
| Abrir un enlace                                | Hacer clic en él (sin mover el ratón)            |
| Abrir un enlace donde un programa usa el ratón | `Ctrl` + clic (`Cmd` en macOS)                   |
| Seleccionar texto dentro de un enlace          | Arrastrar, doble o triple clic, o `Shift` + clic |

Los enlaces se abren con la aplicación por defecto de su escritorio: su navegador para
los enlaces web, su programa de correo para `mailto:`. Un enlace `file:` a un archivo se
abre como una [ruta de archivo](#rutas-de-archivos); a una carpeta, en su gestor de
archivos.

Por seguridad, un programa no puede hacer que un clic haga cualquier cosa:

- los enlaces `http`, `https`, `mailto` y `file` se abren directamente;
- un enlace definido por un programa con otro esquema (`ssh:`, `vscode:`...) pregunta
  antes. El cuadro muestra la dirección completa, en varias líneas si hace falta, una muy
  larga con la parte central recortada. Los espacios y todos los caracteres que no son
  ASCII simple se escriben como `%XX`, para que ninguno pase por otro; la dirección que se
  abre es la original. **Cancelar** tiene el foco: haga clic en **Abrir**, o pulse `Tab` y
  luego `Enter`;
- una dirección sin esquema nunca se abre;
- un enlace `file://` que nombra otra máquina (`file://other-host/...`) no se abre: solo se
  abren los archivos de su propia máquina.

Las URL detectadas se limitan a los cuatro esquemas de arriba.

En la salida de otra máquina (una sesión SSH, o el bloque de un
[`ssh` integrado](command-blocks.md#sesiones-ssh)), un enlace `file:` no es un enlace:
abriría un archivo de su máquina elegido por la otra. Los demás enlaces funcionan.

## Rutas de archivos

La ruta de un archivo existente mostrada en la salida, como `src/main.rs:12:5` en el
mensaje de un compilador, un linter, una prueba o `grep -n`, también es clicable: aparece
subrayada bajo el puntero y se abre en su línea. Se usan los mismos clics que para los
enlaces.

- Se reconoce una ruta con o sin `:línea` o `:línea:columna`. Las carpetas no.
- Una ruta relativa se busca en la carpeta donde empezó el comando y luego en la carpeta
  donde terminó (para `cd x && make`). Sin la
  [integración con el shell](command-blocks.md#integración-con-el-shell), en la carpeta
  actual del shell.
- Una ruta con espacios se reconoce entre comillas, o con sus espacios escapados con `\`.
- No se detecta nada en una sesión SSH (`ssh`, `mosh`...), donde la ruta nombra un archivo
  de otra máquina, ni en la línea de comandos que está escribiendo. Lo mismo vale para lo
  que el [`ssh` integrado](command-blocks.md#sesiones-ssh) muestra en su propio bloque,
  como el mensaje de bienvenida del host, aunque se inicie mediante un alias.
- Otras formas como `archivo(12,5)` abren el archivo sin ir a la línea.

Graphene elige la aplicación en este orden, para las rutas y los enlaces `file:`:

1. su regla para la extensión del archivo (consulte la
   [configuración](configuration.md#links));
2. para un archivo que no es de texto (imagen, PDF, archivo comprimido): la aplicación por
   defecto de su escritorio;
3. para un archivo de texto: `$VISUAL`, o si no `$EDITOR`, tal como estén en el shell del
   panel;
4. sin ninguno de los dos: la aplicación por defecto de su escritorio, sin ir a la línea.

Los editores con ventana propia (VS Code, Zed, JetBrains, Kate, Sublime Text, Emacs...) se
inician solos. Los demás (Vim, Neovim, nano, Helix, micro, Kakoune...) se abren en un
panel nuevo, a la derecha de un panel ancho o debajo de uno alto. Si el panel es demasiado
pequeño, se prueba el otro lado y después una pestaña nueva. El panel se cierra cuando
termina el editor, y cerrarlo pide confirmación como con cualquier programa en ejecución.
Para desactivar la detección, ponga [`links.file_paths`](configuration.md#links) en
`false`. También puede desactivarla, y editar las reglas, en la sección **Enlaces** de los ajustes.
