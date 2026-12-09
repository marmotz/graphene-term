[English](../en/snippets.md) · [Français](../fr/snippets.md) · [Deutsch](../de/snippets.md) · [Italiano](../it/snippets.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Snippets

Un snippet es un comando que se guarda una vez y se inserta en el prompt cada vez que hace
falta, desde la [paleta de comandos](tabs-and-panes.md#paleta-de-comandos). Los snippets
son simples archivos TOML, globales o guardados junto a un proyecto.

- [Insertar un snippet](#insertar-un-snippet)
- [Rellenar los parámetros](#rellenar-los-parámetros)
- [Dónde viven los snippets](#dónde-viven-los-snippets)
- [Archivos de snippets](#archivos-de-snippets)
- [Editar los snippets](#editar-los-snippets)

## Insertar un snippet

`Ctrl+Shift+S` abre la paleta de comandos solo con los snippets. También aparecen en la
paleta completa (`Ctrl+Shift+P`), después de las acciones y antes de las pestañas.

- Escriba para filtrar. La búsqueda mira el nombre, la descripción y las etiquetas de un
  snippet; solo el nombre se resalta.
- El borde derecho de una fila indica de dónde viene el snippet: `global`, o la carpeta de
  su proyecto, con su carpeta personal escrita `~`. El snippet seleccionado muestra su
  descripción bajo su nombre.
- `Intro` inserta el snippet en el cursor del prompt, como un pegado: no se ejecuta nada
  hasta que vuelva a pulsar `Intro`, y un comando de varias líneas se inserta tal como
  está escrito. Con una [difusión](tabs-and-panes.md#difusión) activa, va a cada panel que
  recibe lo que usted escribe.
- Un snippet con parámetros abre primero un [formulario](#rellenar-los-parámetros).
- Los snippets no se añaden a las acciones recientes de la paleta.

Los snippets ofrecidos son los del directorio actual del panel activo. Se vuelven a leer
cada vez que se abre la paleta.

## Rellenar los parámetros

Elegir un snippet cuyo comando tiene parámetros `{{nombre}}` abre un formulario sobre la
ventana en lugar de insertarlo.

- Primero van el nombre del snippet y su descripción, luego un campo por parámetro, cada
  uno con su valor por defecto, todo seleccionado: escribir lo reemplaza. La ayuda de un
  parámetro se escribe en letra pequeña bajo su campo.
- Una vista previa al final muestra el comando tal como se insertará, rellenado con lo que
  contienen los campos en ese momento. Un comando largo se corta tras cuatro líneas.
- `Tab` y `Abajo` pasan al campo siguiente, `Mayús+Tab` y `Arriba` al anterior, dando la
  vuelta; un clic en un campo lo activa. Con más de seis parámetros, el formulario se
  desplaza para mantener visible el campo activo.
- `Intro` inserta el comando rellenado, como un snippet sin parámetros (véase
  [más arriba](#insertar-un-snippet)). `Esc`, o un clic fuera del formulario, lo cierra sin
  insertar nada.
- Un método de entrada (chino, japonés, coreano...) escribe en el campo activo, y su
  composición se muestra tras el texto.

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

La sección **Snippets** de la [pestaña de ajustes](configuration.md#pestaña-de-ajustes)
(`Ctrl+,`) crea y edita los archivos de snippets, sin escribir TOML a mano. El árbol se
lee al abrir la sección y después de cada cambio que haga.

- **Cargar los snippets de los proyectos**, arriba, es el ajuste `snippets.project`.
- **Añadir una carpeta** toma la ruta de una carpeta (`~` es su carpeta personal), que debe
  existir. Una carpeta que contiene `.graphene/snippets/` se añade como proyecto, cualquier
  otra como carpeta de snippets; se escribe en `snippets.folders`. El botón **Quitar** de
  su recuadro la saca de la lista y no toca los archivos.
- **Crear .graphene/snippets en la carpeta actual** aparece cuando el directorio actual del
  panel activo aún no tiene carpeta de proyecto.
- Hay un recuadro por raíz: la carpeta global, los proyectos encontrados desde el
  directorio actual de cada panel de la ventana y, por último, las carpetas añadidas. Un
  recuadro muestra sus carpetas, sus archivos y sus snippets.
- En una carpeta o un archivo, unos botones crean una carpeta, un archivo o un snippet, y lo
  renombran o lo eliminan. Una eliminación pide confirmación; eliminar una carpeta elimina
  todo su contenido, y eliminar el último snippet de un archivo elimina el archivo.
- El formulario de un snippet contiene el nombre, el comando (en varias líneas), la
  descripción, las etiquetas (separadas por comas), el autor, la URL y el correo, y después
  los parámetros encontrados en el comando, cada uno con un valor por defecto y un texto de
  ayuda. **Guardar** escribe el archivo conservando sus comentarios y su formato, y pone
  `updated` en la fecha de hoy. Añadir un segundo snippet a un archivo que contiene uno lo
  reescribe como `[[snippets]]`, y el primer snippet conserva su nombre. `Escape` cierra el
  formulario.
- Bajo un archivo, una línea señala lo que falla: un error de sintaxis, un snippet sin
  `name`, un nombre que un archivo anterior de la raíz ya define (el snippet se ignora), un
  parámetro declarado y no usado en el comando.
