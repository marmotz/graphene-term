[English](../en/effects.md) · [Français](../fr/effects.md) · [Deutsch](../de/effects.md) · [Italiano](../it/effects.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Efectos visuales

Graphene puede animar el cursor de texto. Los efectos están desactivados por defecto: el
terminal dibuja entonces exactamente como sin ellos y nunca se despierta por ellos.

## Efectos del cursor

Elija un efecto con `cursor` en la sección [`[effects]`](configuration.md#effects):

```toml
[effects]
cursor = "trail"
```

| Valor     | Efecto |
|-----------|--------|
| `"off"`   | Sin efecto (por defecto). |
| `"trail"` | Una estela sigue al cursor cuando se mueve y desaparece en un cuarto de segundo. Toma el color del cursor. |

El efecto se dibuja solo en el panel activo, sobre su texto y bajo los diálogos. Se
detiene cuando la ventana no tiene el foco.

## Movimiento reducido

`reduced_motion = true` desactiva todas las animaciones, sea cual sea el valor de
`cursor`:

```toml
[effects]
reduced_motion = true
```
