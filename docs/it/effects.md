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

L'effetto è disegnato solo nel riquadro attivo, sopra il suo testo e sotto le finestre di
dialogo. Si ferma quando la finestra non ha il focus.

## Movimento ridotto

`reduced_motion = true` disattiva tutte le animazioni, qualunque sia il valore di
`cursor`:

```toml
[effects]
reduced_motion = true
```
