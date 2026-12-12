[English](../en/profiles-and-layouts.md) · [Français](../fr/profiles-and-layouts.md) · [Español](../es/profiles-and-layouts.md) · [Italiano](../it/profiles-and-layouts.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Profile und Layouts

Ein **Profil** ist ein benannter Satz von Einstellungen für einen Bereich: das
Programm, das er startet, sein Verzeichnis, seine Umgebung und seine Farben.

- [Profildateien](#profildateien)
- [Schlüssel eines Profils](#schlüssel-eines-profils)
- [Farben eines Bereichs](#farben-eines-bereichs)
- [Schrift eines Bereichs](#schrift-eines-bereichs)
- [Standardprofil](#standardprofil)
- [Gespeicherte Sitzungen](#gespeicherte-sitzungen)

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
| `[font]` | `family` und `size`: Punkte von 6 bis 72 oder `"+2"` / `"-1"` relativ zu `font.size`. Siehe [Schrift eines Bereichs](#schrift-eines-bereichs). |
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
- Der [Zoom des Bereichs](keybindings.md#blättern-und-schriftgröße) kommt obendrauf, und
  das Zurücksetzen führt zur Größe des Profils zurück.
- Ligaturen und `font.features` gelten aus `config.toml` für alle Bereiche.

Das Speichern des Profils oder der Konfiguration ändert die Schrift offener Bereiche sofort.

## Standardprofil

`profiles.default` nennt das Profil der Bereiche, die ohne Profil geöffnet werden:
den ersten Bereich, neue Tabs und Teilungen. Wählen Sie es im Abschnitt **Profile** des
[Einstellungs-Tabs](configuration.md#einstellungs-tab) oder in `config.toml`:

```toml
[profiles]
default = "work"
```

Mit `graphene -e <Programm>` läuft das Programm im ersten Bereich anstelle des Befehls
des Profils, in dem Verzeichnis, aus dem Sie gestartet haben; die Variablen des Profils
gelten weiterhin.

## Gespeicherte Sitzungen

Ein Bereich merkt sich sein Profil: Die
[Sitzungswiederherstellung](configuration.md#window) startet seinen Befehl und seine
Variablen erneut, in dem Verzeichnis, in dem der Bereich war. Ein Fenster, das mit
seinen Programmen zurückgeholt wird, behält sie unverändert.
