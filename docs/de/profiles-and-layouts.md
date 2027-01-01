[English](../en/profiles-and-layouts.md) · [Français](../fr/profiles-and-layouts.md) · [Español](../es/profiles-and-layouts.md) · [Italiano](../it/profiles-and-layouts.md)

# Profile und Layouts

Ein **Profil** ist ein benannter Satz von Einstellungen für einen Bereich: das
Programm, das er startet, sein Verzeichnis, seine Umgebung und seine Farben.

Ein **Layout** ist eine benannte Anordnung von Tabs und Teilungen, mit dem, was jeder seiner Bereiche startet.

- [Profildateien](#profildateien)
- [Schlüssel eines Profils](#schlüssel-eines-profils)
- [Farben eines Bereichs](#farben-eines-bereichs)
- [Schrift eines Bereichs](#schrift-eines-bereichs)
- [Tab-Farbe eines Profils](#tab-farbe-eines-profils)
- [Standardprofil](#standardprofil)
- [Automatischer Wechsel](#automatischer-wechsel)
- [In den Einstellungen bearbeiten](#in-den-einstellungen-bearbeiten)
- [Gespeicherte Sitzungen](#gespeicherte-sitzungen)
- [Layoutdateien](#layoutdateien)
- [Ein Layout öffnen](#ein-layout-öffnen)
- [Öffnen beim Start](#öffnen-beim-start)
- [Tastenkürzel, Palette und Menü](#tastenkürzel-palette-und-menü)
- [Das Fenster als Layout speichern](#das-fenster-als-layout-speichern)
- [Layouts in den Einstellungen bearbeiten](#layouts-in-den-einstellungen-bearbeiten)

## Profildateien

Jedes Profil ist eine Datei im Ordner `profiles` neben `config.toml`
(`~/.config/graphene/profiles/` unter Linux). Sein Name ist der Dateiname ohne
`.toml`. Alle Schlüssel sind optional:

```toml
# profiles/prod.toml
command = ["ssh", "prod"]
cwd = "~/work/api"
theme = "gruvbox-dark"

[env]
AWS_PROFILE = "prod"

[font]
family = "JetBrains Mono"
size = 14

[colors]
background = "#3b0000"
```

## Schlüssel eines Profils

| Schlüssel | Wirkung |
|-----------|---------|
| `command` | Programm, das anstelle Ihrer Shell läuft, gefolgt von seinen Argumenten. Ohne diesen Schlüssel startet Ihre Shell mit ihrer Integration. |
| `cwd` | Startverzeichnis, `~` für Ihren persönlichen Ordner. Ohne diesen Schlüssel das Verzeichnis des aktiven Bereichs. Ein nicht mehr vorhandenes Verzeichnis ergibt das nächste übergeordnete. |
| `[env]` | Variablen, die der Umgebung des Programms hinzugefügt werden. |
| `theme` | Design des Bereichs, nach Name: siehe [Farben eines Bereichs](#farben-eines-bereichs). |
| `tab_color` | Farbe der Tabs, deren aktiver Bereich dieses Profil hat: `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` oder `#rrggbb`. Siehe [Tab-Farbe eines Profils](#tab-farbe-eines-profils). |
| `[font]` | `family`, `size` (Punkte von 6 bis 72 oder `"+2"` / `"-1"` relativ zu `font.size`), `line_height`, `letter_spacing`, `fallback` sowie Familie und Stil `bold_*`, `italic_*` und `bold_italic_*`. Siehe [Schrift eines Bereichs](#schrift-eines-bereichs). |
| `[colors]`, `[ui]` | Farben, die die des Designs ersetzen, mit den Schlüsseln einer [Designdatei](themes.md). |

Eine Datei wird Schlüssel für Schlüssel gelesen: Ein Fehler wird im Banner oben im
Fenster beschrieben, mit Datei, Zeile und Schlüssel, und der Rest des Profils gilt.
Beim Speichern wird ein Profil neu gelesen: Seine Farben gelten sofort für die offenen
Bereiche, Befehl, Verzeichnis und Variablen für die danach geöffneten.

## Farben eines Bereichs

`theme` und `[colors]` / `[ui]` ändern das Raster und die Titelleiste der Bereiche des
Profils: zum Beispiel ein roter Hintergrund für die Produktion. Tab-Leiste, Banner,
Menüs, Dialoge und Einstellungen behalten das Design des Fensters.

- `theme` nennt ein eingebautes Design oder [ein eigenes](themes.md). Ohne den Schlüssel
  geht das Profil vom Design des Fensters aus.
- `[colors]` und `[ui]` ersetzen einzelne Farben dieses Designs, die übrigen bleiben.
- Ein Design, das es nicht gibt, wird im Banner gemeldet, und der Bereich behält das
  Design des Fensters.

Beim Speichern des Profils, seiner Designdatei oder der Konfiguration werden die offenen
Bereiche sofort neu eingefärbt.

## Schrift eines Bereichs

`[font]` ändert die Schrift des Rasters der Bereiche des Profils. Titelleisten und die
übrige Oberfläche behalten ihre Schrift.

- `family` nennt die Schrift des Rasters. Ohne sie verwendet der Bereich `font.family`.
- `size` ist eine Punktzahl von 6 bis 72 oder eine Zeichenkette mit Vorzeichen wie `"+2"`
  oder `"-1"`, die zu `font.size` addiert wird. Ohne sie verwendet der Bereich `font.size`.
- `line_height` (1,0 bis 2,0) und `letter_spacing` (-2 bis 10 logische Pixel) legen den Abstand
  zwischen Zeilen und zwischen Zeichen fest. Ohne sie verwendet der Bereich die Werte von
  [`[font]`](configuration.md#font).
- `fallback` nennt die Familien, die für die Zeichen versucht werden, die der Schrift
  fehlen. Die Liste ersetzt `font.fallback`, sie ergänzt es nicht; `[]` entfernt sie für
  den Bereich.
- `bold_family`, `bold_style`, `italic_family`, `italic_style`, `bold_italic_family` und
  `bold_italic_style` wählen die Schriften für fetten und kursiven Text. Jeder Schlüssel
  ersetzt für sich den aus [`[font]`](configuration.md#font); ein fehlender oder leerer
  Schlüssel behält ihn.
- Der [Zoom des Bereichs](keybindings.md#blättern-und-schriftgröße) kommt obendrauf, und
  das Zurücksetzen führt zur Größe des Profils zurück.
- Ligaturen und `font.features` gelten aus `config.toml` für alle Bereiche.

Das Speichern des Profils oder der Konfiguration ändert die Schrift offener Bereiche sofort.

## Tab-Farbe eines Profils

`tab_color` färbt den Tab, solange ein Bereich des Profils sein aktiver Bereich ist: Der
Tab Ihrer Produktions-Shell wird rot und erhält wieder sein gewöhnliches Aussehen, wenn Sie
zu einem anderen Bereich wechseln.

- Die benannten Farben sind die des Designs des Fensters, nicht die des Profils.
- Eine [dem Tab gegebene Farbe](tabs-and-panes.md#tab-farben) hat Vorrang vor der des
  Profils.
- Die Regeln des [automatischen Wechsels](#automatischer-wechsel) ändern sie wie das
  übrige Aussehen.

## Standardprofil

`profiles.default` nennt das Profil der Bereiche, die ohne Profil geöffnet werden:
den ersten Bereich, neue Tabs und Teilungen. Wählen Sie es im Abschnitt **Profile** des
[Einstellungsfensters](configuration.md#einstellungsfenster) oder in `config.toml`:

```toml
[profiles]
default = "work"
```

Mit `graphene -e <Programm>` läuft das Programm im ersten Bereich anstelle des Befehls
des Profils, in dem Verzeichnis, aus dem Sie gestartet haben; die Variablen des Profils
gelten weiterhin.

## Automatischer Wechsel

Regeln ändern das Aussehen eines Bereichs danach, was in ihm läuft: ein roter Hintergrund,
solange Sie `root` sind oder auf einem Produktionsrechner arbeiten, eine größere Schrift in
Ihrem Folienordner. Sie stehen in `config.toml`, jede mit einem `profile` und einer
Bedingung `when`:

```toml
# config.toml
[[profiles.rules]]
profile = "danger"
when = 'user == "root" || host ~ "prod*"'

[[profiles.rules]]
profile = "big"
when = 'dir ~ "~/slides/**" && !(command == "vim")'
```

| Feld | Inhalt |
|------|--------|
| `user` | Der Benutzer des Programms im Vordergrund, `root` unter `sudo`. In einer ssh-Sitzung der, mit dem Sie verbunden sind. |
| `host` | Der Rechner einer [ssh-Sitzung](command-blocks.md), ohne den Benutzer: sowohl sein `HostName` als auch der Name, den Sie dafür eingegeben haben, etwa ein Alias aus `~/.ssh/config`. Nur dort gesetzt. |
| `dir` | Das aktuelle Verzeichnis, in einer ssh-Sitzung das auf dem Rechner. `~` am Anfang steht für das dortige Heimatverzeichnis. |
| `command` | Das Programm im Vordergrund, am Prompt Ihre Shell. In einer ssh-Sitzung nur, während ein Befehl läuft. |

- `==` und `!=` vergleichen den ganzen Wert. `~` und `!~` prüfen ein Muster: `*` steht für
  beliebigen Text, `?` für ein Zeichen. In `dir` bleiben `*` und `?` in einem Verzeichnis,
  `**` überschreitet sie: `~/slides/**` ist dieses Verzeichnis mit allem darunter.
- `&&`, `||`, `!` und Klammern verknüpfen Tests; `&&` bindet stärker als `||`. Zeichenketten
  stehen in doppelten Anführungszeichen, `\"` und `\\` stehen für ein Anführungszeichen
  und einen umgekehrten Schrägstrich.
- Ein Test auf einen Wert, den der Bereich nicht hat, ist falsch, auch `!=` und `!~`:
  `host != "prod"` ist auf Ihrem Rechner falsch, `!(host == "prod")` ist wahr.
- Ein `host`-Test mit `==` oder `~` ist wahr, wenn einer der beiden Namen passt: Nach
  `ssh prod` mit `HostName 10.0.0.1` gelten sowohl `host ~ "prod*"` als auch
  `host ~ "10.*"`. `!=` und `!~` sind das Gegenteil, wahr, wenn keiner passt. Die Namen sind
  nur bekannt, wenn die [Shell-Integration](command-blocks.md#ssh-sitzungen) auf dem Rechner
  aktiv ist, also nicht im Modus `off`.
- Nur das Aussehen des Profils gilt: Design, Farben, Schrift und Tab-Farbe. Ein laufendes Programm
  behält Befehl, Verzeichnis und Variablen.
- Treffen mehrere Regeln zu, addieren sie sich in der Reihenfolge der Datei: Die erste, die
  einen Wert setzt, behält ihn, die folgenden setzen den Rest, und das Profil des Bereichs
  kommt zuletzt.
- Trifft keine Regel mehr zu, erhält der Bereich sein eigenes Aussehen zurück.

Eine fehlerhafte Bedingung wird im Hinweisbanner mit ihrer Spalte gemeldet, und die Regel
wird ignoriert. Bereiche werden kurz nach einer Ausgabe geprüft, höchstens einmal pro
Sekunde. Unter macOS liefert ein Bereich, der nicht über den Hintergrundserver läuft, Ihre
Shell als `command`.

## In den Einstellungen bearbeiten

Der Abschnitt **Profile** im [Einstellungsfenster](configuration.md#einstellungsfenster) bearbeitet all das,
ohne eine Datei zu öffnen:

- **Standardprofil**, ganz oben.
- **Profile**: links die Liste mit **Neues Profil**, **Duplizieren**, **Umbenennen** und
  **Löschen**; rechts die Felder des gewählten Profils. Ein Befehl wird in einer Zeile
  eingegeben, mit Anführungszeichen um ein Wort mit Leerzeichen; ein leeres Feld entfernt
  seinen Schlüssel. Beim Umbenennen eines Profils werden das Standardprofil sowie die Regeln,
  Layouts und Tastenkürzel, die es nennen, angepasst.
- **Regeln**: je eine Zeile mit Profil und Bedingung, die beim Tippen geprüft wird. Die
  Pfeile ändern ihre Priorität. Eine neue Regel wird hinzugefügt, sobald ihre Bedingung
  gültig ist.

Änderungen werden sofort in die Dateien geschrieben, Ihre Kommentare bleiben erhalten.

## Gespeicherte Sitzungen

Ein Bereich merkt sich sein Profil: Die
[Sitzungswiederherstellung](configuration.md#window) startet seinen Befehl und seine
Variablen erneut, in dem Verzeichnis, in dem der Bereich war. Ein Fenster, das mit
seinen Programmen zurückgeholt wird, behält sie unverändert.

## Layoutdateien

Jedes Layout ist eine Datei im Ordner `layouts` neben `config.toml`
(`~/.config/graphene/layouts/` unter Linux). Sein Name ist der Dateiname ohne
`.toml`. Es führt die Tabs als `[[tab]]`-Tabellen auf:

```toml
# layouts/dev.toml
[[tab]]
title = "api"
active = true

[tab.split]
direction = "right"
ratio = 0.6

[tab.split.first]
profile = "server"

[tab.split.second.split]
direction = "down"

[tab.split.second.split.first]
command = ["npm", "run", "dev"]
cwd = "~/work/api/front"

[tab.split.second.split.second]
profile = "prod"
focus = true

[[tab]]
title = "notes"
[tab.pane]
cwd = "~/notes"
```

Ein Tab enthält einen Bereich, `[tab.pane]`, oder eine Teilung, `[tab.split]`. Eine
Teilung hat eine Seite `first` und eine Seite `second`, jede ein Bereich oder
wiederum eine `split`.

| Schlüssel | Wirkung |
|-----|--------------|
| `title` | Titel des Tabs. Ohne ihn der automatische Titel. |
| `active` | Der Tab, der nach dem Öffnen des Layouts gezeigt wird, sonst der erste. |
| `direction` | `"right"` setzt `first` nach links, `"down"` setzt ihn nach oben. |
| `ratio` | Anteil von `first`, zwischen 0 und 1, standardmäßig 0.5. Ein Bereich ist nie kleiner als 10 Spalten mal 3 Zeilen. |
| `profile` | [Profil](#profildateien) des Bereichs, sonst das Standardprofil. |
| `command`, `cwd`, `[env]` | Was der Bereich startet, anstelle dessen, was sein Profil sagt. `command` wird in Ihrer Shell eingegeben, die nach ihrem Ende offen bleibt. Ohne `cwd` hier oder im Profil das Verzeichnis des aktiven Bereichs; ein nicht mehr vorhandenes Verzeichnis ergibt sein nächstes übergeordnetes. |
| `focus` | Der Bereich mit der Tastatur in seinem Tab, sonst der erste. |
| `color` | [Farbe](tabs-and-panes.md#tab-farben) des Tabs: `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` oder `#rrggbb`. Ohne sie die des Profils. |
| `icon` | [Symbol](tabs-and-panes.md#tab-symbole) des Tabs: `shell`, `editor`, `ssh`, `docker`, `kubernetes`, `git`, `python`, `rust`, `javascript`, `java`, `database`, `build`, `packages`, `files`, `pager`, `monitor`, `network`, `assistant` oder `program`. Ohne ihn das automatische Symbol. |
| `group` | `name` der `[[group]]` des Tabs. Die Tabs einer Gruppe werden nebeneinander gerückt. |
| `name`, `color`, `collapsed` | Einer `[[group]]`: der Name der [Gruppe](tabs-and-panes.md#tab-gruppen), eindeutig in der Datei, ihre Farbe (wie beim Tab geschrieben; ohne sie wird eine gewählt) und ob sie eingeklappt geöffnet wird. Die Gruppe des angezeigten Tabs wird ausgeklappt geöffnet. |

Tabs können auch eine Farbe, ein Symbol und eine Gruppe haben. Eine Gruppe ist eine
`[[group]]`-Tabelle, die ihre Tabs nennen:

```toml
[[group]]
name = "api"
color = "green"
collapsed = false

[[tab]]
group = "api"
color = "#aa3355"
icon = "docker"
[tab.pane]
```

Ein Fehler wird beim Öffnen des Layouts im Banner beschrieben, der Rest der Datei
gilt.

## Ein Layout öffnen

Seine Tabs werden nach dem letzten des Fensters angefügt, das den aktiven zeigt.
Nichts wird geschlossen und kein Programm beendet. Ein Bereich, der nicht starten
kann, wird ausgelassen.

## Öffnen beim Start

`window.startup` legt fest, was ein Start öffnet. Wählen Sie es im Abschnitt **Fenster**
des [Einstellungsfensters](configuration.md#einstellungsfenster) (das Standard-Layout in seinem
Abschnitt **Layouts**) oder in `config.toml`:

```toml
[window]
startup = "layout"

[layouts]
default = "dev"
```

- `"fresh"` (Standard): ein Fenster mit einem Bereich.
- `"session"`: die Fenster der letzten Sitzung, siehe
  [Wiederherstellung der Sitzung](configuration.md#window).
- `"layout"`: das in `layouts.default` genannte Layout. Ist es nicht festgelegt oder
  nicht lesbar, öffnet sich das Fenster mit einem Bereich, und der Hinweis nennt den Grund.
- `"picker"`: Eine Liste fragt, was geöffnet werden soll: die letzte Sitzung, falls
  vorhanden, ein Layout oder ein leeres Fenster. Gesucht wird wie in der Befehlspalette;
  `Esc` behält das leere Fenster. Ohne Sitzung und Layout wird nichts gefragt.

`graphene --layout <name>` öffnet das Layout `<name>`, unabhängig von `window.startup`.
Die Option lässt sich nicht mit `-e`, `-E`, `--quick` oder `--restore-session` verbinden.

Ein beim Start geöffnetes Layout ersetzt den leeren Bereich des Fensters. Das
[Quick terminal](quick-terminal.md), `-e`, `-E` und `--no-restore` öffnen kein Layout
und fragen nichts.

## Tastenkürzel, Palette und Menü

Sobald Profile und Layouts vorhanden sind, starten Sie sie über:

- den Pfeil neben dem `+` der Tableiste (darunter, wenn die Leiste an der Seite liegt):
  ein neuer Tab je Profil, das Standardprofil zuerst und markiert, jedes Layout und
  **Als Layout speichern**;
- die [Befehlspalette](tabs-and-panes.md#befehlspalette): **Layout öffnen**, **Neuer Tab**,
  **Rechts teilen** und **Unten teilen** je Profil sowie **Als Layout speichern**;
- ein Skript, mit [`graphene ctl`](remote-control.md#fenster-tabs-und-bereiche-öffnen):
  `new-tab --profile prod` oder `open-layout dev`;
- ein eigenes Tastenkürzel, festgelegt in der Gruppe **Layouts und Profile** des Abschnitts
  **Tastatur** im [Einstellungsfenster](configuration.md#einstellungsfenster) oder in
  [`keybindings.toml`](keybindings.md#aktionsnamen):

```toml
[keybindings]
"Ctrl+Alt+P" = "new_tab_profile:prod"
"Ctrl+Alt+D" = "open_layout:dev"
```

Ein Tastenkürzel, das ein Profil oder Layout ohne Datei nennt, bleibt erhalten: Beim
Drücken meldet es das im Hinweisbalken.

## Das Fenster als Layout speichern

Das Fenster wird so gespeichert, wie es ist: Tabs, Teilungen und ihre Größen, Titel,
von Ihnen gewählte Farben und Symbole, Gruppen, aktiver Tab und aktive Bereiche, Verzeichnis und Profil jedes Bereichs. Die laufenden
Programme werden nicht gespeichert: Ein Bereich startet wieder seine Shell oder den
Befehl seines Profils. Bei einem vergebenen Namen wird vor dem Ersetzen der Datei
nachgefragt.

## Layouts in den Einstellungen bearbeiten

Der Abschnitt **Layouts** des [Einstellungsfensters](configuration.md#einstellungsfenster)
bearbeitet Layouts, ohne eine Datei zu öffnen:

- **Standard-Layout**, ganz oben: das beim Start mit `window.startup = "layout"` geöffnete.
- Links die Liste mit **Neues Layout**, **Fenster speichern…**, **Umbenennen** und
  **Löschen**. Das Umbenennen eines Layouts aktualisiert das Standard-Layout und die
  Tastenkürzel, die es öffnen.
- Rechts die Tabs des Layouts: hinzufügen, umbenennen, verschieben, entfernen und den beim
  Öffnen angezeigten wählen.
- Über der Vorschau Farbe, Symbol und Gruppe des Tabs. Geben Sie einen Namen ein, um eine
  Gruppe anzulegen, dann benennen Sie sie um, färben sie, lassen sie eingeklappt öffnen oder
  lösen sie auf.
- Darunter eine maßstäbliche Vorschau des Tabs. Klicken Sie auf einen Bereich, um sein
  Profil, seinen Befehl, sein Verzeichnis, seine Variablen und ob er aktiv ist zu ändern;
  teilen Sie ihn rechts oder unten oder entfernen Sie ihn; ziehen Sie einen Rand, um seine
  Größe zu ändern.

Änderungen werden sofort in die Datei geschrieben, Ihre Kommentare bleiben erhalten. Eine
Datei mit einem Fehler wird mit ihren Fehlern angezeigt und nicht verändert, bis Sie ihn
von Hand korrigieren.
