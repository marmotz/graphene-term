[English](../en/keybindings.md) · [Français](../fr/keybindings.md) · [Español](../es/keybindings.md) · [Italiano](../it/keybindings.md)

# Tastenkürzel

Jede Aktion unten hat ein Standard-Tastenkürzel, und jedes Tastenkürzel kann geändert
werden. Die [Befehlspalette](tabs-and-panes.md#befehlspalette) (`Ctrl+Shift+P`) listet
alle Aktionen mit ihrem aktuellen Tastenkürzel auf. Linux verwendet `Ctrl`,
macOS verwendet `Cmd`: siehe [Tastenkürzel unter macOS](#tastenkürzel-unter-macos).

- [Standard-Tastenkürzel](#standard-tastenkürzel)
- [Tastenkürzel unter macOS](#tastenkürzel-unter-macos)
- [Textfelder](#textfelder)
- [Spickzettel](#spickzettel)
- [Tastenkürzel ändern](#tastenkürzel-ändern)
- [Tastenfolgen](#tastenfolgen)
- [Modi](#modi)
- [Tastenhilfe](#tastenhilfe)
- [Tastaturprotokolle](#tastaturprotokolle)
- [Aktionsnamen](#aktionsnamen)

Tastenkürzel, die nur beim Bearbeiten der Befehlszeile funktionieren, stehen auf der
Seite [Eingabeeditor](input-editor.md); Mausgesten stehen auf den Seiten der jeweiligen
Funktion.

## Standard-Tastenkürzel

Dies sind die Tastenkürzel unter Linux; macOS hat [eigene](#tastenkürzel-unter-macos).

### Zwischenablage

| Tasten                                | Aktion                                     |
|---------------------------------------|--------------------------------------------|
| `Ctrl+Shift+C`, Taste `Copy`          | Die Auswahl in die Zwischenablage kopieren |
| `Ctrl+Shift+V`, `Shift+Insert`, Taste `Paste` | Einfügen                           |
| `Ctrl+Shift+Space`                    | Ziele auf dem Bildschirm beschriften ([Hints](hints.md)) |
| `Ctrl+Shift+Y`                        | [Kopiermodus](selection-and-clipboard.md#kopiermodus) betreten |

### Blättern und Schriftgröße

| Tasten                               | Aktion                                                                                 |
|--------------------------------------|----------------------------------------------------------------------------------------|
| `Shift+PageUp` / `Shift+PageDown`    | Eine Seite nach oben / unten blättern (der zuletzt angeklickte Block oder der Verlauf) |
| `Shift+Home` / `Shift+End`           | Anfang / Ende des Verlaufs                                                             |
| `Ctrl+=` oder `Ctrl++`               | Größere Schrift im aktiven Bereich                                                     |
| `Ctrl+-` oder `Ctrl+_`               | Kleinere Schrift im aktiven Bereich                                                    |
| `Ctrl+0`                             | Aktiver Bereich zurück auf die konfigurierte Schriftgröße                              |
| `Ctrl+Shift+0`                       | Jeder Bereich zurück auf die konfigurierte Schriftgröße                                |
| `Ctrl` + Mausrad (`Cmd` unter macOS) | Größere / kleinere Schrift im Bereich unter der Maus                                   |

Jeder Bereich hat seine eigene Schriftgröße. Eine Teilung beginnt mit der Größe des
Bereichs, aus dem sie hervorgeht, ein neuer Tab mit der konfigurierten Größe.

Am Prompt wählen `Shift+Home` und `Shift+End` stattdessen in der Befehlszeile aus
(siehe [Eingabeeditor](input-editor.md)).

### Befehlsblöcke

| Tasten                                    | Aktion                                              |
|-------------------------------------------|-----------------------------------------------------|
| `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` | Den vorherigen / nächsten Befehlsblock auswählen  |
| `Ctrl+Shift+Alt+C`                        | Den Befehl der ausgewählten (oder des letzten) Blöcke kopieren |
| `Ctrl+Shift+Alt+O`                        | Die Ausgabe der ausgewählten (oder des letzten) Blöcke kopieren |
| `Ctrl+Shift+Alt+S`                        | Die ausgewählten (oder den letzten) Blöcke exportieren |
| `Ctrl+Shift+Z`                            | Die ausgewählten (oder den letzten) Blöcke ein- / ausklappen|
| `Ctrl+Shift+M`                            | Den ausgewählten (oder letzten) Block markieren oder sein Lesezeichen entfernen |
| `Ctrl+Shift+J` | Die strukturierte Ansicht des ausgewählten (oder letzten) Blocks oder seinen Text anzeigen |
| `Ctrl+Shift+L` | Die Ausgabe des ausgewählten (oder letzten) Blocks filtern oder seinen Text anzeigen |
| `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown`   | Den vorherigen / nächsten markierten Block auswählen |
| Die markierten Blöcke des Bereichs auflisten | `Ctrl+Alt+B`                                         |
| Im Blockverlauf suchen                       | `Ctrl+Alt+F`                                         |
| Privater Bereich, privater Tab: nichts im Blockverlauf aufzeichnen, oder wieder aufzeichnen| `Ctrl+Alt+P`, `Ctrl+Shift+Alt+P`                     |
| `Ctrl+Shift+Alt+Z`                        | Alle beendeten Blöcke einklappen oder alle ausklappen |

Siehe [Befehlsblöcke](command-blocks.md).

### Suche im Verlauf

| Tasten                         | Aktion                                                       |
|--------------------------------|--------------------------------------------------------------|
| `Ctrl+Shift+F`                 | Die Suchleiste des aktiven Bereichs öffnen oder ihr die Tastatur zurückgeben; in den Einstellungen zum Suchfeld gehen |
| `Enter` / `Shift+Enter`        | In der Leiste: zum älteren / neueren Treffer gehen           |
| `Escape`                       | In der Leiste: sie schließen                                 |

Siehe [Im Verlauf suchen](command-blocks.md#im-verlauf-suchen).

### Bereiche

| Tasten                                       | Aktion                                     |
|----------------------------------------------|--------------------------------------------|
| `Ctrl+Shift+E`                               | Den Bereich teilen, neuer Bereich rechts   |
| `Ctrl+Shift+O`                               | Den Bereich teilen, neuer Bereich unten    |
| `Ctrl+Shift+W`                               | Den Bereich schließen                      |
| `Ctrl+Shift+Left` / `Right` / `Up` / `Down`  | Den Bereich in dieser Richtung fokussieren |
| `Ctrl+Shift+Alt+Left` / `Right`              | Die Größe des Bereichs nach links / rechts ändern |
| `Ctrl+Shift+Alt+Up` / `Down` oder `Ctrl+Shift+Alt+PageUp` / `PageDown` | Die Größe des Bereichs nach oben / unten ändern |
| `Ctrl+Tab` / `Ctrl+Shift+Tab`              | Nächster / vorheriger Bereich              |
| `Ctrl+Shift+X`                               | Den Bereich auf den ganzen Tab maximieren, oder zurück |
| `Ctrl+Shift+B`                               | Eingabe an jeden Bereich des Tabs senden, oder beenden |

Einige Desktops (Cinnamon zum Beispiel) verwenden `Ctrl+Shift+Alt+Up` / `Down` selbst:
Die Varianten mit `PageUp` / `PageDown` tun dasselbe.

Siehe [Tabs und Bereiche](tabs-and-panes.md).

### Tabs

| Tasten                                  | Aktion                |
|-----------------------------------------|-----------------------|
| `Ctrl+Shift+T`                          | Neuer Tab             |
| `Ctrl+Alt+W`                            | Tab schließen         |
| `Ctrl+PageDown`                         | Nächster Tab          |
| `Ctrl+PageUp`                         | Vorheriger Tab        |
| `Alt+1` ... `Alt+9`                     | Zu Tab 1 bis 9 gehen  |

`Alt+1` bis `Alt+9` verwenden auf jeder Tastaturbelegung die Ziffernreihe (auch auf
AZERTY, ohne `Shift`). Ebenso `Ctrl+0` und `Ctrl+Shift+0`; mit `Ctrl+Shift` sind die
Ziffern des Ziffernblocks dieselben Tastenkürzel wie die Ziffernreihe.

### Anwendung

| Tasten          | Aktion                     |
|-----------------|----------------------------|
| `Ctrl+Shift+N`  | [Neues Fenster](tabs-and-panes.md#fenster) |
| `F11`           | [Vollbild](tabs-and-panes.md#fenster), oder zurück |
| `Ctrl+Alt+U`    | [Geschlossenen Tab oder Bereich wieder öffnen](tabs-and-panes.md#geschlossene-tabs-und-bereiche-wieder-öffnen) |
| `Ctrl+Shift+P`  | Befehlspalette             |
| `Ctrl+Shift+S`  | [Snippets](snippets.md)    |
| `Ctrl+,`        | Einstellungsfenster           |
| `Ctrl+Shift+F1` | [Hilfe-Panel](getting-started.md#das-hilfe-panel) |
| `Ctrl+Shift+A`  | [Assistenten-Panel](assistant.md#das-panel), wenn eingeschaltet |
| `Ctrl+Shift+?`  | [Spickzettel der Tastenkürzel](#spickzettel) |
| `Ctrl+Shift+Q`  | Graphene beenden           |

In der Befehlspalette öffnet auf einem [SSH-Host](command-blocks.md#hosts-in-der-befehlspalette)
`Enter` ihn in einem neuen Tab, `Shift+Enter` in einem Bereich rechts und `Alt+Enter`
(`Option+Enter` unter macOS) in einem Bereich darunter.

## Tastenkürzel unter macOS

Unter macOS ersetzen die `Cmd`-Kürzel die `Ctrl`-Kürzel: Die freigewordenen `Ctrl`-Tasten gehen an das Programm im Terminal. In `keybindings.toml` werden sie mit `Cmd` geschrieben (`Cmd+Shift+P`); dort kannst du die `Ctrl`-Kürzel wiederherstellen. `Cmd` ist die Befehlstaste und `Alt` die Wahltaste. `Copy`, `Paste`, `Shift+Insert` und die Tasten zum Blättern bleiben.

| Tasten | Aktion |
|---|---|
| `Cmd+C`, `Copy` | Die Auswahl in die Zwischenablage kopieren |
| `Cmd+V`, `Shift+Insert`, `Paste` | Einfügen |
| `Cmd+Shift+Space` | Die Ziele auf dem Bildschirm beschriften ([Hints](hints.md)) |
| `Cmd+Shift+Y` | [Kopiermodus](selection-and-clipboard.md#kopiermodus) betreten |
| `Shift+PageUp` / `Shift+PageDown`, `Shift+Home` / `Shift+End` | Eine Seite blättern oder zum Anfang / Ende des Verlaufs |
| `Cmd+=` / `Cmd++`, `Cmd+-` / `Cmd+_` | Größere / kleinere Schrift im aktiven Bereich |
| `Cmd+0`, `Cmd+Shift+0` | Aktiven Bereich / alle Bereiche auf die eingestellte Schriftgröße |
| `Cmd+Shift+Up` / `Cmd+Shift+Down` | Vorherigen / nächsten Befehlsblock auswählen |
| `Cmd+Alt+C`, `Cmd+Alt+O` | Befehl / Ausgabe der Blöcke kopieren |
| `Cmd+Alt+S` | Die Blöcke exportieren |
| `Cmd+Shift+Z`, `Cmd+Alt+Z` | Blöcke oder alle beendeten Blöcke ein- / ausklappen |
| `Cmd+Shift+M`, `Cmd+Alt+B` | Block markieren; markierte Blöcke auflisten |
| `Cmd+Alt+F`, `Cmd+Alt+P`, `Cmd+Shift+Alt+P` | Im Blockverlauf suchen; privater Bereich; privater Tab |
| `Cmd+Shift+Alt+Up` / `Cmd+Shift+Alt+Down` | Vorherigen / nächsten markierten Block auswählen |
| `Cmd+Shift+J` | Strukturierte Ansicht eines Blocks oder sein Text |
| `Cmd+Shift+L` | Die Ausgabe des ausgewählten (oder letzten) Blocks filtern oder seinen Text anzeigen |
| `Cmd+F` | Im Verlauf des Bereichs suchen |
| `Cmd+D`, `Cmd+Shift+D` | Bereich teilen, neuer Bereich rechts / unten |
| `Cmd+W`, `Cmd+Alt+W` | Bereich / Tab schließen |
| `Cmd+Alt+Left` / `Right` / `Up` / `Down` | Den Bereich in dieser Richtung fokussieren |
| `Ctrl+Cmd+Left` / `Right` / `Up` / `Down` | Den Bereich in diese Richtung vergrößern |
| `Cmd+]` / `Cmd+[` | Nächster / vorheriger Bereich |
| `Cmd+Shift+Enter` | Bereich auf den ganzen Tab zoomen oder zurück |
| `Cmd+Alt+I` | Eingabe an alle Bereiche des Tabs senden oder beenden |
| `Cmd+N` | Neues Fenster |
| `Ctrl+Cmd+F` | Vollbild, oder zurück |
| `Cmd+Shift+T` | Geschlossenen Tab oder Bereich wieder öffnen |
| `Cmd+T` | Neuer Tab |
| `Cmd+Shift+]` / `Cmd+Shift+[`, `Ctrl+Tab` / `Ctrl+Shift+Tab` | Nächster / vorheriger Tab |
| `Cmd+1` ... `Cmd+9` | Zu Tab 1 bis 9 gehen |
| `Cmd+Shift+P`, `Cmd+Shift+S` | Befehlspalette; [Snippets](snippets.md) |
| `Cmd+,` | Einstellungsfenster |
| `Cmd+Shift+F1`, `Cmd+?` | Hilfebereich; Spickzettel der Tastenkürzel |
| `Cmd+Shift+A` | Assistentenbereich, wenn aktiviert |
| `Cmd+Q` | Graphene beenden |

`Cmd+H` und `Cmd+Alt+H` gehören zum Programmmenü von macOS. **Quit** in diesem Menü schließt das Fenster wie dessen Schließen-Knopf, mit derselben [Bestätigung](tabs-and-panes.md#schließen-und-bestätigung); der Eintrag zeigt kein Tastenkürzel, `Cmd+Q` folgt deinen Kürzeln. `Cmd+1` bis `Cmd+9` und `Cmd+0` verwenden auf jeder Belegung die Ziffernreihe. Die [Textfelder](#textfelder) und der [Eingabeeditor](input-editor.md#tastenkürzel-unter-macos) verwenden die Bearbeitungstasten von macOS. Mit der Maus ersetzt `Cmd` die Taste `Ctrl`: `Cmd` + Klick öffnet einen Link, wo ein Programm die Maus verwendet, fügt der Auswahl einen Block oder dem Broadcast einen Bereich hinzu bzw. entfernt ihn, und `Cmd` + Mausrad ändert die Schriftgröße. `Alt` (Wahltaste) + Ziehen wählt ein Rechteck aus; ein `Alt` + Klick ohne Ziehen bewegt den Cursor im Prompt nicht. `Ctrl` mit der Maus ist kein Befehl von Graphene mehr.

Auf dem Bildschirm (Befehlspalette, Menüs, Einstellungen, Tastenhilfe, Tipps und
Spickzettel) zeigt Graphene diese Kürzel mit den auf Mac-Tastaturen aufgedruckten Symbolen
für Control, Wahl, Umschalt und Befehl, in dieser Reihenfolge und ohne `+`, und die
Pfeiltasten als Pfeilzeichen. Der Filter des Spickzettels versteht beide Formen: die
Symbole oder `Cmd+T`. `keybindings.toml` wird immer mit den Namen (`Cmd+Shift+P`)
geschrieben, nie mit den Symbolen.

## Textfelder

Das Feld der [Befehlspalette](tabs-and-panes.md#befehlspalette), das des Fensters, das
einen Tab umbenennt, ein Lesezeichen benennt oder ein Layout speichert, das der
[Suchleiste](command-blocks.md#im-verlauf-suchen) und die Werte eines
[Snippets](snippets.md#die-parameter-ausfüllen) werden wie eine Zeile eines Editors bearbeitet.
Diese Tasten können nicht geändert werden, außer den Tastenkürzeln zum Kopieren und
Einfügen. In der Suchleiste hat ein Tastenkürzel Vorrang, das Sie auf eine dieser Tasten
gelegt haben, und das Kürzel zum Kopieren kopiert die Markierung des Terminals, wenn im
Feld nichts markiert ist.

- Ein Klick setzt den Cursor; mit der Maus lässt sich nichts markieren.
- `Left` / `Right` bewegen den Cursor, mit `Ctrl` wortweise. `Home` / `End` gehen, wie
  `PageUp` / `PageDown`, an den Anfang und ans Ende.
- `Shift` mit diesen Tasten markiert, und `Ctrl+A` markiert alles.
- `Backspace` / `Delete` löschen die Markierung oder ein Zeichen, mit `Ctrl` ein Wort.
- `Ctrl+C`, `Ctrl+X`, `Ctrl+V` und Ihre Tastenkürzel zum Kopieren und Einfügen
  (`Ctrl+Shift+C`, `Ctrl+Shift+V`) kopieren, schneiden aus und fügen ein. Ohne Markierung
  lassen Kopieren und Ausschneiden die Zwischenablage unverändert.

Unter macOS gelten die Bearbeitungstasten des Systems, und die `Ctrl`-Tasten haben keine
besondere Wirkung:

- `Cmd+A`, `Cmd+C`, `Cmd+X` und `Cmd+V` markieren alles, kopieren, schneiden aus und
  fügen ein.
- `Alt` (Wahltaste) mit `Left` / `Right` geht wortweise, mit `Backspace` / `Delete`
  löscht sie ein Wort.
- `Cmd+Left` / `Cmd+Right` und `Cmd+Up` / `Cmd+Down` gehen an den Anfang und ans Ende.
- `Shift` mit diesen Pfeiltasten markiert.

## Spickzettel

`Ctrl+Shift+?` öffnet das [Hilfe-Panel](getting-started.md#das-hilfe-panel) auf der Seite
**Tastenkürzel**, dem ersten Eintrag seines Menüs, oder schließt es. Die Seite listet
jede Aktion nach Gruppe mit ihren Tastenkürzeln, wie sie gerade eingestellt sind,
einschließlich der Änderungen in `keybindings.toml`, danach die Tasten des
[Eingabeeditors](input-editor.md) am Prompt und die der Befehlspalette, die sich nicht
ändern lassen. Eine Aktion ohne Tastenkürzel zeigt das an: Starten Sie sie aus der
Befehlspalette.

- Die Gruppen sind beim Öffnen der Seite eingeklappt: Klicken Sie auf eine Überschrift,
  um sie aus- oder einzuklappen, oder verwenden Sie **Alle ausklappen** und **Alle
  einklappen**. Eine Überschrift zeigt, wie viele Zeilen ihre Gruppe enthält.
- Tippen Sie in das Filterfeld, um nur die Zeilen zu behalten, deren Name oder
  Tastenkürzel den Text enthält, ohne Rücksicht auf Groß- und Kleinschreibung oder
  Akzente: Die Gruppen mit einem Treffer klappen aus, die anderen bleiben mit dem Zähler 0
  eingeklappt.
- **Bearbeiten** öffnet den Abschnitt **Tastatur** des Einstellungsfensters, um sie zu
  ändern.

`Ctrl+Shift+?` wird in `keybindings.toml` und in der Befehlspalette `Ctrl+?` geschrieben:
`Shift` gehört zum Tippen von `?` (`Shift+/` in QWERTY, `Shift+,` in AZERTY).

Unter macOS öffnet `Cmd+?` den Spickzettel.

## Tastenkürzel ändern

Verwenden Sie den Abschnitt **Tastatur** des Einstellungsfensters (`Ctrl+,`): Klicken
Sie auf **+** nach den Tastenkürzeln einer Aktion tippen Sie seine Tasten und dann `Eingabe`, um es
hinzuzufügen, oder entfernen Sie eines: Eine Taste ergibt ein Tastenkürzel, mehrere eine
[Tastenfolge](#tastenfolgen), `Esc` bricht ab. Eine Sequenz, die auf `Eingabe` endet, lässt
sich nur in der Datei schreiben. Ein bereits belegtes Kürzel kann ersetzt werden; eines,
das eine Aktion ausführen und zugleich eine Sequenz beginnen würde, lässt sich nur
abbrechen. Die Aktionen sind gruppiert (Tabs, Bereiche,
Zwischenablage, Blöcke, Scrollen und Suche, Schrift, Anwendung), jede Gruppe beim
Öffnen des Abschnitts eingeklappt: Klicken Sie auf ihre Überschrift, um sie aus- oder
einzuklappen, oder verwenden Sie **Alle ausklappen** und **Alle einklappen** rechts in
der Filterleiste. Eine Überschrift zeigt, wie viele Aktionen ihre Gruppe enthält.
Tippen Sie in das Feld über der Liste, um nur die Aktionen zu behalten, deren Name den
Text enthält, oder klicken Sie auf **Tastenkürzel suchen** und drücken Sie ein
Tastenkürzel, um die Aktionen zu sehen, die es verwenden: Die Gruppen mit einem Treffer
klappen aus, die anderen bleiben mit ihrer Zahl bei (0) eingeklappt, und das Leeren des
Filters stellt die vorher ausgeklappten Gruppen wieder her. Oder bearbeiten Sie
`keybindings.toml`, das neben der
[Konfigurationsdatei](configuration.md#speicherorte-der-dateien) liegt:

```toml
[keybindings]
"Ctrl+Alt+T" = "new_tab"        # adds a shortcut; Ctrl+Shift+T still works
"Ctrl+Shift+W" = "none"         # removes a default shortcut
"F12" = "toggle_zoom"
```

- Jede Zeile ordnet **ein Tastenkürzel** **einer Aktion** zu. Ihre Zeilen kommen zu den
  Standardwerten hinzu: Ein Standard-Tastenkürzel bleibt, außer Sie ordnen es etwas
  anderem oder `"none"` zu.
- `"none"` entfernt ein Tastenkürzel: Die Taste geht an das im Terminal laufende
  Programm, als hätte Graphene kein Tastenkürzel dafür. Verwenden Sie es, um eine Taste
  Ihrer Shell oder einer Anwendung zurückzugeben.
- Eine Aktion kann mehrere Tastenkürzel haben.
- Ein ungültiges Tastenkürzel oder ein ungültiger Aktionsname wird im Fehlerhinweis
  gemeldet und ignoriert.
- Die Datei hat dasselbe Format wie `config.toml`, mit einer Überschrift
  `[keybindings]`. Graphene legt sie beim ersten Start an, mit den Standardwerten in
  Kommentaren dokumentiert.
- Gespeicherte Änderungen gelten ohne Neustart für die offenen Fenster.
- Tastenkürzel aus dem Abschnitt `[keybindings]` von `config.toml` werden beim Start
  automatisch nach `keybindings.toml` verschoben. Einträge, die schon in
  `keybindings.toml` stehen, haben Vorrang vor den verschobenen.

Layouts und Profile haben auch eigene Einträge in der Palette und Tastenkürzel:
siehe [Profile und Layouts](profiles-and-layouts.md#tastenkürzel-palette-und-menü).

### Ein Tastenkürzel schreiben

Ein Tastenkürzel besteht aus null oder mehr mit `+` verbundenen Modifikatoren, dann
einer Taste:

- **Modifikatoren**: `Ctrl`, `Shift`, `Alt`, `Super` (`Cmd` ist ein anderer Name dafür: die Befehlstaste unter macOS).
- **Taste**: ein Zeichen (`T`, `5`, `,`, `+`) oder ein Tastenname:
  `Left`, `Right`, `Up`, `Down`, `PageUp`, `PageDown`, `Home`, `End`, `Insert`,
  `Delete`, `Backspace`, `Tab`, `Enter`, `Escape`, `Space`, `F1` bis `F24`, `Copy`,
  `Paste`, `Cut`, `ContextMenu`, `PrintScreen`, `Pause`, `ScrollLock`.

Regeln:

- Namen unterscheiden nicht zwischen Groß- und Kleinschreibung, und Buchstaben passen
  in beiden Schreibweisen: `"Ctrl+Shift+t"` ist `Ctrl+Shift+T`.
- Bei einem Zeichen, das kein Buchstabe ist, wird `Shift` ignoriert, weil Ihre
  Tastaturbelegung es schon zum Tippen des Zeichens verwendet: Schreiben Sie
  `"Ctrl++"`, nicht `"Ctrl+Shift+="`.
- `Alt` oder `Cmd` (`Super`) + eine Ziffer entspricht auf jeder Tastaturbelegung der Ziffernreihe.
- Auf einer Tastaturbelegung ohne lateinische Buchstaben (Kyrillisch, Griechisch...)
  entspricht ein Buchstaben-Tastenkürzel der Taste, auf der dieser Buchstabe auf einer
  US-Tastatur liegt.

## Tastenfolgen

Ein Tastenkürzel kann auch eine **Folge** sein: mehrere Kürzel nacheinander, durch ein Leerzeichen getrennt geschrieben.

```toml
[keybindings]
"Ctrl+A V" = "split_right"         # Ctrl+A, dann V
"Ctrl+A R" = "switch_mode:resize"  # wechselt in einen Modus
"Ctrl+Shift+T" = "none"            # gibt die Taste für eine Folge frei
"Ctrl+Shift+T X" = "close_tab"
```

- Während Sie eine Folge tippen, erreichen ihre Tasten das Programm nicht. Eine Taste,
  die sie nicht fortsetzt, bricht sie ab und wird verworfen, ebenso `Escape`. Eine
  Zusatztaste allein ändert nichts.
- Eine unvollendete Folge wird nach fünf Sekunden verworfen: Ändern Sie das mit
  [`[keyboard] sequence_timeout_ms`](configuration.md), `0` wartet unbegrenzt.
- Ein Kürzel kann nicht zugleich eine Aktion ausführen und eine Folge beginnen: Um
  `Ctrl+Shift+T` zum Präfix zu machen, setzen Sie es zuerst auf `"none"`. Ein
  widersprüchlicher Eintrag wird gemeldet und ignoriert.
- Eine Folge hat Vorrang vor dem Eingabeeditor und der Suchleiste. `Escape` kann nicht
  Teil einer Folge sein, und die Leertaste heißt `Space`.
- Die Tasten einer Folge werden nie an andere Bereiche [übertragen](tabs-and-panes.md#broadcast).

## Modi

Ein **Modus** ersetzt die Kürzel durch einzelne Tasten, bis Sie ihn verlassen, um mehrmals die Größe zu ändern oder zu wechseln, ohne ein Präfix zu wiederholen. Sie betreten ihn mit `switch_mode:<Name>`, gebunden an ein Kürzel oder eine Folge. Standardmäßig ist nur der Modus `copy` belegt, mit `Ctrl+Shift+Y`.

| Modus | Tasten |
|---|---|
| `resize` | Pfeile oder `H` `J` `K` `L`: Bereich vergrößern/verkleinern; `=`: angleichen; `Enter`: verlassen |
| `panes` | Pfeile oder `H` `J` `K` `L`: Fokus; `V` / `S`: nach rechts / unten teilen; `X`: schließen; `Z`: Zoom; `Tab`: nächster Bereich; `R`: Größenmodus; `Enter`: verlassen |
| `tabs` | `Left` `Right` oder `H` `L`: vorheriger / nächster; `Shift+Left` / `Shift+Right`: verschieben; `T`: neu; `W`: schließen; `N`: umbenennen und verlassen; `1` bis `9`: zum Tab und verlassen; `Enter`: verlassen |
| `scroll` | Pfeile oder `K` `J`: eine Zeile; `PageUp` `PageDown`: eine Seite; `Home` `End`: Anfang / Ende; `[` `]`: vorheriger / nächster Block; `Enter`: verlassen |
| `copy` | Pfeile oder `H` `J` `K` `L`, `W` `B` `E`, `0` `$` `^`, `Home` `End`, `PageUp` `PageDown`, `G` `Shift+G`: den Cursor des [Kopiermodus](selection-and-clipboard.md#kopiermodus) bewegen; `[`, `]`: zum vorigen oder nächsten Block springen; `Z`: ihn ein- oder ausklappen; `/`, `Ctrl+Shift+F`: suchen, um zu einem Treffer zu springen; `V`, `Shift+V`, `Ctrl+V`, `Shift` + Pfeile: auswählen; `Y`, `Enter`: kopieren und verlassen |

Der Abschnitt **Tastatur** des Einstellungsfensters listet die Modi unter den
Tastenkürzeln auf. Klappen Sie einen Modus auf, um eine Taste hinzuzufügen (**+**, oder
**Taste hinzufügen für…** für das, was er noch nicht ausführt), eine zu entfernen (**×**)
oder **Danach verlassen** anzukreuzen. **Neuer Modus** legt einen eigenen an, den Sie
**Umbenennen** (die `switch_mode:`-Einträge folgen) oder **Löschen** können (die
Tastenkürzel und Tasten, die ihn aktivieren, werden entfernt). **Wiederherstellen** gibt
einem geänderten eingebauten Modus seine Tasten zurück.
Das Feld oben in der Liste **Taste hinzufügen für…** filtert sie nach Namen.
Die erste Zeile eines aufgeklappten Modus enthält die Tastenkürzel und Folgen, die ihn aktivieren: **+** fügt eines hinzu.

Sie können sie auch in `keybindings.toml` ändern oder eigene deklarieren:

```toml
[modes.resize]
"Q" = "exit_mode"                  # fügt einem eingebauten Modus eine Taste hinzu

[modes.git]                        # Ihr eigener Modus
"S" = "split_down, exit"           # führt aus und verlässt den Modus
"R" = "switch_mode:resize"         # ersetzt den aktiven Modus
```

- Ein Modusname besteht aus Buchstaben ohne Akzente, Ziffern und `_`. Ein Modus nimmt nur
  einzelne Kürzel, nie Folgen.
- `"none"` entfernt eine Taste aus einem eingebauten Modus.
- `Escape` verlässt den Modus immer. Eine nicht belegte Taste tut nichts und erreicht das
  Programm nicht.
- Der Modus bleibt beim Wechsel des Bereichs erhalten. Er endet, wenn das Fenster die
  Tastatur verliert, ein Dialog, ein Menü oder die Palette sich
  öffnet oder ein Neuladen ihn entfernt.

## Tastenhilfe

Während Sie eine Folge tippen oder ein Modus aktiv ist, zeigt eine Markierung unten
rechts in den Bereichen die getippten Tasten oder den Namen des Modus. Nach einer halben
Sekunde zeigt eine Liste unten, welche Tasten folgen können und was sie ausführen. Die
Wartezeit legen Sie mit [`[keyboard] key_hints_delay_ms`](configuration.md) fest; `0`
zeigt die Liste sofort.

## Tastaturprotokolle

Manche Programme fordern vom Terminal eine reichere Tastaturkodierung an, die Tasten
unterscheidet, die die klassische Kodierung verwechselt (`Tab` und `Ctrl+I`, `Enter`
und `Ctrl+M`, `Escape` und `Ctrl+[`, `Ctrl+Shift` + ein Buchstabe), und das Loslassen
von Tasten melden kann. Graphene unterstützt beide gebräuchlichen Protokolle:

- das **kitty keyboard protocol**, mit allen seinen Optionen, angefordert von Neovim,
  Helix, Kakoune und fish 4;
- **modifyOtherKeys** von xterm, Stufen 1 und 2, angefordert von Vim und Emacs.

Es gibt nichts einzustellen: Ein Protokoll ist nur aktiv, solange das Programm läuft,
das es angefordert hat, und die anderen Programme bekommen die klassische Kodierung.
Schaltet ein Programm beide ein, gewinnt das kitty-Protokoll. Beim
[Broadcast](tabs-and-panes.md#broadcast) bekommt jeder Bereich die Taste in dem
Protokoll, das sein eigenes Programm angefordert hat.

Was Graphene für sich behält:

- **Tastenkürzel von Graphene** bleiben bei Graphene, auch in einem Programm, das ein
  Protokoll eingeschaltet hat. Um einem Programm eine Taste zu geben, entfernen Sie das
  Tastenkürzel mit `"none"` (siehe [Tastenkürzel ändern](#tastenkürzel-ändern)).
- **Am Prompt** behält der [Eingabeeditor](input-editor.md) seine Tasten, auch wenn die
  Shell (fish 4) das kitty-Protokoll eingeschaltet hat. Nur die Tasten, die er an die
  Shell weitergibt, werden im Protokoll kodiert.
- **Das Loslassen von Tasten** wird nur an ein Programm gesendet, das es angefordert
  hat, und nur für Tasten, deren Drücken an dieses Programm ging, an den Bereich, der
  das Drücken bekam. Eine von Graphene genommene Taste sendet kein Loslassen, ebenso
  wenig eine Taste, die noch gedrückt ist, wenn das Fenster die Tastatur verliert.

Der Zustand von `Caps Lock` und `Num Lock` wird den Programmen nicht gemeldet.

## Aktionsnamen

| Aktion                                   | Was sie tut                                       |
|------------------------------------------|---------------------------------------------------|
| `copy`                                   | Die Auswahl in die Zwischenablage kopieren        |
| `paste`                                  | Aus der Zwischenablage einfügen                   |
| `hints`                                  | Ziele auf dem Bildschirm beschriften              |
| `copy_mode`                              | Den Kopiermodus betreten |
| `copy_left`, `copy_right`, `copy_up`, `copy_down`, `copy_word_next`, `copy_word_previous`, `copy_word_end`, `copy_line_start`, `copy_line_end`, `copy_first_non_blank`, `copy_page_up`, `copy_page_down`, `copy_block_start`, `copy_block_end` | Den Cursor des Kopiermodus bewegen (im Modus `copy`) |
| `copy_select`, `copy_select_lines`, `copy_select_block` | Im Kopiermodus eine Auswahl von Zeichen, Zeilen oder eines Rechtecks beginnen oder verwerfen |
| `copy_extend_left`, `copy_extend_right`, `copy_extend_up`, `copy_extend_down` | Den Cursor des Kopiermodus bewegen und dabei auswählen |
| `create_trigger`                         | Den Trigger-Editor mit dem ausgewählten Text öffnen (kein Standard-Tastaturbefehl) |
| `scroll_page_up`, `scroll_page_down`     | Eine Seite blättern                               |
| `scroll_line_up`, `scroll_line_down`     | Eine Zeile blättern |
| `scroll_to_top`, `scroll_to_bottom`      | Anfang / Ende des Verlaufs                        |
| `font_size_increase`, `font_size_decrease`, `font_size_reset`, `font_size_reset_all` | Schriftgröße |
| `previous_block`, `next_block`           | Den vorherigen / nächsten Befehlsblock auswählen  |
| `select_all_blocks`, `clear_block_selection` | Alle Blöcke auswählen / die Auswahl aufheben (kein Standardkürzel) |
| `rerun_block`                            | Den Befehl eines Blocks erneut ausführen (kein Standardkürzel) |
| `ssh_reconnect`                          | Eine abgebrochene SSH-Verbindung neu aufbauen (kein Standardkürzel) |
| `watch_block`, `stop_watch`              | Einen Block bei jeder Dateiänderung erneut ausführen / beenden (kein Standardkürzel) |
| `copy_command`, `copy_output`            | Befehl / Ausgabe eines Blocks kopieren            |
| `export_block`                           | Das Exportfenster öffnen                          |
| `compare_blocks`                         | Die Ausgaben der beiden ausgewählten Blöcke vergleichen (kein Standardkürzel) |
| `compare_previous`                       | Einen Block mit der vorherigen Ausführung seines Befehls vergleichen (kein Standardkürzel) |
| `mark_for_compare`, `compare_with_marked` | Einen Block markieren / einen anderen damit vergleichen (kein Standardkürzel) |
| `toggle_fold`, `toggle_fold_all`         | Einen Block / alle Blöcke einklappen              |
| `toggle_structured_view` | Die Ausgabe eines Blocks strukturiert oder als Text anzeigen |
| `toggle_filter` | Die Ausgabe eines Blocks filtern oder als Text anzeigen |
| `toggle_bookmark`, `previous_bookmark`, `next_bookmark` | Einen Block markieren / zwischen Lesezeichen wechseln |
| `name_bookmark` | Ein Lesezeichen benennen (kein Standardkürzel) |
| `open_search`                            | Die Suchleiste des Verlaufs öffnen                |
| `open_history`                           | Den [Blockverlauf](command-blocks.md#verlaufsfenster) durchsuchen |
| `split_right`, `split_down`              | Den Bereich teilen                                |
| `close_pane`                             | Den Bereich schließen                             |
| `focus_pane_left`, `focus_pane_right`, `focus_pane_up`, `focus_pane_down` | Einen benachbarten Bereich fokussieren |
| `resize_pane_left`, `resize_pane_right`, `resize_pane_up`, `resize_pane_down` | Die Größe des Bereichs ändern |
| `next_pane`, `previous_pane`             | Durch die Bereiche des Tabs wechseln              |
| `toggle_zoom`                            | Den Bereich maximieren, oder zurück               |
| `toggle_broadcast_all`                   | Eingabe an jeden Bereich des Tabs senden, oder beenden |
| `toggle_pane_private`                    | Nichts vom Bereich im Blockverlauf aufzeichnen, oder beenden |
| `toggle_tab_private`                     | Nichts vom Tab im Blockverlauf aufzeichnen, oder beenden |
| `equalise_panes`                         | Allen Bereichen des Tabs dieselbe Größe geben (kein Standard-Tastenkürzel) |
| `detach_pane`                            | Den Bereich in einen neuen Tab verschieben (kein Standard-Tastenkürzel) |
| `move_tab_to_new_window`                 | Den Tab in ein neues Fenster verschieben (kein Standard-Tastenkürzel) |
| `move_tab_to_window`                     | Den Tab in ein anderes Fenster verschieben (kein Standard-Tastenkürzel) |
| `new_window`                             | Ein weiteres Fenster im Ordner des aktiven Bereichs öffnen |
| `toggle_fullscreen`                      | Den Bildschirm mit dem Fenster füllen, oder zurück |
| `toggle_presentation_mode`               | Den [Präsentationsmodus](tabs-and-panes.md#präsentationsmodus) ein- oder ausschalten (kein Standardkürzel) |
| `reopen_closed`                          | Den zuletzt geschlossenen Tab oder Bereich wieder öffnen |
| `new_tab`, `close_tab`                   | Einen Tab öffnen / schließen                      |
| `rename_tab`                             | Den Tab umbenennen (kein Standard-Tastenkürzel)   |
| `tab_color_red`, `tab_color_green`, `tab_color_yellow`, `tab_color_blue`, `tab_color_magenta`, `tab_color_cyan` | Den aktiven Tab färben (kein Standard-Tastenkürzel) |
| `tab_color_custom`                       | Eine `#rrggbb`-Farbe für den aktiven Tab abfragen (kein Standard-Tastenkürzel) |
| `tab_color_default`                      | Die Farbe des aktiven Tabs entfernen (kein Standard-Tastenkürzel) |
| `tab_icon_shell`, `tab_icon_editor`, `tab_icon_ssh`, `tab_icon_docker`, `tab_icon_kubernetes`, `tab_icon_git`, `tab_icon_python`, `tab_icon_rust`, `tab_icon_javascript`, `tab_icon_java`, `tab_icon_database`, `tab_icon_build`, `tab_icon_packages`, `tab_icon_files`, `tab_icon_pager`, `tab_icon_monitor`, `tab_icon_network`, `tab_icon_assistant`, `tab_icon_program` | Dem aktiven Tab ein Symbol geben (kein Standard-Tastenkürzel) |
| `tab_icon_automatic`                     | Zum Symbol des Programms zurückkehren (kein Standard-Tastenkürzel) |
| `new_tab_group`                          | Den aktiven Tab in eine neue Gruppe legen (kein Standard-Tastenkürzel) |
| `remove_tab_from_group`                  | Den aktiven Tab aus seiner Gruppe nehmen (kein Standard-Tastenkürzel) |
| `rename_tab_group`                       | Die Gruppe des aktiven Tabs umbenennen (kein Standard-Tastenkürzel) |
| `collapse_tab_group`                     | Die Gruppe des aktiven Tabs einklappen (kein Standard-Tastenkürzel) |
| `ungroup_tabs`                           | Die Gruppe des aktiven Tabs auflösen (kein Standard-Tastenkürzel) |
| `tab_group_color_red`, `tab_group_color_green`, `tab_group_color_yellow`, `tab_group_color_blue`, `tab_group_color_magenta`, `tab_group_color_cyan` | Die Gruppe des aktiven Tabs färben (kein Standard-Tastenkürzel) |
| `tab_group_color_custom`                 | Nach einer `#rrggbb`-Farbe der Gruppe des aktiven Tabs fragen (kein Standard-Tastenkürzel) |
| `next_tab`, `previous_tab`               | Durch die Tabs wechseln                           |
| `move_tab_left`, `move_tab_right`        | Den Tab um eine Stelle verschieben oder aus einer Gruppe bzw. hinein bewegen; am Rand wirkungslos (keine Standardbelegung) |
| `go_to_tab_1` ... `go_to_tab_255`        | Über seine Nummer zu einem Tab gehen              |
| `command_palette`                        | Die Befehlspalette öffnen                         |
| `open_settings`                          | Das Einstellungsfenster öffnen                     |
| `toggle_help`                            | Das Hilfe-Panel öffnen oder schließen             |
| `toggle_assistant`                       | Den Assistenten öffnen oder schließen, wenn eingeschaltet|
| `assistant_explain`                      | Den Assistenten einen Block oder die Auswahl erklären lassen |
| `assistant_fix`                          | Den Assistenten einen fehlgeschlagenen Befehl korrigieren lassen |
| `assistant_suggest`                      | Den Assistenten nach einem Befehl fragen                 |
| `show_shortcuts`                         | Den Spickzettel der Tastenkürzel öffnen oder schließen |
| `show_welcome`                           | Das Hilfe-Panel auf der Willkommensseite öffnen |
| `show_onboarding`                        | Das Fenster „Erste Schritte“ öffnen             |
| `changelog`                              | Das Hilfe-Panel auf dem Versionsprotokoll öffnen, die ganze Historie (kein Standardkürzel) |
| `restart`                                | Graphene neu starten und die Programme behalten (kein Standard-Tastenkürzel) |
| `quit`                                   | Graphene beenden                                  |
| `quit_quick_terminal`                    | Das Quick terminal beenden, nur aus seinem eigenen Fenster (kein Standard-Tastenkürzel) |
| `open_layout:<name>` | Das Layout `<name>` in neuen Tabs öffnen |
| `new_tab_profile:<name>` | Einen Tab mit dem Profil `<name>` öffnen |
| `split_right_profile:<name>`, `split_down_profile:<name>` | Den Bereich teilen, der neue mit dem Profil `<name>` |
| `save_layout` | Das Fenster als Layout speichern |
| `none`                                   | Das Tastenkürzel entfernen                        |
