[English](../en/input-editor.md) · [Français](../fr/input-editor.md) · [Deutsch](../de/input-editor.md) · [Italiano](../it/input-editor.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Editor de entrada

En el prompt del shell, Graphene le permite editar la línea de comandos como en un
editor de texto: haga clic para mover el cursor, seleccione con el teclado, sustituya
una selección escribiendo.

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

- [Cuándo está disponible](#cuándo-está-disponible)
- [Atajos en el prompt](#atajos-en-el-prompt)
- [Atajos en macOS](#atajos-en-macos)
- [Seleccionar y reemplazar](#seleccionar-y-reemplazar)
- [Métodos de entrada (IME)](#métodos-de-entrada-ime)
- [Límites](#límites)

## Cuándo está disponible

El editor de entrada funciona en el prompt de zsh, bash o fish iniciados por Graphene con
su [integración con el shell](command-blocks.md#integración-con-el-shell). Está
desactivado mientras se ejecuta un comando, dentro de programas a pantalla completa, y
en shells sin la integración: ahí, cada tecla va al programa como en cualquier
terminal.

Su shell conserva el control total de la línea de comandos: el autocompletado (`Tab`),
el historial (`Up` / `Down`) y sus propios atajos funcionan como de costumbre.

## Atajos en el prompt

| Teclas                          | Acción                                        |
|---------------------------------|-----------------------------------------------|
| Clic izquierdo en la línea de comandos | Mover el cursor ahí                    |
| `Ctrl+Left` / `Ctrl+Right`      | Inicio de la palabra anterior / siguiente     |
| `Ctrl+Backspace` / `Ctrl+Delete` | Borrar la palabra antes / después del cursor |
| `Home` / `End`                  | Inicio / final de la línea                    |
| `Ctrl+Home` / `Ctrl+End`        | Inicio / final de un comando de varias líneas |
| `Shift+Left` / `Shift+Right`    | Ampliar la selección un carácter              |
| `Shift+Up` / `Shift+Down`       | Ampliar la selección una línea                |
| `Shift+Home` / `Shift+End`      | Ampliar la selección hasta el inicio / final de la línea |
| `Ctrl+Shift+Left` / `Ctrl+Shift+Right` | Ampliar la selección hasta el inicio / final de una palabra |
| `Ctrl+A`                        | Seleccionar toda la línea de comandos         |
| `Shift+Enter`                   | Nueva línea, sin ejecutar el comando          |

Con varios paneles en la pestaña, `Ctrl+Shift+Left` / `Right` mueven en cambio el foco
entre paneles (consulte [Pestañas y paneles](tabs-and-panes.md#paneles)).

En el prompt, `Ctrl+A` selecciona la línea de comandos en lugar de ir a su inicio como
suelen hacer los shells: use `Home` para eso. Estos atajos del prompt no se pueden
cambiar en la configuración.

## Atajos en macOS

En macOS el prompt sigue las teclas de edición del sistema. Las teclas `Ctrl` (`Ctrl+A`,
`Ctrl+Left`...) no se interceptan: van al shell. El clic, `Home` / `End`, `Shift` con las
flechas, `Home` o `End`, y `Shift+Enter` funcionan como arriba.

| Teclas                                      | Acción                                             |
|---------------------------------------------|----------------------------------------------------|
| `Alt+Left` / `Alt+Right`                    | Inicio de la palabra anterior / siguiente          |
| `Alt+Backspace` / `Alt+Delete`              | Borrar la palabra antes / después del cursor       |
| `Cmd+Left` / `Cmd+Right`                    | Inicio / final de la línea                         |
| `Cmd+Up` / `Cmd+Down`                       | Inicio / final de un comando de varias líneas      |
| `Alt+Shift+Left` / `Alt+Shift+Right`        | Ampliar la selección hasta el inicio / final de una palabra |
| `Cmd+Shift+Left` / `Cmd+Shift+Right`        | Ampliar la selección hasta el inicio / final de la línea |
| `Cmd+A`                                     | Seleccionar toda la línea de comandos              |

`Alt` es la tecla Opción. `Cmd+Shift+Up` / `Down` seleccionan bloques de comandos, como
en todo el panel.

## Seleccionar y reemplazar

Una selección en la línea de comandos es una selección normal: `Ctrl+Shift+C` la copia,
y en Linux también rellena la selección primaria (pegado con clic central). En fish, los
espacios que dibuja delante de las líneas siguientes de un comando de varias líneas no
se copian.

Escribir, `Backspace`, `Delete`, `Ctrl+Backspace`, `Ctrl+Delete` o `Shift+Enter` sobre
una selección en la línea de comandos la sustituye, como en un editor. Una selección
que llega a la salida por encima del prompt no se sustituye: se borra y la tecla va al
shell como de costumbre.

## Métodos de entrada (IME)

Graphene escribe a través del método de entrada de su sistema (fcitx5 o IBus en Linux,
fuentes de entrada en macOS): texto chino, japonés y coreano, emoji, caracteres
compuestos.

- **En un panel**, el texto en composición se dibuja en el cursor, subrayado. En el
  prompt, el texto a su derecha se desplaza para hacerle sitio; en los programas a
  pantalla completa se dibuja sobre la pantalla. La ventana de candidatos se abre donde
  empieza la composición.
- **El texto confirmado** va al panel activo, o a todos los paneles durante la
  [difusión](tabs-and-panes.md#difusión). En el prompt sustituye una selección en la
  línea de comandos, como al escribir. Nunca activa un atajo de teclado.
- **En la paleta de comandos**, el texto en composición se muestra tras su búsqueda,
  subrayado, y filtra la lista una vez confirmado.
- **En el campo de [búsqueda en el historial](command-blocks.md#buscar-en-el-historial)**,
  el texto en composición se muestra en el campo, subrayado, y entra en él una vez
  confirmado. La ventana de candidatos se abre ahí.
- **En el cuadro que pide un nombre** (pestaña, marcador, disposición), el texto en
  composición se muestra en el campo, subrayado, y entra en él una vez confirmado.
- **En la pestaña de ajustes**, los campos de texto también usan el método de entrada.

Mover el foco (otro panel, la paleta, la barra de búsqueda, otra ventana) descarta el
texto en composición. Para escribir sin el método de entrada, desactive
**Método de entrada (IME)** en la sección **Teclado** de la pestaña de ajustes, o
defina `ime = false` en [`[keyboard]`](configuration.md#keyboard).

## Límites

- En un prompt de continuación (`>`, tras una línea terminada en `\` o con una comilla
  abierta en zsh o bash), las líneas ya introducidas ya no se pueden editar: `Ctrl+A`
  selecciona solo la línea actual.
- Una autosugerencia en gris (fish, zsh-autosuggestions) aún no forma parte de su línea
  de comandos: una selección arrastrada sobre ella puede borrar más de lo seleccionado.
  La función de deshacer de su shell restaura la línea.
- En macOS, el Bash del sistema (3.2) no puede usar el editor de entrada: el prompt se
  comporta como en un terminal sencillo. Use zsh (el shell por defecto de macOS) o un
  Bash más reciente.
- El texto en composición no se muestra en el campo de búsqueda en el historial, solo
  el texto confirmado. El cuadro para renombrar una pestaña, los diálogos y los menús
  contextuales ignoran el método de entrada.
- En la paleta de comandos, el cursor de texto se queda tras el texto en composición.
