[English](../en/tmux.md) · [Français](../fr/tmux.md) · [Deutsch](../de/tmux.md) · [Italiano](../it/tmux.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Sesiones de tmux

Ejecute `tmux -CC` y cada ventana de la sesión de tmux se convierte en una pestaña de
Graphene, cada panel de tmux en un panel, con su historial, sus colores y el ratón. La sesión
sigue en tmux cuando la deja.

- [Abrir una sesión](#abrir-una-sesión)
- [Pestañas y paneles de tmux](#pestañas-y-paneles-de-tmux)
- [Dejar la sesión](#dejar-la-sesión)
- [Límites](#límites)

## Abrir una sesión

Se necesita tmux 3.2 o posterior, en la máquina donde se ejecuta: la suya, o un host al que se
accede con `ssh`. Con una versión anterior, Graphene abandona de inmediato el modo de control, y un
aviso en la esquina de los paneles explica el motivo hasta que hace clic en él.

```bash
tmux -CC new-session -s work
```

```bash
tmux -CC attach-session -t work
```

```bash
ssh -t host tmux -CC attach-session -t work
```

El panel donde escribe el comando se convierte en el **panel de control**: muestra una tarjeta
con el nombre de la sesión, su host y su número de ventanas. Manténgalo abierto, es el enlace
con tmux. Las pestañas de la sesión se abren después de la suya.

## Pestañas y paneles de tmux

- Un icono en la pestaña distingue una pestaña de tmux de las demás. Pase el ratón por la
  pestaña para ver su sesión y su host. Su título es el nombre de la ventana de tmux.
- Cada panel se abre con el historial que guardó tmux, hasta el límite del
  [historial](configuration.md#scrollback) de Graphene.
- Escriba, pegue, seleccione, busque y use la [difusión](tabs-and-panes.md#difusión) como en
  cualquier otro panel. Un clic en un panel también le da el foco en tmux.
- Divida, cierre, mueva, redimensione, amplíe, iguale y renombre con los
  [atajos y gestos habituales](tabs-and-panes.md): Graphene se lo pide a tmux. Una pestaña nueva
  abierta desde una pestaña de tmux es una ventana nueva de la sesión. Lo que cambia en tmux
  también se ve enseguida en Graphene.
- Cerrar un panel o una pestaña de tmux **termina sus programas**, tras una confirmación cuando
  hay alguno en ejecución. Para dejarlos en marcha, [deje la sesión](#dejar-la-sesión).
- Arrastrar un panel lo mueve dentro de su sesión: a otro panel, a otra pestaña de la sesión, o a
  `+` para darle su propia ventana. El orden de las pestañas es solo el de Graphene.
- Un nombre vacío vuelve al nombre automático de tmux.
- Cambiar el tamaño de letra de un panel de tmux lo cambia en toda la sesión, y tmux ajusta sus
  ventanas al espacio disponible.
- La barra de título de un panel de tmux tiene una línea de alto.

## Dejar la sesión

- **Desacoplar**, en la tarjeta del panel de control, cierra las pestañas de la sesión. tmux
  conserva la sesión y sus programas.
- Cerrar el panel de control, o la ventana con **Detener todo**, hace lo mismo.
- **Forzar la salida** sirve cuando tmux ya no responde, por ejemplo tras perder una conexión
  `ssh`.

`tmux -CC attach-session` recupera las pestañas, con su historial.

No hace falta escribirlo cuando el panel de control sigue
[en segundo plano](tabs-and-panes.md#cierre-y-confirmación): tras un fallo, una ventana cerrada
con **Mantener en segundo plano** o una actualización de Graphene, las pestañas de la sesión
vuelven solas, tal como las tiene tmux en ese momento, con el tamaño de letra que tenían.

## Límites

- Un panel no pasa de una sesión a otra, ni entre tmux y las demás pestañas.
- Una pestaña nueva abierta con un perfil o una disposición, y los paneles abiertos con
  [`graphene ctl`](remote-control.md), quedan fuera de tmux. Una pestaña de tmux no se divide con
  un perfil, y `graphene ctl` no ve las pestañas de tmux.
- **Igualar los paneles** iguala el panel activo y sus vecinos directos, no toda la pestaña.
- Los [bloques de comandos](command-blocks.md) y el [editor de entrada](input-editor.md) no
  funcionan en los paneles de tmux.
- `tmux -CC` iniciado en un panel de tmux se abandona enseguida: use allí `tmux` sin `-CC`.
- Una vez detenidos los programas de la ventana, una [sesión restaurada](configuration.md#window)
  abre un shell en lugar del panel de control: vuelva a conectarse.
- En algunas disposiciones anidadas, tmux no tiene ningún comando para mover un borde concreto: se
  queda donde está. Mueva otro borde de la ventana, o cambie la disposición.
- Un panel que escribe más rápido de lo que Graphene lee, con más de 10 segundos de retraso, salta
  a lo que muestra ahora y al historial que guardó tmux.
- [`graphene ctl`](remote-control.md) no escribe nada en un panel de control: use
  `tmux send-keys`.
- Con tmux 3.6 o anterior, un programa que ya espera un pegado cuando se conecta recibe el texto
  pegado como si se escribiera, hasta que vuelve a mostrar su prompt.
