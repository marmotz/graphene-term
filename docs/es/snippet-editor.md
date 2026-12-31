[English](../en/snippet-editor.md) · [Français](../fr/snippet-editor.md) · [Deutsch](../de/snippet-editor.md) · [Italiano](../it/snippet-editor.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Editor de snippets

La sección **Snippets** de la [ventana de ajustes](configuration.md#ventana-de-ajustes)
crea y edita los archivos de [snippets](snippets.md), sin escribir TOML a mano. Ábrala
con `Ctrl+,` y haga clic en **Snippets** en la barra lateral.

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

- [La ubicación](#la-ubicación)
- [Añadir ubicaciones](#añadir-ubicaciones)
- [Categorías y snippets](#categorías-y-snippets)
- [Buscar](#buscar)
- [El formulario de un snippet](#el-formulario-de-un-snippet)
- [Parámetros](#parámetros)
- [Avisos](#avisos)
- [Un ejemplo completo](#un-ejemplo-completo)

## La ubicación

Bajo el interruptor, un selector elige la ubicación cuyos snippets ve, en el orden en que
Graphene los lee:

1. **Snippets globales**, la carpeta global (`snippets/` en el [directorio de configuración](configuration.md#ubicación-de-los-archivos));
2. **Carpeta actual:** seguido de la ruta del directorio actual del panel activo;
3. **Proyecto** seguido del nombre de su carpeta, para cada proyecto encontrado desde el
   directorio actual de cada panel de la ventana;
4. las carpetas que ha añadido, con el nombre de su carpeta.

Dos ubicaciones con el mismo nombre muestran su ruta al lado. La ruta de la ubicación
elegida se muestra bajo el selector, con **Quitar** cuando la ha añadido.

**Snippets globales** es la ubicación que se muestra al abrir la sección. Elija **Carpeta actual**
para guardar snippets con el directorio en el que trabaja: `.graphene/snippets/` no tiene que
existir, se crea con el primer snippet o la primera categoría. La entrada sigue al panel
activo mientras los ajustes están abiertos: cambiar de directorio o de panel cambia los
snippets que ve. Mientras escribe un snippet o un nombre, mueve una categoría o confirma una
eliminación, la sección permanece en la carpeta en la que empezó. También se ofrece una
carpeta dentro de un proyecto, junto al propio proyecto. La entrada no aparece cuando el
directorio actual ya es una ubicación en sí (la carpeta global, o una carpeta de snippets que
ha añadido), ni cuando el panel activo no tiene un directorio local.

Debajo vienen un campo de búsqueda y los botones **Nueva categoría** y **Nuevo snippet**, y
luego el árbol: cada categoría es un encabezado que lista sus snippets (el nombre, la
primera línea del comando, **Editar** y **Eliminar**), y los snippets que no están en
ninguna categoría están bajo **Sin categoría**. Los archivos nunca se muestran: una
categoría es una carpeta, y cada snippet se guarda en su propio archivo.

El árbol se lee al abrir la sección y de nuevo tras cada cambio suyo. Si edita un archivo
a mano con la sección abierta, cambie algo aquí o vuelva a abrir la sección para verlo.

**Cargar los snippets de los proyectos**, arriba, es el ajuste `snippets.project`: activa
o desactiva las carpetas `.graphene/snippets/`.

## Añadir ubicaciones

**Añadir una ubicación** abre un campo que toma la ruta de una carpeta; `~` representa su
carpeta personal. La carpeta debe existir. Una carpeta que contiene `.graphene/snippets/`
se añade como proyecto, cualquier otra como carpeta de snippets. Se escribe en
`snippets.folders`.

El botón **Quitar** de una ubicación añadida la saca de la lista y deja sus archivos
intactos.

## Categorías y snippets

Una categoría es una carpeta de la ubicación, y puede contener otras categorías. Cada una
tiene sus propios botones:

- **Nuevo snippet**, para escribir un snippet en esa categoría;
- **Subcategoría**, para crear una categoría dentro de ella;
- **Renombrar**;
- **Mover**, para ponerla, con todo lo que contiene, en otra categoría o en la raíz de la
  ubicación. No se ofrece cuando no hay adónde ir, y se rechaza cuando el destino ya tiene
  una categoría con ese nombre;
- **Eliminar**.

**Nueva categoría**, junto al campo de búsqueda, crea una categoría en la raíz de la
ubicación. Un snippet tiene **Editar** y **Eliminar**.

Una categoría nueva pide primero un nombre: un nombre sin barra, que no se use ya en ese
lugar. El nombre de un snippet es único en toda la ubicación, sea cual sea su categoría.

Una eliminación pide confirmación. Eliminar una categoría elimina todo lo que contiene, y
eliminar un snippet elimina su archivo. Nada de esto se puede deshacer.

## Buscar

El campo de búsqueda filtra el árbol por el nombre, el comando, la descripción y las
etiquetas de los snippets, sin distinguir mayúsculas. Mientras busca, las categorías sin
resultado se ocultan y las demás se abren.

## El formulario de un snippet

**Nuevo snippet** y **Editar** abren el formulario: en lugar del snippet para **Editar**, al
final de la categoría (o de **Sin categoría**) para uno nuevo. **Guardar** escribe el
archivo conservando sus comentarios y su formato, y pone `updated` con la fecha de hoy.
**Cancelar**, o `Escape`, cierra el formulario sin escribir nada.

| Campo | Qué escribir |
|---|---|
| Nombre | El nombre mostrado en la paleta de comandos. Único en su ubicación. |
| Categoría | **Sin categoría**, o una categoría de la ubicación, escrita `docker / compose`. Elegir otra mueve el snippet. |
| Comando | El texto a insertar. `Enter` hace un salto de línea: un comando de varias líneas se inserta tal cual. Escriba `{{nombre}}` donde se pida un valor. |
| Descripción | Una frase mostrada junto al nombre y buscada con él. |
| Parámetros | Una línea por parámetro encontrado en el comando: véase abajo. |

Las **Opciones avanzadas**, plegadas por defecto, contienen los campos opcionales: las
etiquetas (palabras separadas por comas, para encontrar el snippet por tema), y el autor,
la URL y el correo, que dicen quién escribió el snippet y cómo contactarle, útiles en una
carpeta compartida.

Un snippet nuevo se guarda en su propio archivo, con su nombre, en la carpeta de su
categoría. Un snippet que vive en un archivo escrito a mano con varios snippets se edita
en su sitio, y los demás se dejan intactos.

## Parámetros

Un parámetro es un nombre entre llaves dobles en el comando, como `{{contenedor}}`. El
formulario los lista mientras escribe el comando, así que no los declara usted. Para cada
uno puede definir:

- un **valor por defecto**, seleccionado en el [ventana emergente que pide los valores](snippets.md#rellenar-los-parámetros)
  al insertar el snippet, de modo que `Enter` lo acepta;
- un **texto de ayuda**, mostrado bajo el campo en ese formulario.

Un nombre usa letras, dígitos, `_` y `-`, y no empieza por un dígito. Se permiten espacios
alrededor del nombre (`{{ contenedor }}`). Un mismo nombre usado dos veces se pide una
sola vez. Cualquier otro contenido entre llaves dobles queda como texto.

## Avisos

Bajo el árbol, un bloque lista lo que falla en los archivos de la ubicación, una línea
cada uno con la ruta del archivo. Es el único lugar donde aparece el nombre de un archivo,
porque un archivo ilegible no tiene ningún snippet que mostrar:

- un error de sintaxis: el archivo se omite hasta que lo corrija;
- un snippet sin `name`, que se ignora;
- un nombre que un archivo anterior de la misma ubicación ya define: este snippet se
  ignora;
- un parámetro declarado en el archivo (un valor por defecto o un texto de ayuda) y no
  usado en el comando.

Los errores de lectura también se escriben en el [registro](configuration.md#registros).

## Un ejemplo completo

Para guardar un comando que abre una shell en un contenedor:

1. Haga clic en **Nueva categoría** y llámela `docker`.
2. Haga clic en **Nuevo snippet** en la categoría `docker`.
3. Escriba el nombre `Shell en un contenedor`.
4. Escriba el comando `docker exec -it {{contenedor}} {{shell}}`. Los dos parámetros
   aparecen debajo.
5. Dé a `shell` el valor por defecto `sh`, y a `contenedor` el texto de ayuda `Nombre o id`.
6. Haga clic en **Guardar**.

Después abra la paleta de snippets con `Ctrl+Shift+S`, elija el snippet, rellene el
contenedor y pulse `Enter`: el comando se inserta en el prompt, no se ejecuta.
