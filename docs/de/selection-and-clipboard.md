[English](../en/selection-and-clipboard.md) · [Français](../fr/selection-and-clipboard.md) · [Español](../es/selection-and-clipboard.md) · [Italiano](../it/selection-and-clipboard.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Auswahl und Zwischenablage

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

- [Mit der Maus auswählen](#mit-der-maus-auswählen)
- [Kopieren](#kopieren)
- [Was kopiert wird](#was-kopiert-wird)
- [Kopiermodus](#kopiermodus)
- [Einfügen](#einfügen)
- [Dateien ablegen](#dateien-ablegen)
- [Wenn ein Programm die Maus verwendet](#wenn-ein-programm-die-maus-verwendet)

## Mit der Maus auswählen

| Aktion                           | Mit                                              |
|----------------------------------|--------------------------------------------------|
| Text auswählen                   | Mit links ziehen                                 |
| Ein Wort auswählen               | Doppelklick                                      |
| Eine ganze Zeile auswählen       | Dreifachklick                                    |
| Ein Rechteck (Spalten) auswählen | `Ctrl` + mit links ziehen (`Option` unter macOS) |
| Die Auswahl erweitern            | `Shift` + Linksklick                             |

- Ziehen über den oberen oder unteren Rand eines Bereichs hinaus scrollt ihn.
- Was bei einem Doppelklick als Wort gilt, legt `word_separators` in der
  [Konfiguration](configuration.md#selection) fest. Standardmäßig ist eine URL oder ein
  `host:port` ein Wort.
- Um einen ganzen [Befehlsblock](command-blocks.md#einen-block-auswählen) auszuwählen,
  klicken Sie auf seine Kopfzeile oder seinen Statusbalken; `Shift` oder `Ctrl` + Klick (`Cmd` unter macOS) wählt mehrere aus.
- Die Auswahl bleibt, solange das Programm denselben Text neu zeichnet; sie wird
  aufgehoben, wenn Sie tippen, wenn Sie einfügen oder wenn sich der ausgewählte Text
  ändert.

Am Prompt können Sie Ihre Befehlszeile auch mit der Tastatur auswählen: siehe
[Eingabeeditor](input-editor.md).

## Kopieren

| Kopieren in                      | Wie                                          |
|----------------------------------|----------------------------------------------|
| Die Zwischenablage               | `Ctrl+Shift+C` (oder die Taste `Copy`) oder **Kopieren** im Kontextmenü |
| Die primäre Auswahl (Linux)      | Automatisch: Das Loslassen der Maus nach einer Auswahl kopiert sie dorthin |

`Ctrl+Shift+C` sendet nie `Ctrl+C` an das Programm, auch wenn nichts ausgewählt ist, und
kann daher keinen Befehl versehentlich unterbrechen.

Einige Wayland-Desktops unterstützen die primäre Auswahl nicht; die Zwischenablage
funktioniert trotzdem.

Um einen ganzen Befehlsblock mit seinen Farben oder als Bild einzufügen, verwenden Sie
das [Exportfenster](command-blocks.md#blöcke-exportieren).

Bei ausgewähltem Text erstellt **Trigger erstellen**, unter **Kopieren** im
Rechtsklickmenü, einen [Trigger](triggers.md#einen-trigger-aus-einer-auswahl-erstellen),
der nach dessen erster Zeile sucht.

### Programme, die Text kopieren

Ein Programm kann in die Zwischenablage schreiben (OSC 52): So kopieren Neovim oder tmux,
auch über SSH. Das darf nur das Programm des aktiven Bereichs eines Fensters mit dem Fokus:
Sonst wird nichts geschrieben. Das Lesen der Zwischenablage auf diesem Weg wird immer
abgelehnt.

**Schreiben in die Zwischenablage durch Programme** im Abschnitt **Auswahl** der
Einstellungen (`clipboard.program_write` in der
[Konfiguration](configuration.md#clipboard)) legt fest, was geschieht:

| Wert                    | Wirkung |
|-------------------------|---------|
| **Erlauben** (Standard) | Der Text wird kopiert |
| **Fragen**              | Ein Dialog zeigt den Text und wartet auf Ihre Zustimmung |
| **Ablehnen**            | Nichts wird kopiert, ohne Meldung |

Eine kleine Meldung unten rechts in den Bereichen zeigt jeden kopierten Text und jedes
abgelehnte Schreiben an, außer bei **Ablehnen**. Der Dialog wird wie der vor dem
[Einfügen mehrerer Zeilen](#mehrere-zeilen-einfügen) bedient: **Abbrechen** ist beim Öffnen
hervorgehoben. Er zeigt die ersten acht Zeilen, Steuerzeichen und unsichtbare Zeichen als
`<U+001B>` geschrieben. Solange ein Dialog oder ein Menü offen ist, wird ein Schreiben, das
bestätigt werden müsste, abgelehnt.

Diese Meldungen werden gestapelt, höchstens drei, die neueste unten: Eine vierte ersetzt
die älteste, und dieselbe Meldung erscheint nicht zweimal. Jede trägt das Symbol ihrer
Stufe. Eine Information, etwa ein kopierter Text, schließt sich nach 5 Sekunden; ein
Fehler, etwa ein abgelehntes Schreiben, erhält die Fehlerfarben des Themes und schließt
sich nach 10 Sekunden. Eine Meldung unter der Maus bleibt stehen, und ihre Zeit läuft
weiter, sobald die Maus sie verlässt. Ein Klick schließt nur diese Meldung.

Fehlschläge werden mit denselben Fehlermeldungen angezeigt: ein vom System abgelehntes
Kopieren, ein Einfügen oder eine Adresse, die entfallen, weil ein Dialog über dem Fenster
offen ist, eine Adresse, die Graphene nicht öffnet, ein nicht eingefügter abgelegter Pfad,
eine Shell oder ein Editor, die nicht starten, nicht gespeicherte zuletzt verwendete
Einträge der Befehlspalette und ein nicht eingefügter oder nicht ausgeführter Befehl des
[Assistenten](assistant.md).

## Was kopiert wird

Kopierter Text wird bereinigt, damit er sich gut einfügen lässt:

- Leerzeichen am Ende jeder Zeile werden entfernt;
- die allen Zeilen gemeinsame Einrückung wird entfernt;
- am Ende steht kein Zeilenumbruch, sodass das Einfügen eines kopierten Befehls ihn nie
  von selbst ausführt.

Eine Auswahl, die ein Bild enthält (siehe [Bilder und Links](images-and-links.md)), legt
das Bild ebenfalls in die Zwischenablage, neben den Text: Das Einfügen in ein
Bildbearbeitungsprogramm oder einen Chat ergibt das Bild.

## Kopiermodus

Drücken Sie `Ctrl+Shift+Y` (`Cmd+Shift+Y` unter macOS) oder wählen Sie **Kopiermodus** in
der Befehlspalette, um mit der Tastatur einen Cursor durch die Ausgabe zu bewegen. Der
Cursor beginnt in der letzten sichtbaren Zeile oder in der ersten Zeile des ausgewählten
[Blocks](command-blocks.md#einen-block-auswählen).

| Tasten                                 | Cursor bewegen                      |
|----------------------------------------|-------------------------------------|
| Pfeile oder `H` `J` `K` `L`            | Eine Zelle oder eine Zeile          |
| `W` / `B` / `E`                        | Nächstes / voriges Wort / Wortende  |
| `0` oder `Home`, `$` oder `End`, `^`   | Zeilenanfang / Zeilenende, erstes Zeichen |
| `PageUp` / `PageDown`                  | Eine Seite                          |
| `G` / `Shift+G`                        | Anfang / Ende des Blocks            |
| `[` / `]`                              | Voriger / nächster Block, auf seiner ersten Zeile |
| `/` oder `Ctrl+Shift+F`                | [Suchen](command-blocks.md#im-verlauf-suchen), um zu einem Treffer zu springen |

| Tasten                  | Auswählen und kopieren                                 |
|-------------------------|--------------------------------------------------------|
| `V`                     | Zeichen ab dem Cursor auswählen oder damit aufhören    |
| `Shift+V`               | Ganze Zeilen auswählen                                 |
| `Ctrl+V`                | Ein Rechteck auswählen                                 |
| `Shift` + Pfeile        | Beim Bewegen auswählen                                 |
| `Y` oder `Enter`        | Die Auswahl kopieren und den Modus verlassen           |

- Eine Auswahl reicht von ihrem Anfang bis zum Cursor, beide eingeschlossen, und bleibt im
  Block. Die anderen Bewegungen erweitern sie. `Shift+V` oder `Ctrl+V` ändert die Art einer
  schon begonnenen Auswahl.
- Die Zusammenfassungszeile eines eingeklappten Blocks steht für seine ganze verborgene
  Ausgabe.
- Der kopierte Text geht in die Zwischenablage, [bereinigt](#was-kopiert-wird) wie bei
  einer Mausauswahl, und der Bereich springt ans Ende. Ohne Auswahl verlassen `Y` und
  `Enter` den Modus, ohne zu kopieren.

- Der Cursor bleibt in seinem Block: dessen Befehlszeile, dann dessen Ausgabe. `[` und `]`
  springen zum vorigen oder nächsten Block, wobei die Auswahl verfällt.
- `Z` [klappt](command-blocks.md#einklappen) den Block des Cursors ein oder aus und behält die
  Auswahl. Ein eingeklappter Block besteht aus Befehlszeile und Zusammenfassungszeile.
- `/`, `Ctrl+Shift+F` (`Cmd+F` unter macOS) öffnen die
  [Suchleiste](command-blocks.md#im-verlauf-suchen), die dann die Tastatur hat. Sie durchsucht,
  was der eingefrorene Bildschirm enthält, und der Cursor geht zum aktuellen Treffer:
  `Enter` und `Shift+Enter` führen ihn von einem zum nächsten. Ein Treffer in einem anderen
  Block verwirft die Auswahl, ein Treffer in einer eingeklappten Ausgabe liegt auf deren
  Zusammenfassungszeile. `Esc` schließt die Leiste und lässt den Cursor auf dem Treffer,
  weiterhin im Kopiermodus. Ist beim Betreten des Modus schon eine Suche offen, beginnt der
  Cursor bei ihrem aktuellen Treffer. In einem Vollbildprogramm gibt es keine Suche.
- Der Bildschirm ist eingefroren: Was das Programm währenddessen ausgibt, erscheint beim
  Verlassen.
- In einem Vollbildprogramm (`vim`, `less`...) bewegt sich der Cursor nur über den
  sichtbaren Bildschirm: Es gibt keinen Block zum Anspringen oder Einklappen. Ohne
  Shell-Integration auch nicht, dort ist der ganze Verlauf ein einziger Block.
- Das Mausrad scrollt, ohne den Modus zu verlassen; die nächste Bewegung kehrt zum Cursor
  zurück.
- Verlassen: `Esc`, ein Klick, ein anderer Bereich oder Tab, eine Größenänderung des
  Bereichs, ein Menü, ein Dialog oder ein anderes Fenster. Der Bereich springt ans Ende.

Die Mausauswahl wird beim Betreten des Modus aufgehoben. Die Tasten lassen sich wie die der
anderen [Modi](keybindings.md#modi) im Modus `copy` ändern.

## Einfügen

| Einfügen                         | Mit                                          |
|----------------------------------|----------------------------------------------|
| Die Zwischenablage               | `Ctrl+Shift+V`, `Shift+Insert` (oder die Taste `Paste`) oder **Einfügen** im Kontextmenü |
| Die primäre Auswahl (Linux)      | Mittlerer Mausklick                          |

Wenn das Programm es verlangt (die meisten Shells und Editoren tun das), wird der
eingefügte Text als Einfügung markiert ("bracketed paste"), damit das Programm
eingefügte Zeilen nicht einzeln ausführt.

Steuerzeichen werden aus dem eingefügten Text entfernt, außer Tabulatoren und
Zeilenumbrüchen, damit das Programm nie einen Teil davon als Tastendruck auffasst. Werden welche
entfernt, weist ein kleiner Hinweis unten rechts in den Bereichen darauf hin; er schließt
sich nach 5 Sekunden oder wenn du darauf klickst.

### Mehrere Zeilen einfügen

Ein Programm, das Einfügungen nicht schützt, führt jede eingefügte Zeile sofort beim
Eintreffen aus. Enthält der einzufügende Text einen Zeilenumbruch, auch nur einen am Ende,
und würde ein solches Programm ihn erhalten, fragt Graphene zuerst nach: Der Dialog zeigt
die ersten acht Zeilen und zählt die übrigen. Das betrifft die Zwischenablage, die primäre
Auswahl und **Einfügen** der [Hints](hints.md#das-aktionsmenü); Snippets und die Befehle
des [Assistenten](assistant.md) sind nicht betroffen.

| Taste                             | Im Dialog                            |
|-----------------------------------|--------------------------------------|
| `Eingabetaste`                    | Drückt die hervorgehobene Schaltfläche |
| `Tab`, `Umschalt+Tab`, Pfeiltasten | Verschieben die Hervorhebung         |
| `Esc`                             | Bricht ab                            |
| `Leertaste`                       | Markiert **Nicht mehr fragen**       |

Beim Öffnen ist **Abbrechen** hervorgehoben, die `Eingabetaste` allein fügt also nichts
ein: Klicke auf **Einfügen** oder gehe zuerst dorthin. Während die
[Broadcast](tabs-and-panes.md#broadcast) läuft, gilt ein Dialog für alle Bereiche.
**Nicht mehr fragen** wirkt, wenn du einfügst; **Mehrzeiliges Einfügen bestätigen** im
Abschnitt **Auswahl** der Einstellungen (`clipboard.confirm_paste` in der
[Konfiguration](configuration.md#clipboard)) stellt die Nachfrage wieder her.

## Dateien ablegen

Legen Sie eine Datei oder einen Ordner auf dem Fenster ab, um den Pfad dort einzufügen, wo
Sie gerade tippen. Der Pfad wird eingefügt, bei Bedarf für die Shell maskiert und von
einem Leerzeichen gefolgt: Nichts wird ausgeführt, bevor Sie `Enter` drücken. Mehrere
Dateien ergeben ihre Pfade nacheinander.

- Der Pfad geht an dieselben Bereiche wie eine Einfügung: den aktiven Bereich oder alle
  Bereiche des Tabs, solange die Eingabe per [Broadcast](tabs-and-panes.md#broadcast)
  verteilt wird.
- In einer `ssh`-Sitzung ist es weiterhin der Pfad Ihres Rechners, den `scp` nutzen kann.
- Solange das [Panel des Assistenten](assistant.md#bilder) die Tastatur hat, wird die
  Datei stattdessen an die Frage angehängt.
- Das Ablegen wird ignoriert, solange ein Dialog, ein Menü, die Befehlspalette, die
  Einstellungen, das Exportfenster, die Suchleiste oder der Filter einer Ansicht die
  Tastatur hat.
- Eine Datei, deren Name ein Steuerzeichen (etwa einen Zeilenumbruch) enthält oder kein
  gültiges UTF-8 ist, wird nicht eingefügt; die anderen schon.

## Wenn ein Programm die Maus verwendet

Einige Programme (`vim`, `htop`, `tmux`, `mc`...) verwenden die Maus selbst. In ihrem
Bildschirm gehen Klicks, Ziehen und das Mausrad an das Programm, nicht an Graphene.

- Halten Sie `Shift` gedrückt, um trotzdem wie gewohnt auszuwählen, zu erweitern oder
  mit rechts zu klicken.
- Um dort einen [Link](images-and-links.md#anklickbare-links) zu öffnen, klicken Sie
  ihn mit `Ctrl` + Klick (`Cmd` unter macOS) an.
- `Ctrl` + Mausrad (`Cmd` unter macOS) ändert immer die Schriftgröße des Bereichs, es geht nie an das
  Programm.
- In einem Vollbildprogramm, das die Maus nicht verwendet (`less`, `man`...), scrollt
  das Mausrad das Programm, indem es ihm Pfeiltasten sendet.
- Klicks auf die Titelleiste eines Bereichs, auf die Kopfzeile, den Statusbalken oder das Winkelsymbol
  eines Blocks und auf frühere Befehlsblöcke gehören immer Graphene.
