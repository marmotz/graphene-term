[English](../en/themes.md) · [Français](../fr/themes.md) · [Español](../es/themes.md) · [Italiano](../it/themes.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Designs

Ein Design legt die Farben des Terminals (Text, Hintergrund, Cursor, Auswahl, die 16
ANSI-Farben) und der Oberfläche von Graphene (Tableiste, Bereichsränder, Befehlspalette,
Hinweise) fest.

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

- [Ein Design wählen](#ein-design-wählen)
- [Integrierte Designs](#integrierte-designs)
- [Dem hellen/dunklen Modus des Systems folgen](#dem-hellendunklen-modus-des-systems-folgen)
- [Mindestkontrast](#mindestkontrast)
- [Eigene Designs](#eigene-designs)
- [Ein Design importieren](#ein-design-importieren)
- [Design-Editor](#design-editor)
- [Format der Design-Dateien](#format-der-design-dateien)
- [Durchscheinender Hintergrund](#durchscheinender-hintergrund)

## Ein Design wählen

Jede dieser Möglichkeiten wechselt das Design sofort:

- Rechtsklick ins Fenster, dann **Designs**: Auf ein Design zu zeigen (oder es mit den
  Pfeiltasten zu erreichen) zeigt eine Vorschau im Terminal, und das Schließen des
  Menüs ohne Auswahl stellt die Farben wieder her. Passen nicht alle Designs in die
  Fensterhöhe, öffnet die letzte Zeile, **Mehr...**, die nächsten;
- der Abschnitt **Design** des Einstellungsfensters (`Ctrl+,`);
- `name` im Abschnitt `[theme]` der [Konfigurationsdatei](configuration.md):

  ```toml
  [theme]
  name = "gruvbox-dark"
  ```

Das Menü und das Einstellungsfenster schreiben dieselbe Einstellung in die
Konfigurationsdatei.

Ein [Profil](profiles-and-layouts.md#farben-eines-bereichs) kann einzelnen Bereichen
ein eigenes Design geben.

## Integrierte Designs

| Name                      | Art                    |
|---------------------------|------------------------|
| `graphene-night`          | dunkel (Standard)      |
| `graphene-day`            | hell                   |
| `graphene-contrast-dark`  | dunkel, hoher Kontrast |
| `graphene-contrast-light` | hell, hoher Kontrast   |
| `solarized-dark`          | dunkel                 |
| `solarized-light`         | hell                   |
| `gruvbox-dark`            | dunkel                 |
| `gruvbox-light`           | hell                   |
| `catppuccin-mocha`        | dunkel                 |
| `catppuccin-latte`        | hell                   |
| `dracula`                 | dunkel                 |
| `nord`                    | dunkel                 |
| `tokyo-night`             | dunkel                 |
| `one-dark`                | dunkel                 |
| `rose-pine`               | dunkel                 |
| `rose-pine-dawn`          | hell                   |
| `everforest-dark`         | dunkel                 |
| `kanagawa`                | dunkel                 |
| `ayu-dark`                | dunkel                 |
| `nightfox`                | dunkel                 |

In den beiden Designs mit hohem Kontrast erreichen der Text und die ANSI-Farben
mindestens 7:1 auf dem Hintergrund, außer Schwarz im dunklen und Weiß im hellen, die
Programme meist als Hintergrund zeichnen.

Ihre Dateien liegen im Ordner [themes/](../../themes/) des Repositorys, ein guter
Ausgangspunkt für eigene.

## Dem hellen/dunklen Modus des Systems folgen

Setzen Sie sowohl `light` als auch `dark` im Abschnitt `[theme]`:

```toml
[theme]
light = "graphene-day"
dark = "graphene-night"
```

Graphene verwendet dann das Design `light`, solange Ihr System im hellen Modus ist, und
sonst das Design `dark`, und wechselt, sobald sich der Modus des Systems ändert. `name`
wird nicht verwendet, solange beide gesetzt sind; ist nur eines davon gesetzt, wird
`name` verwendet.

Graphene liest den Modus des Systems aus dem Einstellungsportal des Desktops
(`xdg-desktop-portal`), das die meisten Linux-Desktops bereitstellen. Wo es nicht
verfügbar ist, wird das Design `dark` verwendet.

Wenn Ihr System zusätzlich mehr Kontrast verlangt, verwendet Graphene
`graphene-contrast-light` oder `graphene-contrast-dark` anstelle Ihrer beiden Designs und
kehrt zu ihnen zurück, sobald das System dies nicht mehr verlangt. Ein Design, das Sie im
Menü **Designs** oder im Einstellungsfenster für den aktuellen Modus wählen, hat bis zur
nächsten Änderung des Erscheinungsbilds des Systems (hell oder dunkel, oder Kontrast)
Vorrang vor dem kontrastreichen Design. Diese Wahl wird nicht gespeichert: Nach einem
Neustart ist das kontrastreiche Design wieder da.

## Mindestkontrast

Ein Programm kann Text in Farben ausgeben, die auf dem Hintergrund Ihres Designs schwer
lesbar sind. `minimum_contrast` im Abschnitt `[theme]` oder **Mindestkontrast** im
Abschnitt **Design** des Einstellungsfensters korrigiert solchen Text auf dem Bildschirm:

```toml
[theme]
minimum_contrast = "readable"
```

| Wert         | Mindestkontrast                                                  |
|--------------|------------------------------------------------------------------|
| `"off"`      | keiner (Standard): die Farben werden unverändert dargestellt     |
| `"readable"` | 4,5:1                                                            |
| `"strong"`   | 7:1                                                              |

Die Textfarbe wird auf dunklem Hintergrund in Richtung Weiß, auf hellem in Richtung
Schwarz verschoben, bis das Verhältnis erreicht ist; der Hintergrund ändert sich nie.
Erreicht keine Farbe das Verhältnis, wird Weiß oder Schwarz verwendet. Ausreichend
kontrastreicher Text behält seine Farbe.

Manche Farben bleiben unangetastet: Text in der Farbe seines Hintergrunds (vom Programm
versteckt), Rahmen-, Block- und Powerline-Trennzeichen sowie Bilder. Inaktive Bereiche
bleiben abgedunkelt. Die Oberfläche (Tabs, Befehlspalette, Einstellungen) und die
[Exporte](command-blocks.md#blöcke-exportieren) behalten die Farben des Designs. Bei
[durchscheinendem Hintergrund](#durchscheinender-hintergrund) wird das Verhältnis zur
Hintergrundfarbe des Designs gemessen.

## Eigene Designs

Ein Design ist eine `.toml`-Datei im Ordner `themes` neben Ihrer Konfigurationsdatei:

| System | Design-Ordner                                         |
|--------|-------------------------------------------------------|
| Linux  | `~/.config/graphene/themes/`                          |
| macOS  | `~/Library/Application Support/graphene/themes/`      |

Der Dateiname ohne `.toml` ist der Name des Designs: `themes/my-theme.toml` wird mit
`name = "my-theme"` verwendet und erscheint im Design-Menü und im Einstellungsfenster.

- Eine Design-Datei mit dem Namen eines integrierten Designs ersetzt es.
- Eine Design-Datei braucht nur die Farben, die sie ändert: Jede fehlende Farbe kommt
  aus `graphene-night`.
- Das Speichern der Datei des verwendeten Designs wendet es sofort an.
- Eine ungültige Farbe oder ein unbekannter Schlüssel wird im Hinweis gemeldet und
  ignoriert; ein Name, der zu keinem Design passt, fällt auf `graphene-night` zurück.

Um ein Design zu erstellen oder zu ändern, ohne seine Datei von Hand zu bearbeiten,
verwenden Sie den [Design-Editor](#design-editor).

## Ein Design importieren

Graphene liest die Design-Dateien von iTerm2, Kitty, Alacritty und Ghostty und speichert
ihre Farben als [eigenes Design](#eigene-designs), im
[Design-Editor](#design-editor) oder über die Befehlszeile.

Im Abschnitt **Design-Import** über dem Design-Editor öffnet **Design importieren…** einen Dateidialog. Das importierte Design
erscheint im Editor und die Terminals übernehmen seine Farben, aber noch wird nichts
geschrieben:

- Ändern Sie beliebige Farben und den **Namen des Designs** (zunächst der der Datei).
- **Speichern** schreibt das Design und fügt es der Liste hinzu, ohne es auszuwählen: Die
  Terminals kehren zum verwendeten Design zurück. **Abbrechen** oder das Schließen des
  Einstellungsfensters verwirft es.
- Trägt eines Ihrer Designs diesen Namen, überschreibt **Ersetzen** es, oder geben Sie
  einen anderen Namen ein. Der Name eines integrierten Designs kann nicht verwendet
  werden.
- Was der Import ausgelassen hat, wird unter dem Namen aufgeführt.

Über die Befehlszeile:

```sh
graphene --import-theme ~/Downloads/Dracula.itermcolors
graphene --import-theme colors.toml --name my-theme
```

- Eine `.itermcolors`-Datei wird als iTerm2-Design gelesen, eine `.toml`-Datei als
  Alacritty-Design, jede andere je nach ihren Zeilen als Kitty- oder Ghostty-Design.
- Das Design heißt wie die Datei, ohne Endung und führende Punkte; `--name` gibt ihm
  in der Befehlszeile einen anderen Namen.
- Es wird nicht ausgewählt: [Wählen Sie es](#ein-design-wählen) wie jedes andere Design.
- Nur die Farben werden gelesen, weder Schriften noch Tastenkürzel. Farben, die in der
  Datei fehlen, und die der Oberfläche von Graphene werden aus den anderen abgeleitet;
  ändern Sie sie im [Design-Editor](#design-editor).
- Nur hexadezimale Farben werden gelesen. Andere (Farbnamen, OKLCH) werden gemeldet und
  durch abgeleitete ersetzt, und eingebundene Dateien (`include` von Kitty, `import` von
  Alacritty) werden nicht gelesen.
- In der Befehlszeile wird ein eigenes Design mit demselben Namen nur mit `--replace`
  überschrieben. Der Name eines integrierten Designs wird abgelehnt: Verwenden Sie
  `--name`.
- Die Datei muss eine Hintergrund- oder Textfarbe festlegen und darf höchstens 1 MiB groß
  sein.

Der Befehl zeigt die geschriebene Datei an. Wird nichts importiert, nennt er den Grund und
endet mit dem Code 1.

## Design-Editor

Der **Design-Editor** sitzt am Ende des Abschnitts **Design** des Einstellungsfensters
(`Ctrl+,`). **Zu bearbeitendes Design** wählt das zu ändernde Design; er öffnet sich
auf dem verwendeten Design, aber jedes Design kann bearbeitet werden, ohne zu ihm zu
wechseln.

- **Farben** sind gruppiert in **Terminalfarben**, **Normale ANSI-Farben**, **Helle
  ANSI-Farben** und **Oberflächenfarben**. Klicken Sie auf ein Farbfeld, um eine
  Farbauswahl zu öffnen; die Farbe wird in die Design-Datei geschrieben, wenn sich die
  Auswahl schließt. Während Sie eine Farbe des verwendeten Designs wählen, zeigt das
  Terminal sie sofort; bei einem anderen Design ändert sich nur das Farbfeld.
- Neben jedem Farbfeld kann sein **`#rrggbb`-Code** ausgewählt, kopiert oder durch
  Tippen oder Einfügen eines Codes ersetzt werden (das `#` ist optional). Die Farbe wird
  geschrieben, wenn das Feld den Fokus verliert (`Enter` oder ein Klick anderswo);
  `Escape` verwirft den getippten Code.
- **Ausgewählter Text** hat ein Kästchen **Textfarbe beibehalten**: Ist es aktiviert,
  behält ausgewählter Text seine eigene Farbe (`selection_foreground = ""`).
- **Integrierte Designs können nicht geändert werden**: Ihre Farbfelder,
  **Umbenennen** und **Löschen** sind deaktiviert. Verwenden Sie zuerst
  **Duplizieren**; die Kopie wird zum verwendeten und zum bearbeiteten Design.
- **Duplizieren** und **Umbenennen** fragen nach einem **Neuer Name** (**Bestätigen**
  oder `Enter`, **Abbrechen** oder `Escape`). Das Umbenennen aktualisiert `name`,
  `light` und `dark` im Abschnitt `[theme]`, wo sie das alte Design nannten.
- **Löschen** fragt nach einer Bestätigung und entfernt dann die Design-Datei; `name`,
  `light` und `dark`, die es nannten, fallen auf `graphene-night` zurück.
- Ein Name darf nicht leer sein, kein `/` oder `\` enthalten, nicht mit einem Punkt
  beginnen und nicht der Name eines bestehenden Designs sein (integriert oder eigen).
- **Design importieren…** liest ein Design eines anderen Terminals: siehe
  [Ein Design importieren](#ein-design-importieren).
- **Design-Ordner öffnen** öffnet den Ordner `themes/` Ihrer Konfiguration im
  Dateimanager und legt ihn an, wenn er fehlt.

Der Editor ändert nur die Schlüssel, die Sie anfassen: Kommentare und der Rest einer von
Hand geschriebenen Design-Datei bleiben erhalten.

## Format der Design-Dateien

Farben werden `"#rrggbb"` geschrieben. Ein vollständiges Design hat diese Schlüssel:

```toml
[colors]
foreground = "#d7dae0"
background = "#14161b"
cursor = "#82aaff"
cursor_text = "#14161b"          # text under a block cursor
selection_background = "#33508a"
selection_foreground = ""        # empty: selected text keeps its own color

[colors.normal]                  # ANSI colors 0 to 7
black = "#1c1f26"
red = "#f0717b"
green = "#9ed072"
yellow = "#e7c664"
blue = "#6cb6ff"
magenta = "#c792ea"
cyan = "#5fd7d7"
white = "#c8ccd4"

[colors.bright]                  # ANSI colors 8 to 15
black = "#5c6370"
red = "#ff8b92"
green = "#b5e890"
yellow = "#ffd982"
blue = "#8ecaff"
magenta = "#dcb0ff"
cyan = "#82eaea"
white = "#f2f4f8"

[ui]
tab_bar_background = "#0f1115"
tab_active_background = "#2a2e38"
tab_active_text = "#d7dae0"
tab_inactive_text = "#7f8590"
pane_border = "#2a2e37"
pane_broadcast = "#5fd7d7"       # title bars of the broadcast panes
palette_background = "#1c1f26"
palette_text = "#d7dae0"
palette_match = "#82aaff"        # matched letters in the command palette
palette_selection_background = "#2e3440"
banner_background = "#5c2a30"
banner_text = "#f2f4f8"
search_match_background = "#4a3f1c"    # search matches: scrollback, settings
search_current_background = "#7a5400"  # current scrollback search match
hint_label_foreground = "#101010"      # hint labels, then their targets
hint_label_background = "#ffc82e"
hint_target_background = "#3e361e"
hint_checked_background = "#33508a"    # checked hint targets
```

Das sind die Werte von `graphene-night`. Die beiden Schlüssel `search_*` färben den
Hintergrund der Treffer der [Suche im Verlauf](command-blocks.md#im-verlauf-suchen) und
des aktuellen Treffers; der Text behält seine eigene Farbe.

Die vier `hint_*`-Schlüssel färben die Marken des Hinweismodus, ihre Ziele und die
markierten Ziele. Ein Theme ohne sie bekommt dunkle Marken auf Bernstein, Ziele, die mit
diesem Bernstein über seinem `background` getönt sind, und markierte Ziele in seiner
`selection_background`.

Ein Design, das nur den
Hintergrund ändert:

```toml
[colors]
background = "#000000"
```

## Durchscheinender Hintergrund

`background_opacity` im Abschnitt `[window]` macht den Hintergrund durchsichtig, von
`0.0` (transparent) bis `1.0` (deckend, der Standard):

```toml
[window]
background_opacity = 0.9
```

Nur der Standardhintergrund wird durchscheinend: Von Programmen gezeichnete farbige
Hintergründe, die Auswahl und der Cursor bleiben deckend; Blockkarten werden
durchscheinend getönt, sodass der Desktop durch sie hindurch sichtbar ist. Unter Linux
braucht es einen Compositor (in den meisten Desktops eingebaut).
