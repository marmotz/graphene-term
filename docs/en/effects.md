[Français](../fr/effects.md) · [Español](../es/effects.md) · [Deutsch](../de/effects.md) · [Italiano](../it/effects.md)

# Visual effects

Graphene can animate the text cursor. Effects are off by default: the terminal then draws
exactly as without them and never wakes up for them.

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

The effect is painted in the active pane only, over its text and under the dialogs. It
stops while the window does not have the focus.

## Reduced motion

`reduced_motion = true` turns every animation off, whatever `cursor` says:

```toml
[effects]
reduced_motion = true
```
