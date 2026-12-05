[English](../en/command-blocks.md) · [Français](../fr/command-blocks.md) · [Deutsch](../de/command-blocks.md) · [Italiano](../it/command-blocks.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Bloques de comando

Con zsh, bash o fish, Graphene agrupa cada comando y su salida en un **bloque**: una
tarjeta con una barra de color que indica si el comando tuvo éxito, y que puede
seleccionar, copiar y plegar.

- [Integración con el shell](#integración-con-el-shell)
- [Bloques](#bloques)
- [Seleccionar un bloque](#seleccionar-un-bloque)
- [Copiar un comando o su salida](#copiar-un-comando-o-su-salida)
- [Plegado](#plegado)
- [Desplazamiento](#desplazamiento)
- [Buscar en el historial](#buscar-en-el-historial)

## Integración con el shell

Los bloques necesitan saber dónde empieza y termina cada comando. Graphene lo obtiene de
un pequeño script de integración que carga en su shell al iniciarlo.

- **Shells compatibles**: zsh, bash y fish, leídos de la variable de entorno `SHELL`.
- **Nada que instalar**: sus dotfiles (`.zshrc`, `.bashrc`, `config.fish`...) no se
  modifican, y se cargan como de costumbre. Los temas de prompt como powerlevel10k
  siguen funcionando.
- **Solo el shell que inicia Graphene** está integrado. Un shell que inicie a mano
  dentro de Graphene (escribiendo `bash`, `ssh` a otra máquina) funciona como en
  cualquier terminal: sus comandos no se dividen en bloques.
- **macOS**: el shell se inicia como shell de inicio de sesión, como en Terminal.app.
  El Bash del sistema (3.2) tiene bloques pero no el [editor de entrada](input-editor.md);
  zsh, el shell por defecto de macOS, tiene soporte completo.
- Los demás shells (nushell, xonsh...) funcionan con normalidad, sin bloques.

Para iniciar el shell sin la integración, defina `GRAPHENE_SHELL_INTEGRATION=0` en el
entorno de Graphene:

```bash
GRAPHENE_SHELL_INTEGRATION=0 graphene
```

## Bloques

Cada bloque es una tarjeta que contiene el prompt y el comando que escribió, y luego su
salida. La barra de su margen izquierdo muestra su estado:

| Color de la barra | Significado                          |
|-------------------|--------------------------------------|
| Amarillo          | El comando se está ejecutando        |
| Verde             | Terminó con éxito (código de salida 0) |
| Rojo              | Falló (cualquier otro código de salida) |

Mientras el comando se ejecuta, el progreso que comunica (consulte
[Pestañas y paneles](tabs-and-panes.md#progreso)) también se dibuja en el borde
inferior de su tarjeta.

Los programas a pantalla completa (`vim`, `htop`, `less`...) funcionan como de
costumbre; su pantalla no se divide en bloques.

## Seleccionar un bloque

| Hacer esto                             | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| Seleccionar un bloque                  | Clic en su barra de estado                          |
| Seleccionar el bloque anterior / siguiente | `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown`     |

El bloque actual, el último del panel (el comando en ejecución o el prompt que espera
una entrada), también se puede seleccionar: `Ctrl+Shift+PageDown` va a él desde el
último bloque terminado, y lo selecciona directamente cuando no hay ningún bloque
seleccionado. En el bloque actual, `Ctrl+Shift+PageDown` no hace nada más. Mientras su
comando se ejecuta, se puede copiar su comando, pero su salida solo cuando el comando
ha terminado. En el prompt, no tiene nada que copiar.

El bloque seleccionado es aquel sobre el que actúan los atajos de copia y plegado. Sin
bloque seleccionado, actúan sobre el último bloque terminado.

## Copiar un comando o su salida

| Copiar                                 | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| El comando del bloque                  | `Ctrl+Shift+Alt+C`, o **Copiar el comando del bloque** en el menú del clic derecho |
| La salida del bloque                   | `Ctrl+Shift+Alt+O`, o **Copiar la salida del bloque** en el menú del clic derecho |

El texto va al portapapeles, limpiado como cualquier copia (consulte
[Selección y portapapeles](selection-and-clipboard.md#qué-se-copia)).

## Plegado

Un bloque plegado oculta su salida tras una sola línea "n líneas ocultas".

| Hacer esto                             | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| Plegar / desplegar un bloque           | Clic en el chevron de arriba a la derecha de su tarjeta, `Ctrl+Shift+Z`, o **Plegar el bloque** / **Desplegar el bloque** en el menú del clic derecho |
| Desplegar un bloque plegado            | Clic en su línea "n líneas ocultas"                 |
| Plegar todos los bloques terminados, o desplegarlos todos | `Ctrl+Shift+Alt+Z`               |

Una salida más alta que la ventana se pliega automáticamente cuando su comando termina.
Despliéguela para leerla.

## Desplazamiento

Un bloque muestra como mucho la altura de una ventana; una salida más larga se desplaza
dentro de su tarjeta.

| Hacer esto                                      | Con                                      |
|-------------------------------------------------|------------------------------------------|
| Desplazar el bloque bajo el puntero, o el historial | Rueda del ratón                      |
| Desplazar el bloque seleccionado, o el historial | `Shift+PageUp` / `Shift+PageDown`       |
| Inicio / final del historial                    | `Shift+Home` / `Shift+End` (no en el prompt) |

## Buscar en el historial

`Ctrl+Shift+F` abre una barra de búsqueda arriba a la derecha del panel activo. Busca en
todo el historial del panel mientras escribe, y resalta cada coincidencia; la
coincidencia actual destaca en otro color (dos [colores del tema](themes.md),
**Coincidencias de la búsqueda** y **Coincidencia actual de la búsqueda**).

| Hacer esto                             | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| Abrir la barra de búsqueda, o devolverle el teclado | `Ctrl+Shift+F`, o **Buscar en el historial** en la paleta de comandos |
| Ir a la coincidencia más antigua / más reciente | `Enter` / `Shift+Enter`, o los botones `↑` / `↓` |
| Cerrar la barra                        | `Escape`, o el botón `×`                            |
| Devolver el teclado al shell, con la barra abierta | Clic en el contenido del panel           |
| Devolver el teclado a la barra         | Clic en la barra, o `Ctrl+Shift+F`                  |

**Coincidencia.** La búsqueda ignora las mayúsculas por defecto. Tres interruptores
junto al campo lo cambian:

| Interruptor | Cuando está activo                                         |
|-------------|------------------------------------------------------------|
| `Aa`        | Mayúsculas y minúsculas se distinguen                      |
| `.*`        | El texto es una expresión regular (se muestra `Expresión regular no válida` mientras no se pueda analizar) |
| `ab`        | Solo coinciden palabras completas                          |

Una coincidencia puede abarcar una línea que el terminal partió.

**Filtros.** Dos selectores conservan una parte del historial; haga clic en uno para
pasar a su valor siguiente:

| Selector | Valores                                                       |
|----------|---------------------------------------------------------------|
| Zona     | **Todo**, **Comandos** (el texto del comando, sin el prompt), **Salidas** |
| Estado   | **Todos**, **Éxitos**, **Fallos** (los bloques aún en ejecución quedan fuera de los dos últimos) |

Aparecen en gris sin [integración con el shell](#integración-con-el-shell): la búsqueda
abarca entonces todo el historial, que no está dividido en bloques.

**Contador.** La barra muestra la coincidencia actual y el número de coincidencias, por
ejemplo `2/7`. Las coincidencias se cuentan desde abajo: `1` es la más reciente. `Enter`
sube, hacia las coincidencias más antiguas, y vuelve a empezar tras la más antigua. Por
encima de 10.000 coincidencias el contador muestra `10000+`.

**Ir a una coincidencia.** Cuando la barra se abre, la coincidencia actual es la más
reciente por encima del final de la vista. Ir a una coincidencia desplaza el historial,
o la salida de su bloque, para mostrarla; un bloque plegado se despliega cuando una
coincidencia de su salida pasa a ser la actual. La salida añadida mientras la barra está
abierta se une a las coincidencias sin mover la vista. `Escape` deja la vista en la
última coincidencia mostrada.

**El campo.** `Left` / `Right`, `Home` / `End`, `Backspace`, `Delete` y
`Ctrl+Backspace` (borrar una palabra) editan el texto; `Ctrl+Shift+V` pega, con los
saltos de línea convertidos en espacios. Mientras la barra tiene el teclado, nada de lo
que escriba va al shell, pero los demás atajos de Graphene siguen funcionando. Un panel
estrecho oculta primero los selectores, luego los interruptores.

**No se busca en:** la línea de comandos que está escribiendo, ni en la pantalla de un
programa a pantalla completa (`vim`, `less`, `htop`...). Mientras se ejecuta uno de esos
programas, `Ctrl+Shift+F` no hace nada, y una barra abierta se cierra.

Los atajos se pueden cambiar: consulte [Atajos de teclado](keybindings.md).
