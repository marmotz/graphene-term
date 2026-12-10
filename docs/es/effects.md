[English](../en/effects.md) · [Français](../fr/effects.md) · [Deutsch](../de/effects.md) · [Italiano](../it/effects.md)

> Traducido por IA a partir de la versión en inglés, sin revisar.

# Efectos visuales

Graphene puede animar el cursor de texto y cambiar el aspecto de la ventana. Los efectos están desactivados por defecto: el
terminal dibuja entonces exactamente como sin ellos y nunca se despierta por ellos.

También puede elegir los efectos en la [pestaña de ajustes](configuration.md#pestaña-de-ajustes), sección
**Efectos**: las dos listas ofrecen los efectos integrados y **Archivo…** para su propio shader.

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
| `"glide"` | El cursor se desliza hasta su nuevo sitio en lugar de saltar. Un cursor de bloque aparece de inmediato, y un bloque se desliza hasta él. |
| `"fade"`  | Un cursor parpadeante se desvanece y reaparece en lugar de apagarse y encenderse. No hay diferencia cuando el cursor no parpadea. |
| `"laser"` | Rayos de estilo manga brotan del cursor con cada tecla o pegado, durante 0,4 s, con el color del cursor. |
| `"lightning"` | Con cada tecla o pegado, unos rayos recorren el contorno del bloque de orden en curso (de todo el panel fuera de cualquier bloque), durante 0,4 s. |

El efecto se dibuja solo en el panel activo, sobre su texto y bajo los diálogos. Se
detiene cuando la ventana no tiene el foco.

## Su propio shader

`cursor` también acepta la ruta de un archivo [WGSL](https://www.w3.org/TR/WGSL/) terminado en
`.wgsl`. Una ruta relativa parte de la carpeta de configuración, y `~` representa su carpeta
personal:

```toml
[effects]
cursor = "shaders/glow.wgsl"
```

El archivo define una función, `fn effect(uv: vec2<f32>) -> vec4<f32>`. Graphene la llama para
cada píxel del panel activo, con `uv` de `(0, 0)` en la esquina superior izquierda a `(1, 1)`.
Devuelve un color con alfa premultiplicado, mezclado sobre el panel: `vec4<f32>(0.0)` deja el
píxel como está. Un shader se añade al cursor, no lo sustituye.

Graphene pone el uniform `fx` antes de su código. Los rectángulos son `(x, y, ancho, alto)` en píxeles del panel.

| Campo | Contenido |
|---|---|
| `resolution: vec2<f32>` | tamaño del panel |
| `time: f32` | segundos desde que se activó el efecto |
| `cursor`, `previous_cursor: vec4<f32>` | celda del cursor, ahora y antes de su último movimiento |
| `cursor_color: vec4<f32>` | color del cursor |
| `cursor_style: f32` | `0` bloque, `1` barra, `2` subrayado, `3` bloque hueco |
| `cursor_opacity: f32` | cuánto se ve el cursor según su parpadeo, de `0` a `1` |
| `cursor_changed: f32` | segundos desde el último movimiento del cursor |
| `last_key: f32` | segundos desde la última tecla o el último pegado |
| `block: vec4<f32>` | el bloque de comando activo (todo el panel fuera de cualquier bloque) |
| `reduced_motion: f32` | `1` cuando las animaciones están desactivadas (un shader de cursor no se pinta entonces) |

Este ejemplo, guardado como `shaders/glow.wgsl`, crea un halo que se apaga tras cada tecla:

```wgsl
// A halo around the cursor after each key.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    // The pixel, and its distance to the middle of the cursor.
    let pixel = uv * fx.resolution;
    let center = fx.cursor.xy + fx.cursor.zw * 0.5;
    let reach = fx.cursor.w * 3.0;
    let glow = max(0.0, 1.0 - distance(pixel, center) / reach);
    // Gone half a second after the key.
    let fade = max(0.0, 1.0 - fx.last_key / 0.5);
    let alpha = glow * fade * 0.5;
    return vec4<f32>(fx.cursor_color.rgb * alpha, alpha);
}
```

El shader se vuelve a dibujar cuando ocurre algo en la ventana: una salida, una tecla, el
parpadeo del cursor. Un efecto que cambia con el tiempo, como el ejemplo anterior, necesita
redibujarse continuamente:

```toml
[effects]
cursor = "shaders/glow.wgsl"
animated = true
```

Los archivos de la carpeta `shaders` de la carpeta de configuración se recargan en cuanto los
guarda. Un archivo en otro lugar se vuelve a leer cuando cambia `config.toml`.

Si el archivo no existe o el shader no compila, no se usa ningún efecto y el aviso de
configuración indica el motivo, con la línea del archivo cuando se conoce.

## Efecto de ventana

`window`, en la misma sección, acepta `"off"` (por defecto), `"crt"` o la ruta de un archivo `.wgsl`. `"crt"` da el aspecto de un antiguo tubo de rayos catódicos: líneas de barrido, pantalla ligeramente curvada, esquinas oscurecidas y colores que se mezclan entre sí. No se mueve. `window_scope` indica lo que cubre:

```toml
[effects]
window = "crt"
window_scope = "terminal"
```

| `window_scope` | Lo que cubre el efecto |
|---|---|
| `"terminal"` | Las cuadrículas del terminal, cada panel por separado (por defecto). |
| `"interface"` | Los paneles, la barra de pestañas y el aviso, bajo los diálogos y los ajustes. |
| `"window"` | Toda la ventana. |

Un efecto de ventana y un efecto del cursor se pueden combinar. Su propio shader de ventana define la misma función `effect`, llamada para cada píxel de la zona cubierta, y devuelve el color final del píxel en lugar de un color para mezclar. `sample_scene(uv)` lee lo que Graphene dibujó allí. El uniform `fx` es el mismo, con los rectángulos relativos a la zona y `resolution` como su tamaño.

```wgsl
// Shades of green, like an old monitor.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let color = sample_scene(uv);
    let light = dot(color.rgb, vec3<f32>(0.21, 0.72, 0.07));
    return vec4<f32>(0.0, light, 0.0, color.a);
}
```

Como con un shader de cursor, `animated = true` lo redibuja continuamente, el archivo se recarga al guardarlo y un shader con errores no deja ningún efecto.

## Movimiento reducido

`reduced_motion = true` desactiva todas las animaciones, sea cual sea el valor de
`cursor`. Un efecto de ventana fijo como `crt` se mantiene, y su shader de ventana ya no se
redibuja continuamente:

```toml
[effects]
reduced_motion = true
```
