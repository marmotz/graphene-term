[English](../en/profiles-and-layouts.md) · [Français](../fr/profiles-and-layouts.md) · [Español](../es/profiles-and-layouts.md) · [Italiano](../it/profiles-and-layouts.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Profile und Layouts

Ein **Profil** ist ein benannter Satz von Einstellungen für einen Bereich: das
Programm, das er startet, sein Verzeichnis und seine Umgebung.

- [Profildateien](#profildateien)
- [Schlüssel eines Profils](#schlüssel-eines-profils)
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
| `theme` | Name eines Designs. Wird geprüft, noch nicht angewendet. |
| `[font]` | `family` und `size`: Punkte von 6 bis 72 oder `"+2"` / `"-1"` relativ zu `font.size`. Wird geprüft, noch nicht angewendet. |
| `[colors]`, `[ui]` | Farben, die die des Designs ersetzen, mit den Schlüsseln einer [Designdatei](themes.md). Werden geprüft, noch nicht angewendet. |

Eine Datei wird Schlüssel für Schlüssel gelesen: Ein Fehler wird im Banner oben im
Fenster beschrieben, mit Datei, Zeile und Schlüssel, und der Rest des Profils gilt.
Beim Speichern wird ein Profil neu gelesen: Es gilt für die danach geöffneten Bereiche.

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
