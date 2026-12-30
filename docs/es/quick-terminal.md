[English](../en/quick-terminal.md) · [Français](../fr/quick-terminal.md) · [Deutsch](../de/quick-terminal.md) · [Italiano](../it/quick-terminal.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Quick terminal

El quick terminal es una ventana de terminal anclada a un borde de la pantalla, que se
muestra y oculta con un solo comando. Permanece residente entre dos usos: su shell sigue
ejecutándose mientras está oculto, y vuelve al instante, tal como lo dejó.

## Activar el quick terminal

El quick terminal está desactivado por defecto. Actívelo con **Activar el quick
terminal**, arriba de la sección **Quick terminal** de la
[ventana de ajustes](configuration.md#ventana-de-ajustes), o con la clave `enabled` de
la sección [`[quick_terminal]`](configuration.md#quick_terminal):

```toml
[quick_terminal]
enabled = true
```

Mientras está desactivado, los demás ajustes de esa sección están deshabilitados, con
una nota que explica por qué; se pueden volver a cambiar en cuanto lo active.

Mientras está desactivado, Graphene nunca inicia el quick terminal: ni la primera
ventana que abra, ni el atajo global, ni la entrada de inicio de sesión, y
`graphene --quick-toggle` falla con un mensaje que explica cómo activarlo. El cambio se
aplica la próxima vez que Graphene se inicie: un quick terminal ya en ejecución sigue
hasta que [salga de él](#salir-del-quick-terminal) o hasta el final de su sesión, pero
`graphene --quick-toggle` se niega en cuanto el ajuste está desactivado.

## Mostrarlo y ocultarlo

```bash
graphene --quick-toggle
```

El comando muestra el quick terminal cuando está oculto y lo oculta cuando se muestra.
Requiere `enabled = true` (consulte [Activar el quick terminal](#activar-el-quick-terminal)):
si no, indica cómo activarlo y sale con el código 1. La primera vez, inicia el proceso del quick terminal, que luego permanece en segundo plano
hasta el final de su sesión gráfica, o hasta que
[salga de él](#salir-del-quick-terminal). Asigne el comando a una tecla en su gestor de
ventanas o en los atajos de teclado de su sistema (por ejemplo `F12`).

Solo hay un quick terminal por usuario: ejecutar el comando varias veces a la vez nunca
abre un segundo.

Para mostrarlo u ocultarlo sea cual sea su estado, por ejemplo desde un script, use
[`graphene ctl show` y `graphene ctl hide`](remote-control.md#mostrar-y-ocultar-el-quick-terminal).

## Atajo global

En lugar de asignar el comando en su sistema, puede dar al quick terminal un atajo
global propio con la clave `hotkey` de la sección
[`[quick_terminal]`](configuration.md#quick_terminal), escrito como un
[atajo de teclado](configuration.md#atajos-de-teclado):

```toml
[quick_terminal]
hotkey = "Ctrl+`"
```

El atajo requiere `enabled = true` (consulte
[Activar el quick terminal](#activar-el-quick-terminal)). Funciona desde cualquier
aplicación. Mientras está definido, la primera ventana de Graphene que abra
también inicia el quick terminal en segundo plano, oculto, para que el atajo funcione al
instante, antes de cualquier `graphene --quick-toggle`. Definir el atajo en un Graphene
en ejecución, desde el archivo de configuración o la ventana de ajustes, lo inicia de
la misma manera, y también activar `enabled` mientras el atajo está definido.
Cambiarlo sustituye al anterior sin reiniciar.

Cuando el atajo no se puede registrar, porque otra aplicación ya lo usa, porque la
tecla no tiene equivalente en su sistema o porque el escritorio no lo concede, el error se registra y se muestra en el aviso
de configuración la próxima vez que aparezca el quick terminal. El quick terminal sigue
funcionando con `graphene --quick-toggle`.

- **Linux con X11**: la tecla se reconoce por el carácter que escribe en su distribución
  de teclado (`Alt` con una cifra por la tecla física de la fila de cifras).
- **Linux con Wayland**: el atajo pasa por el escritorio, mediante el
  [portal de atajos globales](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)
  (`xdg-desktop-portal`), para que funcione también desde las aplicaciones Wayland. El
  escritorio puede pedirle que lo confirme, y puede darle otra tecla: `hotkey` es entonces
  una preferencia, y la tecla se cambia en los ajustes de teclado del escritorio. Cuando
  el escritorio no tiene ese portal (Sway, por ejemplo) o no concede el atajo, el aviso de
  configuración lo dice: asigne entonces `graphene --quick-toggle` en los atajos de
  teclado de su escritorio o compositor. El portal reconoce a Graphene por su entrada de
  escritorio (`graphene.desktop`), que instalan los paquetes: sin ella, como con una
  AppImage no integrada en el escritorio, el escritorio puede rechazar el atajo.
- **macOS**: la tecla se reconoce por su posición en un teclado estadounidense. `Super`
  es la tecla Comando. `F21` a `F24`, `PrintScreen`, `Pause`, `ScrollLock` y las teclas
  `Copy`, `Paste` y `Cut` no tienen equivalente.

## Iniciar con la sesión

Con `autostart = true` en la sección [`[quick_terminal]`](configuration.md#quick_terminal),
o **Iniciar con la sesión** marcado en la ventana de ajustes, el quick terminal se
inicia oculto al iniciar sesión, sin abrir ninguna ventana de Graphene. Graphene crea la
entrada al instante y la elimina cuando el ajuste se desactiva, y la vuelve a poner en
cada inicio si se borró o si el ejecutable de Graphene se movió. La entrada solo existe
mientras el quick terminal está activado (`enabled = true`): desactivarlo elimina la
entrada, sin cambiar `autostart`.

- **Linux**, con X11 y Wayland: `graphene-quick-terminal.desktop` en `$XDG_CONFIG_HOME/autostart/`
  (`~/.config/autostart/` por defecto). Para una AppImage, inicia el archivo AppImage.
- **macOS**: `dev.marmotz.graphene.quick-terminal.plist` en `~/Library/LaunchAgents/`.

Al quick terminal residente solo se llega con un atajo: defina un
[atajo global](#atajo-global) o asigne `graphene --quick-toggle` en su sistema. Con
Wayland sin XWayland, donde el quick terminal no está disponible, el ajuste no hace nada.

## Deslizamiento, foco y cierre

El quick terminal se desliza desde su borde al mostrarse y vuelve a salir al ocultarse,
en 150 ms por defecto (`animation_ms`, `0` para mostrarlo y ocultarlo de golpe). Volver
a alternarlo mientras se desliza lo hace volver desde donde está.

Cuando pierde el foco, en favor de otra aplicación, se oculta tras un breve retardo
(`hide_on_focus_loss`, activado por defecto). Sigue visible mientras la
[ventana de ajustes](configuration.md#ventana-de-ajustes) tiene el foco.

Cerrarlo, con su último panel, con la salida del shell o con el atajo de la ventana, no
termina el quick terminal: se oculta, y la próxima vez vuelve con una sola pestaña
nueva, con su shell en su directorio personal. La confirmación que se pide cuando un
programa aún se ejecuta es la misma que para una ventana normal.

En [pantalla completa](tabs-and-panes.md#ventanas), el quick terminal sigue así cuando lo
ocultas y lo vuelves a mostrar, y no se desliza.

## Salir del quick terminal

Para terminar el propio proceso del quick terminal, sin esperar al final de su sesión:

```bash
graphene --quick-quit
```

También puede ejecutar **Salir del quick terminal** desde la paleta de comandos o el
menú del clic derecho del quick terminal, o asignar la
[acción](keybindings.md#nombres-de-las-acciones) `quit_quick_terminal` a un atajo.
**Salir de Graphene**, en el mismo menú, solo lo cierra como se describe arriba.

Sus programas se detienen. Cuando alguno aún se ejecuta, el quick terminal se muestra y
pide primero una confirmación, como al cerrarlo
([`window.on_close`](configuration.md#window) en `"stop"` la omite).

El comando no hace nada cuando no se ejecuta ningún quick terminal, nunca inicia uno, y
también funciona mientras el quick terminal está desactivado. El quick terminal vuelve
con el siguiente `graphene --quick-toggle`, en su próximo inicio de sesión con
`autostart`, o con la siguiente ventana de Graphene mientras haya un atajo global
definido. Hasta entonces, el atajo global no hace nada.

## Reinicio tras una actualización

El quick terminal se ejecuta hasta el final de su sesión, así que sigue ejecutando la
versión anterior tras una actualización. Su
[aviso](configuration.md#reinicio-tras-una-actualización) ofrece entonces reiniciarlo:
vuelve con la nueva versión con sus pestañas y sus programas. También lo hace por sí
mismo, oculto si lo estaba, en cuanto se abre una ventana de la nueva versión.

## Restauración de la sesión

Con [`window.startup = "session"`](configuration.md#window), el quick terminal
guarda sus pestañas como una ventana normal, y las vuelve a abrir la próxima vez que se
inicia su proceso, con `graphene --quick-toggle`, el atajo global o al iniciar sesión.
Cada panel inicia un shell nuevo en su directorio guardado. Su posición y tamaño siguen
viniendo de la sección [`[quick_terminal]`](configuration.md#quick_terminal).

El quick terminal y las ventanas normales se restauran por separado: iniciar el quick
terminal nunca vuelve a abrir una ventana normal, y un quick terminal residente no
impide que las ventanas normales se vuelvan a abrir en el siguiente inicio. Tras
cerrarlo, la única pestaña nueva con la que vuelve a empezar se guarda al instante: un
reinicio no trae de vuelta las pestañas cerradas.

## Dónde aparece

El quick terminal cubre una parte de la pantalla contra uno de sus bordes, fijada en la
sección [`[quick_terminal]`](configuration.md#quick_terminal) de la configuración o en
la sección **Quick terminal** de la ventana de ajustes:

- `edge`: el borde al que está anclado, `top` por defecto;
- `size`: la parte de la pantalla que cubre, 40% por defecto;
- `screen`: la pantalla en la que aparece, la que está bajo el cursor del ratón por
  defecto. La ventana de ajustes ofrece la pantalla bajo el cursor, la pantalla
  principal y las pantallas conectadas cuando se abre.

Estos ajustes se aplican la próxima vez que se muestra. No tiene barra de título, se
queda por encima de las demás ventanas, y aparece en todos los escritorios. Está fuera
de la barra de tareas en Linux, fuera del Dock y del selector de aplicaciones en macOS.

## Plataformas

- **macOS**: el quick terminal aparece en el Space actual, por encima de las
  aplicaciones a pantalla completa, debajo de la barra de menús.
- **Linux con X11**: el quick terminal cubre todo el borde de la pantalla, por encima de
  los paneles del escritorio. Es una ventana de tipo dock: el gestor de ventanas no le
  aplica ningún efecto de apertura y le deja deslizarse desde fuera de la pantalla.
- **Linux con Wayland**: el quick terminal funciona a través de XWayland, el servidor X
  de la sesión Wayland, sin nada que configurar. Las demás ventanas de Graphene siguen
  siendo ventanas Wayland nativas, y los programas iniciados en el quick terminal
  conservan la sesión Wayland. Su [atajo global](#atajo-global) pasa por el portal del
  escritorio. Sin XWayland (`DISPLAY` vacío), `graphene --quick-toggle` muestra
  `the quick terminal needs XWayland under Wayland, and no X server is available (DISPLAY is empty)`
  y sale con el código 1.
