[English](../en/getting-started.md) · [Français](../fr/getting-started.md) · [Español](../es/getting-started.md) · [Italiano](../it/getting-started.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Loslegen

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

## Erster Start

Starten Sie **Graphene Term** aus dem Anwendungsmenü, oder führen Sie `graphene` in
einem anderen Terminal aus.

Ein Fenster öffnet sich mit Ihrer gewohnten Shell (der aus `$SHELL`). Beim ersten Start
schreibt Graphene außerdem seine Konfigurationsdatei, mit jeder Einstellung
auskommentiert (siehe [Konfiguration](configuration.md)); Sie müssen sie zum Loslegen
nicht bearbeiten.

Ist Ihre Shell zsh, bash oder fish, richtet Graphene seine
[Shell-Integration](command-blocks.md#shell-integration) selbst ein: Ihre Dotfiles
werden nicht verändert.

## Fünf Dinge zum Ausprobieren

1. **Befehlsblöcke.** Führen Sie einige Befehle aus, zum Beispiel `ls` und dann
   `false`. Jeder Befehl bildet mit seiner Ausgabe einen Block mit einem farbigen Balken
   links: grün bei Erfolg, rot bei Fehlschlag, gelb, solange er läuft. Klicken Sie auf
   den Balken, um den Block auszuwählen, und drücken Sie dann `Ctrl+Shift+Alt+O`, um
   seine Ausgabe zu kopieren, oder `Ctrl+Shift+Z`, um ihn einzuklappen. Siehe
   [Befehlsblöcke](command-blocks.md).
2. **Die Befehlspalette.** Drücken Sie `Ctrl+Shift+P`, tippen Sie ein paar Buchstaben
   (`teilen`, `design`, `tab`...) und drücken Sie `Enter`. Jede Aktion ist dort, mit
   ihrem Tastenkürzel. Siehe [Tabs und Bereiche](tabs-and-panes.md#befehlspalette).
3. **Das Fenster teilen.** Drücken Sie `Ctrl+Shift+E`, um nach rechts zu teilen,
   `Ctrl+Shift+O`, um nach unten zu teilen. Klicken Sie auf einen Bereich oder wechseln
   Sie mit `Ctrl+Shift+Pfeil` zwischen ihnen, und ziehen Sie die Titelleiste eines
   Bereichs, um ihn zu verschieben. Siehe [Tabs und Bereiche](tabs-and-panes.md).
4. **Das Einstellungsfenster.** Drücken Sie `Ctrl+,`, um die Schrift, den Cursor, die
   Tastenkürzel und mehr zu ändern. Änderungen gelten sofort. Siehe
   [Konfiguration](configuration.md#einstellungsfenster).
5. **Ein Design.** Klicken Sie mit der rechten Maustaste ins Fenster, öffnen Sie
   **Designs** und wählen Sie eines; oder legen Sie es im Einstellungsfenster fest. Siehe
   [Designs](themes.md).

Am Prompt können Sie außerdem in Ihre Befehlszeile klicken, um den Cursor zu bewegen,
und Text mit `Shift+Pfeil` wie in einem Editor auswählen: siehe
[Eingabeeditor](input-editor.md).

## Das Hilfe-Panel

Dieses Handbuch ist in Graphene eingebaut. Drücken Sie `Ctrl+Shift+F1` oder führen Sie
**Hilfe** in der Befehlspalette aus, um es in einem Panel rechts im Fenster zu öffnen;
drücken Sie es erneut, um es zu schließen. Das Panel öffnet sich auf der zuletzt
gelesenen Seite, beim ersten Mal auf dem Index.

- Die Tableiste und die Bereiche machen links davon Platz, wie bei einem schmaleren
  Fenster. Ziehen Sie seinen linken Rand, um seine Breite zu ändern: zwischen 280
  Punkten und 60 % des Fensters, wobei dem Terminal immer 20 Spalten bleiben. Die Breite
  wird für das nächste Mal gespeichert.
- Die Pfeile oben gehen in den gelesenen Seiten zurück und vor; das Menü daneben listet
  alle Seiten, nach dem [Spickzettel der Tastenkürzel](keybindings.md#spickzettel)
  (`Ctrl+Shift+?`) und dem [Versionsprotokoll](#das-versionsprotokoll). Der Link unten öffnet die Seite auf GitHub.
- Die Sonnen- oder Mondschaltfläche neben dem Menü schaltet das Panel zwischen einem
  hellen und einem dunklen Design um, nur für das Panel. Es folgt dem Design des
  Terminals, bis Sie eines wählen; Ihre Wahl wird gespeichert.
- Das Feld darunter durchsucht während der Eingabe alle Seiten des Handbuchs, ohne auf
  Groß- und Kleinschreibung oder Akzente zu achten (`ecran` findet `écran`), Code
  eingeschlossen. Die gefundenen Abschnitte ersetzen die Seite, jeder unter dem Titel
  seiner Seite: Klicken Sie auf einen, um ihn an seiner Überschrift zu öffnen, mit
  hervorgehobenen Treffern. Klicken Sie erneut ins Feld, um die Liste zurückzubekommen;
  leeren Sie es, um die Seite zu sehen. Das Kreuz am Ende des Feldes leert es.
- Links auf eine andere Seite des Handbuchs öffnen sich im Panel. Links auf alles
  andere (das Handbuch in einer anderen Sprache, die Dokumentation für Mitwirkende, eine
  Website) öffnen sich in Ihrem Browser.
- Das Panel übernimmt die Tastatur erst, wenn Sie hineinklicken: bis dahin behält sie
  das Terminal. Nach dem Klick schließt `Escape` es und gibt die Tastatur an den Bereich
  zurück; ein Klick in einen Bereich gibt sie ebenfalls zurück. Die Tastenkürzel von
  Graphene funktionieren weiter.
- **Mehr erfahren** im [Einstellungsfenster](configuration.md#einstellungsfenster) öffnet
  es im zuletzt verwendeten Terminal. Es funktioniert auch im
  [Quick terminal](quick-terminal.md).
- In der [Befehlspalette](tabs-and-panes.md#befehlspalette) öffnet `F1` es beim
  Abschnitt der ausgewählten Aktion.

Das Handbuch folgt der Sprache der Oberfläche: Englisch, Französisch, Spanisch, Deutsch
oder Italienisch (Französisch für `fr-CA`). Das spanische, deutsche und italienische
Handbuch sind von einer KI übersetzt und noch nicht geprüft.

## Das Fenster „Erste Schritte“

Beim ersten Start öffnet sich über dem Terminal das Fenster **Erste Schritte** mit vier
Schritten:

- **Thema**: dem Erscheinungsbild des Systems folgen oder nicht, und das Thema oder das
  helle und das dunkle Thema wählen.
- **Schrift**: die Schriftfamilie und ihre Größe.
- **Tipps und Assistent**: die [Tipps](#tipps) und die
  [Erklärungen fehlgeschlagener Befehle](command-blocks.md#fehlgeschlagene-befehle)
  behalten oder nicht, und, wer den [Assistenten](assistant.md) möchte, einen Anbieter
  mit demselben Formular wie im Abschnitt **KI-Assistent** der Einstellungen einrichten.
  Klicke auf **Testen**, dann auf **Speichern**: Das Speichern eines Anbieters schaltet
  den Assistenten ein, und was eingegeben und nicht gespeichert wurde, geht beim
  Schließen des Fensters verloren.
- **Wichtige Tastenkürzel**: die wichtigsten Tasten, so wie sie auf Ihrem Rechner
  eingestellt sind: die Befehlspalette, das Teilen, einen neuen Tab, die Suche im Verlauf
  und die Hilfe.

Die Schritte zu Thema und Schrift sind dieselben Einstellungen wie im Einstellungsfenster.
Jede Änderung wird sofort in `config.toml` geschrieben und auf das Terminal hinter dem
Fenster angewendet, und einige Beispielzeilen zeigen die Farben und die Schrift. Wer das
Fenster überspringt, behält die Änderungen.

- **Zurück** und **Weiter** führen durch die Schritte, **Fertig** schließt das Fenster
  beim letzten. **Überspringen** oder `Escape` schließen es bei jedem Schritt.
- **Hilfe öffnen** im letzten Schritt schließt das Fenster und öffnet die
  [Willkommensseite](welcome.md) im Hilfe-Panel.

Es öffnet sich einmal, im ersten Fenster oder beim ersten Erscheinen des
[Quick terminal](quick-terminal.md), nicht wenn das Quick terminal verborgen startet.
Ist bereits ein Dialog offen, etwa die Wahl einer Anordnung beim Start, wartet es, bis
dieser geschlossen ist. Nach der Aktualisierung, die es mitbringt, öffnet es sich auch
für Sie einmal.

Alle durchlaufen es einmal, und keine Einstellung schaltet es aus. Öffnen Sie es erneut mit
**Erste Schritte** in der Befehlspalette.

## Die Willkommensseite

Die [Willkommensseite](welcome.md) fasst die wichtigsten Funktionen von Graphene in
wenigen Zeilen zusammen, jede mit ihrem Tastenkürzel und ihrer Seite. Öffnen Sie sie aus
dem [Fenster „Erste Schritte“](#das-fenster-erste-schritte), aus dem Seitenmenü des
Hilfe-Panels oder mit **Willkommensseite** in der Befehlspalette.

## Das Versionsprotokoll

Nach einem Update öffnet sich das Hilfe-Panel von selbst im **Versionsprotokoll** mit dem
Titel „Neuigkeiten seit Version X“: was die neue Version gegenüber der zuletzt
gestarteten bringt. Es öffnet sich einmal pro Update, im ersten Fenster (oder wenn das
[Quick-Terminal](quick-terminal.md) zum ersten Mal erscheint), und nicht beim ersten
Start, wenn es keine frühere Version zum Vergleichen gibt. Es braucht kein Netzwerk.
Schalten Sie es mit `updates.whats_new = false` aus, oder mit **Neuerungen nach einem
Update anzeigen** im Abschnitt **Aktualisierungen** der Einstellungen (siehe
[Konfiguration](configuration.md#updates)).

Jede Version zeigt eine Zusammenfassung dessen, was sich geändert hat: Verwandte
Änderungen stehen in einer Zeile zusammen, die kleinsten fehlen. **Alle Änderungen auf
GitHub ›** unter einer Version öffnet die Seite ihres Release, die alle auflistet (auf
Englisch).

Die Änderungen sind nach Art gruppiert, die Neuerungen zuerst, jede Gruppe mit eigenem
Symbol und eigener Farbe: Neuerungen, inkompatible Änderungen, Entfernungen, veraltete
Funktionen, Änderungen, Leistung, Sicherheit und Fehlerbehebungen. Inkompatible
Änderungen stehen auf einem getönten Banner mit rotem Rand, damit Sie sie lesen, bevor
Sie weitermachen. Mehr als fünf Fehlerbehebungen werden auf ihre Anzahl zugeklappt:
Klicken Sie auf die Zeile, um sie aufzuklappen. **Mehr erfahren ›** unter einem Eintrag
öffnet die Seite der Anleitung, die ihn erklärt.

**Gesamten Verlauf anzeigen**, unter den Änderungen, zeigt alle Versionen: die aktuelle
aufgeklappt, die übrigen zu einer Zeile mit Datum und Anzahl der Änderungen jeder Art
zugeklappt; ein Klick auf eine Zeile klappt sie auf. Öffnen Sie das Versionsprotokoll
erneut, vollständig, über das Seitenmenü des Hilfe-Panels, mit **Versionsprotokoll** in der
Befehlspalette (die Aktion `changelog`, ohne Standardkürzel) oder mit der Schaltfläche
**Versionsprotokoll** unter den Einstellungen **Aktualisierungen**. Sein Link unten öffnet das
vollständige Protokoll, auf Englisch, auf GitHub.

## Tipps

Ab und zu erscheint unten rechts über den Bereichen ein kurzer Tipp, wenn eine Funktion
nützlich wird: was sie tut, ihre Tastenkürzel, wie sie gerade eingestellt sind, und
**Mehr erfahren ›**, das ihre Seite im Hilfe-Panel öffnet. Jeder Tipp erscheint nur
einmal, für alle Fenster und das Quick terminal; er bleibt, bis Sie ihn mit **×**
schließen oder seinem Link folgen.

| Tipp                         | Erscheint, wenn                                                                     |
|------------------------------|-------------------------------------------------------------------------------------|
| Zwei Programme nebeneinander | jeder Tab fünf Minuten nach dem Öffnen des Fensters noch einen einzigen Bereich hat |
| Bereiche anordnen            | Sie zum ersten Mal einen Bereich teilen                                             |
| Jeder Befehl ist ein Block   | ein Befehl länger läuft als `notifications.command_threshold`                       |
| Direkt zu einem Tab          | Sie einen dritten Tab öffnen                                                        |
| Suchen statt scrollen        | Sie mehr als drei Seiten am Stück nach oben scrollen                                |
| Alle Aktionen an einem Ort   | Sie zehn Tastenkürzel benutzen, ohne die Befehlspalette zu öffnen                   |
| Hinweismodus                 | Sie zum ersten Mal den [Hinweismodus](hints.md) aufrufen                            |

Ein Tipp wartet, solange die Befehlspalette, ein Dialog, das Fenster „Erste Schritte“ oder die Willkommensseite offen ist, und erscheint, sobald sie
geschlossen sind. Schalten Sie die Tipps mit `help.tips = false` aus (siehe
[Konfiguration](configuration.md#help)); das blendet auch die
[Erklärungen fehlgeschlagener Befehle](command-blocks.md#fehlgeschlagene-befehle) aus.

## Befehlszeilenoptionen

| Befehl                             | Was er tut                                                           |
|------------------------------------|----------------------------------------------------------------------|
| `graphene`                         | Öffnet ein Fenster mit Ihrer Shell                                   |
| `graphene -e <programm> [args...]` | Öffnet ein Fenster, dessen erster Bereich `<programm>` statt der Shell ausführt |
| `graphene -E <programm> [args...]` | Wie `-e`, aber das Fenster bleibt nach dem Ende von `<programm>` offen, bis eine Taste gedrückt wird |
| `graphene --columns <n> --lines <n>` | Öffnet das Fenster in der Größe für ein Raster aus `<n>` Spalten und `<n>` Zeilen |
| `graphene --layout <name>`         | Öffnet ein Fenster mit dem Layout `<name>` (siehe [Öffnen beim Start](profiles-and-layouts.md#öffnen-beim-start)) |
| `graphene --import-theme <datei> [--name <name>] [--replace]` | Speichert die Farben einer Design-Datei eines anderen Terminals als eigenes Design, ohne ein Fenster zu öffnen (siehe [Ein Design importieren](themes.md#ein-design-importieren)) |
| `graphene --no-restore`            | Öffnet ein neues Fenster, ohne die gespeicherte Sitzung wiederherzustellen, und hält es aus der Sitzung heraus (siehe `window.startup` unter [Konfiguration](configuration.md#window)) |
| `graphene --restore-session <datei>` | Öffnet das in `<datei>` gespeicherte Fenster. Graphene ruft es selbst auf, um jedes Fenster einer wiederhergestellten Sitzung erneut zu öffnen oder nach einer Aktualisierung neu zu starten; Sie brauchen es nicht von Hand |
| `graphene --quick-toggle`          | Blendet das Quick terminal ein oder aus und startet es bei Bedarf (siehe [Quick terminal](quick-terminal.md#anzeigen-und-ausblenden)) |
| `graphene --quick-quit`            | Beendet das Quick terminal, falls es läuft (siehe [Quick terminal](quick-terminal.md#das-quick-terminal-beenden)) |
| `graphene --quick [--hidden]`      | Führt das Quick terminal aus, beim Start mit `--hidden` ausgeblendet (siehe [Quick terminal](quick-terminal.md#mit-der-sitzung-starten)) |
| `graphene --restart`               | Startet Graphene neu, ohne Ihre Programme zu beenden: der Hintergrundprozess geht an diese ausführbare Datei über und die angebundenen Fenster öffnen sich wieder. Nimmt keine weitere Option an (siehe [Neustart nach einer Aktualisierung](configuration.md#neustart-nach-einer-aktualisierung)) |
| `graphene --version`               | Gibt die Version aus und beendet sich                                |
| `graphene --help`                  | Gibt die Befehlszeilenoptionen aus und beendet sich                  |
| `graphene --prune-config [--yes]`  | Entfernt aus der Konfigurationsdatei die Einstellungen, die diese Version nicht kennt (siehe [Konfiguration](configuration.md#unbekannte-einstellungen-entfernen)) |

Ein Argument vor `-e` oder `-E`, das keine dieser Optionen ist, ist ein Fehler: Graphene gibt eine Meldung aus und beendet sich mit Code 2, statt ein Fenster zu öffnen.

### Ein Programm mit `-e` ausführen

`-e` nimmt alles danach als Programm und seine Argumente:

```bash
graphene -e htop
graphene -e ssh my-server
graphene -e vim --clean notes.txt
```

- Das Programm läuft direkt, ohne Shell, und hat daher keine Befehlsblöcke.
- Wenn es endet, schließt sich sein Bereich; war es der letzte Bereich, beendet sich
  Graphene.
- Danach geöffnete Bereiche und Tabs starten wie gewohnt Ihre Shell.
- Optionen nach `-e` gehören dem Programm: `graphene -e less --version` führt
  `less --version` aus. `graphene -e` ohne etwas danach ist ein Fehler.

### Das Fenster mit `-E` offen halten

`-E` funktioniert wie `-e`, nur schließt sich das Fenster nicht, wenn das Programm
endet, sodass seine Ausgabe lesbar bleibt:

```bash
graphene -E ls -la
```

- Nach dem Ende des Programms zeigt der Bereich unter seiner Ausgabe `Programm beendet
  (Code 0). Drücken Sie eine Taste zum Schließen.`, mit dem Exit-Code (oder dem Signal,
  das es beendet hat).
- Jede Taste schließt den Bereich, Tastenkürzel eingeschlossen; eine Modifikatortaste
  allein (`Shift`, `Ctrl`, `Alt`, `Super`) nicht. Blättern und Auswählen mit der Maus
  funktionieren weiter.
- Verwenden Sie `-e` für interaktive Programme und für Werkzeuge, die erwarten, dass
  sich das Fenster schließt (Anwendungsstarter, `$TERMINAL -e`); verwenden Sie `-E`, um
  zu lesen, was ein Befehl ausgegeben hat.
- Wie `-e` steht `-E` am Ende. Sind beide angegeben, gewinnt das erste, und das andere
  wird an das Programm übergeben.

### Fenstergröße in Zellen

`--columns` und `--lines` bemessen das erste Fenster so, dass es dieses Raster fasst,
unabhängig von der Schrift und den `window`-Einstellungen:
`graphene --columns 120 --lines 40 -e htop`.

- Jede der beiden kann allein angegeben werden; die andere Dimension behält die
  konfigurierte Größe.
- Das Fenster öffnet sich nicht maximiert, und seine Größe wird für den nächsten Start
  nicht gespeichert (`window.startup_mode = "remember"`).
- Der Fenstermanager kann die Größe dennoch ablehnen, etwa ein Tiling-Fenstermanager.

## Wie Programme Graphene erkennen

Manche Programme passen sich dem Terminal an, in dem sie laufen. Graphene setzt diese
Variablen in der Umgebung der Programme jedes Bereichs:

| Variable               | Wert                                              |
|------------------------|---------------------------------------------------|
| `TERM_PROGRAM`         | `graphene`                                        |
| `TERM_PROGRAM_VERSION` | Die Version, wie `graphene --version` sie ausgibt |
| `TERM`                 | `xterm-256color`                                  |
| `COLORTERM`            | `truecolor`                                       |

Ein Programm, das diese Variablen nicht erhält, etwa auf einem per SSH erreichten
entfernten Rechner, kann das Terminal selbst mit der XTVERSION-Abfrage (`CSI > q`)
befragen. Graphene antwortet mit seinem Namen und seiner Version,
`graphene(<version>)`. In einem tmux-Bereich antwortet stattdessen tmux.

## Nächste Schritte

- [Tastenkürzel](keybindings.md): die vollständige Liste und wie man sie ändert.
- [Konfiguration](configuration.md): jede Einstellung.
- [Auswahl und Zwischenablage](selection-and-clipboard.md) und
  [Bilder und Links](images-and-links.md).
