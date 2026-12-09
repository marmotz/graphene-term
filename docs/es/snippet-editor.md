[English](../en/snippet-editor.md) · [Français](../fr/snippet-editor.md) · [Deutsch](../de/snippet-editor.md) · [Italiano](../it/snippet-editor.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Editor de snippets

La sección **Snippets** de la [pestaña de ajustes](configuration.md#pestaña-de-ajustes)
crea y edita los archivos de [snippets](snippets.md), sin escribir TOML a mano. Ábrala
con `Ctrl+,` y haga clic en **Snippets** en la barra lateral.

- [El árbol](#el-árbol)
- [Añadir carpetas y proyectos](#añadir-carpetas-y-proyectos)
- [Carpetas, archivos y snippets](#carpetas-archivos-y-snippets)
- [El formulario de un snippet](#el-formulario-de-un-snippet)
- [Parámetros](#parámetros)
- [Avisos](#avisos)
- [Un ejemplo completo](#un-ejemplo-completo)

## El árbol

Bajo el interruptor y el campo que añade una carpeta, la sección muestra una caja por cada
lugar donde viven snippets, en el orden en que Graphene los lee:

1. la carpeta global (`snippets/` en el [directorio de configuración](configuration.md#ubicación-de-los-archivos));
2. los proyectos encontrados desde el directorio actual de cada panel de la ventana;
3. las carpetas que ha añadido.

Una caja lista sus carpetas, sus archivos y, bajo cada archivo, sus snippets. El árbol se
lee al abrir la sección y de nuevo tras cada cambio suyo. Si edita un archivo a mano con
la sección abierta, cambie algo aquí o vuelva a abrir la sección para verlo.

**Cargar los snippets de los proyectos**, arriba, es el ajuste `snippets.project`: activa
o desactiva las carpetas `.graphene/snippets/`.

## Añadir carpetas y proyectos

**Añadir una carpeta** toma la ruta de una carpeta; `~` representa su carpeta personal. La
carpeta debe existir. Una carpeta que contiene `.graphene/snippets/` se añade como
proyecto, cualquier otra como carpeta de snippets. Se escribe en `snippets.folders`.

El botón **Quitar** de una carpeta añadida la saca de la lista y deja sus archivos
intactos.

**Crear .graphene/snippets en la carpeta actual** aparece cuando el directorio actual del
panel activo aún no tiene carpeta de proyecto. Crea la carpeta, lista para los snippets
que guarda con ese proyecto.

## Carpetas, archivos y snippets

Cada carpeta y cada archivo tiene sus propios botones:

- en una carpeta, **Nueva carpeta**, **Nuevo archivo**, **Renombrar** y **Eliminar**;
- en un archivo, **Nuevo snippet**, **Renombrar** y **Eliminar**;
- en un snippet, **Editar** y **Eliminar**.

Una carpeta o un archivo nuevo pide primero un nombre: un nombre sin barra, que no se use
ya en ese lugar. Los nombres de archivo reciben la extensión `.toml` automáticamente.

Una eliminación pide confirmación. Eliminar una carpeta elimina todo lo que contiene, y
eliminar el último snippet de un archivo elimina el archivo. Nada de esto se puede
deshacer.

## El formulario de un snippet

**Nuevo snippet** y **Editar** abren el formulario bajo el archivo. **Guardar** escribe el
archivo conservando sus comentarios y su formato, y pone `updated` con la fecha de hoy.
**Cancelar**, o `Escape`, cierra el formulario sin escribir nada.

| Campo | Qué escribir |
|---|---|
| Nombre | El nombre mostrado en la paleta de comandos. Único en su archivo. |
| Comando | El texto a insertar. `Enter` hace un salto de línea: un comando de varias líneas se inserta tal cual. Escriba `{{nombre}}` donde se pida un valor. |
| Descripción | Una frase mostrada junto al nombre y buscada con él. |
| Etiquetas | Palabras separadas por comas, para encontrar el snippet por tema. |
| Autor, URL, Correo | Quién escribió el snippet y cómo contactarle. Opcionales, útiles en una carpeta compartida. |
| Parámetros | Una línea por parámetro encontrado en el comando: véase abajo. |

Añadir un segundo snippet a un archivo que contiene uno lo convierte en un archivo
`[[snippets]]`, y el primer snippet conserva su nombre.

## Parámetros

Un parámetro es un nombre entre llaves dobles en el comando, como `{{contenedor}}`. El
formulario los lista mientras escribe el comando, así que no los declara usted. Para cada
uno puede definir:

- un **valor por defecto**, seleccionado en el [formulario que pide los valores](snippets.md#rellenar-los-parámetros)
  al insertar el snippet, de modo que `Enter` lo acepta;
- un **texto de ayuda**, mostrado bajo el campo en ese formulario.

Un nombre usa letras, dígitos, `_` y `-`, y no empieza por un dígito. Se permiten espacios
alrededor del nombre (`{{ contenedor }}`). Un mismo nombre usado dos veces se pide una
sola vez. Cualquier otro contenido entre llaves dobles queda como texto.

## Avisos

Bajo un archivo, una línea señala lo que falla:

- un error de sintaxis: el archivo se omite hasta que lo corrija;
- un snippet sin `name`, que se ignora;
- un nombre que un archivo anterior de la misma caja ya define: este snippet se ignora;
- un parámetro declarado en el archivo (un valor por defecto o un texto de ayuda) y no
  usado en el comando.

Los errores de lectura también se escriben en el [registro](configuration.md#registros).

## Un ejemplo completo

Para guardar un comando que abre una shell en un contenedor:

1. Haga clic en **Nuevo archivo** en la carpeta global y llámelo `docker`.
2. Haga clic en **Nuevo snippet** en ese archivo.
3. Escriba el nombre `Shell en un contenedor`.
4. Escriba el comando `docker exec -it {{contenedor}} {{shell}}`. Los dos parámetros
   aparecen debajo.
5. Dé a `shell` el valor por defecto `sh`, y a `contenedor` el texto de ayuda `Nombre o id`.
6. Haga clic en **Guardar**.

Después abra la paleta de snippets con `Ctrl+Shift+S`, elija el snippet, rellene el
contenedor y pulse `Enter`: el comando se inserta en el prompt, no se ejecuta.
