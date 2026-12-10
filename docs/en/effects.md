[Français](../fr/effects.md) · [Español](../es/effects.md) · [Deutsch](../de/effects.md) · [Italiano](../it/effects.md)

# Visual effects

Graphene can animate the text cursor and change the look of the window. Effects are off by default: the terminal then draws
exactly as without them and never wakes up for them.

You can also choose the effects in the [settings tab](configuration.md#settings-tab), section
**Effects**: both lists offer the built-in effects and **File…** for your own shader.

## Cursor effects

Choose an effect with `cursor` in the [`[effects]`](configuration.md#effects) section:

```toml
[effects]
cursor = "trail"
```

| Value     | What it does |
|-----------|--------------|
| `"off"`   | No effect (default). |
| `"trail"` | A trail follows the cursor when it moves, and fades in a quarter of a second. It takes the color of the cursor. |
| `"glide"` | The cursor slides to its new place instead of jumping there. A block cursor shows at once, with a block sliding into it. |
| `"fade"`  | A blinking cursor fades out and in instead of switching off and on. It shows no difference while the cursor does not blink. |
| `"laser"` | Manga style bolts burst out of the cursor at each key or paste, for 0.4 s, in the color of the cursor. |
| `"lightning"` | At each key or paste, bolts run along the outline of the live command block (of the whole pane outside any block), for 0.4 s. |

The effect is painted in the active pane only, over its text and under the dialogs. It
stops while the window does not have the focus.

## Your own shader

`cursor` also takes the path of a [WGSL](https://www.w3.org/TR/WGSL/) file ending in
`.wgsl`. A relative path starts from the configuration folder, and `~` stands for your home
folder:

```toml
[effects]
cursor = "shaders/glow.wgsl"
```

The file defines one function, `fn effect(uv: vec2<f32>) -> vec4<f32>`. Graphene calls it
for every pixel of the active pane, `uv` running from `(0, 0)` at its top-left corner to
`(1, 1)`. It returns a color with premultiplied alpha, blended over the pane: `vec4<f32>(0.0)`
leaves a pixel as it is. A shader adds to the cursor, it does not replace it.

Graphene puts the `fx` uniform before your code. Rectangles are `(x, y, width, height)` in pixels of the pane.

| Field | Content |
|---|---|
| `resolution: vec2<f32>` | size of the pane |
| `time: f32` | seconds since the effect was turned on |
| `cursor`, `previous_cursor: vec4<f32>` | cell of the cursor, now and before its last move |
| `cursor_color: vec4<f32>` | color of the cursor |
| `cursor_style: f32` | `0` block, `1` beam, `2` underline, `3` hollow block |
| `cursor_opacity: f32` | how much of the cursor shows with its blink, from `0` to `1` |
| `cursor_changed: f32` | seconds since the last move of the cursor |
| `last_key: f32` | seconds since the last key or paste |
| `block: vec4<f32>` | the live command block (the whole pane outside any block) |
| `reduced_motion: f32` | `1` when animations are off (a cursor shader is then not painted) |

This example, saved as `shaders/glow.wgsl`, makes a halo that fades after each key:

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

The shader is redrawn when something happens in the window: output, a key, the cursor
blinking. An effect that moves with time, like the example above, needs to be redrawn
continuously:

```toml
[effects]
cursor = "shaders/glow.wgsl"
animated = true
```

Files in the `shaders` folder of the configuration folder are reloaded as soon as you save
them. A file elsewhere is read again when `config.toml` changes.

When the file is missing or the shader does not compile, no effect is used and the
configuration banner shows why, with the line of the file when it is known.

## Window effect

`window` in the same section takes `"off"` (default), `"crt"` or the path of a `.wgsl` file. `"crt"` gives the look of an old cathode ray tube: scanlines, a slightly curved screen, darker corners and color channels bleeding into each other. It does not move. `window_scope` says what it covers:

```toml
[effects]
window = "crt"
window_scope = "terminal"
```

| `window_scope` | What the effect covers |
|---|---|
| `"terminal"` | The terminal grids, each pane on its own (default). |
| `"interface"` | The panes, the tab bar and the banner, under the dialogs and the settings. |
| `"window"` | The whole window. |

A window effect and a cursor effect can be used together. Your own window shader defines the same `effect` function, called for every pixel of the covered zone, and returns the final color of the pixel instead of a color to blend. `sample_scene(uv)` reads what Graphene drew there. The `fx` uniform is the same, its rectangles relative to the zone and `resolution` being its size.

```wgsl
// Shades of green, like an old monitor.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let color = sample_scene(uv);
    let light = dot(color.rgb, vec3<f32>(0.21, 0.72, 0.07));
    return vec4<f32>(0.0, light, 0.0, color.a);
}
```

As for a cursor shader, `animated = true` redraws it continuously, the file is reloaded when saved and a broken shader leaves no effect.

## Reduced motion

`reduced_motion = true` turns every animation off, whatever `cursor` says. A still window
effect such as `crt` stays, and your window shader is no longer redrawn continuously:

```toml
[effects]
reduced_motion = true
```
