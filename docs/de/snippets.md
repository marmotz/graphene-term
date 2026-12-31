[English](../en/snippets.md) · [Français](../fr/snippets.md) · [Español](../es/snippets.md) · [Italiano](../it/snippets.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Snippets

Ein Snippet ist ein Befehl, den Sie einmal speichern und über die
[Befehlspalette](tabs-and-panes.md#befehlspalette) immer dann am Prompt einfügen, wenn
Sie ihn brauchen. Snippets sind einfache TOML-Dateien, global oder zusammen mit einem
Projekt abgelegt.

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

- [Ein Snippet einfügen](#ein-snippet-einfügen)
- [Die Parameter ausfüllen](#die-parameter-ausfüllen)
- [Wo Snippets liegen](#wo-snippets-liegen)
- [Snippet-Dateien](#snippet-dateien)
- [Snippets bearbeiten](#snippets-bearbeiten)

## Ein Snippet einfügen

`Ctrl+Shift+S` öffnet die Befehlspalette nur mit den Snippets. Sie stehen auch in der
vollständigen Palette (`Ctrl+Shift+P`), in ihrer Gruppe **Snippets**.

- Tippen Sie zum Filtern. Die Suche betrachtet Name, Beschreibung und Tags eines
  Snippets; nur der Name wird hervorgehoben.
- Der rechte Rand einer Zeile zeigt, woher das Snippet kommt: `global` oder der Ordner
  seines Projekts, wobei Ihr Home-Ordner als `~` geschrieben wird. Das ausgewählte
  Snippet zeigt seine Beschreibung unter seinem Namen.
- `Enter` fügt das Snippet wie ein Einfügen an der Cursorposition des Prompts ein: nichts
  wird ausgeführt, bis Sie erneut `Enter` drücken, und ein mehrzeiliger Befehl wird so
  eingefügt, wie er geschrieben ist. Bei aktivem [Broadcast](tabs-and-panes.md#broadcast)
  geht es an jeden Bereich, der Ihre Eingaben erhält.
- Ein Snippet mit Parametern öffnet zuerst ein [Popup](#die-parameter-ausfüllen).
- Ein Snippet mit [versteckten Zeichen](#versteckte-zeichen) wird nicht eingefügt.
- Snippets werden nicht zu den zuletzt verwendeten Aktionen der Palette hinzugefügt.

Angeboten werden die Snippets des aktuellen Verzeichnisses des aktiven Bereichs. Sie
werden bei jedem Öffnen der Palette neu gelesen.

Befehlspalette und Einstellungen listen die Snippets nach Namen auf, ohne Groß- und
Kleinschreibung zu beachten; Zahlen zählen als Zahlen, `2` steht also vor `10`. Beginnen Sie
einen Namen mit einer Zahl, um die Reihenfolge festzulegen.

### Versteckte Zeichen

Ein Befehl mit bidirektionalen Steuerzeichen, die den angezeigten Text umordnen, oder
unsichtbaren Zeichen ist vielleicht nicht der, den du liest. Ein solches Snippet wird in keinen
Bereich eingefügt, ob die Zeichen aus seinem Befehl oder aus den Werten seiner Parameter
stammen, Standardwerte eingeschlossen. Eine Meldung in der Ecke der Bereiche weist darauf
hin und zeigt die betroffene Stelle, jedes dieser Zeichen als `<U+202E>` geschrieben; ein Klick
schließt sie, ebenso das nächste eingefügte Snippet oder der nächste Hinweis. Emoji und Schriften, die ihre Zeichen verbinden oder
variieren, werden angenommen. Flaggen von Unterteilungen, etwa die Schottlands, und ein
Verbinder am Wortende werden abgelehnt.

## Die Parameter ausfüllen

Wählen Sie ein Snippet, dessen Befehl `{{name}}`-Parameter enthält, öffnet sich über dem
abgedunkelten Fenster ein Popup, statt dass es eingefügt wird. Im Terminal wird nichts geschrieben, bis
Sie bestätigen.

- Das Popup zeigt den Befehl selbst, an Ort und Stelle ausgefüllt, in Schrift und Farben
  des Terminals: Die Werte sind farbig und heben sich vom Rest des Befehls ab, der gerade
  bearbeitete ist umrahmt. Ein langer Befehl wird umbrochen und scrollt, damit der aktive
  Wert sichtbar bleibt. Zuerst stehen der Name des Snippets und seine Beschreibung.
- Unter dem Befehl stehen der Name des aktiven Parameters, seine Position (`2/3`) und
  seine Hilfe; eine Tastenübersicht schließt das Popup ab.
- Der erste Wert ist aktiv, sein Standardwert markiert: Tippen ersetzt ihn, oder `Links` /
  `Rechts` setzen den Cursor an seinen Anfang oder sein Ende, um ihn zu ergänzen. Ein im
  Befehl mehrfach verwendeter Name wird nur einmal eingegeben.
- Ein Wert wird wie die anderen [Textfelder](keybindings.md#textfelder) bearbeitet:
  zeichen- oder wortweise bewegen, mit `Shift` einen Teil markieren, kopieren,
  ausschneiden und einfügen.
- Ein Parameter ohne Standardwert ist erforderlich: Sein Name erscheint grau, wird beim
  Tippen ersetzt und nie im Befehl behalten.
- `Tab` wechselt zum nächsten Wert, `Umschalt+Tab` zum vorherigen, ohne Umlauf; ein Klick
  auf einen Wert macht ihn aktiv und setzt den Cursor dorthin.
- `Eingabe` fügt den ausgefüllten Befehl ein, wie ein Snippet ohne Parameter (siehe
  [oben](#ein-snippet-einfügen)). Solange ein erforderlicher Wert leer ist, springt
  `Eingabe` zum ersten davon. `Esc` oder ein Klick außerhalb des Popups schließt es, ohne
  etwas einzufügen.
- Eine Eingabemethode (Chinesisch, Japanisch, Koreanisch...) schreibt in den aktiven Wert,
  ihre Komposition wird am Cursor angezeigt.

## Wo Snippets liegen

Für das aktuelle Verzeichnis des Bereichs sucht Graphene in diesen Ordnern nach Snippets,
vom tiefsten zum höchsten:

| Ordner                                              | Snippets von                                           |
|-----------------------------------------------------|--------------------------------------------------------|
| `.graphene/snippets/` im Verzeichnis und in jedem übergeordneten | Dem Projekt (abschaltbar mit `snippets.project`) |
| Jeder Ordner aus `snippets.folders`, der das Verzeichnis enthält | Einem gemeinsamen Snippet-Ordner, in den Einstellungen hinzugefügt |
| `snippets/` im [Konfigurationsverzeichnis](configuration.md#speicherorte-der-dateien) | Globalen Snippets, überall |

Haben zwei Snippets denselben Namen, gewinnt der tiefere Ordner, dann der globale. In
einem Ordner wird jede `*.toml`-Datei gelesen, Unterordner eingeschlossen, in der
Reihenfolge ihrer Pfade. Eine nicht lesbare Datei wird übersprungen, und der Grund wird
ins [Protokoll](configuration.md#protokolle) geschrieben. Zu den beiden Einstellungen
siehe [`[snippets]`](configuration.md#snippets).

## Snippet-Dateien

Eine Datei enthält ein Snippet, seine Schlüssel auf oberster Ebene. Sein Name ist der der
Datei ohne `.toml`, außer wenn `name` angegeben ist.

```toml
# snippets/docker/exec.toml
description = "Shell in a running container"
tags = ["docker"]
command = "docker exec -it {{container}} {{shell}}"
author = "Jane"            # optional
url = "https://example.com" # optional
mail = "jane@example.com"  # optional

[params.shell]
default = "sh"
description = "Shell to start"
```

Eine Datei kann mehrere Snippets als `[[snippets]]`-Tabellen enthalten, jede mit einem
`name`:

```toml
[[snippets]]
name = "rebase-last"
command = "git rebase -i HEAD~{{n}}"

[snippets.params.n]
default = "3"
```

- `command` ist erforderlich. Ein mehrzeiliger TOML-String (`"""..."""`) ergibt ein
  mehrzeiliges Snippet.
- `{{name}}` kennzeichnet einen Parameter, Leerzeichen um den Namen sind erlaubt
  (`{{ n }}`); der Name besteht aus Buchstaben, Ziffern, `_` und `-` und beginnt nicht mit
  einer Ziffer. Jedes andere `{{` bleibt Text. `[params.name]` gibt dem Parameter einen
  Standardwert und einen Hilfetext.
- Eine Datei darf ein `command` auf oberster Ebene nicht mit `[[snippets]]` mischen. In
  einer `[[snippets]]`-Datei wird ein Snippet ohne `name` ignoriert.

## Snippets bearbeiten

Der Abschnitt **Snippets** des [Einstellungsfensters](configuration.md#einstellungsfenster)
(`Ctrl+,`) legt die Snippet-Dateien an und bearbeitet sie, ohne dass Sie TOML von Hand
schreiben müssen. Die Seite [Snippet-Editor](snippet-editor.md) beschreibt den Baum, das
Formular, die Parameter und die Warnungen.
