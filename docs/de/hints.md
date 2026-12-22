[English](../en/hints.md) · [Français](../fr/hints.md) · [Español](../es/hints.md) · [Italiano](../it/hints.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Hints

Der Hinweismodus beschriftet die URLs, Kennungen und Zahlen auf dem Bildschirm, damit
man eines ohne Maus kopieren, öffnen oder einfügen kann.

## Den Modus aufrufen

Drücke `Ctrl+Shift+Space` oder wähle **Ziele auf dem Bildschirm beschriften** in der
[Befehlspalette](tabs-and-panes.md#befehlspalette). Der Bildschirm des aktiven Bereichs
ist im Modus eingefroren: Programme laufen weiter, ihre Ausgabe erscheint beim Verlassen.
Bis dahin erreicht keine Taste das Programm oder löst ein Tastenkürzel aus.

`Escape` verlässt den Modus. Ein Klick, ein Wechsel des Bereichs oder Tabs, eine
Größenänderung oder der Verlust des Fensterfokus ebenso. Ohne etwas zu beschriften oder
im Einstellungs-Tab geschieht nichts.

## Ein Ziel wählen

Tippe die Buchstaben einer Beschriftung. Nicht mehr passende Beschriftungen verschwinden,
`Backspace` löscht einen Buchstaben. Die untersten Ziele bekommen die kürzesten
Beschriftungen. Ist eine Beschriftung vollständig, öffnet sich das Aktionsmenü unter
ihrem Ziel.

Die Buchstaben legt `alphabet` im
[Abschnitt `[hints]`](configuration.md#hints) fest, die Farben das [Theme](themes.md).

## Das Aktionsmenü

| Taste    | Eintrag   | Wirkung                                                                    |
|----------|-----------|----------------------------------------------------------------------------|
| `c`      | Kopieren  | Kopiert den Text in die Zwischenablage und die primäre Auswahl             |
| `o`      | Öffnen    | Öffnet Links und URLs; nur sichtbar, wenn alle Ziele geöffnet werden können |
| `i`      | Einfügen  | Fügt den Text nur in den aktiven Bereich ein, auch bei Eingabeverteilung   |

`Enter` kopiert. Die Pfeiltasten bewegen sich im Menü, `Escape` führt zu den
Beschriftungen zurück.

## Mehrere Ziele auswählen

Tippe eine Beschriftung und dann `Leertaste` im Menü: Das Menü schließt sich und das Ziel
bleibt markiert. `Leertaste` nach derselben Beschriftung hebt die Markierung auf. `Enter`
öffnet das Menü für alle markierten Ziele; eine vollständig getippte Beschriftung fügt ihr
Ziel hinzu. Die Texte werden durch ein Leerzeichen getrennt kopiert oder eingefügt.

## Was erkannt wird

| Ziel       | Beispiele                                                          |
|------------|--------------------------------------------------------------------|
| Links      | Von Programmen gesetzte Hyperlinks (OSC 8) und URLs im Text        |
| UUIDs      | `123e4567-e89b-12d3-a456-426614174000`                             |
| Adressen   | IPv4, mit oder ohne Port, und IPv6                                 |
| Git-Hashes | 7 bis 40 Hexadezimalziffern mit mindestens einem Buchstaben        |
| Zahlen     | 4 Ziffern oder mehr                                                |
| Eigene     | Die `patterns` von [`[hints]`](configuration.md#hints)             |

Nur die Zeilen auf dem Bildschirm werden durchsucht, ohne eingeklappte Ausgaben.
