[English](../en/effects.md) · [Français](../fr/effects.md) · [Español](../es/effects.md) · [Italiano](../it/effects.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Visuelle Effekte

Graphene kann den Textcursor animieren. Die Effekte sind standardmäßig ausgeschaltet: Das
Terminal zeichnet dann genau wie ohne sie und wacht nie ihretwegen auf.

## Cursor-Effekte

Wählen Sie einen Effekt mit `cursor` im Abschnitt [`[effects]`](configuration.md#effects):

```toml
[effects]
cursor = "trail"
```

| Wert      | Wirkung |
|-----------|---------|
| `"off"`   | Kein Effekt (Standard). |
| `"trail"` | Eine Spur folgt dem Cursor, wenn er sich bewegt, und verblasst in einer Viertelsekunde. Sie hat die Farbe des Cursors. |
| `"glide"` | Der Cursor gleitet an seine neue Stelle, statt dorthin zu springen. Ein Blockcursor erscheint sofort, und ein Block gleitet zu ihm. |
| `"fade"`  | Ein blinkender Cursor blendet aus und ein, statt aus- und anzugehen. Ohne Blinken gibt es keinen Unterschied. |

Der Effekt wird nur im aktiven Bereich gezeichnet, über dessen Text und unter den
Dialogen. Er hält an, solange das Fenster nicht den Fokus hat.

## Weniger Bewegung

`reduced_motion = true` schaltet alle Animationen aus, unabhängig vom Wert von `cursor`:

```toml
[effects]
reduced_motion = true
```
