[English](../en/remote-control.md) · [Français](../fr/remote-control.md) · [Deutsch](../de/remote-control.md) · [Italiano](../it/remote-control.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Control remoto

El comando `graphene ctl` se comunica con el Graphene en ejecución desde un shell o un
script. Lista las ventanas, las pestañas y los paneles, los abre, los cierra, les da el foco,
escribe en ellos, lee su texto e indica lo que ocurre en ellos.

`graphene ctl --help` lista las acciones, y `graphene ctl <acción> --help` las opciones de
una de ellas.

## Listar las ventanas, pestañas y paneles

```bash
graphene ctl list
```

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  build  [focused]
├─ tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  build  [active]
│  ├─ pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  build  cwd:/home/ada/app  cmd:cargo build  [active]
│  └─ pane 0197a3c4-08d7-7e42-b6c1-5a4b3c2d1e0f  ~/app  cwd:/home/ada/app
└─ tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60  ~
   └─ pane 0197a3c5-91a9-7d14-8e9f-7c6b5a493827  ~  cwd:/home/ada  [active]
```

Cada línea da un identificador, un título y, para un panel, su directorio (`cwd:`) y el
comando que se ejecuta en él (`cmd:`). Sin la
[integración con el shell](command-blocks.md#integración-con-el-shell), el comando es solo el nombre del
programa. Las marcas entre corchetes indican lo que es particular:

| Marca                     | Significado                                                          |
|---------------------------|----------------------------------------------------------------------|
| `focused`                 | La ventana tiene el foco del teclado                                 |
| `active`                  | La pestaña que muestra la ventana, el panel con el foco en su pestaña |
| `quick terminal`          | La ventana es el [quick terminal](quick-terminal.md)                 |
| `hidden`                  | El quick terminal se está ejecutando, pero no está en la pantalla    |
| `detached`                | La ventana está cerrada, con sus programas conservados en segundo plano |
| `not responding`          | La ventana no respondió en 2 segundos: sus pestañas no se listan     |
| `too old to be controlled` | La ventana usa una versión sin control remoto: sus pestañas no se listan |

Un identificador es el mismo mientras exista su ventana, pestaña o panel, incluso cuando la
ventana se cierra conservando sus programas y luego se recupera. Los programas de un panel
encuentran su identificador en la variable `GRAPHENE_PANE_ID`.

## Elegir un destino

| Opción            | Destino                                                                 |
|-------------------|-------------------------------------------------------------------------|
| `--window <id>`   | La ventana con este identificador                                       |
| `--tab <id>`      | La pestaña con este identificador                                       |
| `--pane <id>`     | El panel con este identificador                                         |
| `--match <filtro>` | Los paneles que coinciden; repítala para añadir condiciones, que deben cumplirse todas |

| Filtro          | Coincide con                                                              |
|-----------------|---------------------------------------------------------------------------|
| `title:<texto>` | Un título del panel o de su pestaña que contiene el texto                 |
| `cwd:<texto>`   | Un directorio que contiene el texto; un `~` inicial es su carpeta personal |
| `cmd:<texto>`   | Un comando en ejecución que contiene el texto                             |
| `kind:<tipo>`   | `quick` para el quick terminal, `normal` para las demás ventanas          |

```bash
graphene ctl list --match cwd:~/app
graphene ctl list --match title:build --match cmd:cargo
graphene ctl list --match kind:quick
graphene ctl list --pane "$GRAPHENE_PANE_ID"
```

El texto se busca tal cual, distinguiendo mayúsculas y minúsculas. Cuando nada coincide, el
comando muestra un error y termina con el código 1.

`list` muestra todo lo que coincide, y todo si no hay destino. Las acciones siguientes
aceptan un solo destino, salvo `new-window` y `watch`, que no aceptan ninguno:

- Sin destino, se aplican al panel donde se ejecuta el comando o, fuera de Graphene, al
  panel activo de la última ventana que tuvo el foco. Un
  [quick terminal](quick-terminal.md) oculto va después de las ventanas en pantalla.
- Una ventana designa su pestaña activa, y una pestaña su panel activo.
- Cuando `--match` encuentra varios destinos, no se hace nada: el error los lista con sus
  identificadores.

## Abrir ventanas, pestañas y paneles

```bash
graphene ctl new-window --cwd ~/app
graphene ctl new-tab --title logs --cwd /var/log -- tail -f syslog
graphene ctl split --direction down --ratio 0.3
graphene ctl new-tab --profile prod
graphene ctl open-layout dev
```

`new-window` abre una ventana, `new-tab` una pestaña en la ventana de destino, y `split`
corta en dos el panel de destino. El panel nuevo toma el
[perfil predeterminado](profiles-and-layouts.md#perfil-predeterminado), o el de `--profile`.
Ejecuta el programa escrito después de `--`, si no el de su perfil o su shell, y toma el
foco. `open-layout` abre las pestañas de una
[disposición](profiles-and-layouts.md#archivos-de-disposición) después de las de la ventana de destino.

`new-window` inicia Graphene cuando no se está ejecutando. También `new-tab` y `open-layout`
sin destino, que abren una ventana cuando no hay ninguna en pantalla, aunque haya un quick
terminal oculto. La ventana se abre junto a las separadas, sin recuperarlas, y queda fuera
de la [sesión guardada](configuration.md#window).

| Opción               | Acción             | Efecto                                                                           |
|----------------------|--------------------|----------------------------------------------------------------------------------|
| `--cwd <carpeta>`    | `new-window`, `new-tab`, `split` | Empieza en esta carpeta, en lugar de la del perfil, si no del panel activo o, para `new-window`, del comando |
| `--title <texto>`    | `new-window`, `new-tab` | Da nombre a la pestaña                                                      |
| `--profile <nombre>` | `new-window`, `new-tab`, `split` | Usa este [perfil](profiles-and-layouts.md); `--cwd` y el programa después de `--` prevalecen sobre los suyos |
| `--layout <nombre>`  | `new-window`       | Abre las pestañas de esta disposición. Solo `--cwd` la acompaña, para los paneles a los que la disposición no da carpeta |
| `--direction <lado>` | `split`            | Pone el panel nuevo a la derecha (`right`, por defecto) o debajo (`down`)        |
| `--ratio <número>`   | `split`            | Da al panel nuevo esta parte del panel dividido, entre 0 y 1 (`0.5` por defecto) |

Muestran los identificadores de la ventana, la pestaña y el panel nuevo:

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04
tab 0197a3c8-22b1-7c40-a5d6-4e3f2a1b0c9d
pane 0197a3c8-22b0-7f12-91c3-8d7e6f5a4b3c
```

Una disposición muestra los identificadores de todas las pestañas que abrió, cada una seguida
de sus paneles.

Un perfil o una disposición que no existe, o un archivo de disposición que no da nada que
abrir, es un error: no se abre nada. Con un error menor en el archivo, el resto se abre y el
aviso superior de la ventana indica lo que falla.

## Dar el foco y cerrar

```bash
graphene ctl focus --match title:logs
graphene ctl close --tab 0197a3c8-22b1-7c40-a5d6-4e3f2a1b0c9d
```

Ambas se aplican a la ventana de `--window` (o de `--match kind:`), a la pestaña de `--tab`,
o si no a un panel.

- `focus` muestra el destino y trae su ventana al frente. En Wayland, el escritorio puede
  dejar la ventana detrás de las demás: el comando lo indica.
- `close` nunca pide confirmación, ni siquiera con un programa en ejecución. Una ventana
  sigue [`on_close`](tabs-and-panes.md#cierre-y-confirmación): sus programas continúan en
  segundo plano con `keep`, y se detienen con `stop` igual que con `ask`.

## Escribir en un panel

```bash
graphene ctl send-text --match cwd:~/app $'cargo test\n'
graphene ctl send-text --stdin --pane "$pane" < commands.txt
graphene ctl send-key --match title:build ctrl+c up enter
```

`send-text` escribe el texto tal cual, o el de su entrada estándar con `--stdin` (1 MiB como
máximo). Un salto de línea pulsa `Intro`: sin él, el shell espera con el texto en su prompt.
`send-key` pulsa teclas una tras otra, escritas como en los
[atajos de teclado](keybindings.md). Escriba `--` antes de un texto que empieza por un guion.

Solo el panel de destino los recibe, incluso cuando la entrada va a varios paneles.

## Leer un panel

```bash
graphene ctl get-text --match title:build
graphene ctl get-text --pane "$pane" --history > history.txt
graphene ctl get-text --pane "$pane" --block 1 --ansi
```

`get-text` muestra el texto del panel de destino:

| Opción             | Texto                                                                           |
|--------------------|---------------------------------------------------------------------------------|
| `--screen`         | Las últimas líneas, tantas como tiene la pantalla, desde el último borrado (por defecto) |
| `--history`        | Todo lo que guarda el panel, incluidos los [bloques plegados](command-blocks.md) |
| `--block <número>` | Un bloque de comando terminado: `1` es el último, `2` el anterior                |
| `--ansi`           | Conserva los colores y atributos, como secuencias ANSI; se combina con las otras opciones |

- Las líneas cortadas por el ancho del panel se vuelven a unir, y se quitan los espacios de
  su final, como al copiarlas.
- Las líneas no dependen de lo que haya desplazado o plegado en la ventana. Un programa a
  pantalla completa, como un editor, da su propia pantalla.
- Un bloque es su comando, su salida y cómo terminó. El comando en ejecución no cuenta: su
  salida está en la pantalla y el historial. La salida es la que copiaría, sin la sangría
  común a todas sus líneas; `--ansi` la conserva.

```text
cargo test
error: could not compile `app`
[exit code 101]
```

Los bloques necesitan la [integración con el shell](command-blocks.md#integración-con-el-shell).

## Actuar sobre una ventana separada

Una ventana cerrada conservando sus programas en segundo plano también responde, sin abrirse:

```bash
graphene ctl get-text --match title:build
graphene ctl show --match title:build
```

- `send-text`, `send-key` y `get-text` funcionan como en una ventana abierta.
- `close` detiene los programas del panel, la pestaña o la ventana, sea cual sea el valor de
  `on_close`.
- `show` vuelve a abrir la ventana, con sus programas aún en ejecución. Una ventana ya
  abierta queda como está.
- `new-tab`, `open-layout`, `split` y `focus` se rechazan: vuelva a abrir antes la ventana con `show`.

`get-text` y `send-key` recorren toda la salida conservada del panel: tras una salida muy
larga, pueden tardar unos segundos. Se abandonan con un error al cabo de 10 segundos.

## Mostrar y ocultar el quick terminal

```bash
graphene ctl show --match kind:quick
graphene ctl hide --match kind:quick
```

El [quick terminal](quick-terminal.md) responde como cualquier otra ventana, con
`kind:quick` para designarlo. Dos acciones lo muestran y lo ocultan:

- `show` lo desliza en la pantalla y le da el foco. Cuando no se está ejecutando, `show` lo
  inicia, y Graphene con él. Debe estar
  [activado](quick-terminal.md#activar-el-quick-terminal).
- `hide` lo desliza fuera de la pantalla; sus programas continúan. Falla cuando el quick
  terminal no se está ejecutando, y en cualquier otra ventana.

A diferencia de `graphene --quick-toggle`, se pueden repetir: `show` nunca oculta un quick
terminal visible, y `hide` nunca lo muestra. Mientras está oculto, las demás acciones
funcionan en él sin mostrarlo, salvo `focus`.

## Seguir lo que ocurre

```bash
graphene ctl watch
graphene ctl watch --event command-finished --event pane-exited
```

`watch` muestra una línea por evento, en cuanto llega, hasta que pulse `Ctrl+C`. `--event`
solo conserva los eventos de un tipo; repítalo para conservar varios.

```text
tab-opened  window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60
command-finished  window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  [exit code 101]  4.2s  cargo test
```

| Evento                       | Cuándo                                                                                                              | Campos de `--json`, además de `type` y `window` |
|------------------------------|---------------------------------------------------------------------------------------------------------------------|-------------------------------------------------|
| `window-opened`              | Se abrió una ventana, o se volvió a abrir una separada                                                              | Ninguno |
| `window-detached`            | Se cerró una ventana, con sus programas conservados en segundo plano                                                | Ninguno |
| `window-closed`              | Se cerró una ventana, o terminó el último programa de una separada                                                  | Ninguno |
| `tab-opened`, `tab-closed`   | Se abrió o se cerró una pestaña                                                                                     | `tab` |
| `pane-opened`, `pane-closed` | Se abrió o se cerró un panel                                                                                        | `tab`, `pane` |
| `pane-exited`                | El programa de un panel terminó por sí solo                                                                         | `pane`, `exit_code` (`null` cuando lo detuvo una señal) |
| `command-finished`           | Terminó un comando en un panel (necesita la [integración con el shell](command-blocks.md#integración-con-el-shell)) | `tab`, `pane`, `command`, `exit_code` (`null` si se desconoce), `duration_ms` |
| `focus-changed`              | Otro panel recibió el foco del teclado                                                                              | `tab`, `pane` |

- Una ventana que se abre o se cierra con sus pestañas y paneles solo da el evento de la
  ventana.
- `pane-exited` precede al `pane-closed` de su panel, o al `window-closed` de su ventana. Un
  panel que usted cierra no da ningún `pane-exited`.
- Mostrar el quick terminal da `focus-changed` una vez que tiene el foco; ocultarlo no da
  ningún evento propio.
- Un panel movido a otra pestaña no se abre ni se cierra; solo puede hacerlo su pestaña.
- En una ventana separada, los comandos no se siguen: solo se indican los programas que
  terminan y lo que se cierra.

Con `--json`, cada línea es un objeto JSON:

```bash
graphene ctl watch --event command-finished --json | jq -r '"\(.exit_code) \(.command)"'
```

`watch` no inicia Graphene, y termina con el código de salida 3 cuando Graphene se detiene o
su proceso en segundo plano se actualiza o se reinicia: vuelva a ejecutarlo para continuar.
Si lo que lee su salida es demasiado lento, termina con un error en lugar de saltarse
eventos. Mientras se ejecuta, el proceso en segundo plano sigue en ejecución, incluso sin
ninguna ventana.

## Usarlo en un script

`--json` muestra un objeto JSON. El de `list` contiene `windows`, cada una con sus `tabs`,
cada una con sus `panes`.

```bash
graphene ctl list --json
```

| Objeto  | Campos                                                                            |
|---------|-----------------------------------------------------------------------------------|
| Ventana | `id`, `kind` (`normal` o `quick`), `title`, `attached` (`false` cuando está separada), `hidden` (`true` para un quick terminal oculto), `focused`, `focused_at_ms` (último foco, en milisegundos desde 1970, o `null`), `controllable`, `responding`, `tabs` |
| Pestaña | `id`, `title`, `active`, `panes`                                                  |
| Panel   | `id`, `title`, `cwd` y `command` (`null` cuando se desconocen), `active`          |

`new-window`, `new-tab`, `open-layout` y `split` muestran los identificadores `window`, `tab`
y `pane`; una disposición da los que muestra, y `tabs`, todas las pestañas abiertas, con su
identificador `tab` y los de sus `panes`. `focus` muestra `raised`, `false` cuando la ventana
puede haber quedado detrás de las demás; `get-text` muestra `text` o, para un bloque,
`command` (`null` si está vacío), `output`, `status` (`success`, `failure`, `unknown`,
`cancelled` o `empty`) y `exit_code` (`null` si se desconoce); las otras acciones muestran un
objeto vacío.

```bash
pane=$(graphene ctl split --json | jq -r .pane)
graphene ctl send-text --pane "$pane" $'make\n'
graphene ctl get-text --pane "$pane" --block 1 --json | jq .exit_code
```

`send-text` no espera a que termine el comando: hasta entonces, el bloque 1 es el anterior.

Los errores van a la salida de error, y el código de salida los distingue:

| Código | Significado                                                                        |
|--------|------------------------------------------------------------------------------------|
| 0      | Hecho                                                                              |
| 1      | Rechazado: ningún destino o varios coinciden, o la acción es imposible             |
| 2      | Argumentos incorrectos                                                             |
| 3      | Graphene no se está ejecutando, y solo `new-window`, `new-tab`, `open-layout` y `show --match kind:quick` lo inician; o se detuvo durante `watch` |
| 4      | El control remoto está desactivado                                                 |

## Desactivarlo

Solo su propio usuario puede usar `graphene ctl` con sus ventanas. Para negarlo también a
sus programas, desactive **Permitir el control remoto** en la sección **Ventana** de la
[ventana de ajustes](configuration.md#ventana-de-ajustes), o escriba en `config.toml`:

```toml
[window]
remote_control = false
```

El cambio se aplica al comando siguiente, sin reiniciar Graphene. Un `watch` en ejecución
termina con el evento siguiente.

## Límites

- Un historial de más de unos 80 MB, colores incluidos, se rechaza: lea la pantalla o un
  bloque.
- Una ventana que no responde en 2 segundos se abandona con un error, pero aún puede
  realizar la acción más tarde. El envío del texto de un panel (`get-text`) dispone de
  10 segundos, igual que una ventana nueva, o reabierta, para abrirse.
- Una ventana que ejecuta ella misma sus programas, como dice el aviso en su parte superior
  (consulte [Cierre](tabs-and-panes.md#cierre-y-confirmación)), no se lista.
- Tras una actualización de Graphene, el primer `graphene ctl` pasa el proceso en segundo
  plano a la nueva versión, como hace abrir una ventana: las ventanas de la versión anterior
  se cierran y se vuelven a abrir, con sus programas aún en ejecución.
- `send-text` y `send-key` se rechazan en el panel de control de una
  [sesión de tmux](tmux.md), que ejecutaría lo escrito como sus comandos: use
  `tmux send-keys`.
