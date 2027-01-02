[English](../en/keybindings.md) · [Français](../fr/keybindings.md) · [Deutsch](../de/keybindings.md) · [Italiano](../it/keybindings.md)

# Atajos de teclado

Cada acción de abajo tiene un atajo por defecto, y todos los atajos se pueden cambiar.
La [paleta de comandos](tabs-and-panes.md#paleta-de-comandos) (`Ctrl+Shift+P`) lista
todas las acciones con su atajo actual. Linux usa `Ctrl`
y macOS usa `Cmd`: consulta [Atajos de macOS](#atajos-de-macos).

- [Atajos por defecto](#atajos-por-defecto)
- [Atajos de macOS](#atajos-de-macos)
- [Campos de texto](#campos-de-texto)
- [Hoja de referencia](#hoja-de-referencia)
- [Cambiar los atajos](#cambiar-los-atajos)
- [Secuencias de teclas](#secuencias-de-teclas)
- [Modos](#modos)
- [Ayuda de teclas](#ayuda-de-teclas)
- [Protocolos de teclado](#protocolos-de-teclado)
- [Nombres de las acciones](#nombres-de-las-acciones)

Los atajos que solo funcionan al editar la línea de comandos están en la página
[Editor de entrada](input-editor.md); los gestos del ratón están en las páginas de cada
función.

## Atajos por defecto

Estos son los atajos de Linux; macOS tiene [los suyos](#atajos-de-macos).

### Portapapeles

| Teclas                                | Acción                                     |
|---------------------------------------|--------------------------------------------|
| `Ctrl+Shift+C`, tecla `Copy`          | Copiar la selección al portapapeles        |
| `Ctrl+Shift+V`, `Shift+Insert`, tecla `Paste` | Pegar                              |
| `Ctrl+Shift+Space`                    | Etiquetar los objetivos en pantalla ([hints](hints.md)) |
| `Ctrl+Shift+Y`                        | Entrar en el [modo copia](selection-and-clipboard.md#modo-copia) |

### Desplazamiento y tamaño de fuente

| Teclas                                    | Acción                                                                             |
|-------------------------------------------|------------------------------------------------------------------------------------|
| `Shift+PageUp` / `Shift+PageDown`         | Subir / bajar una página (el último bloque en el que se hizo clic, o el historial) |
| `Shift+Home` / `Shift+End`                | Inicio / final del historial                                                       |
| `Ctrl+=` o `Ctrl++`                       | Fuente más grande en el panel activo                                               |
| `Ctrl+-` o `Ctrl+_`                       | Fuente más pequeña en el panel activo                                              |
| `Ctrl+0`                                  | El panel activo vuelve al tamaño de fuente configurado                             |
| `Ctrl+Shift+0`                            | Todos los paneles vuelven al tamaño de fuente configurado                          |
| `Ctrl` + rueda del ratón (`Cmd` en macOS) | Fuente más grande / más pequeña en el panel bajo el ratón                          |

Cada panel tiene su propio tamaño de fuente. Una división empieza con el tamaño del panel
del que procede, una pestaña nueva con el tamaño configurado.

En el prompt, `Shift+Home` y `Shift+End` seleccionan en cambio en la línea de comandos
(consulte [Editor de entrada](input-editor.md)).

### Bloques de comando

| Teclas                                    | Acción                                              |
|-------------------------------------------|-----------------------------------------------------|
| `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` | Seleccionar el bloque de comando anterior / siguiente |
| `Ctrl+Shift+Alt+C`                        | Copiar el comando de los bloques seleccionados (o del último)|
| `Ctrl+Shift+Alt+O`                        | Copiar la salida de los bloques seleccionados (o del último)|
| `Ctrl+Shift+Alt+S`                        | Exportar los bloques seleccionados (o el último)            |
| `Ctrl+Shift+Z`                            | Plegar / desplegar los bloques seleccionados (o el último)|
| `Ctrl+Shift+M`                            | Marcar el bloque seleccionado (o el último) o quitar su marcador |
| `Ctrl+Shift+J` | Mostrar la vista estructurada del bloque seleccionado (o del último), o su texto |
| `Ctrl+Shift+L` | Filtrar la salida del bloque seleccionado (o del último), o mostrar su texto |
| `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown`   | Seleccionar el bloque marcado anterior / siguiente |
| Listar los bloques marcados del panel     | `Ctrl+Alt+B`                                       |
| Buscar en el historial de bloques         | `Ctrl+Alt+F`                                       |
| Panel privado, pestaña privada: no registrar nada en el historial de bloques, o volver a registrar| `Ctrl+Alt+P`, `Ctrl+Shift+Alt+P`                   |
| `Ctrl+Shift+Alt+Z`                        | Plegar todos los bloques terminados, o desplegarlos todos |

Consulte [Bloques de comando](command-blocks.md).

### Búsqueda en el historial

| Teclas                         | Acción                                                       |
|--------------------------------|--------------------------------------------------------------|
| `Ctrl+Shift+F`                 | Abrir la barra de búsqueda del panel activo, o devolverle el teclado; en los ajustes, ir al campo de búsqueda |
| `Enter` / `Shift+Enter`        | En la barra: ir a la coincidencia más antigua / más reciente |
| `Escape`                       | En la barra: cerrarla                                        |

Consulte [Buscar en el historial](command-blocks.md#buscar-en-el-historial).

### Paneles

| Teclas                                       | Acción                                     |
|----------------------------------------------|--------------------------------------------|
| `Ctrl+Shift+E`                               | Dividir el panel, panel nuevo a la derecha |
| `Ctrl+Shift+O`                               | Dividir el panel, panel nuevo debajo       |
| `Ctrl+Shift+W`                               | Cerrar el panel                            |
| `Ctrl+Shift+Left` / `Right` / `Up` / `Down`  | Dar el foco al panel en esa dirección      |
| `Ctrl+Shift+Alt+Left` / `Right`              | Cambiar el tamaño del panel hacia la izquierda / derecha |
| `Ctrl+Shift+Alt+Up` / `Down`, o `Ctrl+Shift+Alt+PageUp` / `PageDown` | Cambiar el tamaño del panel hacia arriba / abajo |
| `Ctrl+Tab` / `Ctrl+Shift+Tab`              | Panel siguiente / anterior                 |
| `Ctrl+Shift+X`                               | Ampliar el panel a toda la pestaña, o volver |
| `Ctrl+Shift+B`                               | Difundir la entrada a todos los paneles de la pestaña, o detener |

Algunos escritorios (Cinnamon, por ejemplo) usan `Ctrl+Shift+Alt+Up` / `Down` para sí
mismos: las variantes con `PageUp` / `PageDown` hacen lo mismo.

Consulte [Pestañas y paneles](tabs-and-panes.md).

### Pestañas

| Teclas                                  | Acción                |
|-----------------------------------------|-----------------------|
| `Ctrl+Shift+T`                          | Nueva pestaña         |
| `Ctrl+Alt+W`                            | Cerrar la pestaña     |
| `Ctrl+PageDown`                         | Pestaña siguiente     |
| `Ctrl+PageUp`                         | Pestaña anterior      |
| `Alt+1` ... `Alt+9`                     | Ir a la pestaña 1 a 9 |

`Alt+1` a `Alt+9` usan la fila de cifras del teclado en cualquier distribución (también
en AZERTY, sin `Shift`). Lo mismo `Ctrl+0` y `Ctrl+Shift+0`; con `Ctrl+Shift`, las
cifras del teclado numérico son los mismos atajos que la fila de cifras.

### Aplicación

| Teclas          | Acción                     |
|-----------------|----------------------------|
| `Ctrl+Shift+N`  | [Ventana nueva](tabs-and-panes.md#ventanas) |
| `F11`           | [Pantalla completa](tabs-and-panes.md#ventanas), o volver |
| `Ctrl+Alt+U`    | [Reabrir la pestaña o el panel cerrado](tabs-and-panes.md#reabrir-pestañas-y-paneles-cerrados) |
| `Ctrl+Shift+P`  | Paleta de comandos         |
| `Ctrl+Shift+S`  | [Snippets](snippets.md)    |
| `Ctrl+,`        | Ventana de ajustes         |
| `Ctrl+Shift+F1` | [Panel de ayuda](getting-started.md#el-panel-de-ayuda) |
| `Ctrl+Shift+A`  | [Panel del asistente](assistant.md#el-panel), si está activado |
| `Ctrl+Shift+?`  | [Hoja de referencia de los atajos](#hoja-de-referencia) |
| `Ctrl+Shift+Q`  | Salir de Graphene          |

En la paleta de comandos, sobre un [host SSH](command-blocks.md#hosts-en-la-paleta-de-comandos),
`Enter` lo abre en una pestaña nueva, `Shift+Enter` en un panel a la derecha y
`Alt+Enter` (`Option+Enter` en macOS) en un panel debajo.

## Atajos de macOS

En macOS los atajos con `Cmd` sustituyen a los de `Ctrl`: las teclas `Ctrl` liberadas van al programa que se ejecuta en la terminal. En `keybindings.toml` se escriben con `Cmd` (`Cmd+Shift+P`); allí puedes recuperar los atajos `Ctrl`. `Cmd` es la tecla Comando y `Alt` la tecla Opción. Se conservan `Copy`, `Paste`, `Shift+Insert` y las teclas de desplazamiento.

| Teclas | Acción |
|---|---|
| `Cmd+C`, `Copy` | Copiar la selección al portapapeles |
| `Cmd+V`, `Shift+Insert`, `Paste` | Pegar |
| `Cmd+Shift+Space` | Etiquetar los objetivos en pantalla ([hints](hints.md)) |
| `Cmd+Shift+Y` | Entrar en el [modo copia](selection-and-clipboard.md#modo-copia) |
| `Shift+PageUp` / `Shift+PageDown`, `Shift+Home` / `Shift+End` | Desplazar una página, o ir arriba / abajo del historial |
| `Cmd+=` / `Cmd++`, `Cmd+-` / `Cmd+_` | Fuente más grande / más pequeña en el panel activo |
| `Cmd+0`, `Cmd+Shift+0` | Panel activo / todos los paneles al tamaño configurado |
| `Cmd+Shift+Up` / `Cmd+Shift+Down` | Seleccionar el bloque de comando anterior / siguiente |
| `Cmd+Alt+C`, `Cmd+Alt+O` | Copiar el comando / la salida de los bloques |
| `Cmd+Alt+S` | Exportar los bloques |
| `Cmd+Shift+Z`, `Cmd+Alt+Z` | Plegar / desplegar los bloques, o todos los terminados |
| `Cmd+Shift+M`, `Cmd+Alt+B` | Marcar un bloque; listar los bloques marcados |
| `Cmd+Alt+F`, `Cmd+Alt+P`, `Cmd+Shift+Alt+P` | Buscar en el historial de bloques; panel privado; pestaña privada |
| `Cmd+Shift+Alt+Up` / `Cmd+Shift+Alt+Down` | Seleccionar el bloque marcado anterior / siguiente |
| `Cmd+Shift+J` | Vista estructurada de un bloque, o su texto |
| `Cmd+Shift+L` | Filtrar la salida del bloque seleccionado (o del último), o mostrar su texto |
| `Cmd+F` | Buscar en el historial del panel |
| `Cmd+D`, `Cmd+Shift+D` | Dividir el panel, panel nuevo a la derecha / abajo |
| `Cmd+W`, `Cmd+Alt+W` | Cerrar el panel / la pestaña |
| `Cmd+Alt+Left` / `Right` / `Up` / `Down` | Enfocar el panel en esa dirección |
| `Ctrl+Cmd+Left` / `Right` / `Up` / `Down` | Redimensionar el panel hacia esa dirección |
| `Cmd+]` / `Cmd+[` | Panel siguiente / anterior |
| `Cmd+Shift+Enter` | Ampliar el panel a toda la pestaña, o volver |
| `Cmd+Alt+I` | Difundir la entrada a todos los paneles de la pestaña, o parar |
| `Cmd+N` | Ventana nueva |
| `Ctrl+Cmd+F` | Pantalla completa, o volver |
| `Cmd+Shift+T` | Reabrir la pestaña o el panel cerrado |
| `Cmd+T` | Pestaña nueva |
| `Cmd+Shift+]` / `Cmd+Shift+[`, `Ctrl+Tab` / `Ctrl+Shift+Tab` | Pestaña siguiente / anterior |
| `Cmd+1` ... `Cmd+9` | Ir a la pestaña 1 a 9 |
| `Cmd+Shift+P`, `Cmd+Shift+S` | Paleta de comandos; [snippets](snippets.md) |
| `Cmd+,` | Ventana de ajustes |
| `Cmd+Shift+F1`, `Cmd+?` | Panel de ayuda; hoja de referencia de los atajos |
| `Cmd+Shift+A` | Panel del asistente, si está activado |
| `Cmd+Q` | Salir de Graphene |

`Cmd+H` y `Cmd+Alt+H` pertenecen al menú de aplicación de macOS. La entrada **Quit** de ese menú cierra la ventana como su botón de cierre, con la misma [confirmación](tabs-and-panes.md#cierre-y-confirmación); no muestra ningún atajo, ya que `Cmd+Q` sigue tus atajos. `Cmd+1` a `Cmd+9` y `Cmd+0` usan la fila de cifras en cualquier distribución. Los [campos de texto](#campos-de-texto) y el [editor de entrada](input-editor.md#atajos-en-macos) usan las teclas de edición de macOS. Con el ratón, `Cmd` sustituye a `Ctrl`: `Cmd` + clic abre un enlace donde un programa usa el ratón, añade o quita un bloque de la selección, o un panel del conjunto de difusión, y `Cmd` + rueda cambia el tamaño de la fuente. `Alt` (Opción) + arrastrar selecciona un rectángulo; un `Alt` + clic sin arrastrar no mueve el cursor del prompt. `Ctrl` con el ratón ya no es una orden de Graphene.

En pantalla (paleta de comandos, menús, ajustes, ayuda de teclas, consejos y hoja de
referencia), Graphene muestra estos atajos con los símbolos impresos en los teclados Mac,
para Control, Opción, Mayúsculas y Comando, en ese orden y sin `+`, y las flechas como
signos. El filtro de la hoja de referencia acepta las dos formas: los símbolos o `Cmd+T`.
`keybindings.toml` se escribe siempre con los nombres (`Cmd+Shift+P`), nunca con los
símbolos.

## Campos de texto

El campo de la [paleta de comandos](tabs-and-panes.md#paleta-de-comandos), el del cuadro
que renombra una pestaña, pone nombre a un marcador o guarda una disposición, el de la
[barra de búsqueda](command-blocks.md#buscar-en-el-historial) y los valores de un
[snippet](snippets.md#rellenar-los-parámetros) se editan como una línea de un editor.
Estas teclas no se pueden cambiar, salvo los atajos de copiar y pegar. En la barra de
búsqueda, un atajo que haya asignado a una de estas teclas tiene prioridad, y el atajo de
copiar copia la selección del terminal cuando no hay nada seleccionado en el campo.

- Un clic coloca el cursor; no hay selección con el ratón.
- `Left` / `Right` mueven el cursor, por palabras con `Ctrl`. `Home` / `End`, como
  `PageUp` / `PageDown`, van al principio y al final.
- `Shift` con estas teclas selecciona, y `Ctrl+A` selecciona todo.
- `Backspace` / `Delete` borran la selección o un carácter, una palabra con `Ctrl`.
- `Ctrl+C`, `Ctrl+X`, `Ctrl+V` y sus atajos de copiar y pegar (`Ctrl+Shift+C`,
  `Ctrl+Shift+V`) copian, cortan y pegan. Sin selección, copiar y cortar dejan el
  portapapeles como está.

En macOS, las teclas de edición son las del sistema, y las teclas `Ctrl` no hacen nada
especial:

- `Cmd+A`, `Cmd+C`, `Cmd+X` y `Cmd+V` seleccionan todo, copian, cortan y pegan.
- `Alt` (Opción) con `Left` / `Right` avanza por palabras, y con `Backspace` / `Delete`
  borra una palabra.
- `Cmd+Left` / `Cmd+Right` y `Cmd+Up` / `Cmd+Down` van al principio y al final.
- `Shift` con estas flechas selecciona.

## Hoja de referencia

`Ctrl+Shift+?` abre el [panel de ayuda](getting-started.md#el-panel-de-ayuda) en la página
**Atajos de teclado**, primera entrada de su menú, o lo cierra. La página lista cada
acción por grupo con sus atajos tal como están configurados, con los cambios de
`keybindings.toml`, y luego las teclas del [editor de entrada](input-editor.md) en el
prompt y las de la paleta de comandos, que no se pueden cambiar. Una acción sin atajo lo
indica: ejecútala desde la paleta de comandos.

- Los grupos están plegados al abrir la página: haz clic en un encabezado para
  desplegarlo o plegarlo, o usa **Desplegar todo** y **Plegar todo**. Un encabezado
  muestra cuántas filas tiene su grupo.
- Escribe en el campo de filtro para conservar las filas cuyo nombre o atajo contiene el
  texto, sin tener en cuenta mayúsculas ni acentos: los grupos con un resultado se
  despliegan, los demás quedan plegados con un recuento de 0.
- **Editar** abre la sección **Teclado** de la ventana de ajustes, para
  cambiarlos.

`Ctrl+Shift+?` se escribe `Ctrl+?` en `keybindings.toml` y en la paleta de comandos:
`Shift` sirve para escribir `?` (`Shift+/` en QWERTY, `Shift+,` en AZERTY).

En macOS la hoja de referencia se abre con `Cmd+?`.

## Cambiar los atajos

Use la sección **Teclado** de la ventana de ajustes (`Ctrl+,`): haga clic en
**+** tras los atajos de una acción teclee sus teclas y pulse `Intro` para añadirlo, o quite uno: una tecla forma un atajo,
varias una [secuencia](#secuencias-de-teclas), `Esc` cancela. Una secuencia que termina en
`Intro` solo puede escribirse en el archivo. Si el atajo ya se usa, se ofrece
reemplazarlo; uno que ejecutaría una acción y además iniciaría una secuencia solo puede
cancelarse. Las
acciones están agrupadas (Pestañas, Paneles, Portapapeles, Bloques, Desplazamiento y
búsqueda, Fuente, Aplicación), cada grupo plegado al abrir la sección: haga clic en su
encabezado para desplegarlo o plegarlo, o use **Desplegar todo** y **Plegar todo** a la
derecha de la barra de filtro. Un encabezado muestra cuántas acciones contiene su grupo.
Escriba en el campo sobre la lista para conservar solo las acciones cuyo nombre contiene
el texto, o haga clic en **Buscar un atajo** y pulse un atajo para ver las acciones que
lo usan: los grupos con un resultado se despliegan, los demás se quedan plegados con su
recuento en (0), y borrar el filtro devuelve los grupos desplegados antes. O edite
`keybindings.toml`, que está junto al
[archivo de configuración](configuration.md#ubicación-de-los-archivos):

```toml
[keybindings]
"Ctrl+Alt+T" = "new_tab"        # adds a shortcut; Ctrl+Shift+T still works
"Ctrl+Shift+W" = "none"         # removes a default shortcut
"F12" = "toggle_zoom"
```

- Cada línea asocia **un atajo** a **una acción**. Sus líneas se suman a los atajos por
  defecto: un atajo por defecto se mantiene salvo que lo asocie a otra cosa o a
  `"none"`.
- `"none"` quita un atajo: la tecla va al programa que se ejecuta en el terminal, como
  si Graphene no tuviera atajo para ella. Úselo para devolver una tecla a su shell o a
  una aplicación.
- Una acción puede tener varios atajos.
- Un atajo o un nombre de acción no válido se indica en el aviso de errores y se ignora.
- El archivo tiene el mismo formato que `config.toml`, con un encabezado
  `[keybindings]`. Graphene lo crea en el primer inicio, con los valores por defecto
  documentados en comentarios.
- Los cambios guardados se aplican a las ventanas abiertas sin reiniciar.
- Los atajos que estaban en la sección `[keybindings]` de `config.toml` se mueven
  automáticamente a `keybindings.toml` al iniciar. Las entradas que ya están en
  `keybindings.toml` prevalecen sobre las movidas.

Las disposiciones y los perfiles también tienen entradas en la paleta y atajos:
vea [Perfiles y disposiciones](profiles-and-layouts.md#atajos-paleta-y-menú).

### Escribir un atajo

Un atajo es cero o más modificadores unidos con `+`, y luego una tecla:

- **Modificadores**: `Ctrl`, `Shift`, `Alt`, `Super` (`Cmd` es otro nombre suyo: la tecla Comando en macOS).
- **Tecla**: un carácter (`T`, `5`, `,`, `+`), o un nombre de tecla:
  `Left`, `Right`, `Up`, `Down`, `PageUp`, `PageDown`, `Home`, `End`, `Insert`,
  `Delete`, `Backspace`, `Tab`, `Enter`, `Escape`, `Space`, `F1` a `F24`, `Copy`,
  `Paste`, `Cut`, `ContextMenu`, `PrintScreen`, `Pause`, `ScrollLock`.

Reglas:

- Los nombres no distinguen mayúsculas, y las letras coinciden en ambos casos:
  `"Ctrl+Shift+t"` es `Ctrl+Shift+T`.
- Para un carácter que no es una letra, `Shift` se ignora, porque su distribución de
  teclado ya lo usa para escribir el carácter: escriba `"Ctrl++"`, no
  `"Ctrl+Shift+="`.
- `Alt` o `Cmd` (`Super`) + una cifra corresponde a la fila de cifras en cualquier distribución de
  teclado.
- En una distribución de teclado sin letras latinas (cirílico, griego...), un atajo con
  letra corresponde a la tecla donde está esa letra en un teclado estadounidense.

## Secuencias de teclas

Un atajo también puede ser una **secuencia**: varios atajos tecleados uno tras otro, escritos separados por un espacio.

```toml
[keybindings]
"Ctrl+A V" = "split_right"         # Ctrl+A, luego V
"Ctrl+A R" = "switch_mode:resize"  # entra en un modo
"Ctrl+Shift+T" = "none"            # libera la tecla para empezar una secuencia
"Ctrl+Shift+T X" = "close_tab"
```

- Mientras se teclea una secuencia, sus teclas no llegan al programa. Una tecla que no la
  continúa la cancela y se descarta, igual que `Escape`. Una tecla modificadora sola no
  cambia nada.
- Una secuencia sin terminar se abandona al cabo de cinco segundos: cámbielo con
  [`[keyboard] sequence_timeout_ms`](configuration.md), `0` espera indefinidamente.
- Un atajo no puede a la vez ejecutar una acción y empezar una secuencia: para que
  `Ctrl+Shift+T` sea un prefijo, asígnele antes `"none"`. Una entrada en conflicto se
  señala y se ignora.
- Una secuencia tiene prioridad sobre el editor de entrada y la barra de búsqueda.
  `Escape` no puede formar parte de una secuencia, y el espacio se escribe `Space`.
- Las teclas de una secuencia nunca se [difunden](tabs-and-panes.md#difusión).

## Modos

Un **modo** sustituye los atajos por teclas simples hasta que salga de él, para redimensionar o moverse varias veces sin repetir un prefijo. Se entra con `switch_mode:<nombre>`, asignado a un atajo o a una secuencia. Solo el modo `copy` tiene un atajo por defecto, `Ctrl+Shift+Y`.

| Modo | Teclas |
|---|---|
| `resize` | Flechas o `H` `J` `K` `L`: redimensionar el panel; `=`: igualar; `Enter`: salir |
| `panes` | Flechas o `H` `J` `K` `L`: dar el foco; `V` / `S`: dividir a la derecha / abajo; `X`: cerrar; `Z`: zoom; `Tab`: panel siguiente; `R`: modo de redimensionado; `Enter`: salir |
| `tabs` | `Left` `Right` o `H` `L`: anterior / siguiente; `Shift+Left` / `Shift+Right`: mover; `T`: nueva; `W`: cerrar; `N`: renombrar y salir; `1` a `9`: ir a la pestaña y salir; `Enter`: salir |
| `scroll` | Flechas o `K` `J`: una línea; `PageUp` `PageDown`: una página; `Home` `End`: principio / final; `[` `]`: bloque anterior / siguiente; `Enter`: salir |
| `copy` | Flechas o `H` `J` `K` `L`, `W` `B` `E`, `0` `$` `^`, `Home` `End`, `PageUp` `PageDown`, `G` `Shift+G`: mover el cursor del [modo copia](selection-and-clipboard.md#modo-copia); `[`, `]`: saltar al bloque anterior o siguiente; `Z`: plegarlo o desplegarlo; `/`, `Ctrl+Shift+F`: buscar, para saltar a un resultado; `V`, `Shift+V`, `Ctrl+V`, `Shift` + flechas: seleccionar; `Y`, `Enter`: copiar y salir |

La sección **Teclado** de la ventana de ajustes muestra los modos bajo los atajos.
Despliegue un modo para añadir una tecla (**+**, o **Añadir una tecla para…** para lo que
todavía no ejecuta), quitar una (**×**) o marcar **Salir después**. **Modo nuevo** crea
uno propio, que puede **Renombrar** (las entradas `switch_mode:` lo siguen) o
**Eliminar** (se quitan los atajos y las teclas que entran en él). **Restablecer**
devuelve sus teclas a un modo integrado modificado.
El campo en lo alto de la lista **Añadir una tecla para…** la filtra por nombre.
La primera línea de un modo desplegado contiene los atajos y las secuencias que entran en él: **+** añade uno.

También puede cambiarlos, o declarar los suyos, en `keybindings.toml`:

```toml
[modes.resize]
"Q" = "exit_mode"                  # añade una tecla a un modo integrado

[modes.git]                        # su propio modo
"S" = "split_down, exit"           # ejecuta y sale del modo
"R" = "switch_mode:resize"         # sustituye el modo activo
```

- El nombre de un modo usa letras sin acento, cifras y `_`. Un modo solo admite atajos simples,
  nunca secuencias.
- `"none"` quita una tecla de un modo integrado.
- `Escape` siempre sale del modo. Una tecla sin asignación no hace nada y no llega al
  programa.
- El modo se mantiene al cambiar de panel. Se abandona cuando la ventana pierde el
  teclado, se abre un diálogo, un menú, o la paleta, o una recarga
  lo elimina.

## Ayuda de teclas

Mientras escribe una secuencia o hay un modo activo, una insignia en la esquina inferior
derecha de los paneles muestra las teclas pulsadas o el nombre del modo. Tras medio
segundo, una lista en la parte inferior muestra las teclas que pueden seguir y lo que
ejecutan. El tiempo de espera se ajusta con
[`[keyboard] key_hints_delay_ms`](configuration.md); `0` muestra la lista al momento.

## Protocolos de teclado

Algunos programas piden al terminal una codificación de teclado más rica, que distingue
teclas que la codificación clásica confunde (`Tab` y `Ctrl+I`, `Enter` y `Ctrl+M`,
`Escape` y `Ctrl+[`, `Ctrl+Shift` + una letra) y puede comunicar cuándo se sueltan las
teclas. Graphene admite los dos protocolos en uso:

- el **kitty keyboard protocol**, con todas sus opciones, que piden Neovim, Helix,
  Kakoune y fish 4;
- **modifyOtherKeys** de xterm, niveles 1 y 2, que piden Vim y Emacs.

No hay nada que configurar: un protocolo solo está activo mientras se ejecuta el
programa que lo pidió, y los demás programas reciben la codificación clásica. Cuando un
programa activa los dos, gana el protocolo kitty. Con la
[difusión](tabs-and-panes.md#difusión), cada panel recibe la tecla en el protocolo que
pidió su propio programa.

Lo que Graphene se reserva:

- **Los atajos de Graphene** siguen siendo de Graphene, incluso en un programa que
  activó un protocolo. Para dar una tecla al programa, quite el atajo con `"none"`
  (consulte [Cambiar los atajos](#cambiar-los-atajos)).
- **En el prompt**, el [editor de entrada](input-editor.md) conserva sus teclas incluso
  cuando el shell (fish 4) activó el protocolo kitty. Solo las teclas que pasa al shell
  se codifican en el protocolo.
- **La liberación de teclas** solo se envía a un programa que la pidió, y solo para
  teclas cuya pulsación fue a ese programa, al panel que recibió la pulsación. Una tecla
  tomada por Graphene no envía liberación, ni tampoco una tecla aún pulsada cuando la
  ventana pierde el teclado.

El estado de `Caps Lock` y `Num Lock` no se comunica a los programas.

## Nombres de las acciones

| Acción                                   | Qué hace                                          |
|------------------------------------------|---------------------------------------------------|
| `copy`                                   | Copiar la selección al portapapeles               |
| `paste`                                  | Pegar desde el portapapeles                       |
| `hints`                                  | Etiquetar los objetivos en pantalla               |
| `copy_mode`                              | Entrar en el modo copia |
| `copy_left`, `copy_right`, `copy_up`, `copy_down`, `copy_word_next`, `copy_word_previous`, `copy_word_end`, `copy_line_start`, `copy_line_end`, `copy_first_non_blank`, `copy_page_up`, `copy_page_down`, `copy_block_start`, `copy_block_end` | Mover el cursor del modo copia (en el modo `copy`) |
| `copy_select`, `copy_select_lines`, `copy_select_block` | Empezar o abandonar una selección de caracteres, líneas o un rectángulo en el modo copia |
| `copy_extend_left`, `copy_extend_right`, `copy_extend_up`, `copy_extend_down` | Mover el cursor del modo copia seleccionando |
| `create_trigger`                         | Abrir el editor de disparadores con el texto seleccionado (sin atajo por defecto) |
| `scroll_page_up`, `scroll_page_down`     | Desplazar una página                              |
| `scroll_line_up`, `scroll_line_down`     | Desplazar una línea |
| `scroll_to_top`, `scroll_to_bottom`      | Inicio / final del historial                      |
| `font_size_increase`, `font_size_decrease`, `font_size_reset`, `font_size_reset_all` | Tamaño de fuente |
| `previous_block`, `next_block`           | Seleccionar el bloque de comando anterior / siguiente |
| `select_all_blocks`, `clear_block_selection` | Seleccionar todos los bloques / deseleccionarlos (sin atajo por defecto) |
| `rerun_block`                            | Volver a ejecutar el comando de un bloque (sin atajo predeterminado) |
| `ssh_reconnect`                          | Restablecer una conexión SSH cortada (sin atajo predeterminado) |
| `watch_block`, `stop_watch`              | Volver a ejecutar un bloque con cada cambio de archivos / detener (sin atajo predeterminado) |
| `copy_command`, `copy_output`            | Copiar el comando / la salida de un bloque        |
| `export_block`                           | Abrir la ventana de exportación                   |
| `compare_blocks`                         | Comparar las salidas de los dos bloques seleccionados (sin atajo por defecto) |
| `compare_previous`                       | Comparar un bloque con la ejecución anterior de su comando (sin atajo por defecto) |
| `mark_for_compare`, `compare_with_marked` | Marcar un bloque / comparar otro con él (sin atajo por defecto) |
| `toggle_fold`, `toggle_fold_all`         | Plegar un bloque / todos los bloques              |
| `toggle_structured_view` | Mostrar la salida de un bloque como datos estructurados o como texto |
| `toggle_filter` | Filtrar la salida de un bloque o mostrarla como texto |
| `toggle_bookmark`, `previous_bookmark`, `next_bookmark` | Marcar un bloque / ir de marcador en marcador |
| `name_bookmark` | Nombrar un marcador (sin atajo por defecto) |
| `open_search`                            | Abrir la barra de búsqueda en el historial        |
| `open_history`                           | Buscar en el [historial de bloques](command-blocks.md#ventana-del-historial) |
| `split_right`, `split_down`              | Dividir el panel                                  |
| `close_pane`                             | Cerrar el panel                                   |
| `focus_pane_left`, `focus_pane_right`, `focus_pane_up`, `focus_pane_down` | Dar el foco a un panel vecino |
| `resize_pane_left`, `resize_pane_right`, `resize_pane_up`, `resize_pane_down` | Cambiar el tamaño del panel |
| `next_pane`, `previous_pane`             | Recorrer los paneles de la pestaña                |
| `toggle_zoom`                            | Ampliar el panel, o volver                        |
| `toggle_broadcast_all`                   | Difundir la entrada a todos los paneles de la pestaña, o detener |
| `toggle_pane_private`                    | No registrar nada del panel en el historial de bloques, o detener |
| `toggle_tab_private`                     | No registrar nada de la pestaña en el historial de bloques, o detener |
| `equalise_panes`                         | Dar a todos los paneles de la pestaña el mismo tamaño (sin atajo por defecto) |
| `detach_pane`                            | Mover el panel a una pestaña nueva (sin atajo por defecto) |
| `move_tab_to_new_window`                 | Mover la pestaña a una ventana nueva (sin atajo por defecto) |
| `move_tab_to_window`                     | Mover la pestaña a otra ventana (sin atajo por defecto) |
| `new_window`                             | Abrir otra ventana en la carpeta del panel activo |
| `toggle_fullscreen`                      | Ocupar la pantalla con la ventana, o volver       |
| `toggle_presentation_mode`               | Activar o desactivar el [modo presentación](tabs-and-panes.md#modo-presentación) (sin atajo por defecto) |
| `reopen_closed`                          | Reabrir la última pestaña o panel cerrado |
| `new_tab`, `close_tab`                   | Abrir / cerrar una pestaña                        |
| `rename_tab`                             | Renombrar la pestaña (sin atajo por defecto)      |
| `tab_color_red`, `tab_color_green`, `tab_color_yellow`, `tab_color_blue`, `tab_color_magenta`, `tab_color_cyan` | Colorear la pestaña activa (sin atajo por defecto) |
| `tab_color_custom`                       | Pedir un color `#rrggbb` para la pestaña activa (sin atajo por defecto) |
| `tab_color_default`                      | Quitar el color de la pestaña activa (sin atajo por defecto) |
| `tab_icon_shell`, `tab_icon_editor`, `tab_icon_ssh`, `tab_icon_docker`, `tab_icon_kubernetes`, `tab_icon_git`, `tab_icon_python`, `tab_icon_rust`, `tab_icon_javascript`, `tab_icon_java`, `tab_icon_database`, `tab_icon_build`, `tab_icon_packages`, `tab_icon_files`, `tab_icon_pager`, `tab_icon_monitor`, `tab_icon_network`, `tab_icon_assistant`, `tab_icon_program` | Dar un icono a la pestaña activa (sin atajo por defecto) |
| `tab_icon_automatic`                     | Volver al icono del programa (sin atajo por defecto) |
| `new_tab_group`                          | Poner la pestaña activa en un grupo nuevo (sin atajo por defecto) |
| `remove_tab_from_group`                  | Sacar la pestaña activa de su grupo (sin atajo por defecto) |
| `rename_tab_group`                       | Renombrar el grupo de la pestaña activa (sin atajo por defecto) |
| `collapse_tab_group`                     | Contraer el grupo de la pestaña activa (sin atajo por defecto) |
| `ungroup_tabs`                           | Disolver el grupo de la pestaña activa (sin atajo por defecto) |
| `tab_group_color_red`, `tab_group_color_green`, `tab_group_color_yellow`, `tab_group_color_blue`, `tab_group_color_magenta`, `tab_group_color_cyan` | Colorear el grupo de la pestaña activa (sin atajo por defecto) |
| `tab_group_color_custom`                 | Pedir un color `#rrggbb` del grupo de la pestaña activa (sin atajo por defecto) |
| `next_tab`, `previous_tab`               | Recorrer las pestañas                             |
| `move_tab_left`, `move_tab_right`        | Mover la pestaña un puesto, o sacarla de un grupo o meterla en él; sin efecto en el extremo (sin atajo por defecto) |
| `go_to_tab_1` ... `go_to_tab_255`        | Ir a una pestaña por su número                    |
| `command_palette`                        | Abrir la paleta de comandos                       |
| `open_settings`                          | Abrir la ventana de ajustes                     |
| `toggle_help`                            | Abrir o cerrar el panel de ayuda                  |
| `toggle_assistant`                       | Abrir o cerrar el asistente, si está activado     |
| `assistant_explain`                      | Pedir al asistente que explique un bloque o la selección |
| `assistant_fix`                          | Pedir al asistente que corrija un comando fallido |
| `assistant_suggest`                      | Pedir un comando al asistente                     |
| `show_shortcuts`                         | Abrir o cerrar la hoja de referencia de los atajos |
| `show_welcome`                           | Abrir el panel de ayuda en la página de bienvenida |
| `show_onboarding`                        | Abrir la ventana de primeros pasos                 |
| `changelog`                              | Abrir el panel de ayuda en el registro de versiones, todo el historial (sin atajo por defecto) |
| `restart`                                | Reiniciar Graphene conservando los programas (sin atajo por defecto) |
| `quit`                                   | Salir de Graphene                                 |
| `quit_quick_terminal`                    | Salir del quick terminal, solo desde su propia ventana (sin atajo por defecto) |
| `open_layout:<name>` | Abrir la disposición `<nombre>` en pestañas nuevas |
| `new_tab_profile:<name>` | Abrir una pestaña con el perfil `<nombre>` |
| `split_right_profile:<name>`, `split_down_profile:<name>` | Dividir el panel, el nuevo con el perfil `<nombre>` |
| `save_layout` | Guardar la ventana como disposición |
| `none`                                   | Quitar el atajo                                   |
