[English](../en/hints.md) · [Français](../fr/hints.md) · [Español](../es/hints.md) · [Italiano](../it/hints.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Hints

Der Hinweismodus beschriftet die URLs, Dateipfade, Kennungen und Zahlen auf dem Bildschirm, damit
man eines ohne Maus kopieren, öffnen oder einfügen kann.

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

## Den Modus aufrufen

Drücke `Ctrl+Shift+Space` oder wähle **Ziele auf dem Bildschirm beschriften** in der
[Befehlspalette](tabs-and-panes.md#befehlspalette). Der Bildschirm des aktiven Bereichs
ist im Modus eingefroren: Programme laufen weiter, ihre Ausgabe erscheint beim Verlassen.
Bis dahin erreicht keine Taste das Programm oder löst ein Tastenkürzel aus.

`Escape` verlässt den Modus. Ein Klick, ein Wechsel des Bereichs oder Tabs, eine
Größenänderung oder der Verlust des Fensterfokus ebenso. Ohne etwas zu beschriften oder
im Einstellungsfenster geschieht nichts.

## Ein Ziel wählen

Die Beschriftungen sind kleine Marken über dem Bildschirm, der sich nicht bewegt: Jede steht
im freien Platz vor ihrem Ziel oder im Rand und verdeckt die ersten Zeichen nur, wenn Text
direkt anschließt. Der übrige Bildschirm ist abgeblendet. Beim ersten Mal erklärt ein Tipp
den Modus.

Tippe die Buchstaben einer Beschriftung. Nicht mehr passende Beschriftungen verschwinden,
`Backspace` löscht einen Buchstaben. Ist eine Beschriftung vollständig, öffnet sich das Aktionsmenü unter
ihrem Ziel.

Die Beschriftungen folgen von oben nach unten dem Alphabet (`a`, `b`, `c`...), bei mehr als 26
Zielen haben die letzten zwei Buchstaben. Eine Zeile über der Tableiste erinnert an die Tasten.

Die Farben des Modus legt das
[Theme](themes.md) fest.

## Das Aktionsmenü

| Taste    | Eintrag   | Wirkung                                                                    |
|----------|-----------|----------------------------------------------------------------------------|
| `c`      | Kopieren  | Kopiert den Text in die Zwischenablage und die primäre Auswahl             |
| `o`      | Öffnen    | Öffnet Links, URLs, Dateien; nur sichtbar, wenn alles geöffnet werden kann  |
| `i`      | Einfügen  | Fügt den Text nur in den aktiven Bereich ein, auch bei Eingabeverteilung   |

`Enter` kopiert. Die Pfeiltasten bewegen sich im Menü, `Escape` führt zu den
Beschriftungen zurück.

**Einfügen** fügt nichts ein, wenn der Text [versteckte Zeichen](snippets.md#versteckte-zeichen)
enthält, die ein Programm ausgegeben haben kann, damit er sich anders liest: Eine Meldung in der Ecke der
Bereiche weist darauf hin und zeigt die betroffene Stelle, ein Klick schließt sie. **Kopieren** ist davon nicht betroffen.
Ein mehrzeiliger Text wird unter Umständen [zuerst bestätigt](selection-and-clipboard.md#mehrere-zeilen-einfügen).

## Mehrere Ziele auswählen

Ein getipptes Ziel wird sofort grün, und sein Menü öffnet sich darunter. Tippe eine Beschriftung und dann `Leertaste` im Menü (oder den Eintrag **Markieren**): Das Menü
schließt sich, Ziel und Beschriftung bekommen ein ✓, und die Zeile über der Tableiste zählt die
markierten. Tippe die nächste Beschriftung und wieder `Leertaste`. `Leertaste` nach einer
markierten Beschriftung hebt die Markierung auf. `Enter` öffnet das Menü für alle markierten
Ziele; eine vollständig getippte Beschriftung fügt ihr Ziel hinzu. Die Texte werden durch ein
Leerzeichen getrennt kopiert oder eingefügt. Ist ein Ziel markiert, bekommen die nächsten das ✓ schon beim Tippen.

## Was erkannt wird

Auf einem Prompt wird nichts beschriftet: bei einem ausgeführten Befehl nur das Getippte, beim
aktuellen Prompt nichts. Dafür ist die [Shell-Integration](command-blocks.md) nötig.

| Ziel       | Beispiele                                                          |
|------------|--------------------------------------------------------------------|
| Links      | Von Programmen gesetzte Hyperlinks (OSC 8) und URLs im Text        |
| Pfade      | Vorhandene Dateien, mit oder ohne `:Zeile:Spalte`                  |
| UUIDs      | `123e4567-e89b-12d3-a456-426614174000`                             |
| Adressen   | IPv4, mit oder ohne Port, und IPv6                                 |
| Git-Hashes | 7 bis 40 Hexadezimalziffern mit mindestens einem Buchstaben        |
| Zahlen     | 4 Ziffern oder mehr                                                |
| Eigene     | Die `patterns` von [`[hints]`](configuration.md#hints)             |

Nur die Zeilen auf dem Bildschirm werden durchsucht, ohne eingeklappte Ausgaben.

Pfade werden wie die [anklickbaren Dateipfade](images-and-links.md#dateipfade) erkannt:
Nur vorhandene Dateien werden beschriftet, keine in einer entfernten Sitzung oder auf dem
gerade getippten Befehl, und **Öffnen** öffnet sie wie ein Klick an ihrer Zeile. Links, die
[vor dem Öffnen nachfragen](images-and-links.md#anklickbare-links), werden in einem einzigen Fenster gesammelt. Die
Beschriftungen warten höchstens 150 ms auf die Festplatte: Danach erscheinen sie ohne die
noch nicht geprüften Pfade.
