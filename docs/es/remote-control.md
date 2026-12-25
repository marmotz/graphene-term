[English](../en/remote-control.md) · [Français](../fr/remote-control.md) · [Deutsch](../de/remote-control.md) · [Italiano](../it/remote-control.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Control remoto

El comando `graphene ctl` se comunica con el Graphene en ejecución desde un shell o un
script. Lista las ventanas, las pestañas y los paneles, con sus directorios y los comandos
en ejecución.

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
| `detached`                | La ventana está cerrada, con sus programas conservados en segundo plano |
| `not responding`          | La ventana no respondió en 2 segundos: sus pestañas no se listan     |
| `too old to be controlled` | La ventana usa una versión sin control remoto: sus pestañas no se listan |

Un identificador es el mismo mientras exista su ventana, pestaña o panel, incluso cuando la
ventana se cierra conservando sus programas y luego se recupera. Los programas de un panel
encuentran su identificador en la variable `GRAPHENE_PANE_ID`.

## Elegir qué listar

| Opción            | Conserva                                                                |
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

## Usarlo en un script

`--json` muestra un objeto JSON: `windows`, cada una con sus `tabs`, cada una con sus
`panes`.

```bash
graphene ctl list --json
```

| Objeto  | Campos                                                                            |
|---------|-----------------------------------------------------------------------------------|
| Ventana | `id`, `kind` (`normal` o `quick`), `title`, `attached` (`false` cuando está separada), `focused`, `focused_at_ms` (último foco, en milisegundos desde 1970, o `null`), `controllable`, `responding`, `tabs` |
| Pestaña | `id`, `title`, `active`, `panes`                                                  |
| Panel   | `id`, `title`, `cwd` y `command` (`null` cuando se desconocen), `active`          |

Los errores van a la salida de error, y el código de salida los distingue:

| Código | Significado                                                                        |
|--------|------------------------------------------------------------------------------------|
| 0      | Hecho                                                                              |
| 1      | Rechazado: nada coincide, o el Graphene en ejecución no puede responder            |
| 2      | Argumentos incorrectos                                                             |
| 3      | Graphene no se está ejecutando: `graphene ctl list` nunca lo inicia                |
| 4      | El control remoto está desactivado                                                 |

## Desactivarlo

Solo su propio usuario puede usar `graphene ctl` con sus ventanas. Para negarlo también a
sus programas, desactive **Permitir el control remoto** en la sección **Ventana** de la
[pestaña de ajustes](configuration.md#pestaña-de-ajustes), o escriba en `config.toml`:

```toml
[window]
remote_control = false
```

El cambio se aplica al comando siguiente, sin reiniciar Graphene.

## Límites

- Una ventana que ejecuta ella misma sus programas, como dice el aviso en su parte superior
  (consulte [Cierre](tabs-and-panes.md#cierre-y-confirmación)), no se lista.
- Tras una actualización de Graphene, el primer `graphene ctl` pasa el proceso en segundo
  plano a la nueva versión, como hace abrir una ventana: las ventanas de la versión anterior
  se cierran y se vuelven a abrir, con sus programas aún en ejecución.
