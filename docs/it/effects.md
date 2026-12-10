[English](../en/effects.md) · [Français](../fr/effects.md) · [Español](../es/effects.md) · [Deutsch](../de/effects.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Effetti visivi

Graphene può animare il cursore di testo e cambiare l'aspetto della finestra. Gli effetti sono disattivati per impostazione
predefinita: il terminale disegna allora esattamente come senza di essi e non si risveglia
mai per loro.

Gli effetti si scelgono anche nella [scheda delle impostazioni](configuration.md#scheda-delle-impostazioni), sezione
**Effetti**: i due elenchi offrono gli effetti integrati e **File…** per il tuo shader.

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

## Effetto finestra

`window`, nella stessa sezione, accetta `"off"` (predefinito), `"crt"` o il percorso di un file `.wgsl`. `"crt"` dà l'aspetto di un vecchio tubo catodico: righe di scansione, schermo leggermente curvo, angoli scuriti e colori che sbavano l'uno sull'altro. Non si muove. `window_scope` indica che cosa copre:

```toml
[effects]
window = "crt"
window_scope = "terminal"
```

| `window_scope` | Che cosa copre l'effetto |
|---|---|
| `"terminal"` | Le griglie del terminale, ogni riquadro per sé (predefinito). |
| `"interface"` | I riquadri, la barra delle schede e il banner, sotto le finestre di dialogo e le impostazioni. |
| `"window"` | Tutta la finestra. |

Un effetto finestra e un effetto del cursore si possono combinare. Il tuo shader di finestra definisce la stessa funzione `effect`, chiamata per ogni pixel della zona coperta, e restituisce il colore finale del pixel invece di un colore da fondere. `sample_scene(uv)` legge ciò che Graphene vi ha disegnato. L'uniform `fx` è lo stesso, con i rettangoli relativi alla zona e `resolution` pari alla sua dimensione.

```wgsl
// Shades of green, like an old monitor.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let color = sample_scene(uv);
    let light = dot(color.rgb, vec3<f32>(0.21, 0.72, 0.07));
    return vec4<f32>(0.0, light, 0.0, color.a);
}
```

Come per uno shader del cursore, `animated = true` lo ridisegna di continuo, il file viene ricaricato al salvataggio e uno shader errato non lascia alcun effetto.

## Movimento ridotto

`reduced_motion = true` disattiva tutte le animazioni, qualunque sia il valore di
`cursor`. Un effetto finestra immobile come `crt` resta, e il tuo shader di finestra non
viene più ridisegnato di continuo:

```toml
[effects]
reduced_motion = true
```
