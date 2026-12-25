[English](../en/remote-control.md) · [Français](../fr/remote-control.md) · [Español](../es/remote-control.md) · [Italiano](../it/remote-control.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Fernsteuerung

Der Befehl `graphene ctl` spricht das laufende Graphene aus einer Shell oder einem Skript
an. Er listet die Fenster, Tabs und Bereiche auf, mit ihren Verzeichnissen und laufenden
Befehlen.

`graphene ctl --help` listet die Aktionen auf, `graphene ctl <Aktion> --help` die Optionen
einer Aktion.

## Fenster, Tabs und Bereiche auflisten

```bash
graphene ctl list
```

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  build  [focused]
├─ tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  build  [active]
│  ├─ pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  build  cwd:/home/ada/app  cmd:cargo build  [active]
│  └─ pane 0197a3c4-08d7-7e42-b6c1-5a4b3c2d1e0f  ~/app  cwd:/home/ada/app
└─ tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60  ~
   └─ pane 0197a3c5-91a9-7d14-8e9f-7c6b5a493827  ~  cwd:/home/ada  [active]
```

Jede Zeile nennt eine Kennung, einen Titel und bei einem Bereich sein Verzeichnis (`cwd:`)
und den darin laufenden Befehl (`cmd:`). Ohne die
[Shell-Integration](command-blocks.md#shell-integration) ist der Befehl nur der Name des Programms.
Die Angaben in eckigen Klammern zeigen Besonderheiten:

| Angabe                    | Bedeutung                                                            |
|---------------------------|----------------------------------------------------------------------|
| `focused`                 | Das Fenster hat den Tastaturfokus                                    |
| `active`                  | Der Tab, den das Fenster zeigt, der Bereich mit dem Fokus in seinem Tab |
| `quick terminal`          | Das Fenster ist das [Quick terminal](quick-terminal.md)              |
| `detached`                | Das Fenster ist geschlossen, seine Programme laufen im Hintergrund weiter |
| `not responding`          | Das Fenster hat nicht binnen 2 Sekunden geantwortet: seine Tabs fehlen |
| `too old to be controlled` | Das Fenster hat eine Version ohne Fernsteuerung: seine Tabs fehlen   |

Eine Kennung bleibt gleich, solange ihr Fenster, Tab oder Bereich besteht, auch wenn das
Fenster geschlossen wird, seine Programme behält und später übernommen wird. Die Programme
eines Bereichs finden seine Kennung in der Variablen `GRAPHENE_PANE_ID`.

## Auswählen, was aufgelistet wird

| Option            | Behält                                                                  |
|-------------------|-------------------------------------------------------------------------|
| `--window <id>`   | Das Fenster mit dieser Kennung                                          |
| `--tab <id>`      | Den Tab mit dieser Kennung                                              |
| `--pane <id>`     | Den Bereich mit dieser Kennung                                          |
| `--match <Filter>` | Die passenden Bereiche; mehrfach angegeben müssen alle Bedingungen zutreffen |

| Filter         | Passt auf                                                                  |
|----------------|----------------------------------------------------------------------------|
| `title:<Text>` | Einen Titel des Bereichs oder seines Tabs, der den Text enthält            |
| `cwd:<Text>`   | Ein Verzeichnis, das den Text enthält; `~` am Anfang ist Ihr persönlicher Ordner |
| `cmd:<Text>`   | Einen laufenden Befehl, der den Text enthält                               |
| `kind:<Art>`   | `quick` für das Quick terminal, `normal` für die anderen Fenster           |

```bash
graphene ctl list --match cwd:~/app
graphene ctl list --match title:build --match cmd:cargo
graphene ctl list --match kind:quick
graphene ctl list --pane "$GRAPHENE_PANE_ID"
```

Der Text wird unverändert gesucht, Groß- und Kleinschreibung zählen. Passt nichts, zeigt der
Befehl einen Fehler und endet mit dem Code 1.

## In einem Skript verwenden

`--json` gibt ein JSON-Objekt aus: `windows`, jedes mit seinen `tabs`, jeder mit seinen
`panes`.

```bash
graphene ctl list --json
```

| Objekt  | Felder                                                                            |
|---------|-----------------------------------------------------------------------------------|
| Fenster | `id`, `kind` (`normal` oder `quick`), `title`, `attached` (`false`, wenn es abgetrennt ist), `focused`, `focused_at_ms` (letzter Fokus, in Millisekunden seit 1970, oder `null`), `controllable`, `responding`, `tabs` |
| Tab     | `id`, `title`, `active`, `panes`                                                  |
| Bereich | `id`, `title`, `cwd` und `command` (`null`, wenn unbekannt), `active`             |

Fehler gehen auf die Standardfehlerausgabe, und der Exit-Code unterscheidet sie:

| Code | Bedeutung                                                                            |
|------|--------------------------------------------------------------------------------------|
| 0    | Erledigt                                                                             |
| 1    | Abgelehnt: nichts passt, oder das laufende Graphene kann nicht antworten             |
| 2    | Falsche Argumente                                                                    |
| 3    | Graphene läuft nicht: `graphene ctl list` startet es nie                             |
| 4    | Die Fernsteuerung ist ausgeschaltet                                                  |

## Ausschalten

Nur Ihr eigener Benutzer kann `graphene ctl` mit Ihren Fenstern verwenden. Um es auch Ihren
Programmen zu verweigern, schalten Sie **Fernsteuerung erlauben** im Abschnitt **Fenster**
des [Einstellungs-Tabs](configuration.md#einstellungs-tab) aus, oder schreiben Sie in
`config.toml`:

```toml
[window]
remote_control = false
```

Die Änderung gilt ab dem nächsten Befehl, ohne Neustart von Graphene.

## Grenzen

- Ein Fenster, das seine Programme selbst ausführt, wie der Hinweis an seinem oberen Rand
  sagt (siehe [Schließen](tabs-and-panes.md#schließen-und-bestätigung)), wird nicht
  aufgelistet.
- Nach einem Update von Graphene bringt das erste `graphene ctl` den Hintergrundprozess auf
  die neue Version, wie das Öffnen eines Fensters: Die Fenster der vorherigen Version
  schließen und öffnen sich wieder, ihre Programme laufen weiter.
