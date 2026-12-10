[English](../en/effects.md) · [Français](../fr/effects.md) · [Español](../es/effects.md) · [Deutsch](../de/effects.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Effetti visivi

Graphene può animare il cursore di testo. Gli effetti sono disattivati per impostazione
predefinita: il terminale disegna allora esattamente come senza di essi e non si risveglia
mai per loro.

## Effetti del cursore

Scegliete un effetto con `cursor` nella sezione [`[effects]`](configuration.md#effects):

```toml
[effects]
cursor = "trail"
```

| Valore    | Effetto |
|-----------|---------|
| `"off"`   | Nessun effetto (predefinito). |
| `"trail"` | Una scia segue il cursore quando si sposta e svanisce in un quarto di secondo. Prende il colore del cursore. |
| `"glide"` | Il cursore scivola fino al nuovo posto invece di saltarvi. Un cursore a blocco compare subito, raggiunto da un blocco che scivola. |
| `"fade"`  | Un cursore lampeggiante svanisce e ricompare in dissolvenza invece di spegnersi e accendersi. Nessuna differenza quando il cursore non lampeggia. |
| `"laser"` | A ogni tasto o incolla, dal cursore partono per 0,4 s fulmini in stile manga, nel colore del cursore. |
| `"lightning"` | A ogni tasto o incolla, per 0,4 s dei fulmini percorrono il contorno del blocco di comando in corso (di tutto il riquadro fuori da ogni blocco). |

L'effetto è disegnato solo nel riquadro attivo, sopra il suo testo e sotto le finestre di
dialogo. Si ferma quando la finestra non ha il focus.

## Il tuo shader

`cursor` accetta anche il percorso di un file [WGSL](https://www.w3.org/TR/WGSL/) che termina
in `.wgsl`. Un percorso relativo parte dalla cartella di configurazione e `~` indica la tua
cartella personale:

```toml
[effects]
cursor = "shaders/glow.wgsl"
```

Il file definisce una funzione, `fn effect(uv: vec2<f32>) -> vec4<f32>`. Graphene la chiama
per ogni pixel del riquadro attivo, con `uv` da `(0, 0)` in alto a sinistra a `(1, 1)`.
Restituisce un colore con alfa premoltiplicato, fuso sopra il riquadro: `vec4<f32>(0.0)` lascia
il pixel com'è. Uno shader si aggiunge al cursore, non lo sostituisce.

Graphene mette l'uniform `fx` prima del tuo codice. I rettangoli sono `(x, y, larghezza, altezza)` in pixel del riquadro.

| Campo | Contenuto |
|---|---|
| `resolution: vec2<f32>` | dimensione del riquadro |
| `time: f32` | secondi dall'attivazione dell'effetto |
| `cursor`, `previous_cursor: vec4<f32>` | cella del cursore, ora e prima del suo ultimo spostamento |
| `cursor_color: vec4<f32>` | colore del cursore |
| `cursor_style: f32` | `0` blocco, `1` barra, `2` sottolineatura, `3` blocco vuoto |
| `cursor_opacity: f32` | quanto si vede il cursore secondo il lampeggio, da `0` a `1` |
| `cursor_changed: f32` | secondi dall'ultimo spostamento del cursore |
| `last_key: f32` | secondi dall'ultimo tasto o incolla |
| `block: vec4<f32>` | il blocco di comando attivo (tutto il riquadro fuori da ogni blocco) |
| `reduced_motion: f32` | `1` quando le animazioni sono disattivate (uno shader del cursore allora non viene disegnato) |

Questo esempio, salvato come `shaders/glow.wgsl`, crea un alone che svanisce dopo ogni tasto:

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

Lo shader viene ridisegnato quando succede qualcosa nella finestra: un output, un tasto, il
lampeggio del cursore. Un effetto che cambia nel tempo, come l'esempio sopra, va ridisegnato
di continuo:

```toml
[effects]
cursor = "shaders/glow.wgsl"
animated = true
```

I file nella cartella `shaders` della cartella di configurazione vengono ricaricati appena li
salvi. Un file altrove viene riletto quando cambia `config.toml`.

Se il file manca o lo shader non si compila, non viene usato alcun effetto e il banner di
configurazione ne spiega il motivo, con la riga del file quando è nota.

## Movimento ridotto

`reduced_motion = true` disattiva tutte le animazioni, qualunque sia il valore di
`cursor`:

```toml
[effects]
reduced_motion = true
```
