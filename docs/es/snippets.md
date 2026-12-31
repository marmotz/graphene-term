[English](../en/snippets.md) · [Français](../fr/snippets.md) · [Deutsch](../de/snippets.md) · [Italiano](../it/snippets.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Snippets

Un snippet es un comando que se guarda una vez y se inserta en el prompt cada vez que hace
falta, desde la [paleta de comandos](tabs-and-panes.md#paleta-de-comandos). Los snippets
son simples archivos TOML, globales o guardados junto a un proyecto.

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

- [Insertar un snippet](#insertar-un-snippet)
- [Rellenar los parámetros](#rellenar-los-parámetros)
- [Dónde viven los snippets](#dónde-viven-los-snippets)
- [Archivos de snippets](#archivos-de-snippets)
- [Editar los snippets](#editar-los-snippets)

## Insertar un snippet

`Ctrl+Shift+S` abre la paleta de comandos solo con los snippets. También aparecen en la
paleta completa (`Ctrl+Shift+P`), en su grupo **Snippets**.

- Escriba para filtrar. La búsqueda mira el nombre, la descripción y las etiquetas de un
  snippet; solo el nombre se resalta.
- El borde derecho de una fila indica de dónde viene el snippet: `global`, o la carpeta de
  su proyecto, con su carpeta personal escrita `~`. El snippet seleccionado muestra su
  descripción bajo su nombre.
- `Intro` inserta el snippet en el cursor del prompt, como un pegado: no se ejecuta nada
  hasta que vuelva a pulsar `Intro`, y un comando de varias líneas se inserta tal como
  está escrito. Con una [difusión](tabs-and-panes.md#difusión) activa, va a cada panel que
  recibe lo que usted escribe.
- Un snippet con parámetros abre primero una [ventana emergente](#rellenar-los-parámetros).
- Un snippet con [caracteres ocultos](#caracteres-ocultos) no se inserta.
- Los snippets no se añaden a las acciones recientes de la paleta.

Los snippets ofrecidos son los del directorio actual del panel activo. Se vuelven a leer
cada vez que se abre la paleta.

La paleta y los ajustes muestran los snippets por nombre, sin distinguir mayúsculas; los
números cuentan como números, así que `2` va antes que `10`. Empiece un nombre con un
número para elegir el orden.

### Caracteres ocultos

Un comando con controles bidireccionales, que reordenan el texto mostrado, o caracteres
invisibles puede no ser el que usted lee. Un snippet así no se inserta en ningún panel, ya
vengan los caracteres de su comando o de los valores de sus parámetros, valores por defecto
incluidos. Un aviso en la esquina de los paneles lo
indica y muestra la parte afectada, con cada uno de esos caracteres escrito como `<U+202E>`; un
clic lo cierra, igual que el siguiente snippet o hint insertado. Se
admiten los emoji y las escrituras que unen o varían sus caracteres. Se rechazan las banderas
de subdivisiones, como la de Escocia, y un carácter de unión al final de una palabra.

## Rellenar los parámetros

Elegir un snippet cuyo comando tiene parámetros `{{nombre}}` abre una ventana emergente
sobre la ventana oscurecida en lugar de insertarlo. No se escribe nada en el terminal hasta que se
confirma.

- La ventana emergente muestra el propio comando, rellenado en su sitio, con la fuente y
  los colores del terminal: los valores van coloreados y se distinguen del resto del
  comando, y el que se edita lleva un marco. Un comando largo se ajusta a varias líneas y
  se desplaza para mantener visible el valor activo. Primero van el nombre del snippet y
  su descripción.
- Bajo el comando están el nombre del parámetro activo, su posición (`2/3`) y su ayuda;
  un recordatorio de las teclas cierra la ventana.
- El primer valor está activo, con su valor por defecto seleccionado: escribir lo
  reemplaza, o `Izquierda` / `Derecha` colocan el cursor al principio o al final para
  completarlo. Un nombre usado varias veces en el comando se escribe una sola vez.
- Un valor se edita como los demás [campos de texto](keybindings.md#campos-de-texto):
  moverse por caracteres o palabras, seleccionar una parte con `Shift`, copiar, cortar y
  pegar.
- Un parámetro sin valor por defecto es obligatorio: su nombre aparece en gris, se
  reemplaza al escribir y nunca se conserva en el comando.
- `Tab` pasa al valor siguiente, `Mayús+Tab` al anterior, sin dar la vuelta; un clic en un
  valor lo activa y coloca el cursor allí.
- `Intro` inserta el comando rellenado, como un snippet sin parámetros (véase
  [más arriba](#insertar-un-snippet)). Mientras un valor obligatorio esté vacío, `Intro`
  va al primero de ellos. `Esc`, o un clic fuera de la ventana emergente, la cierra sin
  insertar nada.
- Un método de entrada (chino, japonés, coreano...) escribe en el valor activo, y su
  composición se muestra en el cursor.

## Dónde viven los snippets

Para el directorio actual del panel, Graphene busca snippets en estas carpetas, de la más
profunda a la menos profunda:

| Carpeta                                             | Snippets de                                            |
|-----------------------------------------------------|--------------------------------------------------------|
| `.graphene/snippets/` en el directorio y en cada uno de sus padres | El proyecto (se desactiva con `snippets.project`) |
| Cada carpeta de `snippets.folders` que contiene el directorio | Una carpeta de snippets compartida, añadida en los ajustes |
| `snippets/` en el [directorio de configuración](configuration.md#ubicación-de-los-archivos) | Snippets globales, en todas partes |

Cuando dos snippets tienen el mismo nombre, gana la carpeta más profunda y después la
global. Dentro de una carpeta se lee cada archivo `*.toml`, subcarpetas incluidas, en el
orden de sus rutas. Un archivo ilegible se omite y el motivo se escribe en el
[registro](configuration.md#registros). Vea [`[snippets]`](configuration.md#snippets) para
los dos ajustes.

## Archivos de snippets

Un archivo contiene un snippet, con sus claves en la raíz. Su nombre es el del archivo,
sin `.toml`, salvo que se indique `name`.

```toml
# snippets/docker/exec.toml
description = "Shell in a running container"
tags = ["docker"]
command = "docker exec -it {{container}} {{shell}}"
author = "Jane"            # optional
url = "https://example.com" # optional
mail = "jane@example.com"  # optional

[params.shell]
default = "sh"
description = "Shell to start"
```

Un archivo puede contener varios snippets como tablas `[[snippets]]`, cada una con un
`name`:

```toml
[[snippets]]
name = "rebase-last"
command = "git rebase -i HEAD~{{n}}"

[snippets.params.n]
default = "3"
```

- `command` es obligatorio. Una cadena TOML multilínea (`"""..."""`) da un snippet de
  varias líneas.
- `{{name}}` marca un parámetro, con espacios permitidos alrededor del nombre (`{{ n }}`);
  el nombre usa letras, dígitos, `_` y `-`, y no empieza por un dígito. Cualquier otro
  `{{` queda como texto. `[params.name]` da al parámetro un valor por defecto y un texto
  de ayuda.
- Un archivo no puede mezclar un `command` en la raíz con `[[snippets]]`. En un archivo
  `[[snippets]]`, un snippet sin `name` se ignora.

## Editar los snippets

La sección **Snippets** de la [ventana de ajustes](configuration.md#ventana-de-ajustes)
(`Ctrl+,`) crea y edita los archivos de snippets, sin escribir TOML a mano. La página
[editor de snippets](snippet-editor.md) describe el árbol, el formulario, los parámetros y
los avisos.
