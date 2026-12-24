[English](../en/triggers.md) · [Français](../fr/triggers.md) · [Español](../es/triggers.md) · [Italiano](../it/triggers.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Trigger

Ein Trigger sucht ein Muster in der Ausgabe Ihrer Befehle. Jeder legt fest, was ein Treffer
bewirkt: ihn hervorheben, Sie benachrichtigen oder ein Lesezeichen auf den Befehlsblock
setzen.

Trigger werden in `triggers.toml` eingerichtet, einer eigenen Datei neben
[`config.toml`](configuration.md#speicherorte-der-dateien). Graphene legt sie nicht an:
Schreiben Sie sie selbst. Gespeicherte Änderungen gelten ohne Neustart.

## Die Trigger-Datei

```toml
# Ein integrierter Trigger: sein Muster kommt von Graphene.
[[trigger]]
preset = "errors"

[[trigger]]
name = "Bereitstellung beendet"
pattern = 'deployed to (\w+)'
regex = true
case_sensitive = false
highlight = "line"
color = "green"
notify = true
bookmark = false
enabled = true
```

| Schlüssel | Standard | Werte |
|---|---|---|
| `preset` | nicht gesetzt | Name eines integrierten Triggers, siehe unten. |
| `name` | erforderlich | Name Ihres Triggers. |
| `pattern` | erforderlich | Was gesucht wird. |
| `regex` | `false` | `true`: Das Muster ist ein regulärer Ausdruck mit der Syntax der [Verlaufssuche](command-blocks.md). `false`: Es wird wörtlich gesucht. |
| `case_sensitive` | `false` | `true`: Groß- und Kleinschreibung werden unterschieden. |
| `highlight` | nicht gesetzt | `"match"` oder `"line"`: was hervorgehoben wird. Nicht gesetzt: nichts. |
| `color` | `"yellow"` | `"red"`, `"yellow"`, `"green"`, `"blue"`, `"magenta"` oder `"cyan"`. |
| `notify` | `false` | `true`: sendet eine Benachrichtigung. |
| `bookmark` | `false` | `true`: setzt ein Lesezeichen auf den Befehlsblock. |
| `enabled` | `true` | `false`: Der Trigger tut nichts. |

Ein ungültiger Eintrag (Name oder Muster fehlt, ungültiger regulärer Ausdruck, unbekannter
integrierter Trigger oder Wert) wird mit seiner Zeile gemeldet und ignoriert; die anderen
bleiben aktiv. Eine Datei, die kein gültiges TOML ist, behält die zuvor geladenen Trigger.

## Integrierte Trigger

Keiner ist aktiv, solange die Datei ihn nicht nennt.

| `preset` | Sucht | Standardmäßig |
|---|---|---|
| `errors` | `error:`, `error[E0308]:`, `panicked at`, Python-Tracebacks, Zeilen, die mit `FAIL` beginnen, Fehler von npm und make | hebt die Zeile rot hervor |
| `warnings` | `warning:`, `WARN:`, Warnungen von npm | hebt die Zeile gelb hervor |
| `build-finished` | die Zusammenfassungszeile eines Builds oder von Tests: cargo, Jest, pytest, Node.js, Gradle und Maven | benachrichtigt |
| `password` | eine Abfrage eines Passworts oder einer Passphrase, wie die von sudo und ssh | benachrichtigt |

Ein `preset`-Eintrag darf `highlight`, `color`, `notify`, `bookmark` und `enabled` ändern.
Die anderen Schlüssel werden abgelehnt: Das Muster bleibt das von Graphene und folgt
dessen Versionen.

## Grenzen

Ein Treffer bleibt innerhalb einer Zeile, umbrochene Teile eingeschlossen.
