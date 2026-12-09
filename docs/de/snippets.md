[English](../en/snippets.md) · [Français](../fr/snippets.md) · [Español](../es/snippets.md) · [Italiano](../it/snippets.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Snippets

Ein Snippet ist ein Befehl, den Sie einmal speichern und über die
[Befehlspalette](tabs-and-panes.md#befehlspalette) immer dann am Prompt einfügen, wenn
Sie ihn brauchen. Snippets sind einfache TOML-Dateien, global oder zusammen mit einem
Projekt abgelegt.

- [Ein Snippet einfügen](#ein-snippet-einfügen)
- [Wo Snippets liegen](#wo-snippets-liegen)
- [Snippet-Dateien](#snippet-dateien)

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
- Ein Snippet mit Parametern wird noch nicht eingefügt: Das Formular, das sie ausfüllt,
  gehört nicht zu dieser Version.
- Snippets werden nicht zu den zuletzt verwendeten Aktionen der Palette hinzugefügt.

Angeboten werden die Snippets des aktuellen Verzeichnisses des aktiven Bereichs. Sie
werden bei jedem Öffnen der Palette neu gelesen.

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
