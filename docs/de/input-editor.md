[English](../en/input-editor.md) · [Français](../fr/input-editor.md) · [Español](../es/input-editor.md) · [Italiano](../it/input-editor.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Eingabeeditor

Am Prompt der Shell lässt Graphene Sie Ihre Befehlszeile wie in einem Texteditor
bearbeiten: Klicken Sie, um den Cursor zu bewegen, wählen Sie mit der Tastatur aus,
ersetzen Sie eine Auswahl durch Tippen.

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

- [Wann er verfügbar ist](#wann-er-verfügbar-ist)
- [Tastenkürzel am Prompt](#tastenkürzel-am-prompt)
- [Tastenkürzel unter macOS](#tastenkürzel-unter-macos)
- [Auswählen und ersetzen](#auswählen-und-ersetzen)
- [Eingabemethoden (IME)](#eingabemethoden-ime)
- [Grenzen](#grenzen)

## Wann er verfügbar ist

Der Eingabeeditor funktioniert am Prompt von zsh, bash oder fish, wenn Graphene sie mit
seiner [Shell-Integration](command-blocks.md#shell-integration) gestartet hat. Er ist
aus, während ein Befehl läuft, in Vollbildprogrammen und in Shells ohne die
Integration: Dort geht jede Taste wie in jedem Terminal an das Programm.

Ihre Shell behält die volle Kontrolle über die Befehlszeile: Vervollständigung
(`Tab`), Verlauf (`Up` / `Down`) und Ihre eigenen Tastenbelegungen verhalten sich wie
gewohnt.

## Tastenkürzel am Prompt

| Tasten                          | Aktion                                        |
|---------------------------------|-----------------------------------------------|
| Linksklick in die Befehlszeile  | Den Cursor dorthin bewegen                    |
| `Ctrl+Left` / `Ctrl+Right`      | Anfang des vorherigen / nächsten Worts        |
| `Ctrl+Backspace` / `Ctrl+Delete` | Das Wort vor / nach dem Cursor löschen       |
| `Home` / `End`                  | Anfang / Ende der Zeile                       |
| `Ctrl+Home` / `Ctrl+End`        | Anfang / Ende eines mehrzeiligen Befehls      |
| `Shift+Left` / `Shift+Right`    | Die Auswahl um ein Zeichen erweitern          |
| `Shift+Up` / `Shift+Down`       | Die Auswahl um eine Zeile erweitern           |
| `Shift+Home` / `Shift+End`      | Die Auswahl bis zum Anfang / Ende der Zeile erweitern |
| `Ctrl+Shift+Left` / `Ctrl+Shift+Right` | Die Auswahl bis zum Anfang / Ende eines Worts erweitern |
| `Ctrl+A`                        | Die ganze Befehlszeile auswählen              |
| `Shift+Enter`                   | Neue Zeile, ohne den Befehl auszuführen       |

Mit mehreren Bereichen im Tab bewegen `Ctrl+Shift+Left` / `Right` stattdessen den Fokus
zwischen den Bereichen (siehe [Tabs und Bereiche](tabs-and-panes.md#bereiche)).

Am Prompt wählt `Ctrl+A` die Befehlszeile aus, statt wie in Shells üblich zu ihrem
Anfang zu springen: Verwenden Sie dafür `Home`. Diese Tastenkürzel am Prompt können in
der Konfiguration nicht geändert werden.

## Tastenkürzel unter macOS

Unter macOS folgt der Prompt den Bearbeitungstasten des Systems. Die `Ctrl`-Tasten
(`Ctrl+A`, `Ctrl+Left`...) werden nicht abgefangen: Sie gehen an die Shell. Klicken,
`Home` / `End`, `Shift` mit den Pfeiltasten, `Home` oder `End`, und `Shift+Enter`
funktionieren wie oben.

| Tasten                                      | Aktion                                             |
|---------------------------------------------|----------------------------------------------------|
| `Alt+Left` / `Alt+Right`                    | Anfang des vorherigen / nächsten Worts             |
| `Alt+Backspace` / `Alt+Delete`              | Das Wort vor / nach dem Cursor löschen             |
| `Cmd+Left` / `Cmd+Right`                    | Anfang / Ende der Zeile                            |
| `Cmd+Up` / `Cmd+Down`                       | Anfang / Ende eines mehrzeiligen Befehls           |
| `Alt+Shift+Left` / `Alt+Shift+Right`        | Die Auswahl bis zum Anfang / Ende eines Worts erweitern |
| `Cmd+Shift+Left` / `Cmd+Shift+Right`        | Die Auswahl bis zum Anfang / Ende der Zeile erweitern |
| `Cmd+A`                                     | Die ganze Befehlszeile auswählen                   |

`Alt` ist die Wahltaste. `Cmd+Shift+Up` / `Down` wählen Befehlsblöcke aus, wie überall im
Bereich.

## Auswählen und ersetzen

Eine Auswahl in der Befehlszeile ist eine gewöhnliche Auswahl: `Ctrl+Shift+C` kopiert
sie, und unter Linux füllt sie auch die primäre Auswahl (Einfügen mit mittlerem
Mausklick). In fish werden die Leerzeichen, die es vor den folgenden Zeilen eines
mehrzeiligen Befehls zeichnet, nicht mitkopiert.

Tippen, `Backspace`, `Delete`, `Ctrl+Backspace`, `Ctrl+Delete` oder `Shift+Enter` über
einer Auswahl in der Befehlszeile ersetzt sie, wie in einem Editor. Eine Auswahl, die
bis in die Ausgabe über dem Prompt reicht, wird nicht ersetzt: Sie wird aufgehoben, und
die Taste geht wie gewohnt an die Shell.

## Eingabemethoden (IME)

Graphene tippt über die Eingabemethode Ihres Systems (fcitx5 oder IBus unter Linux,
Eingabequellen unter macOS): chinesischer, japanischer und koreanischer Text, Emoji,
zusammengesetzte Zeichen.

- **In einem Bereich** wird der gerade zusammengesetzte Text am Cursor gezeichnet,
  unterstrichen. Am Prompt rückt der Text rechts davon zur Seite, um Platz zu machen; in
  Vollbildprogrammen wird er über den Bildschirm gezeichnet. Das Kandidatenfenster
  öffnet sich dort, wo die Zusammensetzung beginnt.
- **Bestätigter Text** geht an den aktiven Bereich, oder beim
  [Broadcast](tabs-and-panes.md#broadcast) an jeden Bereich. Am Prompt ersetzt er eine
  Auswahl in der Befehlszeile, wie beim Tippen. Er löst nie ein Tastenkürzel aus.
- **In der Befehlspalette** wird der zusammengesetzte Text nach Ihrer Suche angezeigt,
  unterstrichen, und filtert die Liste, sobald er bestätigt ist.
- **Im Feld der [Suche im Verlauf](command-blocks.md#im-verlauf-suchen)** wird der
  zusammengesetzte Text im Feld angezeigt, unterstrichen, und geht beim Bestätigen
  hinein. Das Kandidatenfenster öffnet sich dort.
- **Im Dialog, der nach einem Namen fragt** (Tab, Lesezeichen, Layout), wird der
  zusammengesetzte Text im Feld angezeigt, unterstrichen, und geht beim Bestätigen
  hinein.
- **Im Einstellungsfenster** verwenden Textfelder ebenfalls die Eingabemethode.

Wenn der Fokus wechselt (ein anderer Bereich, die Palette, die Suchleiste, ein anderes
Fenster), wird der zusammengesetzte Text verworfen. Um ohne die Eingabemethode zu
tippen, schalten Sie **Eingabemethode (IME)** im Abschnitt **Tastatur** des
Einstellungsfensters aus, oder setzen Sie `ime = false` in
[`[keyboard]`](configuration.md#keyboard).

## Grenzen

- An einem Fortsetzungs-Prompt (`>`, nach einer Zeile mit `\` am Ende oder einem offenen
  Anführungszeichen in zsh oder bash) lassen sich die bereits eingegebenen Zeilen nicht
  mehr bearbeiten: `Ctrl+A` wählt nur die aktuelle Zeile aus.
- Ein grauer Autovorschlag (fish, zsh-autosuggestions) ist noch nicht Teil Ihrer
  Befehlszeile: Eine darüber gezogene Auswahl kann mehr löschen als ausgewählt. Das
  Rückgängigmachen Ihrer Shell stellt die Zeile wieder her.
- Unter macOS kann die Bash des Systems (3.2) den Eingabeeditor nicht verwenden: Der
  Prompt verhält sich wie in einem einfachen Terminal. Verwenden Sie zsh (der Standard
  von macOS) oder eine neuere Bash.
- Der zusammengesetzte Text wird im Feld der Suche im Verlauf nicht angezeigt, nur der
  bestätigte Text. Das Feld zum Umbenennen eines Tabs, Dialoge und Kontextmenüs
  ignorieren die Eingabemethode.
- In der Befehlspalette bleibt die Einfügemarke nach dem zusammengesetzten Text.
