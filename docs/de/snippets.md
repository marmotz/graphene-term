[English](../en/snippets.md) · [Français](../fr/snippets.md) · [Español](../es/snippets.md) · [Italiano](../it/snippets.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Snippets

Ein Snippet ist ein Befehl, den Sie einmal speichern und über die
[Befehlspalette](tabs-and-panes.md#befehlspalette) immer dann am Prompt einfügen, wenn
Sie ihn brauchen. Snippets sind einfache TOML-Dateien, global oder zusammen mit einem
Projekt abgelegt.

- [Ein Snippet einfügen](#ein-snippet-einfügen)
- [Die Parameter ausfüllen](#die-parameter-ausfüllen)
- [Wo Snippets liegen](#wo-snippets-liegen)
- [Snippet-Dateien](#snippet-dateien)
- [Snippets bearbeiten](#snippets-bearbeiten)

## Ein Snippet einfügen

`Ctrl+Shift+S` öffnet die Befehlspalette nur mit den Snippets. Sie stehen auch in der
vollständigen Palette (`Ctrl+Shift+P`), nach den Aktionen und vor den Tabs.

- Tippen Sie zum Filtern. Die Suche betrachtet Name, Beschreibung und Tags eines
  Snippets; nur der Name wird hervorgehoben.
- Der rechte Rand einer Zeile zeigt, woher das Snippet kommt: `global` oder der Ordner
  seines Projekts, wobei Ihr Home-Ordner als `~` geschrieben wird. Das ausgewählte
  Snippet zeigt seine Beschreibung unter seinem Namen.
- `Enter` fügt das Snippet wie ein Einfügen an der Cursorposition des Prompts ein: nichts
  wird ausgeführt, bis Sie erneut `Enter` drücken, und ein mehrzeiliger Befehl wird so
  eingefügt, wie er geschrieben ist. Bei aktivem [Broadcast](tabs-and-panes.md#broadcast)
  geht es an jeden Bereich, der Ihre Eingaben erhält.
- Ein Snippet mit Parametern öffnet zuerst ein [Formular](#die-parameter-ausfüllen).
- Snippets werden nicht zu den zuletzt verwendeten Aktionen der Palette hinzugefügt.

Angeboten werden die Snippets des aktuellen Verzeichnisses des aktiven Bereichs. Sie
werden bei jedem Öffnen der Palette neu gelesen.

## Die Parameter ausfüllen

Wählen Sie ein Snippet, dessen Befehl `{{name}}`-Parameter enthält, öffnet sich über dem
Fenster ein Formular, statt dass es eingefügt wird.

- Zuerst stehen der Name des Snippets und seine Beschreibung, dann ein Feld pro Parameter,
  jedes mit seinem Standardwert, ganz markiert: Tippen ersetzt ihn. Die Hilfe eines
  Parameters steht in kleiner Schrift unter seinem Feld.
- Eine Vorschau unten zeigt den Befehl so, wie er eingefügt wird, gefüllt mit dem, was die
  Felder gerade enthalten. Ein langer Befehl wird nach vier Zeilen abgeschnitten.
- `Tab` und `Pfeil nach unten` wechseln zum nächsten Feld, `Umschalt+Tab` und
  `Pfeil nach oben` zum vorherigen, jeweils mit Umlauf; ein Klick auf ein Feld macht es
  aktiv. Bei mehr als sechs Parametern scrollt das Formular, damit das aktive Feld sichtbar
  bleibt.
- `Eingabe` fügt den ausgefüllten Befehl ein, wie ein Snippet ohne Parameter (siehe
  [oben](#ein-snippet-einfügen)). `Esc` oder ein Klick außerhalb des Formulars schließt es,
  ohne etwas einzufügen.
- Eine Eingabemethode (Chinesisch, Japanisch, Koreanisch...) schreibt in das aktive Feld,
  ihre Komposition wird nach dem Text angezeigt.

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

Der Abschnitt **Snippets** des [Einstellungs-Tabs](configuration.md#einstellungs-tab)
(`Ctrl+,`) legt die Snippet-Dateien an und bearbeitet sie, ohne dass Sie TOML von Hand
schreiben müssen. Der Baum wird beim Öffnen des Abschnitts und nach jeder Ihrer Änderungen
neu gelesen.

- **Snippets der Projekte laden**, ganz oben, ist die Einstellung `snippets.project`.
- **Ordner hinzufügen** nimmt den Pfad eines Ordners (`~` steht für Ihren Home-Ordner), der
  existieren muss. Ein Ordner, der `.graphene/snippets/` enthält, wird als Projekt
  hinzugefügt, jeder andere als Snippet-Ordner; er wird in `snippets.folders`
  geschrieben. Die Schaltfläche **Entfernen** seines Rahmens nimmt ihn aus der Liste und
  lässt die Dateien unberührt.
- **.graphene/snippets im aktuellen Ordner anlegen** erscheint, wenn das aktuelle
  Verzeichnis des aktiven Bereichs noch keinen Projektordner hat.
- Es gibt einen Rahmen pro Wurzel: den globalen Ordner, die Projekte, die vom aktuellen
  Verzeichnis jedes Bereichs des Fensters aus gefunden werden, dann die hinzugefügten
  Ordner. Ein Rahmen zeigt seine Ordner, seine Dateien und deren Snippets.
- An einem Ordner oder einer Datei legen Schaltflächen einen Ordner, eine Datei oder ein
  Snippet an und benennen sie um oder löschen sie. Löschen verlangt eine Bestätigung; ein
  Ordner wird mit seinem gesamten Inhalt gelöscht, und mit dem letzten Snippet einer Datei
  wird die Datei gelöscht.
- Das Snippet-Formular enthält den Namen, den Befehl (mehrzeilig), die Beschreibung, die
  Tags (durch Kommas getrennt), den Autor, die URL und die E-Mail-Adresse, dann die im
  Befehl gefundenen Parameter, jeweils mit Standardwert und Hilfetext. **Speichern**
  schreibt die Datei und behält ihre Kommentare und ihr Layout bei; `updated` erhält das
  heutige Datum. Wird einer Datei mit einem Snippet ein zweites hinzugefügt, wird sie als
  `[[snippets]]` neu geschrieben, und das erste Snippet behält seinen Namen. `Escape`
  schließt das Formular.
- Unter einer Datei weist eine Zeile auf Fehler hin: einen Syntaxfehler, ein Snippet ohne
  `name`, einen Namen, den eine frühere Datei der Wurzel schon definiert (das Snippet wird
  ignoriert), einen Parameter, der deklariert, aber im Befehl nicht verwendet wird.
