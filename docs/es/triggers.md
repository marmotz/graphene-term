[English](../en/triggers.md) · [Français](../fr/triggers.md) · [Deutsch](../de/triggers.md) · [Italiano](../it/triggers.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Disparadores

Un disparador busca un patrón en la salida de sus comandos. Cada uno indica qué hace una
coincidencia: resaltarla, notificarle o poner un marcador en el bloque del comando.

Active los disparadores incluidos en los ajustes, o escriba `triggers.toml`, un archivo
aparte junto a [`config.toml`](configuration.md#ubicación-de-los-archivos). Sus propios
disparadores también se crean allí. Los cambios guardados se aplican sin reiniciar.

## En los ajustes

La sección **Disparadores** de la [pestaña de ajustes](configuration.md#pestaña-de-ajustes) enumera
los disparadores incluidos, cada uno con su interruptor y lo que busca: activar uno escribe
su entrada en `triggers.toml`; desactivarlo quita la entrada, o la conserva con
`enabled = false` cuando cambia las acciones. Debajo están sus disparadores, en el orden del
archivo, cada uno con su interruptor, sus acciones y un botón **Eliminar**, que pide
confirmación. Los comentarios del archivo se conservan. Mientras el archivo no sea TOML
válido, la sección no se puede editar: corrija el archivo a mano.

### El editor de disparadores

**Añadir un trigger** abre el editor, igual que **Editar** en uno de sus disparadores y
**Personalizar** en uno incluido: este parte de una copia y, al guardar, desactiva el
disparador incluido. El editor contiene el nombre, el patrón con sus interruptores
**Regex** y **Distinguir mayúsculas**, las acciones (**Resaltar**, la coincidencia o la
línea entera con su color, **Notificar** y **Marcar el bloque**), y después **Guardar** y
**Cancelar** (`Escape`). Una expresión regular no válida se indica bajo el patrón y no se
puede guardar.

La vista previa, debajo, muestra las líneas de la salida de los comandos del panel activo
que coinciden, la más reciente primero (50 como máximo), con el número de coincidencias.
Sigue cada cambio del patrón.

### Crear un disparador desde una selección

Seleccione texto en un panel y elija **Crear un disparador** en el
[menú del clic derecho](selection-and-clipboard.md#copiar), bajo **Copiar**, o en la
[paleta de comandos](tabs-and-panes.md#paleta-de-comandos). El editor se abre en un disparador
nuevo cuyo patrón es la primera línea de la selección, sin los espacios de los extremos, con
**Regex** desactivado: el texto se busca tal cual. Póngale un nombre, elija lo que hace y
guárdelo. La acción es `create_trigger`; no tiene
[ningún atajo por defecto](keybindings.md#nombres-de-las-acciones). Ambas entradas solo se ofrecen si
hay texto seleccionado.

## El archivo de disparadores

```toml
# Un disparador integrado: su patrón viene de Graphene.
[[trigger]]
preset = "errors"

[[trigger]]
name = "Despliegue terminado"
pattern = 'deployed to (\w+)'
regex = true
case_sensitive = false
highlight = "line"
color = "green"
notify = true
bookmark = false
enabled = true
```

| Clave | Predeterminado | Valores |
|---|---|---|
| `preset` | sin definir | Nombre de un disparador integrado, más abajo. |
| `name` | obligatorio | Nombre de su disparador. |
| `pattern` | obligatorio | Lo que se busca. |
| `regex` | `false` | `true`: el patrón es una expresión regular, con la sintaxis de la [búsqueda en el historial](command-blocks.md). `false`: se busca tal cual. |
| `case_sensitive` | `false` | `true`: mayúsculas y minúsculas difieren. |
| `highlight` | sin definir | `"match"` o `"line"`: lo que se resalta. Sin definir: nada. |
| `color` | `"yellow"` | `"red"`, `"yellow"`, `"green"`, `"blue"`, `"magenta"` o `"cyan"`. |
| `notify` | `false` | `true`: envía una notificación. |
| `bookmark` | `false` | `true`: pone un marcador en el bloque del comando. |
| `enabled` | `true` | `false`: el disparador no hace nada. |

Una entrada no válida (falta el nombre o el patrón, expresión regular no válida, disparador
integrado o valor desconocido) se señala con su línea y se ignora; las demás siguen activas.
Un archivo que no es TOML válido conserva los disparadores cargados antes.

## Disparadores integrados

Ninguno está activo mientras el archivo no lo nombre.

| `preset` | Busca | De forma predeterminada |
|---|---|---|
| `errors` | `error:`, `error[E0308]:`, `panicked at`, las trazas de Python, las líneas que empiezan por `FAIL`, los errores de npm y make | resalta la línea en rojo |
| `warnings` | `warning:`, `WARN:`, las advertencias de npm | resalta la línea en amarillo |
| `build-finished` | la línea de resumen de una compilación o de pruebas: cargo, Jest, pytest, Node.js, Gradle y Maven | notifica |
| `password` | una petición de contraseña o de frase de paso, como las de sudo y ssh | notifica |

Una entrada `preset` puede cambiar `highlight`, `color`, `notify`, `bookmark` y `enabled`.
Las demás claves se rechazan: el patrón sigue siendo el de Graphene y sigue sus versiones.

## Resaltado

Un trigger con `highlight` tiñe el fondo de lo que encuentra con su color del
[tema](themes.md): solo la coincidencia (`"match"`) o la línea entera, incluidas las
filas ajustadas (`"line"`). El texto conserva sus colores. Cuando dos triggers cubren el
mismo texto, gana el último del archivo, y las coincidencias de la búsqueda en el
historial se muestran por encima.

Solo se resalta la salida de los comandos, nunca el prompt ni el comando escrito, y nada
mientras se muestra un programa a pantalla completa. Se aplica a todo el historial en
cuanto se guarda el archivo. Necesita la integración con el shell: un panel sin ella no
tiene salida de comandos que recorrer.

## Notificaciones

Un trigger con `notify` envía una notificación cuando la salida de un comando coincide
con él: su título es el nombre del trigger y su cuerpo la línea, cortada a 200 caracteres.
Notifica una vez por comando, en la primera coincidencia, en cuanto aparece la línea,
incluida una petición sin salto de línea como `Password:`.

Como las demás notificaciones, no se muestra para el panel que está mirando, se cuenta en
su pestaña y respeta el
[límite de frecuencia](configuration.md#notificationsrate_limit). No se envía nada por el
texto del prompt, por un programa a pantalla completa ni sin la integración con el shell.

Si un comando termina y todavía no ha mirado la notificación de su trigger, no se envía
la de [comando terminado](configuration.md#notifications): sustituiría a la del trigger.

## Marcadores

Un disparador con `bookmark` pone un [marcador](command-blocks.md#marcadores) en el bloque
del comando en cuanto la salida coincide, con el nombre del disparador. Un marcador sin
nombre recibe ese nombre; uno que usted haya nombrado no cambia. Actúa una vez por
comando: un marcador que quite mientras el comando se ejecuta no vuelve.

## Límites

Una coincidencia cabe en una línea, incluidas sus partes ajustadas.
