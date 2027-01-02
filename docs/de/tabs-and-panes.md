[English](../en/tabs-and-panes.md) · [Français](../fr/tabs-and-panes.md) · [Español](../es/tabs-and-panes.md) · [Italiano](../it/tabs-and-panes.md)

# Tabs und Bereiche

Ein Fenster enthält Tabs, und jeder Tab kann in Bereiche geteilt werden, jeder mit
seiner eigenen Shell.

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

- [Tabs](#tabs)
- [Fenster](#fenster)
- [Bereiche](#bereiche)
- [Titelleiste des Bereichs](#titelleiste-des-bereichs)
- [Bereiche mit der Maus verschieben](#bereiche-mit-der-maus-verschieben)
- [Zoom](#zoom)
- [Befehlspalette](#befehlspalette)
- [Schließen und Bestätigung](#schließen-und-bestätigung)
- [Geschlossene Tabs und Bereiche wieder öffnen](#geschlossene-tabs-und-bereiche-wieder-öffnen)

Alle Tastenkürzel unten sind die Standardwerte; siehe [Tastenkürzel](keybindings.md), um
sie zu ändern.

## Tabs

| Aktion                                 | Mit                                              |
|----------------------------------------|--------------------------------------------------|
| Einen Tab öffnen                       | `Ctrl+Shift+T` oder Klick auf `+` in der Tableiste |
| Einen Tab eines Profils oder ein Layout öffnen | Klick auf den Pfeil neben `+` ([Profile und Layouts](profiles-and-layouts.md#tastenkürzel-palette-und-menü)) |
| Den Tab schließen                      | `Ctrl+Alt+W`, mittlerer Mausklick auf den Tab oder sein `×` |
| Nächster / vorheriger Tab              | `Ctrl+PageDown` / `Ctrl+PageUp` |
| Zu Tab 1 bis 9 gehen                   | `Alt+1` ... `Alt+9`                              |
| Einen Tab anzeigen                     | Darauf klicken                                   |
| Die Tabs umordnen                      | Einen Tab entlang der Leiste ziehen              |
| Den Tab in ein neues Fenster lösen     | Den Tab aus dem Fenster ziehen                   |
| Den Tab umbenennen                     | Doppelklick auf den Tab, **Tab umbenennen** in seinem Menü oder in der Befehlspalette |
| Den Tab in ein anderes Fenster verschieben | **In Fenster verschieben** in seinem Menü oder die Befehlspalette ([Fenster](#fenster)) |
| Tab-Menü (neuer Tab, schließen, verschieben, Gruppe, umbenennen, Farbe, Symbol, Einstellungen, Designs, beenden) | Rechtsklick auf einen Tab |

Die Tableiste wird immer angezeigt. Ihr erster Platz, ein Schieberegler-Symbol, ist kein Tab: Er öffnet das
[Einstellungsfenster](configuration.md#einstellungsfenster).
Den Rand der Tableiste legt `position` im Abschnitt `[tabs]` der
[Konfiguration](configuration.md#tabs) fest: `"top"` (Standard), `"bottom"`, `"left"`
oder `"right"`. Links oder rechts werden die Tabs gestapelt.

[Vergleichs-Tabs](command-blocks.md#blöcke-vergleichen) stehen hinter den anderen Tabs. Sie
werden wie diese angeklickt, geschlossen und mit den Tab-Kürzeln erreicht, lassen sich aber
weder verschieben noch umbenennen oder gruppieren und haben kein Tab-Menü. Solange einer
angezeigt wird, sind die Bereiche verdeckt, und die Kürzel, die auf sie wirken, tun nichts.

Ein Tab zeigt den Titel seines fokussierten Bereichs. Beim Umbenennen öffnet sich ein
Feld mit diesem Titel, ganz ausgewählt: Tippen Sie den neuen ein und drücken Sie
`Enter`, oder `Escape`, um ihn unverändert zu lassen. Der Name bleibt beim Tab, wenn er
verschoben wird, und der Fenstertitel folgt ihm. Ein leerer Name kehrt zum
automatischen Titel zurück. Die Titelleisten der Bereiche behalten ihre eigenen Titel,
und ein in einen neuen Tab verschobener Bereich beginnt mit dem automatischen Titel.
Das Feld wird mit den [Tasten eines Textfelds](keybindings.md#textfelder) bearbeitet.

### Tab-Farben

Geben Sie einem Tab eine Farbe, um ihn unter den anderen wiederzufinden: Rechtsklick auf
den Tab, dann **Farbe**.

- **Rot**, **Grün**, **Gelb**, **Blau**, **Magenta** und **Cyan** sind die des
  [Designs](themes.md): Der Tab folgt einem Designwechsel.
- **Andere...** fragt nach einer freien Farbe, geschrieben als `#rrggbb`. Ein leeres Feld
  entfernt die Farbe.
- **Standard** entfernt die von Ihnen gegebene Farbe: Der Tab übernimmt die des
  [Profils seines aktiven Bereichs](profiles-and-layouts.md#tab-farbe-eines-profils), falls
  vorhanden.

Die Farbe tönt den Hintergrund des Tabs, beim angezeigten Tab stärker, und lässt den Titel
unverändert: Die Tönung wird abgeschwächt, wenn der Titel sonst schwer lesbar würde. Die
Farbe bleibt beim Tab, wenn er verschoben wird, auch in ein anderes Fenster, und wird mit
der Sitzung wiederhergestellt. [Layouts](profiles-and-layouts.md#layoutdateien) behalten sie auch.

Die [Befehlspalette](#befehlspalette) färbt den aktiven Tab, und jede dieser Aktionen kann
ein [Tastenkürzel](keybindings.md) erhalten: Keine hat standardmäßig eines.

### Tab-Symbole

Jeder Tab zeigt vor seinem Titel ein Symbol des Programms, das in seinem aktiven Bereich
läuft: eine Shell an ihrer Eingabeaufforderung, ein Editor, `ssh`, Container (`docker`,
`podman`), Kubernetes, `git`, Python, Rust, JavaScript, Java, Datenbanken,
Build-Werkzeuge, Paket- und Dateimanager, Pager, Systemmonitore, Netzwerkwerkzeuge,
KI-Assistenten oder ein Zahnrad für jedes andere Programm. Das Symbol folgt dem Fokus von
Bereich zu Bereich. Eine `ssh`-Sitzung an ihrer Eingabeaufforderung zeigt das
`ssh`-Symbol, wenn der Bereich auf dem Host [Befehlsblöcke](command-blocks.md) hat.

Um einem Tab ein eigenes Symbol zu geben, klicken Sie ihn mit der rechten Maustaste an und
wählen **Symbol**. Es bleibt, was auch immer im Tab läuft, wandert mit ihm in ein anderes
Fenster und wird mit der Sitzung wiederhergestellt. [Layouts](profiles-and-layouts.md#layoutdateien) behalten es auch. **Automatisch** kehrt zum Symbol des Programms zurück. Die
[Befehlspalette](#befehlspalette) tut dasselbe für den aktiven Tab, und jede dieser
Aktionen kann ein [Tastenkürzel](keybindings.md) erhalten: Keine hat eines vorab.

`icons = false` im Abschnitt `[tabs]` der
[Konfiguration](configuration.md#tabs) oder **Programmsymbole** im Einstellungsfenster
schaltet die automatischen Symbole aus: Nur die von Ihnen gewählten werden angezeigt.

Außerhalb von Linux kennt ein Bereich, der ohne den
[Hintergrundprozess](#schließen-und-bestätigung) läuft, sein Programm nicht: Sein Tab
behält das Shell-Symbol. Ein [tmux](tmux.md)-Tab behält seine eigene Markierung und zeigt
nur dann ein zweites Symbol, wenn Sie eines gewählt haben.

### Tab-Gruppen

Fassen Sie zusammengehörige Tabs in einer Gruppe mit Namen und Farbe zusammen: Rechtsklick
auf einen Tab, dann **Zu Gruppe hinzufügen**, **Neue Tab-Gruppe**, und den Namen eingeben.
Dasselbe Untermenü fügt den Tab einer vorhandenen Gruppe hinzu. Bei einem Tab in einer Gruppe
verschiebt ihn **In Gruppe verschieben** in eine andere, neue oder vorhandene, und **Aus der
Gruppe entfernen** nimmt ihn heraus.

Die Tabs einer Gruppe folgen ihrem Etikett und tragen ihre Farbe bei einer Leiste oben oder
unten im Fenster an der unteren Kante, bei einer seitlichen Leiste an der äußeren Kante. Jeder Tab
behält seine eigene Farbe und sein eigenes Symbol.

| Ziel                           | So geht es                                            |
|--------------------------------|-------------------------------------------------------|
| Gruppe ein- oder ausklappen    | Klick auf ihr Etikett                                 |
| Die ganze Gruppe verschieben   | Ihr Etikett entlang der Leiste ziehen                 |
| Einen Tab zur Gruppe hinzufügen | Ihn zwischen zwei ihrer Tabs oder auf ihr Etikett ziehen |
| Einen Tab aus der Gruppe nehmen | Ihn von den anderen Tabs der Gruppe wegziehen        |
| Die Gruppe umbenennen          | Doppelklick auf ihr Etikett                           |
| Gruppenmenü (umbenennen, Farbe, einklappen, auflösen) | Rechtsklick auf ihr Etikett |

Eine eingeklappte Gruppe zeigt nur ihr Etikett, mit der Zahl ihrer Tabs, den darin noch nicht
gesehenen [Benachrichtigungen](configuration.md#notifications) und dem Balken eines
[Fortschritts](#fortschritt) mit Fehler. Ein Sprung zu einem ihrer Tabs, über die
Befehlspalette oder mit `Alt+1` ... `Alt+9`, klappt die Gruppe aus: verborgene Tabs behalten
ihre Nummer. Wird die Gruppe des angezeigten Tabs eingeklappt, erscheint der nächstgelegene
verbleibende Tab; die letzte Gruppe mit allen Tabs lässt sich nicht einklappen.

**Gruppe auflösen** entfernt die Gruppe und lässt ihre Tabs, wo sie sind. Eine Gruppe
verschwindet mit ihrem letzten Tab. Gruppen werden mit der Sitzung wiederhergestellt, und ein
in ein anderes Fenster verschobener Tab nimmt seine Gruppe mit.
[Layouts](profiles-and-layouts.md#layoutdateien) behalten sie ebenfalls; die Sitzung
bei [tmux](tmux.md)-Tabs nicht.

Die [Befehlspalette](#befehlspalette) wirkt auf die Gruppe des aktiven Tabs: neue Gruppe,
umbenennen, Farbe, einklappen, auflösen und den Tab entfernen. Jede dieser Aktionen kann ein
[Tastenkürzel](keybindings.md) erhalten: keine hat standardmäßig eines.

## Fenster

`Ctrl+Shift+N` oder **Neues Fenster** in der [Befehlspalette](#befehlspalette) öffnet ein
weiteres Fenster, dessen Shell im Ordner des aktiven Bereichs startet. Vom
[Quick terminal](quick-terminal.md) aus öffnet sich ein normales Fenster.

Das neue Fenster hat einen einzigen Bereich: [`window.startup`](configuration.md#window)
wird nicht angewendet, im Hintergrund behaltene Fenster bleiben dort und keine
gespeicherte Sitzung wird wieder geöffnet. Es wird wie jedes andere Fenster in der Sitzung
gespeichert.

`F11` oder **Vollbild umschalten** in der Befehlspalette lässt das Fenster ohne Rahmen den
ganzen Bildschirm füllen und gibt ihm beim zweiten Mal seine Größe zurück. Das Vollbild wird
nicht gemerkt: Beim nächsten Start öffnet sich das Fenster wie davor. Unter macOS lautet das
Tastenkürzel `Ctrl+Cmd+F`.

Ein Tab kann in ein anderes Fenster wechseln, während seine Programme weiterlaufen. Klicken Sie
mit der rechten Maustaste auf den Tab, öffnen Sie **In Fenster verschieben** und wählen Sie **Neues
Fenster** oder eines der anderen Fenster, benannt nach ihrem aktiven Tab und mit der Anzahl
ihrer Tabs. In der Befehlspalette wirken **Tab in ein neues Fenster verschieben** und **Tab in
ein Fenster verschieben…**, das die Fenster auflistet, auf den aktiven Tab. Keiner der beiden
Befehle hat ein Standard-Tastenkürzel.

Sie können einen Tab auch aus dem Fenster ziehen. Unter X11 wird er zum Fenster, sobald er es
verlässt: Der Desktop bewegt es mit dem Zeiger und setzt es dort ab, wo Sie loslassen, samt Andocken
an den Bildschirmrändern, und zieht man den einzigen Tab eines Fensters, wird das Fenster bewegt.
Lassen Sie es über der Tableiste eines Graphene-Fensters los, um den Tab dorthin zu verschieben, zwischen die Tabs an der Stelle:
zurück in das verlassene Fenster, um abzubrechen, oder in ein anderes. Über einer solchen Leiste wird
das gezogene Fenster durchscheinend. Eine Markierung auf der Leiste zeigt, wohin er kommt. Unter Wayland und macOS bekommt der Tab ein eigenes Fenster,
wenn Sie ihn außerhalb des Fensters loslassen (die Titelleiste zählt als außerhalb), und kann nicht
auf ein anderes gezogen werden: Verwenden Sie **In Fenster verschieben**.

Der Tab behält seine Teilungen, den Verlauf, die Befehlsblöcke, die Einklappungen und die
Lesezeichen, und das Fenster, das ihn übernimmt, zeigt ihn an und kommt in den Vordergrund,
soweit das System es erlaubt. Wird der einzige Tab eines Fensters in ein anderes verschoben,
schließt sich das verlassene Fenster ohne Nachfrage. Die Unterhaltung mit dem
[Assistenten](assistant.md), der Broadcast, ungesehene Benachrichtigungen und das Warten auf
einen Tastendruck bei `-E` gehen nicht mit.

Manche Tabs lassen sich nicht verschieben, ihnen wird dann nichts angeboten: tmux-Tabs und der
Tab, der eine tmux-Sitzung steuert, die des [Quick-Terminals](quick-terminal.md) und die eines
Fensters, dessen Programme nicht im Hintergrund laufen. **Neues Fenster** entfällt bei einem
Tab, der allein in seinem Fenster ist. Ein Fenster einer älteren Graphene-Version wird nicht
aufgeführt. Kann ein Tab sein Ziel nach dem Verlassen nicht erreichen, bleibt er in einem
[Hintergrundfenster](#schließen-und-bestätigung) erhalten.
Wird ein solcher Tab außerhalb seines Fensters losgelassen, wird nichts verschoben.

## Präsentationsmodus

**Präsentationsmodus ein- oder ausschalten** in der [Befehlspalette](#befehlspalette) oder im
Rechtsklickmenü eines Bereichs oder Tabs macht das Fenster in einem Video oder beim Teilen
des Bildschirms besser lesbar; derselbe Eintrag stellt es wieder her. Es gibt kein
Standardkürzel: Sie können `toggle_presentation_mode` [ein eigenes](keybindings.md) geben.

Solange er eingeschaltet ist, wird der Text der Bereiche mit 150 % seiner Größe gezeichnet,
höchstens mit 72 Punkt. Den Prozentwert legen Sie mit
[`presentation.text_size`](configuration.md#presentation) fest, von 100, das die Größe
behält, bis 300. Der Zoom eines Bereichs und die Schriften der
[Profile](profiles-and-layouts.md) bleiben im Verhältnis, während die Tableiste, die
Seitenleisten und die Menüs ihre Größe behalten. Wie beim Zoomen erhalten die Programme
weniger Spalten und Zeilen.

Die Tastenkürzel und Sondertasten, die Sie drücken, erscheinen in einer Karte unten in der
Mitte der Bereiche, über allem anderen im Fenster: Kombinationen mit `Strg`, `Alt` (nicht
unter macOS) und `Super` (`Cmd`), Tasten wie `Eingabe`, `Esc`, `Tab`, `Rücktaste`, die
Pfeile oder `F1`, sowie die Tasten, die ein Kürzel, eine Tastenfolge oder ein
[Modus](keybindings.md#modi) übernimmt. Die Karte behält die letzten vier, zeichnet jede als Tastaturtaste, mit ihrem Symbol statt
ihres Namens, wo Tastaturen eines tragen (Pfeile, `Eingabe`, `Tab`, `Bild auf`, die
Zusatztasten von macOS), zählt eine
wiederholte Taste (`×3`) und entfernt jede zwei Sekunden nach ihrem letzten Druck.
**Getippter Text wird nie angezeigt**, ein Passwort kann also nicht erscheinen: weder
Buchstaben, Ziffern, Satzzeichen oder `Leertaste` noch die mit `AltGr`, `Strg+Alt`,
`Option` unter macOS oder einer Tottaste erzeugten Zeichen. Setzen Sie
[`presentation.show_keys`](configuration.md#presentation) auf `false`, um keine Taste
anzuzeigen.

Das Fenster sendet außerdem keine
[Desktop-Benachrichtigung](configuration.md#notifications), und das Abzeichen seines Symbols
steigt nicht. Die Tabs und Bereiche zählen weiterhin, was Sie nicht gesehen haben, die vom
[Ratenlimit](configuration.md#notificationsrate_limit) zurückgehaltenen Benachrichtigungen
werden beim Start des Modus verworfen, und keine wird nachträglich gesendet: Beim Verlassen
wird nur das Abzeichen aktualisiert. Die anderen Fenster benachrichtigen weiterhin. Setzen
Sie [`presentation.mute_notifications`](configuration.md#presentation) auf `false`, um die
Benachrichtigungen zu behalten.

Geheimnisse, die Graphene erkennt, etwa Schlüssel, Tokens und Passwörter, werden als
gleich breite Punkte (`•`) dargestellt: in den Bereichen (Verlauf, laufende Ausgabe und
die Zeile, die Sie tippen), in den Titeln der Tabs, der Bereiche und des Fensters, in der
Befehlspalette, den Menüs, den Tooltips der Links, den Meldungen und den Vergleichen. Ein
einmal erkannter Wert bleibt überall verborgen, wo er im Fenster wieder erscheint, bis Sie
den Modus verlassen. Die [Regeln](configuration.md#secrets) sind dieselben wie sonst, Ihre
eigenen eingeschlossen. Nur die Anzeige ändert sich: **Wer eine verborgene Stelle kopiert,
erhält den echten Text**. Setzen Sie
[`presentation.mask_secrets`](configuration.md#presentation) auf `false`, um nichts zu
verbergen.

**Die Erkennung findet nicht jedes Geheimnis.** Insbesondere:

- Ein Geheimnis wird erst verborgen, wenn es erkannt ist: Die ersten Zeichen eines Tokens
  wie `ghp_…` sind beim Tippen sichtbar. Ab sechs Zeichen wird ein solcher Anfang gemerkt
  und bleibt überall verborgen, bis Sie den Modus verlassen.
- Gelesen werden nur der Bildschirminhalt und die 100 Zeilen darüber (bis zu 100 weitere,
  um eine umbrochene Zeile zu vervollständigen): Was weiter oben beginnt oder in einer
  eingeklappten oder ausgeblendeten Ausgabe steht, nicht.
- Ein durch eine Spalte einer strukturierten Ansicht abgeschnittenes Token wird
  möglicherweise nicht erkannt, und die Erklärung eines fehlgeschlagenen Befehls wird
  zeilenweise gelesen.
- Nicht verborgen werden: Bilder, Ihr Benutzername, der Rechnername und Ihr persönlicher
  Ordner, die Dialoge (etwa die Vorschau eines Einfügens oder einer von einem Programm
  verlangten Kopie) und die Textfelder (Suche, Eingabe der Palette, Umbenennen), der
  [Assistent](assistant.md) und das Exportfenster, die eigene Maskierungen haben.

Der Modus betrifft nur das Fenster, in dem Sie ihn einschalten, und eine kurze Meldung zeigt
ihn an und erinnert an die Grenzen der Erkennung, wenn Geheimnisse verborgen werden. Er
ändert weder Einstellungen noch Zoom: Beim Verlassen ist alles wie zuvor, und beim
nächsten Start ist er nicht mehr aktiv.

## Bereiche

| Aktion                                 | Mit                                              |
|----------------------------------------|--------------------------------------------------|
| Teilen, neuer Bereich rechts           | `Ctrl+Shift+E`                                   |
| Teilen, neuer Bereich unten            | `Ctrl+Shift+O`                                   |
| Den Bereich schließen                  | `Ctrl+Shift+W` oder `×` auf seiner Titelleiste   |
| Einen Bereich fokussieren              | Hineinklicken oder `Ctrl+Shift+Pfeil`            |
| Nächster / vorheriger Bereich          | `Ctrl+Tab` / `Ctrl+Shift+Tab`                  |
| Die Größe des Bereichs ändern          | Den Trenner zwischen zwei Bereichen ziehen oder `Ctrl+Shift+Alt+Pfeil` |
| Allen Bereichen dieselbe Größe geben   | **Bereiche angleichen** in der Befehlspalette    |
| Den Bereich in einen neuen Tab verschieben | **Bereich in einen neuen Tab verschieben** in der Befehlspalette, oder ihn ziehen (siehe unten) |

- Ein neuer Bereich startet im aktuellen Verzeichnis des fokussierten Bereichs.
- Ein Bereich braucht mindestens 10 Spalten und 3 Zeilen: Eine Teilung, die ihn kleiner
  machen würde, tut nichts.
- Die Bereiche ohne Fokus sind leicht abgedunkelt.
- Am Prompt der Shell wählen `Ctrl+Shift+Left` / `Right` Wörter in der Befehlszeile aus
  (siehe [Eingabeeditor](input-editor.md)); mit mehreren Bereichen im Tab bewegen sie
  stattdessen den Fokus.

Um mehrmals hintereinander zu wechseln, zu teilen oder die Größe zu ändern oder Tabs zu verwalten, binden Sie ein Kürzel an den [Modus](keybindings.md#modi) `panes`, `resize` oder `tabs`.

Die Fenster einer tmux-Sitzung können ebenfalls Tabs sein: siehe [tmux-Sitzungen](tmux.md).

## Titelleiste des Bereichs

Jeder Bereich hat oben eine Titelleiste mit seinem Titel (von der Shell oder dem
laufenden Programm gesetzt, sonst das aktuelle Verzeichnis) und einer Schaltfläche `×`.
Die Leiste ist schmal, etwas heller
als das Terminal (bei einem hellen Design dunkler). Bei mehreren Bereichen hat der fokussierte einen
Rahmen in der Akzentfarbe und einen kontrastreicheren Titel als die anderen; ein einzelner
Bereich braucht keine Markierung. In einem [tmux-Fenster](tmux.md) gibt es keinen Rahmen:
Der Titel und die Abdunkelung der anderen Bereiche zeigen den fokussierten. Klicks auf die
Leiste verarbeitet Graphene, sie erreichen nie das Programm im Bereich.
In einer [SSH-Sitzung](command-blocks.md#ssh-sitzungen) wird das Verzeichnis des Hosts
angezeigt, als `benutzer@host:verzeichnis`.

| Auf der Titelleiste | Bewirkt                               |
|---------------------|---------------------------------------|
| Klick               | Den Bereich fokussieren               |
| Doppelklick         | Den Bereich maximieren, oder zurück   |
| `×`                 | Den Bereich schließen                 |
| Rechtsklick         | Bereichsmenü                          |
| Ziehen              | Den Bereich verschieben (siehe unten) |

Das Bereichsmenü, das sich auch mit einem Rechtsklick in den Bereich öffnet, bietet
Kopieren und Einfügen, dann Teilen, Zoom und Schließen, dann Einstellungen, Designs und
Beenden (und im [Quick terminal](quick-terminal.md#das-quick-terminal-beenden) dessen
Beenden). Neuer Tab und Tab schließen stehen im Menü des Tabs. Solange ein Befehl [bei
jeder Änderung erneut ausgeführt](command-blocks.md#bei-jeder-änderung-erneut-ausführen)
wird, steht **Überwachung beenden** an erster Stelle. Bei einem Rechtsklick auf einen
beendeten [Befehlsblock](command-blocks.md) bietet das Menü auch an, seinen Befehl oder
seine Ausgabe zu kopieren, und fasst die übrigen Aktionen des Blocks in den Untermenüs
**Block**, **Daten** und **Assistent** zusammen; sie gelten für die ganze Blockauswahl,
wenn der angeklickte Block dazugehört. Außerhalb eines Blocks bietet eine Auswahl
weiterhin **Assistent**, und ausgewählte Blöcke **Auswahl aufheben**. Wo ein Programm die
Maus verwendet (siehe [Auswahl und
Zwischenablage](selection-and-clipboard.md#wenn-ein-programm-die-maus-verwendet)), halten
Sie beim Rechtsklick in den Bereich `Shift` gedrückt.

Ein Schloss auf einer Titelleiste kennzeichnet einen [privaten Bereich](command-blocks.md#private-bereiche-und-tabs), dessen
Befehle nicht im Blockverlauf aufgezeichnet werden.

## Bereiche mit der Maus verschieben

Ziehen Sie einen Bereich an seiner Titelleiste und lassen Sie ihn los:

- nahe einem Rand eines anderen Bereichs: Er wird auf dieser Seite platziert;
- in der Mitte eines anderen Bereichs: Die beiden Bereiche tauschen die Plätze;
- auf einem Tab: Er wandert in diesen Tab (halten Sie ihn eine Sekunde über einem Tab,
  um diesen Tab anzuzeigen und ihn genau abzulegen);
- auf `+` oder dem leeren Teil der Tableiste: Er wandert in einen neuen Tab.

Eine durchscheinende Hervorhebung zeigt, wo der Bereich landen wird. `Escape` bricht das
Ziehen ab.

## Zoom

`Ctrl+Shift+X` oder ein Doppelklick auf die Titelleiste lässt den Bereich den ganzen Tab
füllen; dasselbe noch einmal stellt die Anordnung wieder her. Die anderen Bereiche
laufen währenddessen weiter.

## Broadcast

`Ctrl+Shift+B` sendet, was Sie tippen und einfügen, gleichzeitig an jeden Bereich des
Tabs; dasselbe Tastenkürzel beendet es wieder. Jeder Bereich verarbeitet die Tasten in
seinem eigenen Zustand (Prompt, laufendes Programm). Tastenkürzel von Graphene werden
nie gesendet: Sie wirken nur auf den aktiven Bereich. Der Broadcast läuft weiter,
während ein Bereich maximiert ist.

`Ctrl`+Klick (`Cmd` unter macOS) auf einen Bereich (oder auf seine Titelleiste) fügt ihn der
Broadcast-Gruppe hinzu oder entfernt ihn, ohne ihn zu fokussieren. Der erste
`Ctrl`+Klick fügt auch den aktiven Bereich hinzu, sodass der Broadcast zwischen den
beiden Bereichen beginnt; auf einem Link öffnet `Ctrl`+Klick weiterhin den Link.
`Ctrl`+Ziehen (`Option` unter macOS) macht weiterhin eine rechteckige Auswahl, außer wo die Anwendung die Maus
abfängt.
In einem Tab mit nur einem Bereich gibt es kein Ziel für den Broadcast: `Ctrl`+Klick wirkt wie überall sonst.

Die Titelleiste eines Bereichs in der Gruppe wird in der Designfarbe
`ui.pane_broadcast` gezeichnet und beginnt mit `»` und der Zahl der Bereiche in der
Gruppe.

## Fortschritt

Programme, die ihren Fortschritt mit der Sequenz `OSC 9;4` melden (wie `winget`,
`systemd`, einige Build-Werkzeuge und Paketmanager oder jedes Skript, das
`\e]9;4;1;50\a` ausgibt), bekommen einen schmalen Fortschrittsbalken am unteren Rand der
Titelleiste des Bereichs und ihres Tabs (der Tab folgt seinem aktiven Bereich). Der
Balken wird in der Akzentfarbe gezeichnet, rot nach einem Fehler, gelb bei einer Pause;
ein unbekannter Fortschritt zeigt ein Segment, das den Balken entlanggleitet. Er
verschwindet, wenn das Programm ihn löscht, wenn der Befehl endet oder nach 15 Sekunden
ohne Neuigkeiten. `[window] progress = false` (siehe [Konfiguration](configuration.md))
blendet jeden Fortschrittsbalken aus.

Fehler und Pause lassen sich auch ohne Farben unterscheiden: Nach einem Fehler ist der
gefüllte Teil gestrichelt, bei einer Pause unterbrechen ihn zwei Kerben kurz vor seinem
Ende (ein sehr kurzer bleibt durchgehend).

Unter Linux erscheint der Fortschritt des aktiven Tabs auch auf dem Graphene-Symbol der
Taskleiste oder des Docks, wo der Desktop es unterstützt (KDE Plasma, Ubuntu Dock, Dash
to Dock, Plank und Cinnamon unter X11). Ein Fehler oder eine Pause zeigt dort seinen
Wert; ein unbekannter Fortschritt zeigt keinen Balken.

Unter macOS erscheint er als Balken über dem Graphene-Symbol im Dock, in denselben
Farben wie im Fenster; ein unbekannter Fortschritt füllt den ganzen Balken, abgedunkelt.
Der Zähler ungesehener Benachrichtigungen bleibt darüber sichtbar.

## Befehlspalette

`Ctrl+Shift+P` öffnet die Befehlspalette: jede Aktion mit ihrem Tastenkürzel, «Snippet einfügen»,
Ihre [Snippets](snippets.md), die offenen Tabs und Bereiche, um zu einem zu springen, sowie die [SSH-Hosts](command-blocks.md#hosts-in-der-befehlspalette), um sich mit
einem zu verbinden. Außerdem bietet sie «In den Modus … wechseln» für jeden
[Modus](keybindings.md#modi), mit dem ersten dafür belegten Tastenkürzel.

- Tippen zum Filtern. Die Suche ist unscharf (`nrt` findet „Nach rechts teilen“) und
  ignoriert Groß- und Kleinschreibung, außer Sie tippen einen Großbuchstaben.
- `Up` / `Down` zum Auswählen, `Enter` zum Ausführen, `Escape` zum Schließen.
- Das Fenster hinter der Palette, das Hilfefeld eingeschlossen, wird abgedunkelt; ein
  Klick dorthin schließt sie.
- Der getippte Text wird dort korrigiert, wo der Fehler ist: Cursor bewegen, markieren,
  kopieren und einfügen mit den [Tasten eines Textfelds](keybindings.md#textfelder).
- Die ausgewählte Aktion zeigt unter ihrem Namen, was sie tut. `F1`, oder ein Klick auf
  `F1` am Fuß der Palette, öffnet ihren Abschnitt dieses Handbuchs im
  [Hilfe-Panel](getting-started.md#das-hilfe-panel); bei einem Tab oder Bereich diesen
  Abschnitt.
- In der vollständigen Palette stehen, solange das Feld leer ist, die Einträge in Gruppen mit Titel: **Zuletzt
  verwendet**, höchstens die fünf zuletzt ausgeführten Aktionen, danach **Tabs** (mit den
  offenen Tabs und Bereichen), **Bereiche**, **Zwischenablage**, **Blöcke**, **Scrollen
  und Suchen**, **Schrift**, **Anwendung**, **Snippets**, **Profile und Layouts**,
  **SSH-Hosts** und **Modi**. Eine kürzlich ausgeführte Aktion bleibt auch in ihrer Gruppe, und eine leere
  Gruppe wird nicht angezeigt.
- Beim Tippen ist die Liste flach, der beste Treffer zuerst, und kürzlich ausgeführte
  Aktionen entscheiden bei Gleichstand. Sie werden zwischen Starts gespeichert.
- Das Symbol links von jedem Eintrag zeigt seine Gruppe.
- `Ctrl+Shift+S` öffnet die Palette nur mit den [Snippets](snippets.md), wie der Eintrag
  «Snippet einfügen».

Aktionen ohne Standard-Tastenkürzel, wie **Bereiche angleichen** und
**Bereich in einen neuen Tab verschieben**, werden von hier ausgeführt (oder bekommen
ein Tastenkürzel, siehe [Tastenkürzel](keybindings.md#tastenkürzel-ändern)).

## Schließen und Bestätigung

Das Schließen eines Bereichs, eines Tabs oder des Fensters, während darin ein anderes
Programm als die Shell läuft (ein Editor, auch der [aus einem Pfad geöffnete](images-and-links.md#dateipfade), `ssh`, ein Build...), fragt nach Bestätigung
und nennt das Programm. Läuft nur die Shell, schließt es sofort. Unter macOS fragt das
Schließen nur in einem Fenster ohne den unten beschriebenen Hinweis; in einem Fenster
mit ihm fragt das Schließen nie.

Unter macOS bewirkt **Quit** im Programmmenü dasselbe wie das Schließen des Fensters.
Das Beenden über das Dock oder beim Abmelden fragt nicht nach.

Wenn die Shell eines Bereichs endet (`exit`, `Ctrl+D`), schließt sich der Bereich; wenn
sich der letzte Bereich des Fensters schließt, beendet sich Graphene.

Die Programme der Bereiche laufen in einem Graphene-Hintergrundprozess, der mit dem
ersten Fenster gestartet wird, und nicht im Fenster selbst. Das Schließen des Fensters,
während eines von ihnen läuft, fragt, was mit ihnen geschehen soll:

- **Im Hintergrund behalten** (Standard, `Enter`): Das Fenster schließt sich, seine
  Programme laufen weiter.
- **Alle beenden**: Das Fenster schließt sich, und seine Programme werden beendet.
- **Abbrechen** (`Escape`): Das Fenster bleibt offen.

Setzen Sie **Nicht mehr fragen** (oder drücken Sie `Space`), um die Antwort zur
Einstellung [`window.on_close`](configuration.md#window) zu machen: Die nächsten Fenster
tun es dann ohne zu fragen. Setzen Sie sie im Einstellungsfenster auf `"ask"` zurück, um
den Dialog wieder zu bekommen. Laufen nur Shells, schließt sich das Fenster, und sie
werden beendet, unabhängig von der Einstellung. Das Schließen eines Bereichs oder eines
Tabs beendet immer seine Programme. Das Quick terminal beendet sie ebenfalls immer, da
es neu beginnt oder sich beendet.

Stürzt das Fenster ab, oder wurde es unter Beibehaltung seiner Programme geschlossen,
laufen diese weiter. Der nächste Start von Graphene öffnet es wieder, wie es war: seine Größe, Tabs, Bereiche, Tab-Namen, eingeklappten Blöcke und Lesezeichen samt Namen, und in jedem
Bereich sein Bildschirm, sein Verlauf und seine Befehlsblöcke, mit seinem noch laufenden
Programm. Vollbildprogramme (ein Editor, `htop`) zeichnen ihren Bildschirm neu. Bilder
kommen ebenfalls zurück, auch die aus einer temporären Datei oder gemeinsamem Speicher
(`icat`); eines, das ausgegeben wurde, während kein Fenster offen war, kommt nur zurück,
wenn seine Datei noch da ist. Jedes abgestürzte Fenster öffnet sich in einem eigenen
Fenster, und ein Bereich, dessen Programm inzwischen endete, wird weggelassen. Behaltene
Programme leben so lange wie Ihre Desktop-Sitzung. Die gespeicherte
Sitzung (`window.startup = "session"`) wird dann nicht wiederhergestellt. Ein Start mit `-e`
öffnet immer ein neues Fenster.

Eine Aktualisierung von Graphene behält sie ebenfalls: Das erste Fenster der neuen
Version überführt den Hintergrundprozess in die neue Version, ohne seine Programme zu
beenden, und übernimmt die im Hintergrund behaltenen Fenster. Fenster der vorherigen
Version, die zu diesem Zeitpunkt noch offen sind, schließen sich und öffnen sich mit der
neuen Version wieder, mit ihren Bereichen und ihren noch laufenden Programmen; das
gerade gestartete Fenster kann eines davon sein. Um sie zu überführen, ohne ein weiteres
Fenster zu starten, klicken Sie auf **Neu starten** im
[Hinweis](configuration.md#neustart-nach-einer-aktualisierung), den jedes nach der
Installation der neuen Version zeigt: Die anderen folgen. Ein Fenster, das aus einer
anderen Datei als der aktualisierten gestartet wurde (ein unter anderem Namen
heruntergeladenes AppImage), schließt sich stattdessen und kommt beim nächsten Start
zurück. Während das [Quick terminal](quick-terminal.md) läuft, überlassen gewöhnliche Fenster ihm
seine Tabs; ist es abgestürzt, übernimmt sie das nächste Fenster.

Um Graphene auf Abruf neu zu starten und Ihre Programme zu behalten, führen Sie `graphene --restart` oder **Graphene neu starten** in der Befehlspalette aus: Jedes an den Hintergrundprozess angebundene Fenster öffnet sich mit seinen Bereichen und weiterlaufenden Programmen wieder, und die im Hintergrund gehaltenen Fenster bleiben unverändert (siehe [Neustart nach einer Aktualisierung](configuration.md#neustart-nach-einer-aktualisierung)).

Während ein Fenster im Hintergrund behalten wird, zeigt ein Symbol im
Benachrichtigungsbereich (der Menüleiste unter macOS) das an.
Klicken Sie darauf oder wählen Sie **Wieder öffnen** in seinem Menü, um Graphene zu
öffnen, das diese Fenster übernimmt; **Alle beenden** beendet ihre Programme. Das Symbol
verschwindet mit dem letzten von ihnen. Unter macOS klicken Sie darauf, um sein Menü zu
öffnen. Unter Linux braucht es ein Panel, das Statussymbole anzeigt (KDE, Cinnamon,
Xfce oder GNOME mit der Erweiterung AppIndicator); ohne eines löst jedes im Hintergrund
behaltene Fenster stattdessen eine Benachrichtigung mit einer Schaltfläche
**Wieder öffnen** aus.

Wenn
dieser Prozess nicht gestartet werden kann, führt das Fenster seine Programme selbst aus,
und ein Hinweis oben sagt es: *Die Programme dieses Fensters werden beim Schließen
beendet*. Klicken Sie auf **×**, um ihn auszublenden.

Liegt die Ursache im Ordner, den Graphene mit diesem Prozess teilt, nennt der Hinweis
ihn und sagt, warum er abgelehnt wird: *Programme enden mit diesem Fenster, symbolischer
Link abgelehnt: /run/user/1000/graphene*. Dieser Ordner muss ein echter Ordner sein, der
Ihnen gehört:

- **symbolischer Link abgelehnt** oder **kein Ordner**: Löschen Sie den Link oder die
  Datei an diesem Pfad;
- **Ordner eines anderen Benutzers abgelehnt**: Bitten Sie diesen Benutzer oder einen
  Administrator, ihn zu löschen, oder starten Sie Graphene mit `TMPDIR` auf einen
  eigenen Ordner gesetzt, wenn der Pfad im temporären Ordner liegt.

Schließen Sie dann jedes Graphene-Fenster und öffnen Sie es wieder: Es legt den Ordner
selbst an.

## Geschlossene Tabs und Bereiche wieder öffnen

`Ctrl+Alt+U` oder **Geschlossenen Tab oder Bereich wieder öffnen** in der
[Befehlspalette](#befehlspalette) holt zurück, was zuletzt geschlossen wurde. Unter macOS ist das
Kürzel `Cmd+Shift+T`. Das funktioniert, egal wie der Tab oder Bereich verschwunden ist: über eine
Schließen-Schaltfläche oder ein Kürzel, `exit`, `Ctrl+D` oder `graphene ctl close`.

Er kommt mit seiner Anordnung, seinen Verzeichnissen, Profilen, Schriftgrößen und seinem Namen
zurück, mit neuen Shells: Beim Schließen wurden seine Programme beendet.

Ist der [Blockverlauf](command-blocks.md#blockverlauf) eingeschaltet, kommt das, was jeder
Bereich angezeigt hat, über seiner neuen Shell zurück, als echte Blöcke, die sich kopieren,
einklappen und exportieren lassen: die beendeten Befehle, dann der beim Schließen laufende,
gefolgt von einer Trennzeile. Es ist das, was der Verlauf enthält: Befehle eines privaten
Bereichs, ausgeschlossene und die eines nicht eingetragenen SSH-Hosts kommen nicht zurück,
Geheimnisse bleiben verdeckt, und angezeigt werden die neuesten Blöcke bis zur Grenze des
[Scrollbacks](configuration.md#scrollback). Eingeklappte Zustände und Lesezeichen werden nicht
wiederhergestellt. Solange der Schlüsselbund gesperrt ist, wird nichts angezeigt und nichts
erfragt.

Die wiederhergestellte Ausgabe bleibt bei einem Bereich, dessen Programm weiterläuft: nachdem
sein Fenster [abgetrennt](#schließen-und-bestätigung) und zurückgeholt, sein Tab in ein anderes Fenster verschoben oder
Graphene [neu gestartet](configuration.md#neustart-nach-einer-aktualisierung) wurde. Sie wird dann unter denselben Bedingungen erneut aus dem Verlauf
gelesen: Was inzwischen gelöscht oder bereinigt wurde, kommt nicht zurück.

Ist der Verlauf aus, wie standardmäßig, beginnt der Bereich leer, mit einer Zeile, die sagt,
dass das Einschalten die Ausgabe aufbewahren würde.

- Ein Tab kehrt an seinen Platz in der Tableiste zurück.
- Ein Bereich kehrt an seinen Platz in seinem Tab zurück. Er öffnet sich in einem neuen Tab, wenn
  dieser Tab oder alle seine Nachbarn verschwunden sind oder das Fenster nun zu klein für ihn ist.
- Eine Shell, die beendet war, startet wieder im letzten Verzeichnis, in dem Graphene sie gesehen
  hat.

Von jedem Fenster werden die letzten 10 Schließvorgänge behalten und beim Schließen des Fensters
vergessen: Wer den letzten Tab schließt, verliert sie. Die Tabs und Bereiche von
[tmux-Sitzungen](tmux.md) werden nicht behalten.
