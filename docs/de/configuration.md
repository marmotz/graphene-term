[English](../en/configuration.md) · [Français](../fr/configuration.md) · [Español](../es/configuration.md) · [Italiano](../it/configuration.md)

# Konfiguration

Graphene funktioniert ohne jede Konfiguration. Um sie zu ändern, verwenden Sie das
[Einstellungsfenster](#einstellungsfenster) (`Ctrl+,`) oder bearbeiten Sie die
Konfigurationsdatei von Hand: Beide schreiben dieselbe Datei, und jede Änderung gilt
sofort für das offene Fenster.

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

- [Speicherorte der Dateien](#speicherorte-der-dateien)
- [Die Konfigurationsdatei](#die-konfigurationsdatei)
- [Live-Neuladen und Fehler](#live-neuladen-und-fehler)
- [Einstellungsfenster](#einstellungsfenster)
- [Unbekannte Einstellungen entfernen](#unbekannte-einstellungen-entfernen)
- [Referenz der Einstellungen](#referenz-der-einstellungen)
- [Suche nach Aktualisierungen](#suche-nach-aktualisierungen)
- [Neustart nach einer Aktualisierung](#neustart-nach-einer-aktualisierung)
- [Gespeicherter Zustand](#gespeicherter-zustand)
- [Protokolle](#protokolle)

## Speicherorte der Dateien

| System | Konfigurationsdatei                                        | Datei der Tastenkürzel                                        |
|--------|------------------------------------------------------------|---------------------------------------------------------------|
| Linux  | `~/.config/graphene/config.toml`                           | `~/.config/graphene/keybindings.toml`                         |
| macOS  | `~/Library/Application Support/graphene/config.toml`       | `~/Library/Application Support/graphene/keybindings.toml`     |

Ist `XDG_CONFIG_HOME` gesetzt, werden stattdessen
`$XDG_CONFIG_HOME/graphene/config.toml` und `$XDG_CONFIG_HOME/graphene/keybindings.toml`
verwendet, auf beiden Systemen. Ihre eigenen [Designs](themes.md#eigene-designs) kommen
in einen Ordner `themes` neben `config.toml`.

`triggers.toml` im selben Ordner enthält Ihre [Trigger](triggers.md); Graphene legt sie nicht an.

## Die Konfigurationsdatei

Die Datei verwendet das Format [TOML](https://toml.io). Graphene legt sie beim ersten
Start an, mit jeder Einstellung auskommentiert und auf ihren Standardwert gesetzt, jede
mit einer kurzen Erklärung (auf Englisch):

```toml
# [font]
## Size in points, from 6 to 72.
# size = 14.0
```

Um eine Einstellung zu ändern, entfernen Sie das `#` vor ihr und vor ihrer
Abschnittsüberschrift und ändern dann den Wert:

```toml
[font]
size = 12.0
```

Wenn eine neue Version von Graphene Einstellungen hinzufügt, fügt sie sie beim Start
auskommentiert in Ihre bestehende Datei ein. Ihre Werte, Ihre Kommentare und die
Einstellungen, die sie nicht kennt, bleiben unverändert.

## Live-Neuladen und Fehler

Gespeicherte Änderungen an `config.toml`, `keybindings.toml`, `triggers.toml` und Ihren Design-Dateien
gelten ohne Neustart für die offenen Fenster, mit einigen Ausnahmen:

- ein Bereich, dessen Schrift mit `Ctrl+=` / `Ctrl+-` vergrößert wurde, behält seinen
  Abstand zur neuen `font.size`;
- `window.width`, `window.height` und `window.startup_mode` betreffen nur danach
  geöffnete Fenster.

Diese Dateien können symbolische Verknüpfungen sein, etwa in ein Dotfiles-Repository:
Graphene schreibt in das Ziel der Verknüpfung, die eine Verknüpfung bleibt, und lädt die
Datei neu, wenn sich das Ziel ändert. Dasselbe gilt für Design-, Shader-, Profil-,
Layout- und Snippet-Dateien.

Ein Fehler in der Datei hält Graphene nicht an. Ein Hinweis oben im Fenster beschreibt
jedes Problem (klicken Sie darauf, um ihn auszublenden; siehe unten, wenn die einzigen
Probleme unbekannte Einstellungen sind):

- eine Einstellung mit ungültigem Wert behält ihren Standardwert, oder ihren vorherigen
  Wert, wenn die Datei neu geladen wird;
- eine Zahl außerhalb des Bereichs wird in den Bereich zurückgeholt;
- eine unbekannte Einstellung wird ignoriert;
- ein TOML-Syntaxfehler lässt die ganze Datei ignorieren, bis er behoben ist.

Sind die einzigen Probleme unbekannte Einstellungen, nimmt der Hinweis stattdessen die
neutralen Farben der Befehlspalette an: Er sagt, dass die Einstellung ignoriert wird, und
bietet **Anzeigen**, das das [Einstellungsfenster](#einstellungsfenster) öffnet, in dem Sie sie
[entfernen](#unbekannte-einstellungen-entfernen) können, und **×**, das den Hinweis
ausblendet. Ein Klick an anderer Stelle des Hinweises bewirkt nichts. Er erscheint bei
jedem Start wieder, solange die Einstellung in ihrer Datei bleibt. Eine unbekannte
Einstellung in einer Layout-Datei behält den Fehlerhinweis.

Der Hinweis und das Einstellungsfenster schreiben diese Fehler in der Sprache der
Oberfläche (`language`). Das Detail eines TOML-Syntaxfehlers und der Text eines
Systemfehlers (eine Datei, die nicht gelesen oder geschrieben werden kann) bleiben auf
Englisch, nach einem übersetzten Präfix.

## Einstellungsfenster

Die Einstellungen haben ein eigenes Fenster, das Sie neben das Terminal oder auf einen
anderen Bildschirm legen können. Öffnen Sie es mit `Ctrl+,`, dem Schieberegler-Symbol am
Anfang der Tableiste, **Einstellungen** in der
[Befehlspalette](tabs-and-panes.md#befehlspalette) oder im Kontextmenü. Jede Änderung wird
sofort in `config.toml` geschrieben, oder in `keybindings.toml` für die Tastenkürzel,
unter Beibehaltung der Kommentare der Dateien, und dann wie eine Bearbeitung von Hand
angewendet: Alle Terminalfenster zeigen sie, während die Einstellungen offen bleiben.

Es gibt ein einziges Einstellungsfenster für alle Terminalfenster: Die Einstellungen erneut
zu öffnen holt es in den Vordergrund. Es öffnet sich wieder mit seiner letzten Größe und
Position (unter Wayland nur mit der Größe). Es schließt mit `Escape`, dem Tastenkürzel zum
Schließen eines Tabs oder seiner Schließen-Schaltfläche, und mit Ihrem letzten sichtbaren
Terminalfenster: Ein minimiertes Fenster zählt, ein ausgeblendetes
[Quick terminal](quick-terminal.md) nicht. Beim Schließen werden Abschnitt, Suche und
Aufgeklapptes vergessen: Es öffnet sich wieder beim Abschnitt **Design**.

Was ein Terminal braucht, geht an das zuletzt verwendete: das aus den Einstellungen
gespeicherte Layout (dort wird vor dem Ersetzen nachgefragt), das mit **Mehr erfahren**
geöffnete Hilfe-Panel, die Live-Vorschau eines Triggers und die Projektordner der
Snippets. Die gerade gewählten Farben und das gewählte Design erscheinen in allen
Terminalfenstern.

Die anderen Tastenkürzel des Terminals tun in diesem Fenster nichts. Solange ein Textfeld
die Tastatur hat, bleiben die Tasten, die seinen Text eingeben oder bearbeiten, bei ihm,
auch wenn sie das Tastenkürzel zum Schließen eines Tabs sind: Tasten ohne `Ctrl`, `Alt`
oder `Super` außer den Funktionstasten, `Ctrl` oder `Super` mit `A`, `C`, `X`, `V`, `Z`
oder `Y`, sowie `Ctrl`, `Alt` oder `Super` mit den Pfeiltasten, `Home`, `End`, der
Rücktaste oder `Delete`. Während ein Tastenkürzel aufgenommen wird, gehen alle Tasten an
die Aufnahme.

Die Seitenleiste zeigt die Abschnitte in Gruppen:

| Gruppe | Abschnitte |
|---|---|
| Darstellung | **Design**, **Schrift**, **Cursor**, **Effekte**, **Fenster**, **Tabs**, **Präsentation** |
| Terminal | **Verlauf**, **Blöcke**, **Blockverlauf**, **Auswahl**, **Links**, **Hints**, **Geheimnisse**, **Benachrichtigungen** |
| Tastatur und Automatisierung | **Tastatur**, **Snippets**, **Trigger**, **Quick terminal** |
| Sitzungen | **Profile**, **Layouts**, **SSH** |
| Anwendung | **Sprache**, **Aktualisierungen**, **Hilfe** |

Das Feld über den Abschnitten durchsucht die Einstellungen: Tippen Sie einen Teil des Namens
eines Abschnitts oder einer Gruppe, des Titels eines Rahmens, der Beschriftung oder der
kurzen Zeile einer Einstellung oder ihres Schlüssels in der Datei (`font.size`), ohne
Rücksicht auf Groß- und Kleinschreibung oder Akzente. Die Seitenleiste zeigt dann nur die
Abschnitte, die ihn enthalten, und der erste öffnet sich, wenn der angezeigte Abschnitt
nicht dazugehört. Das Gefundene wird auf der Seite hervorgehoben, die zum ersten Treffer
rollt; enthält nur der Schlüssel der Einstellung den Text, wird die ganze Beschriftung
hervorgehoben. Die anderen Einstellungen bleiben stehen. Das Feld hat beim Öffnen des Fensters
die Tastatur, und `Ctrl+Shift+F` gibt sie ihm zurück. Das Kreuz im Feld oder `Escape` löscht
die Suche; ist das Feld leer, schließt `Escape` das Fenster.

**Nur geänderte**, unter dem Suchfeld, beschränkt das Fenster auf die Einstellungen, deren
Wert vom Standard abweicht. Die Seitenleiste listet nur die Abschnitte auf, die eine solche
enthalten, und eine Seite zeigt nur diese Einstellungen: keine Listen, keinen Theme-Editor
und keine Tastenkürzel. Mit einer Suche dazu bleiben nur die geänderten Einstellungen, die
sie findet. Eine bei aktivem Filter zurückgesetzte Einstellung verschwindet von der Seite.
Ist keine geändert, sagt die Seite das.

Die Suche umfasst auch den Abschnitt **Tastatur**: die Namen der Aktionen, ihrer Gruppen und
der [Modi](keybindings.md#modi), die Tasten der Modi und was sie ausführen, aber nicht die
Tastenkürzel der Aktionen. Findet sie Aktionen, behält die Liste der Tastenkürzel nur diese,
als hätten Sie den Text in ihren Filter getippt; die gefundenen Modi klappen aus. Das
Löschen der Suche stellt den Filter sowie die vorher ausgeklappten Gruppen und Modi wieder
her.

Sie findet auch die Namen Ihrer Profile, Layouts, Snippets und Trigger, aber nicht deren Inhalt
(Befehle, Muster), sowie die Texte des Design-Editors mit dem Namen jeder Farbe, der
mitgelieferten Trigger, der Öffnungsregeln, der Hint-Muster, der SSH-Hosts und der
Profilregeln. Sobald Sie ein Profil oder ein Layout haben, werden auch die Beschriftungen
seiner Felder (**Befehl**, **Umgebungsvariablen**...) gefunden. Ein gefundenes Snippet
erscheint an seinem Speicherort mit geöffneten Ordnern; das Löschen der Suche stellt den
Speicherort und die vorher eingeklappten Ordner wieder her.

- Die Einstellungen stehen in Rahmen. **Fenster**, **Cursor**, **Benachrichtigungen**
  und **Quick terminal** haben mehrere, mit Titeln, ebenso **Auswahl**.
- Der Cursor-Effekt steht auch unter **Cursor**, der Fenster-Effekt und sein Bereich auch
  unter **Fenster**: Es sind dieselben Einstellungen wie unter **Effekte**.
- Unter jeder Einstellung sagt eine kurze Zeile, was sie bewirkt, und nennt ihren
  Standardwert. **Mehr erfahren** öffnet das [Hilfe-Panel](getting-started.md#das-hilfe-panel)
  des zuletzt verwendeten Terminals, bei der Einstellung in der [Referenz](#referenz-der-einstellungen) unten.
- **Tastatur**: die Einstellungen der Tastatur, dann unter **Tastenkürzel** jede Aktion
  mit ihren Tastenkürzeln. Klicken Sie auf
  **+** nach den Tastenkürzeln einer Aktion und drücken Sie das neue, um es
  hinzuzufügen (`Escape` bricht ab), oder entfernen Sie eines.
- **Profile**: das Standardprofil, die Liste der Profile mit ihren Feldern und die Regeln,
  die sie wechseln. Siehe [In den Einstellungen bearbeiten](profiles-and-layouts.md#in-den-einstellungen-bearbeiten).
- **Layouts**: das Standard-Layout, die Liste der Layouts und eine Vorschau, in der ihre
  Tabs und Bereiche bearbeitet werden. Siehe [Layouts in den Einstellungen bearbeiten](profiles-and-layouts.md#layouts-in-den-einstellungen-bearbeiten).
- **Trigger**: die mitgelieferten [Trigger](triggers.md#in-den-einstellungen) zum Einschalten
  und Ihre eigenen zum Hinzufügen, Bearbeiten mit Live-Vorschau,
  Ein-, Ausschalten oder Löschen.
- **Snippets**: der Schalter für die Projektordner, die Ordner, die Sie hinzufügen, und ein
  Editor für die Snippet-Dateien. Siehe [Snippets bearbeiten](snippets.md#snippets-bearbeiten).
- Eine Einstellung, deren Wert vom Standard abweicht, hat einen Punkt vor ihrer
  Beschriftung und hinter ihrem Steuerelement eine Schaltfläche **Auf Standard
  zurücksetzen**, deren Tooltip den Standard nennt. Die Schaltfläche entfernt den Schlüssel
  aus der Datei und behält die Kommentare darum, sodass die Einstellung den Standardwerten
  künftiger Versionen folgt. Ein Schlüssel, der mit dem Standardwert geschrieben ist, wird
  nicht markiert. **Dem Erscheinungsbild des Systems folgen** entfernt sowohl das helle als
  auch das dunkle Theme. Eine ausgegraute Einstellung, die nicht gilt, lässt sich erst
  zurücksetzen, wenn sie gilt. Die Listen (Öffnungsregeln, Hint-Muster, Trigger, SSH-Hosts)
  haben keine Markierung, und die Tastenkürzel behalten ihre eigene Schaltfläche
  **Wiederherstellen**.
- Enthält ein Abschnitt geänderte Einstellungen, setzt die Schaltfläche **Abschnitt
  zurücksetzen…** rechts neben seinem Titel sie alle zurück, nach einer Bestätigung, die
  sie nennt. Gerade ausgeblendete Einstellungen werden ebenfalls zurückgesetzt, und
  **Effekte** umfasst auch die unter **Cursor** und **Fenster** gezeigten Effekte. Die
  Listen, Ihre Theme-Dateien und die Tastenkürzel bleiben, wie sie sind.
- Zahlen werden im Format der Sprache der Oberfläche angezeigt (`1,280` auf Englisch,
  `1 280` auf Französisch). Geben Sie sie mit deren Dezimaltrennzeichen oder einem Punkt
  ein; Tausendertrennzeichen werden ignoriert, und die Datei behält immer den Punkt.
- Listen zeigen ihre Werte mit Namen in der Sprache der Oberfläche (**Balken** für
  `beam`, **Alle 2 Tage** für `2d`); die Datei behält den Wert. Sprachen werden in ihrer
  eigenen Sprache genannt (**Français (Canada)**), unabhängig von der Sprache der
  Oberfläche.
- Probleme in der Datei werden unter der betroffenen Einstellung angezeigt; unbekannte
  Einstellungen werden oben aufgelistet, jede mit ihrer Datei, ihrer Zeile und einer
  Schaltfläche **Löschen** (siehe [Unbekannte Einstellungen entfernen](#unbekannte-einstellungen-entfernen)).
- Solange eine Datei einen Syntaxfehler hat, zeigt das Fenster ihn und sperrt, was von
  dieser Datei abhängt (die Liste der Tastenkürzel für `keybindings.toml`, die anderen
  Einstellungen, auch die des Abschnitts **Tastatur**, für `config.toml`), bis Sie die Datei von Hand korrigieren.

## Unbekannte Einstellungen entfernen

Einstellungen, die Graphene nicht kennt (ein Tippfehler oder eine Einstellung einer
älteren Version), werden ignoriert und in der Datei behalten, bis Sie sie entfernen.

Das [Einstellungsfenster](#einstellungsfenster) listet die von `config.toml`,
`keybindings.toml`, `triggers.toml`, dem verwendeten Design und Ihren Profilen auf.
**Löschen** entfernt eine davon sofort aus ihrer Datei und behält die Kommentare und die
Formatierung des Rests bei.

Die Befehlszeile entfernt alle auf einmal aus `config.toml` und `keybindings.toml`:

```bash
graphene --prune-config
```

Der Befehl listet die unbekannten Einstellungen beider Dateien auf und fragt nach einer
Bestätigung. Außerhalb eines interaktiven Terminals ändert er nichts, außer Sie fügen
`--yes` hinzu:

```bash
graphene --prune-config --yes
```

Bekannte Einstellungen werden immer behalten, auch mit einem ungültigen Wert, und eine
Datei mit einem TOML-Syntaxfehler wird nie geändert. Eine fehlende `keybindings.toml`
wird aus ihrer Vorlage angelegt.

## Referenz der Einstellungen

Das ist die vollständige Liste. Die angegebenen Werte sind die Standardwerte.

### Allgemein

| Einstellung | Standard | Werte                                                                 |
|-------------|----------|-----------------------------------------------------------------------|
| `language` | `"auto"` | `"auto"`, `"en-US"`, `"en-GB"`, `"fr"`, `"fr-CA"`, `"es"`, `"de"`, `"it"`: Sprache der Oberfläche (Menüs, Palette, Einstellungen, Hinweise). `"en"` wird weiterhin für `"en-US"` akzeptiert, und Groß- und Kleinschreibung wird ignoriert. `"auto"` folgt der Sprache und Region des Systems: `fr_CA` ergibt Französisch (Kanada), `fr_BE` Französisch, `en_GB` Englisch (Vereinigtes Königreich), `es_*`, `de_*` und `it_*` Spanisch, Deutsch und Italienisch unabhängig von der Region (`es_MX` ergibt Spanisch), jede andere Sprache Englisch (Vereinigte Staaten). Wie man eine Übersetzung korrigiert, steht unter [Graphene übersetzen](../../i18n/CONTRIBUTING.md) (auf Englisch). Eine regionale Variante zeigt den Text ihrer Basissprache, wo sie keinen eigenen hat. Zahlen und Zeitdauern folgen ebenfalls der Sprache (`1,280` auf Englisch, `1 280` auf Französisch), ebenso die Konfigurationsfehler. |

`language` steht am Anfang der Datei, vor jedem Abschnitt.

### `[font]`

| Einstellung | Standard | Werte                                                                                  |
|-------------|----------|----------------------------------------------------------------------------------------|
| `family` | `""`    | Name der Schriftfamilie. Leer verwendet die Festbreitenschrift des Systems. Unter Linux listet `fc-list : family` die installierten Schriften auf. |
| `size`   | `14.0`  | Größe in Punkt, von 6 bis 72.                                                           |
| `line_height` | `1.3` | Höhe einer Zeile als Vielfaches der Größe, von 1,0 bis 2,0. |
| `letter_spacing` | `0.0` | Logische Pixel zwischen den Zeichen, von -2 bis 10; ein negativer Wert rückt sie zusammen. |
| `bold_family` | `""` | Schriftfamilie des fetten Texts. Leer: `family`. |
| `bold_style` | `""` | Stil des fetten Texts: eine Stärke (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), gefolgt oder nicht von `Italic` oder `Oblique`. Leer: `Bold`. |
| `italic_family` | `""` | Schriftfamilie des kursiven Texts. Leer: `family`. |
| `italic_style` | `""` | Stil des kursiven Texts: eine Stärke (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), gefolgt oder nicht von `Italic` oder `Oblique`. Leer: `Italic`. |
| `bold_italic_family` | `""` | Schriftfamilie des fett-kursiven Texts. Leer: `family`. |
| `bold_italic_style` | `""` | Stil des fett-kursiven Texts: eine Stärke (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), gefolgt oder nicht von `Italic` oder `Oblique`. Leer: `Bold Italic`. |
| `fallback` | `[]` | Familien, die in dieser Reihenfolge für die Zeichen versucht werden, die `family` nicht hat, zum Beispiel `["Symbols Nerd Font", "Noto Color Emoji"]`. Ein Zeichen, das keine davon hat, übernehmen wie ohne Liste die Schriften des Systems. Eine nicht installierte Familie wird übersprungen. Diese Zeichen gehören nicht zu Ligaturen. |
| `ligatures` | `true` | Zeigt die Ligaturen der Schriften, die welche haben (Fira Code, JetBrains Mono...): `->`, `===` und Ähnliches werden als ein Symbol gezeichnet. |
| `features` | `""`   | OpenType-Features des Terminaltexts, durch Leerzeichen oder Kommas getrennt: `"ss01"` oder `"+ss01"` schaltet ein Feature ein, `"-calt"` schaltet es aus, `"cv05=2"` setzt einen Wert. Ein Tag hat 4 Zeichen; wird ein Tag wiederholt, gewinnt das letzte. Beispiel: `"zero ss01"`. |

Die Rahmenzeichen und Blockelemente (U+2500 bis U+259F) und die Powerline-Trennzeichen
(U+E0B0 bis U+E0B3) stammen nicht aus der Schriftart: Graphene zeichnet sie in der Größe
der Zelle, sodass Rahmen und Trennzeichen des Prompts bei jeder Größe, Zeilenhöhe und
jedem Zeichenabstand lückenlos aneinanderschließen. Fett, Kursiv und die obigen
Schrifteinstellungen ändern ihre Form nicht. Braille, Sextanten und die anderen
Mosaikzeichen kommen weiterhin aus der Schriftart.

### `[window]`

| Einstellung          | Standard    | Werte                                                                                  |
|----------------------|-------------|----------------------------------------------------------------------------------------|
| `startup_mode`       | `"default"` | `"default"`: mit `width` × `height` öffnen. `"maximized"`: maximiert öffnen. `"remember"`: mit der Größe und dem Maximierungszustand des zuletzt geschlossenen Fensters öffnen. |
| `width`              | `960`       | Breite eines neuen Fensters in logischen Pixeln (größer als null).                      |
| `height`             | `600`       | Höhe eines neuen Fensters in logischen Pixeln (größer als null).                        |
| `padding`            | `8`         | Mindestabstand um den Text in logischen Pixeln (null oder mehr).                        |
| `background_opacity` | `1.0`       | Von `0.0` (transparent) bis `1.0` (deckend). Siehe [Designs](themes.md#durchscheinender-hintergrund). |
| `progress`           | `true`      | Zeigt den von Programmen gemeldeten Fortschritt (OSC 9;4) in Tabs, Bereichsleisten, Blöcken und der Taskleiste. `false` blendet ihn überall aus. |
| `startup`            | `"fresh"`   | `"fresh"`: ein Fenster mit einem Bereich. `"session"`: die letzte Sitzung (unten). `"layout"`: das Layout `layouts.default`. `"picker"`: eine Liste fragt, was geöffnet werden soll. Siehe [Öffnen beim Start](profiles-and-layouts.md#öffnen-beim-start). Jeder Wert speichert die Fenster, damit ein Wechsel zu `"session"` das letzte wiederfindet. Mit `"session"`: Graphene speichert das offene Fenster, solange es läuft (seine Tabs, deren Namen, die Anordnung der Bereiche, das Verzeichnis jeder Shell und die Schriftgröße jedes Bereichs), und öffnet es beim nächsten Start wieder, in seiner Größe und, auf demselben Bildschirm, an seiner Position. Fenster, die zusammen geschlossen wurden, innerhalb von 15 Sekunden vor dem letzten (Abmeldung, Herunterfahren, Absturz), kommen alle zurück, jedes in einem eigenen Fenster; ein lange vor den anderen geschlossenes Fenster nicht. Ein Start, während ein anderes Fenster offen ist, öffnet ein neues Fenster. Jeder Bereich startet eine neue Shell in seinem gespeicherten Verzeichnis oder, wenn es fehlt, in seinem nächsten noch vorhandenen übergeordneten Verzeichnis. Wird nur beim Start gelesen. Mit `-e`, `--columns`, `--lines` oder `--no-restore` gestartete Fenster bleiben außen vor. Das [Quick terminal](quick-terminal.md#wiederherstellung-der-sitzung) wird getrennt wiederhergestellt. Fenster, deren Programme einen Absturz überlebt haben oder im Hintergrund behalten wurden, kommen stattdessen zurück, mit diesen Programmen (siehe [Schließen](tabs-and-panes.md#schließen-und-bestätigung)). |
| `on_close`           | `"ask"`     | Was das Schließen eines Fensters mit den darin noch laufenden Programmen macht: `"ask"` zeigt einen Dialog, `"keep"` behält sie im Hintergrund, damit der nächste Start sie übernimmt, `"stop"` beendet sie. Das Setzen von **Nicht mehr fragen** im Dialog schreibt die Antwort hierher. Laufen nur Shells, schließt sich das Fenster, und sie werden beendet, unabhängig vom Wert. Ein Fenster, das seine Programme selbst ausführt (siehe den Hinweis unter [Schließen](tabs-and-panes.md#schließen-und-bestätigung)), und das Quick terminal können sie nicht behalten: `"keep"` fragt dort. |
| `remote_control`     | `true`      | Ob `graphene ctl` die Fenster, Tabs und Bereiche von der Befehlszeile oder einem Skript aus auflisten kann (siehe [Fernsteuerung](remote-control.md)). `false` lehnt es ab, ab dem nächsten Befehl. |

### `[scrollback]`

| Einstellung | Standard | Werte                                           |
|-------------|----------|-------------------------------------------------|
| `lines` | `10000` | Zahl der zu behaltenden Verlaufszeilen, bis 100000. Markierte Blöcke haben ein zweites Limit derselben Größe (siehe [Lesezeichen](command-blocks.md#lesezeichen)). |
| `standard_marks` | `true` | `true` oder `false`. Trennt [Befehlsblöcke](command-blocks.md#shells-ohne-die-integration) an den OSC-133-Marken einer Shell ohne die Integration, etwa nushell oder einer mit `kubectl` erreichten Shell. Liest auch das [aktuelle Verzeichnis](command-blocks.md#aktuelles-verzeichnis), das sie mit OSC 7 senden. |
| `subshell_integration` | `true` | `true` oder `false`. Auch eine [in einer integrierten Shell getippte](command-blocks.md#in-einer-integrierten-shell-getippte-shells) `bash`, `zsh` oder `fish` oder eine mit [`sudo`](command-blocks.md#mit-sudo-geöffnete-shells), [`su`](command-blocks.md#mit-su-geöffnete-shells) oder [`docker` und `podman`](command-blocks.md#in-einem-container-geöffnete-shells) geöffnete Shell ist integriert, mit vollständigen Befehlsblöcken. |

### `[blocks]`

| Einstellung      | Standard | Werte                                                          |
|------------------|----------|----------------------------------------------------------------|
| `show_duration`  | `true`   | `true` oder `false`. Zeigt in der [Kopfzeile](command-blocks.md#kopfzeile) des Blocks, wie lange ein Befehl lief oder schon läuft, ab 1 s. |
| `show_exit_code` | `true`   | `true` oder `false`. Zeigt dort den Exit-Code eines fehlgeschlagenen Befehls. |
| `show_start_time` | `true`   | `true` oder `false`. Zeigt dort, wann ein Befehl gestartet wurde, mit Datum, wenn es nicht heute war. |
| `rerun_button` | `true` | `true` oder `false`. Zeigt in der Kopfzeile des Blocks unter dem Zeiger eine Schaltfläche, die [den Befehl erneut ausführt](command-blocks.md#einen-befehl-erneut-ausführen). |
| `copy_command_button` | `true` | `true` oder `false`. Zeigt in der Kopfzeile des Blocks unter dem Zeiger eine Schaltfläche, die den Befehl kopiert. |
| `copy_output_button` | `true` | `true` oder `false`. Zeigt dort eine Schaltfläche, die die Ausgabe kopiert; fehlt, solange der Befehl läuft. |
| `menu_button` | `true` | `true` oder `false`. Zeigt dort eine Schaltfläche, die das Menü des Blocks öffnet. Sind alle sieben aus, haben die Blöcke keine Kopfzeile. |
| `failure_dashes` | `true` | `true` oder `false`. Strichelt den Statusbalken eines [fehlgeschlagenen Befehls](command-blocks.md#blöcke). |

### `[history]`

Der [Verlauf der beendeten Blöcke](command-blocks.md#blockverlauf), standardmäßig aus.

| Schlüssel | Standard | Bedeutung |
| --- | --- | --- |
| `enabled` | `false` | Zeichnet die beendeten Befehle und ihre Ausgabe in einer verschlüsselten Datenbank auf, deren Schlüssel im Schlüsselbund des Systems liegt. |
| `max_size_mb` | `500` | Größe in MiB, oberhalb der die ältesten Blöcke entfernt werden, mindestens 1. |
| `max_age_days` | `90` | Alter in Tagen, oberhalb dessen ein Block entfernt wird, mindestens 1. |
| `hosts` | `[]` | Entfernte Hosts, deren Blöcke ebenfalls aufgezeichnet werden, jeder als `user@host`. |
| `exclude_commands` | `[]` | Befehlszeilen, die nicht aufgezeichnet werden, `*` steht für beliebigen Text. |
| `exclude_directories` | `[]` | Ordner, deren Befehle samt Unterordnern nicht aufgezeichnet werden: vollständige Pfade oder mit `~` beginnend. |

### `[cursor]`

| Einstellung | Standard  | Werte                                                                                 |
|-------------|-----------|---------------------------------------------------------------------------------------|
| `shape`    | `"block"` | `"block"`, `"beam"` oder `"underline"`.                                               |
| `blinking` | `false`   | `true` oder `false`. Programme können Form und Blinken des Cursors weiterhin selbst ändern. |

### `[effects]`

| Einstellung      | Standard     | Werte |
|------------------|--------------|-------|
| `cursor`         | `"off"`      | `"off"`, `"glide"`, `"fade"` oder der Pfad eines `.wgsl`-Shaders: Effekt des Cursors. |
| `window`         | `"off"`      | `"off"`, `"crt"` oder der Pfad eines `.wgsl`-Shaders: Effekt des Fensters. |
| `window_scope`   | `"terminal"` | `"terminal"` (der Terminaltext), `"interface"` (auch die Panels und Leisten, nicht die Dialoge) oder `"window"` (alles): Bereich des Fenstereffekts. |
| `animated`       | `false`      | `true` oder `false`. Zeichnet für eigene Shader ständig neu. Die eingebauten Effekte ignorieren es. |
| `reduced_motion` | `false`      | `true` oder `false`. Schaltet alle Animationen ab. |

Der Pfad eines Shaders ist relativ zum Konfigurationsordner, und `~` steht für Ihren
persönlichen Ordner. Ein Name, der weder ein aufgeführter Wert noch ein auf `.wgsl` endender
Pfad ist, wird gemeldet: Der Effekt behält seinen bisherigen Wert.

Siehe [Visuelle Effekte](effects.md).

### `[keyboard]`

| Einstellung | Standard | Werte                                                                                                          |
|-------------|----------|----------------------------------------------------------------------------------------------------------------|
| `ime`   | `true`  | `true` oder `false`. Tippt Text über die Eingabemethode des Systems (IME) im Terminalfenster: CJK-Text, Emoji, zusammengesetzte Zeichen. |
| `sequence_timeout_ms` | `5000` | `0` bis `60000`. Zeit für die nächste Taste einer Tastenfolge, in Millisekunden; `0` wartet unbegrenzt. |
| `key_hints_delay_ms` | `500` | `0` bis `10000`. Wartezeit, bevor die nächsten Tasten einer Folge oder eines Modus aufgelistet werden, in Millisekunden; `0` zeigt sie sofort. |

Unter macOS verhindert `ime = false` auch, dass Tottasten kombinieren (`^` und dann `e`
ergibt nicht mehr `ê`).

### `[selection]`

| Einstellung       | Standard     | Werte                                             |
|-------------------|--------------|---------------------------------------------------|
| `word_separators` | (siehe unten) | Zeichen, die bei einem Doppelklick ein Wort beenden. |

Der Standardwert ist:

```toml
word_separators = ",│`|\"' ()[]{}<>\t"
```

`:` steht nicht in der Liste, sodass eine URL oder ein `host:port` mit einem Doppelklick
ganz ausgewählt wird.

### `[clipboard]`

| Einstellung | Standard | Werte |
|---|---|---|
| `program_write` | `"allow"` | `"allow"`, `"ask"` oder `"deny"`: erlauben, nachfragen oder ablehnen, wenn ein Programm Text kopiert. Siehe [Programme, die Text kopieren](selection-and-clipboard.md#programme-die-text-kopieren). |
| `confirm_paste` | `true` | `true` oder `false`: nachfragen, bevor mehrere Zeilen in ein Programm eingefügt werden, das jede sofort ausführen würde. Siehe [Mehrere Zeilen einfügen](selection-and-clipboard.md#mehrere-zeilen-einfügen). |

### `[tabs]`

| Einstellung | Standard | Werte                                                                  |
|-------------|----------|------------------------------------------------------------------------|
| `position` | `"top"` | Rand der Tableiste: `"top"`, `"bottom"`, `"left"` oder `"right"`. Siehe [Tabs und Bereiche](tabs-and-panes.md#tabs). |
| `icons`    | `true`  | Zeigt auf jedem Tab das Symbol des Programms seines aktiven Bereichs. Siehe [Tab-Symbole](tabs-and-panes.md#tab-symbole). |

### `[presentation]`

| Einstellung          | Standard | Werte                                                                                                                                                     |
|----------------------|----------|-----------------------------------------------------------------------------------------------------------------------------------------------------------|
| `text_size`          | `150`    | Prozentwert von 100 bis 300: Textgröße der Bereiche im [Präsentationsmodus](tabs-and-panes.md#präsentationsmodus). `100` behält die Größe.                |
| `show_keys`          | `true`   | `true` oder `false`. Zeigt die gedrückten Kürzel und Sondertasten, nie den getippten Text, im [Präsentationsmodus](tabs-and-panes.md#präsentationsmodus). |
| `mute_notifications` | `true`   | `true` oder `false`. Keine Desktop-Benachrichtigung und kein Abzeichen im [Präsentationsmodus](tabs-and-panes.md#präsentationsmodus).                     |
| `mask_secrets`       | `true`   | `true` oder `false`. Stellt erkannte Geheimnisse im [Präsentationsmodus](tabs-and-panes.md#präsentationsmodus) als Punkte dar; die Erkennung findet nicht jedes. |

### `[theme]`

| Einstellung | Standard           | Werte                                                                     |
|-------------|--------------------|---------------------------------------------------------------------------|
| `name`  | `"graphene-night"` | Name des Designs: ein integriertes Design oder eine Ihrer Design-Dateien.     |
| `light` | nicht gesetzt      | Design, wenn das System im hellen Modus ist. Braucht auch `dark`.             |
| `dark`  | nicht gesetzt      | Design, wenn das System im dunklen Modus ist. Braucht auch `light`.           |
| `minimum_contrast` | `"off"` | Kontrast, auf den schwer lesbarer Text auf dem Bildschirm korrigiert wird: `"off"`, `"readable"` (4,5:1) oder `"strong"` (7:1). Siehe [Designs](themes.md#mindestkontrast). |

Sind `light` und `dark` beide gesetzt, folgt Graphene dem Erscheinungsbild des Systems,
und `name` wird nicht verwendet. Verlangt das System mehr Kontrast, treten die
mitgelieferten kontrastreichen Designs an ihre Stelle. Siehe
[Designs](themes.md#dem-hellendunklen-modus-des-systems-folgen).

### `[layouts]`

| Einstellung | Standard | Werte |
|---|---|---|
| `default` | nicht festgelegt | Layout, das bei `window.startup = "layout"` geöffnet wird: der Name einer Datei des Ordners `layouts` ohne `.toml`. Siehe [Öffnen beim Start](profiles-and-layouts.md#öffnen-beim-start). |

### `[profiles]`

| Einstellung | Standard | Werte |
|---|---|---|
| `default` | nicht gesetzt | Profil der Bereiche, die ohne Profil geöffnet werden: Name einer Datei des Ordners `profiles` ohne `.toml`. Siehe [Profile und Layouts](profiles-and-layouts.md#standardprofil). |
| `rules` | keine | `[[profiles.rules]]`-Tabellen, die das Aussehen eines Bereichs danach ändern, was in ihm läuft. Siehe [Automatischer Wechsel](profiles-and-layouts.md#automatischer-wechsel). |

### Tastenkürzel

Tastenkürzel werden nicht in `config.toml` festgelegt: Sie haben ihre eigene Datei,
`keybindings.toml` (ein Abschnitt `[keybindings]`, dasselbe Format). Siehe die Seite
[Tastenkürzel](keybindings.md#tastenkürzel-ändern) für die Syntax, die Aktionsnamen und
die Standard-Tastenkürzel. Ein in `config.toml` gefundener Abschnitt `[keybindings]`
wird beim Start nach `keybindings.toml` verschoben.

### `[updates]`

| Einstellung | Standard | Werte                                                                                          |
|-------------|----------|------------------------------------------------------------------------------------------------|
| `check`    | `true`   | `true` oder `false`. Auf GitHub nach einer neueren Version suchen; `false` macht überhaupt keinen Netzwerkaufruf. |
| `interval` | `"auto"` | `"auto"`, `"6h"`, `"12h"`, `"24h"`, `"2d"`, `"3d"` oder `"1w"`. `"auto"` ist 24 Stunden für eine Veröffentlichung, 6 Stunden für einen Entwicklungs-Build. |
| `whats_new` | `true`   | `true` oder `false`. Das [Versionsprotokoll](getting-started.md#das-versionsprotokoll) mit den Änderungen beim ersten Start einer neueren Version öffnen. Macht keinen Netzwerkaufruf, funktioniert also auch mit `check = false`. |

Die Schaltfläche **Versionsprotokoll** unter diesen Einstellungen öffnet das Versionsprotokoll, die ganze Historie.

### `[notifications]`

| Einstellung         | Standard | Werte                                                                                   |
|---------------------|----------|-----------------------------------------------------------------------------------------|
| `program`           | `true`  | `true` oder `false`. Die von Programmen angeforderten Benachrichtigungen zeigen (OSC 9, OSC 777). |
| `command_finished`  | `true`  | `true` oder `false`. Benachrichtigen, wenn ein Befehl endet, der mindestens `command_threshold` Sekunden lief. |
| `command_threshold` | `10`    | Ganze Zahl von Sekunden, mindestens 1. Ein Wert unter 1 wird abgelehnt und der vorherige behalten. |
| `bell`              | `false` | `true` oder `false`. Die Terminalglocke in eine Benachrichtigung verwandeln.             |

Eine Änderung gilt ab der nächsten Benachrichtigung.

Die Benachrichtigungen der [Trigger](triggers.md#benachrichtigungen) werden in
`triggers.toml` verlangt: Diese Einstellungen schalten sie nicht ab.

#### `[notifications.rate_limit]`

Hält ein Programm in einer Schleife davon ab, den Desktop zu überfluten: Einige
Benachrichtigungen hintereinander werden alle angezeigt, dann werden sie gestreckt.

| Einstellung   | Standard | Werte                                                                                   |
|---------------|----------|-----------------------------------------------------------------------------------------|
| `burst_count` | `5`     | Ganze Zahl, mindestens 1. Benachrichtigungen, die ein Bereich auf einmal senden kann, bevor er begrenzt wird. |
| `per_second`  | `1.0`   | Zahl, null oder größer. Benachrichtigungen pro Sekunde, sobald der Schub aufgebraucht ist: `0.2` ist eine alle 5 Sekunden. `0` schaltet die Begrenzung aus. |

Beide stehen auch im Abschnitt **Benachrichtigungen** des
[Einstellungsfensters](#einstellungsfenster). Ein ungültiger Wert wird abgelehnt und der
vorherige behalten. Zum Beispiel, um 3 Benachrichtigungen hintereinander zu erlauben,
dann eine alle 5 Sekunden:

```toml
[notifications.rate_limit]
burst_count = 3
per_second = 0.2
```

- Jeder Bereich hat seine eigene Begrenzung, geteilt von seinen Programmen, seinen
  Befehlen und seiner Glocke.
- Jenseits der Begrenzung wird nur die neueste Benachrichtigung des Bereichs behalten.
  Sie erscheint, sobald die Begrenzung es erlaubt, außer Sie sehen sich den Bereich
  vorher an oder schließen ihn.
- Die Zähler auf den Tabs und Bereichsleisten zählen jede Benachrichtigung sofort,
  angezeigt oder nicht.
- Die Zahl ungesehener Benachrichtigungen auf dem Fenstersymbol und die
  Aufmerksamkeitsanforderungen des Fensters (die Glocke) folgen denselben Einstellungen,
  jede für sich. Die Zahl holt den genauen Gesamtwert auf und sinkt sofort; die
  überzähligen Anforderungen werden ignoriert.

#### Desktop-Unterstützung

Unter Linux gehen Benachrichtigungen über D-Bus an den Benachrichtigungsserver des
Desktops: Jeder Bereich zeigt höchstens eine, ein Klick darauf bringt den Bereich
zurück, und die Zahl ungesehener Benachrichtigungen des Fensters wird von Docks, die das
unterstützen (KDE Plasma, das Ubuntu-Dock, Dash to Dock), auf dem Taskleistensymbol
angezeigt. Ohne Benachrichtigungsserver werden nur die Zähler auf den Tabs und
Bereichsleisten angezeigt. Unter Wayland hängt es vom Compositor ab, ob ein Klick auf
eine Benachrichtigung das Fenster nach vorne holt.

Unter macOS gehen Benachrichtigungen an die Mitteilungszentrale, die bei der ersten um
Erlaubnis fragt: Jeder Bereich zeigt höchstens eine, ein Klick darauf bringt den Bereich
zurück, und die Zahl ungesehener Benachrichtigungen des Fensters wird auf dem Dock-Symbol
angezeigt. Benachrichtigungen erfordern, dass Graphene aus `Graphene.app` läuft; auf
andere Weise gestartet werden nur das Dock-Abzeichen und die Zähler auf den Tabs und
Bereichsleisten angezeigt.

### `[quick_terminal]`

Ein Terminal, das von einem Bildschirmrand hereingleitet und zwischen zwei Verwendungen
resident bleibt. Verfügbar unter macOS und unter Linux mit X11 und, über XWayland, unter
Wayland; ohne XWayland startet es nicht, und sein Einstellungsabschnitt ist deaktiviert. Siehe
[Quick terminal](quick-terminal.md) für den Befehl, der es anzeigt.

| Einstellung          | Standard   | Werte                                                                                  |
|----------------------|------------|----------------------------------------------------------------------------------------|
| `enabled`            | `false`    | `true` oder `false`. Graphene erlauben, das Quick terminal zu starten. Solange `false`, wird es nie gestartet, und `graphene --quick-toggle` schlägt fehl. Gilt beim nächsten Start von Graphene. |
| `hotkey`             | `""`       | Natives globales Tastenkürzel, das das Quick terminal ein- oder ausblendet, geschrieben wie ein [Tastenkürzel](#tastenkürzel) (`"Ctrl+F12"`). Leer: keines. Unter Wayland fragt die Desktopumgebung nach Bestätigung und kann eine andere Taste verwenden: siehe [Globales Tastenkürzel](quick-terminal.md#globales-tastenkürzel). |
| `edge`               | `"top"`    | Bildschirmrand, von dem es hereingleitet: `"top"`, `"bottom"`, `"left"` oder `"right"`. |
| `size`               | `40`       | Prozent des Bildschirms, von 10 bis 100: die Höhe für `top` und `bottom`, die Breite für `left` und `right`. Die andere Dimension nimmt den ganzen Bildschirm ein. |
| `screen`             | `"active"` | `"active"` (der Bildschirm unter dem Mauszeiger), `"primary"` oder der Name eines Bildschirms. Ein Name, der zu keinem Bildschirm passt, fällt auf `"active"` zurück. |
| `animation_ms`       | `150`      | Dauer des Hereingleitens in Millisekunden, `0` für keines, höchstens 1000.             |
| `hide_on_focus_loss` | `true`     | `true` oder `false`. Das Quick terminal ausblenden, wenn es den Fokus verliert.        |
| `autostart`          | `false`    | `true` oder `false`. Das Quick terminal bei der Anmeldung ausgeblendet starten. Siehe [Mit der Sitzung starten](quick-terminal.md#mit-der-sitzung-starten). |

`edge`, `size`, `screen` und `animation_ms` gelten beim nächsten Anzeigen des Quick
terminal.

### `[help]`

| Einstellung | Standard | Werte                                                                                    |
|-------------|----------|------------------------------------------------------------------------------------------|
| `tips`      | `true`   | `true` oder `false`. Jeden [Tipp](getting-started.md#tipps) einmal zeigen, wenn seine Funktion nützlich wird, und die [Erklärungen fehlgeschlagener Befehle](command-blocks.md#fehlgeschlagene-befehle). `false` schaltet beides aus. Das [Fenster „Erste Schritte“](getting-started.md#das-fenster-erste-schritte) öffnet sich in jedem Fall einmal. |

### `[snippets]`

| Einstellung | Standard | Werte |
|-------------|----------|-------|
| `project`   | `true`   | `true` oder `false`. Den Ordner `.graphene/snippets/` des aktuellen Verzeichnisses und jedes seiner übergeordneten Ordner laden. |
| `folders`   | `[]`     | Liste von Pfaden. Zusätzliche Snippet-Ordner oder Projektordner, deren Snippets verfügbar sind, wenn das aktuelle Verzeichnis darin liegt. `~` steht für den Home-Ordner. Von den Einstellungen geschrieben. |

Die globalen Snippets sind die `*.toml`-Dateien im Ordner `snippets` des Konfigurationsverzeichnisses.

### `[ssh]`

| Einstellung   | Standard  | Werte |
|---------------|-----------|-------|
| `integration` | `"cache"` | `"cache"`, `"ephemeral"`, `"ask"` oder `"off"`: Shell-Integration der Hosts, die mit `ssh` erreicht werden. `"cache"` kopiert die Skripte einmal auf den Host, `"ephemeral"` sendet sie bei jeder Verbindung und hinterlässt keine Datei, `"ask"` fragt bei der ersten Verbindung, `"off"` ist ein reines `ssh`. |

`[ssh.hosts]` enthält die Ausnahmen: je Host ein Schlüssel `"benutzer@host"` oder `"host"` mit einem dieser Werte. Zuerst wird `benutzer@host` gesucht, dann `host`, dann `integration`. Ein unbekannter Wert wird gemeldet: `integration` behält dann den bisherigen Wert, ein Host-Eintrag wird ignoriert. Siehe [SSH-Sitzungen](command-blocks.md#ssh-sitzungen).

```toml
[ssh]
integration = "cache"

[ssh.hosts]
"deploy@prod.example.com" = "ephemeral"
"backup.example.com" = "off" # alle Benutzer dieses Hosts
```

### `[links]`

| Einstellung  | Standard | Werte |
|--------------|----------|-------|
| `file_paths` | `true`   | `true` oder `false`: In der Ausgabe gezeigte [Dateipfade](images-and-links.md#dateipfade) sind anklickbar. `file:`-Links sind nicht betroffen. |
| `open`       | `[]`     | Regeln, die je nach Endung wählen, wie Dateien geöffnet werden. Die erste passende Regel gewinnt. |

Eine Regel hat `extensions` (eine Liste, ohne Punkt, Groß- und Kleinschreibung egal),
`command` und optional `mode`: `"auto"` (Standard: ein Bereich für Terminal-Editoren,
sonst für sich), `"pane"` oder `"external"`. In `command` werden `{file}`, `{line}` und
`{column}` ersetzt (Zeile und Spalte sind 1, wenn unbekannt). Der Befehl wird nicht durch
eine Shell ausgeführt. Ohne `{file}` wird die Datei angehängt, mit der Zeile bei den
Editoren, die Graphene kennt. Eine ungültige Regel wird gemeldet und ignoriert.

Beide Schlüssel lassen sich auch im Abschnitt **Links** der Einstellungen bearbeiten: der Schalter, dann eine Tabelle mit einer Zeile pro Regel. Eine Zeile wird gespeichert, sobald sie eine Endung und einen Befehl hat. Beim Bearbeiten der Tabelle wird die Liste neu geschrieben: Kommentare darin und als ungültig ignorierte Regeln werden entfernt.

```toml
[links]
open = [
  { extensions = ["png", "jpg"], command = "gimp {file}", mode = "external" },
  { extensions = ["md"], command = "nvim +{line} {file}" },
]
```

### `[hints]`

| Einstellung | Standard | Werte |
|-------------|----------|-------|
| `patterns`  | `[]` | Eigene Ziele als Tabellen mit `name` und `regex`. |

`regex` verwendet die Syntax der Suche mit regulären Ausdrücken. Ein Muster mit leerem Namen, ungültigem Ausdruck oder einem Ausdruck, der auf leeren Text passt, wird gemeldet und ignoriert; die anderen bleiben. Änderungen gelten beim nächsten Anzeigen der Marken.

```toml
[hints]
patterns = [
  { name = "ticket", regex = "[A-Z]+-[0-9]+" },
]
```

Die Muster lassen sich auch im Bereich **Hints** der Einstellungen bearbeiten, in einer Tabelle mit einer Zeile je Muster. Eine Zeile wird geschrieben, sobald sie einen Namen und einen gültigen Ausdruck hat. Das Bearbeiten der Tabelle schreibt die Liste neu: Kommentare darin und als ungültig ignorierte Muster werden entfernt.

### `[secrets]`

`rules` ändert und ergänzt die Regeln, die Geheimnisse erkennen. Sie gelten für das [Exportfenster](command-blocks.md#geheimnisse-verbergen), den [Blockverlauf](command-blocks.md#blockverlauf) und den [Assistenten](assistant.md#was-gesendet-wird). Die eingebauten Regeln werden mit Graphene ausgeliefert, ein Update bringt also die neuen mit: Deine Datei enthält nur deine Änderungen.

| Schlüssel | Werte |
|---|---|
| `name` | Erforderlich. Der Name einer eingebauten Regel ändert diese; ein anderer Name fügt eine Regel hinzu. |
| `regex` | Der Ausdruck, für eigene Regeln erforderlich. Das Geheimnis ist die Gruppe namens `v`, `d`, `s`, `od` oder `os`, sonst der ganze Treffer. |
| `ignore` | Ein Ausdruck: Ein Geheimnis, das er findet, bleibt lesbar. `""` ignoriert keines. Die eingebauten Regeln ignorieren Verweise und Platzhalter wie `$NAME`, `<name>` oder `***`. |
| `enabled` | `false` schaltet die Regel ab. |

```toml
[secrets]
rules = [
  { name = "jwt", enabled = false },
  { name = "my-token", regex = "MYT-[0-9a-f]{32}" },
]
```

Die eingebauten Regeln sind `private-key`, `github-token`, `github-fine-grained-token`, `gitlab-token`, `aws-access-key`, `slack-token`, `stripe-key`, `openai-anthropic-key`, `google-api-key`, `npm-token`, `hugging-face-token`, `jwt`, `authorization-header`, `url-password`, `assignment`, `pass-assignment`, `secret-option` und `curl-user`. Der Abschnitt **Geheimnisse** der Einstellungen listet alle auf, links auf, jede mit einem Kästchen zum Abschalten. Rechts steht die gewählte Regel mit ihrem ganzen Ausdruck, den ignorierten Werten und, wenn sie geändert ist, einem Knopf zum Zurücksetzen. **Regel hinzufügen** fügt eigene Regeln hinzu. Eine ungültige Regel wird gemeldet und ignoriert.

### `[ai]`

| Einstellung | Standard | Werte |
|---|---|---|
| `enabled` | `false` | `true` oder `false`: der KI-Assistent. |
| `provider` | `""` | Standardanbieter: der Name einer Tabelle `[ai.providers.<name>]`. Leer für den ersten in alphabetischer Reihenfolge. `"@last-used"` für den der zuletzt gesendeten Anfrage. Mit `"@last-used"` wird auch das gewählte Modell gemerkt. |

Jede Tabelle `[ai.providers.<name>]` beschreibt einen Anbieter. Sein Name enthält nur Buchstaben ohne Akzente, Ziffern, `-` und `_`.

| Schlüssel | Typen | Werte |
|---|---|---|
| `type` | alle | `"claude-code"` oder `"codex"` für den gleichnamigen Befehl mit seinem eigenen Konto, `"openai"` oder `"anthropic"` für eine API in diesem Format. Erforderlich. |
| `model` | alle | Name des Modells. Für eine API erforderlich; ein Befehl hat seinen eigenen Standard. |
| `models` | alle | Im Panel zusätzlich zu `model` angebotene Modelle: je eine Tabelle `[[ai.providers.<name>.models]]` mit `name` und `images` (`true`, wenn das Modell Bilder liest, standardmäßig `false`). Kein Name doppelt. |
| `base_url` | API | Adresse der API, mit `https`. `http` ist nur zu diesem Computer erlaubt (`localhost`, `127.0.0.0/8`, `::1`). Ohne sie die öffentliche API von OpenAI oder Anthropic. |
| `api_key_env` | API | Name der Umgebungsvariable mit dem API-Schlüssel. Ohne sie kommt der Schlüssel aus dem Schlüsselbund des Systems. |
| `auth` | API | Header mit dem Schlüssel: `"bearer"` (`Authorization: Bearer`) oder `"x-api-key"`. Ohne Angabe `bearer` für `openai` und `x-api-key` für `anthropic`. |
| `headers` | API | Tabelle zusätzlicher HTTP-Header, die im Klartext mit jeder Anfrage gesendet werden. Ein Header mit demselben Namen wie einer von Graphene ersetzt diesen. `{session_id}` in einem Wert wird durch eine Kennung der Unterhaltung ersetzt. `content-type`, `content-length`, `host`, `connection` und `transfer-encoding` werden abgelehnt, ebenso `authorization`, `x-api-key`, `api-key` und `cookie`, deren Wert geheim ist und in `secret_headers` gehört. |
| `secret_headers` | API | Namen der HTTP-Header mit geheimem Wert, etwa `["authorization"]`. Die Werte liegen im Schlüsselbund des Systems, in den Einstellungen eingegeben, nie in dieser Datei. Fehlt einer, wird die Anfrage abgebrochen. Mit `authorization`, `x-api-key` oder `api-key` ist der API-Schlüssel optional. |
| `command` | Befehl | Pfad des Befehls, wenn er nicht im `PATH` von Graphene liegt. |
| `preview` | alle | `"auto"` (Standard) zeigt den Inhalt vor dem Senden an einen entfernten Anbieter, `"always"` auch an einen lokalen. |

Ein API-Schlüssel gehört nie in diese Datei: ein Schlüssel `api_key` wird gemeldet und ignoriert. Ein Anbieter mit einem ungültigen Wert oder ohne einen erforderlichen Schlüssel wird ganz ignoriert oder bleibt beim Neuladen der Datei, wie er war.

Diese Schlüssel haben auch Bedienelemente im Abschnitt **KI-Assistent** der Einstellungen, der einen API-Schlüssel im Schlüsselbund des Systems speichert und einen Anbieter testet.

Bei einer API können die Einstellungen auch die Modellliste des Servers laden (`GET <base_url>/models`, für `anthropic` `<base_url>/v1/models`), mit dem Schlüssel und den Headern einer Anfrage.

```toml
[ai]
enabled = true
provider = "claude"

[ai.providers.claude]
type = "claude-code"

[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "<model>"

[ai.providers.work]
type = "anthropic"
model = "<model>"
api_key_env = "ANTHROPIC_API_KEY"

[[ai.providers.work.models]]
name = "<model>"
images = true

[ai.providers.work.headers]
x-session = "{session_id}"
```

## Suche nach Aktualisierungen

Solange `updates.check` `true` ist, fragt Graphene im Hintergrund bei GitHub nach, ob es
eine neuere Version gibt, höchstens einmal pro `updates.interval`. Das ist die einzige
Netzwerkanfrage, die Graphene stellt. Gibt es eine neuere Version, bietet ein Hinweis
oben im Fenster an:

- **Version ansehen**: öffnet die Seite der Version in Ihrem Browser;
- **Diese Version ignorieren**: blendet den Hinweis dauerhaft aus, bis zu einer noch
  neueren Version;
- **×**: blendet ihn bis zum nächsten Start aus.

Ein in der Zukunft datierter letzter Prüfzeitpunkt, den eine falsche Systemuhr
hinterlässt, schiebt die nächste Prüfung nicht mehr auf: Graphene behandelt ihn, als wäre
nie geprüft worden, und prüft beim nächsten Start erneut.

## Neustart nach einer Aktualisierung

Wenn eine neuere Version von Graphene installiert wird, während ein Fenster oder das
[Quick terminal](quick-terminal.md) läuft, sagt ein Hinweis oben das innerhalb einer
Minute an, oder sobald Sie zu ihm zurückkehren: *Graphene 0.6.0 ist installiert*. Er
bietet an:

- **Neu starten**: öffnet dieses Fenster mit der neuen Version wieder, mit seiner Größe,
  seinen Tabs und Bereichen; die anderen Fenster und das Quick terminal folgen;
- **×**: blendet den Hinweis aus, bis eine noch neuere Version installiert wird.

Mehrere Hinweise können gleichzeitig erscheinen, vom oberen Fensterrand aus gestapelt: die Konfigurationsfehler, dann die Programme, die mit dem Fenster enden, dann dieser, dann die Update-Prüfung von oben, die eine bereits installierte Version auslässt. Das Schließen eines Hinweises lässt die anderen stehen.

Die Programme laufen während des Neustarts weiter, da sie im
[Hintergrundprozess](tabs-and-panes.md#schließen-und-bestätigung) laufen. In einem
Fenster, das *Die Programme dieses Fensters werden beim Schließen beendet* anzeigt (der
Hinweis erscheint, sobald Sie jenen geschlossen haben), werden sie stattdessen beendet, und das Fenster startet nur über seinen eigenen Hinweis neu: Eine Bestätigung wird verlangt, wenn noch eines läuft, wie beim
Schließen des Fensters ([`window.on_close`](#window) auf `"stop"` überspringt sie), dann
öffnen sich die Tabs mit neuen Shells in ihren Verzeichnissen wieder, unabhängig
von `window.startup`.

Sie können auch auf Abruf neu starten, ohne auf eine neuere Version zu warten: Führen Sie `graphene --restart` in einem beliebigen Terminal aus oder die Aktion **Graphene neu starten** der Befehlspalette (kein Standard-Tastenkürzel; weisen Sie der Aktion `restart` in den Tastenkürzeln eines zu). Der Hintergrundprozess geht an die aktuelle ausführbare Datei über, und jedes daran angebundene Fenster öffnet sich mit seinen Tabs, Bereichen und weiterlaufenden Programmen wieder; im Hintergrund gehaltene Fenster bleiben unverändert. `graphene --restart` öffnet kein Fenster und nimmt keine weitere Option an, außer `--help`: bei einer anderen gibt es einen Fehler aus und endet mit dem Code 2. Ohne Hintergrundprozess öffnet es ein Fenster, wie `graphene` allein; schlägt die Übergabe fehl, gibt es den Grund aus und endet mit dem Code 1. Aus der Palette öffnet sich ein Fenster, dessen Übergabe fehlschlägt, allein auf dem bestehenden Prozess wieder, die anderen bleiben offen. Ein Fenster, dessen Programme in seinem eigenen Prozess laufen, startet sich selbst neu, mit der oben beschriebenen Bestätigung, und `graphene --restart` rührt es nicht an.

Das stellt keine Netzwerkanfrage und hängt nicht von `updates.check` ab. Graphene sieht
sich die ausführbare Datei an, aus der es gestartet wurde: Ein unter anderem Namen
heruntergeladenes AppImage wird nicht bemerkt, ebenso wenig eine zurückgespielte ältere
Version.

## Gespeicherter Zustand

Graphene behält einige Dateien zwischen Starts: die letzte Fenstergröße (für
`startup_mode = "remember"`), das Ergebnis der letzten Suche nach Aktualisierungen, die
zuletzt aus der Befehlspalette ausgeführten Aktionen, die Breite des
[Hilfe-Panels](getting-started.md#das-hilfe-panel) und ob das Fenster „Erste Schritte“
schon gezeigt wurde. Der
Unterordner `sessions/` enthält eine Datei pro
offenem Fenster, die während seiner Laufzeit neu geschrieben und nach dem Schließen für
den nächsten Start behalten wird.

| System | Zustandsordner                              |
|--------|---------------------------------------------|
| Linux  | `~/.local/state/graphene/`                  |
| macOS  | `~/Library/Application Support/graphene/`   |

Ist `XDG_STATE_HOME` gesetzt, wird stattdessen `$XDG_STATE_HOME/graphene/` verwendet.
Den Ordner zu löschen ist harmlos.

## Protokolle

Graphene schreibt Warnungen und Fehler in seine Standardfehlerausgabe. Die
Umgebungsvariable `RUST_LOG` legt die Stufe fest (Standard `warn`), zum Beispiel:

```bash
RUST_LOG=info graphene
```

Starten Sie Graphene aus einem anderen Terminal, um sie zu sehen.
