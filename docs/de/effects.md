[English](../en/effects.md) · [Français](../fr/effects.md) · [Español](../es/effects.md) · [Italiano](../it/effects.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Visuelle Effekte

Graphene kann den Textcursor animieren und das Aussehen des Fensters verändern. Die Effekte sind standardmäßig ausgeschaltet: Das
Terminal zeichnet dann genau wie ohne sie und wacht nie ihretwegen auf.

Die Effekte lassen sich auch im [Einstellungs-Tab](configuration.md#einstellungs-tab) wählen, Abschnitt
**Effekte**: Beide Listen bieten die eingebauten Effekte und **Datei…** für Ihren eigenen Shader.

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
| `"laser"` | Bei jeder Taste und beim Einfügen schießen 0,4 s lang Blitze im Manga-Stil aus dem Cursor, in der Farbe des Cursors. |
| `"lightning"` | Bei jeder Taste und beim Einfügen laufen 0,4 s lang Blitze am Rand des laufenden Befehlsblocks entlang (außerhalb eines Blocks am Rand des ganzen Bereichs). |

Der Effekt wird nur im aktiven Bereich gezeichnet, über dessen Text und unter den
Dialogen. Er hält an, solange das Fenster nicht den Fokus hat.

## Eigener Shader

`cursor` nimmt auch den Pfad einer [WGSL](https://www.w3.org/TR/WGSL/)-Datei mit der Endung
`.wgsl`. Ein relativer Pfad beginnt im Konfigurationsordner, `~` steht für Ihren persönlichen
Ordner:

```toml
[effects]
cursor = "shaders/glow.wgsl"
```

Die Datei definiert eine Funktion, `fn effect(uv: vec2<f32>) -> vec4<f32>`. Graphene ruft sie
für jedes Pixel des aktiven Bereichs auf; `uv` läuft von `(0, 0)` oben links bis `(1, 1)`. Sie
gibt eine Farbe mit vormultipliziertem Alpha zurück, die über den Bereich gelegt wird:
`vec4<f32>(0.0)` lässt das Pixel unverändert. Ein Shader ergänzt den Cursor, er ersetzt ihn
nicht.

Graphene setzt das Uniform `fx` vor Ihren Code. Rechtecke sind `(x, y, Breite, Höhe)` in Pixeln des Bereichs.

| Feld | Inhalt |
|---|---|
| `resolution: vec2<f32>` | Größe des Bereichs |
| `time: f32` | Sekunden seit dem Einschalten des Effekts |
| `cursor`, `previous_cursor: vec4<f32>` | Zelle des Cursors, jetzt und vor seiner letzten Bewegung |
| `cursor_color: vec4<f32>` | Farbe des Cursors |
| `cursor_style: f32` | `0` Block, `1` Balken, `2` Unterstrich, `3` hohler Block |
| `cursor_opacity: f32` | wie viel vom Cursor beim Blinken zu sehen ist, von `0` bis `1` |
| `cursor_changed: f32` | Sekunden seit der letzten Bewegung des Cursors |
| `last_key: f32` | Sekunden seit der letzten Taste oder dem letzten Einfügen |
| `block: vec4<f32>` | der laufende Befehlsblock (außerhalb eines Blocks der ganze Bereich) |
| `reduced_motion: f32` | `1`, wenn Animationen abgeschaltet sind (ein Cursor-Shader wird dann nicht gezeichnet) |

Dieses Beispiel, gespeichert als `shaders/glow.wgsl`, erzeugt einen Lichthof, der nach jeder Taste verblasst:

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

Der Shader wird neu gezeichnet, wenn im Fenster etwas passiert: eine Ausgabe, eine Taste,
das Blinken des Cursors. Ein Effekt, der sich mit der Zeit ändert, wie das Beispiel oben, muss
fortlaufend neu gezeichnet werden:

```toml
[effects]
cursor = "shaders/glow.wgsl"
animated = true
```

Dateien im Ordner `shaders` des Konfigurationsordners werden beim Speichern sofort neu
geladen. Eine Datei an anderer Stelle wird neu gelesen, wenn sich `config.toml` ändert.

Fehlt die Datei oder lässt sich der Shader nicht übersetzen, wird kein Effekt verwendet, und
das Konfigurationsbanner nennt den Grund, mit der Zeile der Datei, wenn sie bekannt ist.

## Fenstereffekt

`window` im selben Abschnitt nimmt `"off"` (Standard), `"crt"` oder den Pfad einer `.wgsl`-Datei. `"crt"` gibt das Aussehen einer alten Bildröhre: Abtastzeilen, leicht gewölbter Bildschirm, dunklere Ecken und ineinanderlaufende Farben. Nichts bewegt sich. `window_scope` legt fest, was er bedeckt:

```toml
[effects]
window = "crt"
window_scope = "terminal"
```

| `window_scope` | Was der Effekt bedeckt |
|---|---|
| `"terminal"` | Die Terminalraster, jeder Bereich für sich (Standard). |
| `"interface"` | Die Bereiche, die Tableiste und das Banner, unter den Dialogen und Einstellungen. |
| `"window"` | Das ganze Fenster. |

Ein Fenstereffekt und ein Cursor-Effekt lassen sich kombinieren. Ihr eigener Fenster-Shader definiert dieselbe Funktion `effect`, aufgerufen für jedes Pixel der bedeckten Zone, und gibt die endgültige Farbe des Pixels zurück statt einer Farbe zum Überlagern. `sample_scene(uv)` liest, was Graphene dort gezeichnet hat. Das Uniform `fx` ist dasselbe, seine Rechtecke relativ zur Zone, und `resolution` ist deren Größe.

```wgsl
// Shades of green, like an old monitor.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let color = sample_scene(uv);
    let light = dot(color.rgb, vec3<f32>(0.21, 0.72, 0.07));
    return vec4<f32>(0.0, light, 0.0, color.a);
}
```

Wie bei einem Cursor-Shader zeichnet `animated = true` ihn fortlaufend neu, die Datei wird beim Speichern neu geladen, und ein fehlerhafter Shader ergibt keinen Effekt.

## Weniger Bewegung

`reduced_motion = true` schaltet alle Animationen aus, unabhängig vom Wert von `cursor`. Ein
unbewegter Fenstereffekt wie `crt` bleibt, und Ihr Fenster-Shader wird nicht mehr
fortlaufend neu gezeichnet:

```toml
[effects]
reduced_motion = true
```
