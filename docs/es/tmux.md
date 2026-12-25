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
accede con `ssh`.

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
- tmux decide los paneles y sus tamaños: lo que se divide, cierra, renombra o amplía en tmux se
  ve enseguida en Graphene. tmux ajusta sus ventanas a la de Graphene.
- La barra de título de un panel de tmux tiene una línea de alto.

## Dejar la sesión

- **Desacoplar**, en la tarjeta del panel de control, cierra las pestañas de la sesión. tmux
  conserva la sesión y sus programas.
- Cerrar el panel de control hace lo mismo.
- **Forzar la salida** sirve cuando tmux ya no responde.

`tmux -CC attach-session` recupera las pestañas, con su historial.

## Límites

- Divida, cierre, renombre, mueva, redimensione y amplíe un panel o una pestaña de tmux desde
  tmux: Graphene ignora por ahora estas acciones en ellos. Una pestaña nueva se abre fuera de
  tmux.
- El tamaño de letra de un panel de tmux es el de la ventana.
- Los [bloques de comandos](command-blocks.md) y el [editor de entrada](input-editor.md) no
  funcionan en los paneles de tmux.
- `tmux -CC` iniciado en un panel de tmux se abandona enseguida: use allí `tmux` sin `-CC`.
- Las pestañas de tmux no forman parte de la sesión restaurada: vuelva a conectarse.
- Con tmux 3.6 o anterior, un programa que ya espera un pegado cuando se conecta recibe el texto
  pegado como si se escribiera, hasta que vuelve a mostrar su prompt.
