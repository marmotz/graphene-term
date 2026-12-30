[English](../en/triggers.md) · [Français](../fr/triggers.md) · [Español](../es/triggers.md) · [Italiano](../it/triggers.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Trigger

Ein Trigger sucht ein Muster in der Ausgabe Ihrer Befehle. Jeder legt fest, was ein Treffer
bewirkt: ihn hervorheben, Sie benachrichtigen oder ein Lesezeichen auf den Befehlsblock
setzen.

Schalten Sie die mitgelieferten Trigger in den Einstellungen ein, oder schreiben Sie
`triggers.toml`, eine eigene Datei neben
[`config.toml`](configuration.md#speicherorte-der-dateien). Eigene Trigger legen Sie dort
ebenfalls an. Gespeicherte Änderungen gelten ohne Neustart.

## In den Einstellungen

Der Abschnitt **Trigger** des [Einstellungsfensters](configuration.md#einstellungsfenster) listet die
mitgelieferten Trigger auf, jeden mit seinem Schalter und dem, wonach er sucht:
Einschalten schreibt seinen Eintrag in `triggers.toml`; Ausschalten entfernt den Eintrag
oder behält ihn mit `enabled = false`, wenn er die Aktionen ändert. Darunter folgen Ihre
Trigger in der Reihenfolge der Datei, jeder mit Schalter, Aktionen und einer Schaltfläche
**Löschen**, die bestätigt werden muss. Die Kommentare der Datei bleiben erhalten. Solange
die Datei kein gültiges TOML ist, lässt sich der Abschnitt nicht bearbeiten: Korrigieren Sie
die Datei von Hand.

### Der Trigger-Editor

**Trigger hinzufügen** öffnet den Editor, ebenso **Bearbeiten** bei einem eigenen Trigger
und **Anpassen** bei einem mitgelieferten: Letzteres beginnt mit einer Kopie und schaltet
beim Speichern den mitgelieferten Trigger aus. Der Editor enthält den Namen, das Muster mit
den Schaltern **Regex** und **Groß-/Kleinschreibung**, die Aktionen (**Hervorheben**, den
Treffer oder die ganze Zeile mit ihrer Farbe, **Benachrichtigen** und **Lesezeichen
setzen**), dann **Speichern** und **Abbrechen** (`Escape`). Ein ungültiger regulärer
Ausdruck wird unter dem Muster gemeldet und kann nicht gespeichert werden.

Die Vorschau darunter zeigt die passenden Zeilen der Befehlsausgabe des aktiven Bereichs,
die neueste zuerst (höchstens 50), mit der Anzahl der Treffer. Sie folgt jeder Änderung des
Musters.

### Einen Trigger aus einer Auswahl erstellen

Wählen Sie Text in einem Bereich aus und dann **Trigger erstellen** im
[Rechtsklickmenü](selection-and-clipboard.md#kopieren), unter **Kopieren**, oder in der
[Befehlspalette](tabs-and-panes.md#befehlspalette). Der Editor öffnet sich mit einem neuen
Trigger, dessen Muster die erste Zeile der Auswahl ohne Leerzeichen am Rand ist, mit
ausgeschaltetem **Regex**: Der Text wird wörtlich gesucht. Geben Sie ihm einen Namen, wählen
Sie, was er tut, und speichern Sie. Die Aktion heißt `create_trigger`; sie hat
[keinen Standard-Tastaturbefehl](keybindings.md#aktionsnamen). Beide Einträge werden nur
angeboten, solange Text ausgewählt ist.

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

## Hervorhebung

Ein Trigger mit `highlight` tönt den Hintergrund dessen, was er findet, mit seiner Farbe
des [Themas](themes.md): nur den Treffer (`"match"`) oder die ganze Zeile,
umbrochene Zeilen inbegriffen (`"line"`). Der Text behält seine Farben. Decken zwei
Trigger denselben Text ab, gewinnt der letzte der Datei, und die Treffer der
Verlaufssuche liegen darüber.

Hervorgehoben wird nur die Ausgabe von Befehlen, nie der Prompt oder der eingegebene
Befehl, und nichts, solange ein Vollbildprogramm angezeigt wird. Es gilt für den ganzen
Verlauf, sobald die Datei gespeichert ist. Dafür ist die Shell-Integration nötig: Ein
Bereich ohne sie hat keine Befehlsausgabe zum Durchsuchen.

## Benachrichtigungen

Ein Trigger mit `notify` sendet eine Benachrichtigung, wenn die Ausgabe eines Befehls zu
ihm passt: Ihr Titel ist der Name des Triggers, ihr Text die Zeile, nach 200 Zeichen
abgeschnitten. Er benachrichtigt einmal pro Befehl, beim ersten Treffer, sobald die Zeile
erscheint, auch bei einer Abfrage ohne Zeilenumbruch wie `Password:`.

Wie die anderen Benachrichtigungen wird sie für den Bereich, den Sie gerade ansehen,
nicht gezeigt, an seinem Tab gezählt und durch die
[Ratenbegrenzung](configuration.md#notificationsrate_limit) beschränkt. Nichts wird für
den Text des Prompts, für ein Vollbildprogramm oder ohne die Shell-Integration
gesendet.

Endet ein Befehl, bevor Sie die Benachrichtigung seines Triggers angesehen haben, wird
die Meldung [Befehl beendet](configuration.md#notifications) nicht gesendet: Sie würde
die des Triggers ersetzen.

## Lesezeichen

Ein Trigger mit `bookmark` setzt ein [Lesezeichen](command-blocks.md#lesezeichen) auf den
Befehlsblock, sobald die Ausgabe passt, und benennt es nach dem Trigger. Ein Lesezeichen
ohne Namen erhält diesen Namen; ein von Ihnen benanntes bleibt unverändert. Er wirkt
einmal pro Befehl: Ein Lesezeichen, das Sie während des Befehls entfernen, kommt nicht
zurück.

## Grenzen

Ein Treffer bleibt innerhalb einer Zeile, umbrochene Teile eingeschlossen.
