# German. Same identifiers as en-US.ftl, which documents each message.

## Terminal actions

copy = Kopieren
paste = Einfügen
scroll-page-up = Eine Seite nach oben blättern
scroll-page-down = Eine Seite nach unten blättern
scroll-line-up = Eine Zeile nach oben blättern
scroll-line-down = Eine Zeile nach unten blättern
move-tab-left = Tab nach links verschieben
move-tab-right = Tab nach rechts verschieben
move-tab-to-new-window = Tab in ein neues Fenster verschieben
move-tab-to-window = Tab in ein Fenster verschieben…
move-tab = In Fenster verschieben
add-to-tab-group = Zu Gruppe hinzufügen
move-to-tab-group = In Gruppe verschieben
move-to-new-window = Neues Fenster
move-to-other-window = { $title } ({ $tabs ->
    [one] 1 Tab
   *[other] { $tabs } Tabs
})
move-tab-placeholder = Fenster auswählen
untitled-window = Fenster ohne Titel
scroll-to-top = Zum Anfang springen
scroll-to-bottom = Zum Ende springen
font-size-increase = Schrift vergrößern
font-size-decrease = Schrift verkleinern
font-size-reset = Schriftgröße zurücksetzen
font-size-reset-all = Schriftgröße in allen Bereichen zurücksetzen

## Command blocks actions

previous-block = Vorheriger Befehlsblock
next-block = Nächster Befehlsblock
select-all-blocks = Alle Blöcke auswählen
clear-block-selection = Auswahl aufheben
select-block = Block auswählen
deselect-block = Block abwählen
select-up-to-here = Bis hierher auswählen
copy-command = Befehl des Blocks kopieren
copy-output = Ausgabe des Blocks kopieren
copy-block = Block kopieren
toggle-fold = Block ein- / ausklappen
toggle-fold-all = Alle Blöcke ein- / ausklappen
fold-block = Block einklappen
unfold-block = Block ausklappen
rerun-block = Block erneut ausführen
ssh-reconnect = SSH neu verbinden
watch-block = Block bei jeder Änderung erneut ausführen
stop-watch = Überwachung beenden
block-submenu = Block
data-submenu = Daten
toggle-bookmark = Lesezeichen setzen / entfernen
toggle-structured-view = Strukturierte Ansicht / Text
show-as-format = Als { $format } anzeigen
show-as-text = Text anzeigen
toggle-filter = Ausgabe filtern / Text
filter-output = Ausgabe filtern
copy-result = Ergebnis kopieren
copy-as-command = Als Befehl kopieren
copy-value = Wert kopieren
copy-row = Zeile kopieren
copy-subtree = Teilbaum kopieren
copy-path = Pfad kopieren
copy-all = Alles kopieren
copy-all-shown = Alles kopieren: wie angezeigt
copy-all-data = Alles kopieren: vollständig
export-data = Daten exportieren
export-data-shown = Exportieren: wie angezeigt
export-data-all = Exportieren: vollständig
structured-text = Text
structured-table = Tabelle
structured-filter = Filter:
structured-slow = Große Ausgabe: Die strukturierte Ansicht kann langsam sein
filter-label = Filter
filter-keep = behalten
filter-exclude = ausschließen
filter-before = davor
filter-after = danach
filter-add-text = + Text
filter-waiting = wartet auf das Ende des JSON
filter-not-json = die Eingabe ist kein JSON
filter-truncated = Ausgabe gekürzt: zu groß
filter-lines = { $shown ->
    [one] { $shown } Zeile
   *[other] { $shown } Zeilen
}
# $shown: the lines the filter leaves; $total: the lines of the output.
filter-count = { $total ->
    [one] { $shown } / { $total } Zeile
   *[other] { $shown } / { $total } Zeilen
}
block-menu = Blockmenü
rerun-no-command = Dieser Block hat keinen Befehl, der erneut ausgeführt werden kann.
rerun-other-host = Der Prompt ist nicht auf dem Host, auf dem dieser Befehl lief.
reconnect-no-connection = Es gibt keine abgebrochene Verbindung, die neu aufgebaut werden kann.
rerun-no-directory-change = Diese Shell kann nicht in das Verzeichnis des Blocks wechseln.
rerun-directory-title = Im Verzeichnis des Blocks ausführen?
rerun-directory-message = Der Prompt ist nicht mehr in dem Verzeichnis, in dem dieser Befehl lief.
rerun-directory-unavailable = Diese Shell kann nicht für einen Befehl dorthin zurück. Öffnen Sie eine neue.
rerun-directory-original = Block:  { $path }
rerun-directory-current = Prompt: { $path }
rerun-here = Hier ausführen
rerun-original = Ursprüngliches Verzeichnis
rerun-directory-failed = Befehl nicht ausgeführt: Wechsel nach { $path } nicht möglich
watch-remote = Dateien eines entfernten Hosts können nicht überwacht werden.
watch-no-thread = Die Dateien können nicht überwacht werden.
watch-indicator = Überwacht
watch-stop-tooltip = Überwachung von { $path } beenden
watch-box-title = Bei jeder Dateiänderung erneut ausführen
watch-box-directory = Überwachtes Verzeichnis
watch-box-patterns = Außerdem ignorieren
watch-box-patterns-hint = Muster wie in .gitignore, eines pro Zeile. Von .gitignore ausgeschlossene Dateien werden bereits ignoriert.
watch-box-keys = { $modifier }+Enter: starten   Tab: nächstes Feld   Esc: abbrechen
watch-no-directory = Dieses Verzeichnis gibt es nicht.
watch-invalid-pattern = Ungültiges Muster: { $pattern }
watch-directory-gone = Überwachung beendet: Das Verzeichnis wurde entfernt.
watch-limit = Überwachung beendet: Die Systemgrenze für überwachte Dateien ist erreicht. Ignorieren Sie mehr Dateien oder überwachen Sie ein kleineres Verzeichnis.
watch-failed = Überwachung beendet: { $error }
watch-stopped-cleared = Überwachung beendet: Der Bildschirm wurde gelöscht.
watch-stopped-host = Überwachung beendet: Die Shell hat den Host gewechselt.
blocks-selected = { $count ->
    [one] 1 Block ausgewählt
   *[other] { $count } Blöcke ausgewählt
}
selection-export = Exportieren
block-status-bar = Klick: Block auswählen · Shift+Klick: Bereich · { $modifier }+Klick: hinzufügen oder entfernen
name-bookmark = Lesezeichen benennen
previous-bookmark = Vorheriges Lesezeichen
next-bookmark = Nächstes Lesezeichen
list-bookmarks = Lesezeichen auflisten
create-trigger = Trigger erstellen
bookmark-block = Lesezeichen setzen
remove-bookmark = Lesezeichen entfernen
lines-hidden = { $rows ->
    [one] { $rows } Zeile ausgeblendet
   *[other] { $rows } Zeilen ausgeblendet
}
# Erklärungen unter dem letzten fehlgeschlagenen Befehl und die Schaltfläche, die den
# vorgeschlagenen Befehl an die Eingabezeile setzt.
failure-command-not-found = Der Befehl „{ $name }“ wurde nicht gefunden. Vielleicht ist er nicht installiert oder falsch geschrieben.
failure-command-unknown = Ein Befehl wurde nicht gefunden. Vielleicht ist er nicht installiert oder falsch geschrieben.
failure-not-executable = „{ $path }“ darf nicht ausgeführt werden. Erteilen Sie das Ausführungsrecht und starten Sie es erneut.
failure-permission = Sie dürfen nicht auf „{ $path }“ zugreifen. Prüfen Sie den Besitzer und die Rechte.
failure-permission-unknown = Sie dürfen das nicht tun. Prüfen Sie die Rechte der betroffenen Dateien.
failure-no-such-file = „{ $path }“ existiert nicht. Prüfen Sie den Namen und den Ordner, in dem Sie sind.
failure-no-such-file-unknown = Eine Datei oder ein Ordner existiert nicht. Prüfen Sie die Namen und den Ordner, in dem Sie sind.
failure-port-in-use = Port { $port } wird bereits von einem anderen Programm benutzt. Beenden Sie es oder wählen Sie einen anderen Port.
failure-port-in-use-unknown = Der Netzwerkport wird bereits von einem anderen Programm benutzt. Beenden Sie es oder wählen Sie einen anderen Port.
failure-disk-full = Der Datenträger ist voll. Schaffen Sie Platz und führen Sie den Befehl erneut aus.
failure-insert = Einfügen
failure-run = Ausführen

## Search bar

open-search = Im Verlauf des Bereichs suchen
open-history = Im Blockverlauf suchen
hints = Ziele auf dem Bildschirm beschriften
copy-mode = Kopiermodus
copy-left = Cursor nach links
copy-right = Cursor nach rechts
copy-up = Cursor nach oben
copy-down = Cursor nach unten
copy-word-next = Nächstes Wort
copy-word-previous = Voriges Wort
copy-word-end = Wortende
copy-line-start = Zeilenanfang
copy-line-end = Zeilenende
copy-first-non-blank = Erstes Zeichen der Zeile
copy-page-up = Cursor eine Seite nach oben
copy-page-down = Cursor eine Seite nach unten
copy-block-start = Blockanfang
copy-block-end = Blockende
copy-select = Zeichen auswählen
copy-select-lines = Zeilen auswählen
copy-select-block = Rechteck auswählen
copy-extend-left = Auswahl nach links erweitern
copy-extend-right = Auswahl nach rechts erweitern
copy-extend-up = Auswahl nach oben erweitern
copy-extend-down = Auswahl nach unten erweitern
hint-open = Öffnen
hint-insert = Einfügen
# Name of the global shortcut, shown by the desktop under Wayland.
global-shortcut-description = Quick terminal ein- oder ausblenden
hint-help = Hinweismodus · Etikett tippen, dann c kopieren · o öffnen · i einfügen · Leertaste mehrere wählen · Esc beenden
hint-check = Markieren / aufheben
hint-checked = Hinweismodus · { $count } markiert · Weiteres Etikett und Leertaste, oder Eingabe zum Ausführen · Esc beenden
search-placeholder = Suchen
invalid-regex = Ungültiger regulärer Ausdruck
search-zone-both = Alles
search-zone-command = Befehle
search-zone-output = Ausgaben
search-status-all = Alle
search-status-success = Erfolge
search-status-failure = Fehlschläge

## Tabs and panes actions

new-window = Neues Fenster
toggle-fullscreen = Vollbild umschalten
toggle-presentation-mode = Präsentationsmodus ein- oder ausschalten
reopen-closed = Geschlossenen Tab oder Bereich wieder öffnen
new-tab = Neuer Tab
close-tab = Tab schließen
close-pane = Bereich schließen
next-tab = Nächster Tab
previous-tab = Vorheriger Tab
go-to-tab = Zu Tab { $tab } wechseln
split-right = Nach rechts teilen
split-down = Nach unten teilen
focus-pane = { $direction ->
    [left] Zum linken Bereich wechseln
    [right] Zum rechten Bereich wechseln
    [up] Zum oberen Bereich wechseln
   *[down] Zum unteren Bereich wechseln
}
resize-pane = { $direction ->
    [left] Größe des Bereichs nach links ändern
    [right] Größe des Bereichs nach rechts ändern
    [up] Größe des Bereichs nach oben ändern
   *[down] Größe des Bereichs nach unten ändern
}
next-pane = Nächster Bereich
previous-pane = Vorheriger Bereich
toggle-zoom = Bereich maximieren / wiederherstellen
toggle-broadcast-all = Eingabe an alle Bereiche senden / beenden
toggle-pane-private = Privater Bereich: nichts aufzeichnen / beenden
toggle-tab-private = Privater Tab: nichts aufzeichnen / beenden
zoom-pane = Bereich maximieren
unzoom-pane = Bereich wiederherstellen
split-vertical = Vertikal teilen
split-horizontal = Horizontal teilen
equalise-panes = Bereiche angleichen
detach-pane = Bereich in einen neuen Tab verschieben
rename-tab = Tab umbenennen
tab-color = { $color ->
    [red] Tab rot färben
    [green] Tab grün färben
    [yellow] Tab gelb färben
    [blue] Tab blau färben
    [magenta] Tab magenta färben
    [cyan] Tab cyan färben
    [custom] Tab mit freier Farbe färben...
   *[default] Tab-Farbe entfernen
}
tab-color-menu = Farbe
tab-color-name = { $color ->
    [red] Rot
    [green] Grün
    [yellow] Gelb
    [blue] Blau
    [magenta] Magenta
    [cyan] Cyan
    [custom] Andere...
   *[default] Standard
}
tab-color-heading = Tab-Farbe
tab-color-hint = Geben Sie eine Farbe als #rrggbb ein, oder lassen Sie das Feld leer für den Standard.
tab-color-invalid = Das ist keine Farbe: # und sechs Hexadezimalziffern eingeben.
# Einträge des Tab-Menüs, des Menüs eines Gruppenetiketts und der Palette.
new-tab-group = Neue Tab-Gruppe
remove-tab-from-group = Aus der Gruppe entfernen
rename-tab-group = Gruppe umbenennen
collapse-tab-group = Gruppe einklappen
expand-tab-group = Gruppe ausklappen
ungroup-tabs = Gruppe auflösen
tab-group-menu = Gruppe
tab-group-color = { $color ->
    [red] Tab-Gruppe rot färben
    [green] Tab-Gruppe grün färben
    [yellow] Tab-Gruppe gelb färben
    [blue] Tab-Gruppe blau färben
    [magenta] Tab-Gruppe magenta färben
    [cyan] Tab-Gruppe cyan färben
   *[custom] Tab-Gruppe mit eigener Farbe färben...
}
tab-group-color-heading = Gruppenfarbe
tab-group-color-hint = Geben Sie eine Farbe als #rrggbb ein.
tab-icon = { $icon ->
    [shell] Tab-Symbol: Shell
    [editor] Tab-Symbol: Editor
    [ssh] Tab-Symbol: SSH
    [docker] Tab-Symbol: Container
    [kubernetes] Tab-Symbol: Kubernetes
    [git] Tab-Symbol: Git
    [python] Tab-Symbol: Python
    [rust] Tab-Symbol: Rust
    [javascript] Tab-Symbol: JavaScript
    [java] Tab-Symbol: Java
    [database] Tab-Symbol: Datenbank
    [build] Tab-Symbol: Build
    [packages] Tab-Symbol: Pakete
    [files] Tab-Symbol: Dateimanager
    [pager] Tab-Symbol: Pager
    [monitor] Tab-Symbol: Systemmonitor
    [network] Tab-Symbol: Netzwerk
    [assistant] Tab-Symbol: Assistent
    [program] Tab-Symbol: Anderes Programm
   *[automatic] Automatisches Tab-Symbol
}
tab-icon-menu = Symbol
tab-icon-name = { $icon ->
    [shell] Shell
    [editor] Editor
    [ssh] SSH
    [docker] Container
    [kubernetes] Kubernetes
    [git] Git
    [python] Python
    [rust] Rust
    [javascript] JavaScript
    [java] Java
    [database] Datenbank
    [build] Build
    [packages] Pakete
    [files] Dateimanager
    [pager] Pager
    [monitor] Systemmonitor
    [network] Netzwerk
    [assistant] Assistent
    [program] Anderes Programm
   *[automatic] Automatisch
}
themes = Designs
more-themes = Mehr...
command-palette = Befehlspalette
insert-snippet = Snippet einfügen
snippets-placeholder = Snippet eingeben
bookmarks-placeholder = Lesezeichen oder Befehl eingeben
startup-placeholder = Auswählen, was geöffnet wird
restore-last-session = Letzte Sitzung wiederherstellen
empty-window = Leeres Fenster
layout-tag = Layout
snippet-popup-keys = Tab: nächster Wert · Umschalt+Tab: vorheriger · Eingabe: einfügen · Esc: abbrechen
snippet-global = global
add = Hinzufügen
remove = Entfernen
snippets-global-root = Globale Snippets
snippets-project-root = Projekt { $name }
# $path: the current folder of the active pane.
snippets-current-root = Aktueller Ordner: { $path }
snippets-current-pending = .graphene/snippets wird mit dem ersten Snippet erstellt
snippets-add-folder = Speicherort hinzufügen
snippets-add-folder-hint = Ein Ordner mit Snippets oder ein Projekt mit einem Ordner .graphene/snippets. ~ steht für den Home-Ordner.
snippets-folder-missing = Dieser Ordner existiert nicht
snippets-new-category = Neue Kategorie
snippets-subcategory = Unterkategorie
snippets-no-category = Ohne Kategorie
snippets-search = Snippet suchen
snippets-move = Verschieben
snippets-warnings = Warnungen
snippets-advanced = Erweiterte Optionen
snippets-new-snippet = Neues Snippet
snippets-name-invalid = Gib einen Namen ohne Schrägstrich ein
snippets-name-taken = Dieser Name wird bereits verwendet
snippets-confirm-delete = { $name } löschen? Das kann nicht rückgängig gemacht werden.
snippets-empty = Noch nichts vorhanden
snippet-save = Speichern
edit = Bearbeiten
# Short help under a field of the snippet form.
snippet-hint = { $hint ->
    [name] Wird in der Befehlspalette angezeigt. Eindeutig an seinem Speicherort.
    [command] Enter beginnt eine neue Zeile. Schreiben Sie {"{{"}name{"}}"}, wo ein Wert abgefragt werden soll.
    [description] Wird neben dem Namen angezeigt und mit ihm durchsucht.
    [tags] Wörter, um das Snippet nach Thema zu finden.
    [credits] Autor, URL und E-Mail sind optional: sie nennen den Urheber eines geteilten Snippets.
   *[params] Im Befehl gefunden. Der Standardwert ist bei der Abfrage vorausgewählt, die Hilfe steht unter dem Feld.
}
snippet-params-hint = Parameter sind die Namen in doppelten geschweiften Klammern im Befehl.
snippet-notice-duplicate = { $name } ist bereits in einer früheren Datei definiert: dieses wird ignoriert.
snippet-notice-unused = Der Parameter { $param } von { $snippet } wird im Befehl nicht verwendet.
snippet-label = { $label ->
    [name] Name
    [category] Kategorie
    [command] Befehl
    [description] Beschreibung
    [tags] Tags (durch Kommas getrennt)
    [author] Autor
    [url] URL
    [mail] E-Mail
    [params] Parameter
    [param-default] Standardwert
   *[param-help] Hilfe
}
open-settings = Einstellungen
quit = Graphene beenden
quit-quick-terminal = Quick terminal beenden
restart-graphene = Graphene neu starten
toggle-help = Hilfe
show-shortcuts = Tastenkürzel
show-welcome = Willkommensseite
show-onboarding = Erste Schritte

## Settings window

settings-section = { $section ->
    [language] Sprache
    [font] Schrift
    [window] Fenster
    [scrollback] Verlauf
    [blocks] Blöcke
    [history] Blockverlauf
    [cursor] Cursor
    [effects] Effekte
    [selection] Auswahl
    [tabs] Tabs
    [presentation] Präsentation
    [theme] Design
    [keyboard] Tastatur
    [triggers] Trigger
    [notifications] Benachrichtigungen
    [quick-terminal] Quick terminal
    [help] Hilfe
    [snippets] Snippets
    [ssh] SSH
    [profiles] Profile
    [layouts] Layouts
    [links] Links
    [hints] Hints
    [secrets] Geheimnisse
   *[updates] Aktualisierungen
    [assistant] KI-Assistent
}
settings-sidebar-group = { $group ->
    [appearance] Darstellung
    [terminal] Terminal
    [automation] Tastatur und Automatisierung
    [sessions] Sitzungen
   *[application] Anwendung
}
settings-field = { $field ->
    [language] Sprache
    [font-family] Familie
    [font-size] Größe
    [font-line-height] Zeilenhöhe
    [font-letter-spacing] Zeichenabstand
    [font-ligatures] Ligaturen
    [font-features] OpenType-Funktionen
    [font-bold-family] Schrift für Fettdruck
    [font-bold-style] Stil für Fettdruck
    [font-italic-family] Schrift für Kursiv
    [font-italic-style] Stil für Kursiv
    [font-bold-italic-family] Schrift für Fett-Kursiv
    [font-bold-italic-style] Stil für Fett-Kursiv
    [startup-mode] Fenstergröße
    [window-startup] Beim Start
    [default-layout] Standardlayout
    [window-width] Breite
    [window-height] Höhe
    [padding] Innenabstand
    [background-opacity] Deckkraft des Hintergrunds
    [window-progress] Fortschritt der Programme anzeigen
    [on-close] Beim Schließen eines Fensters
    [remote-control] Fernsteuerung erlauben
    [scrollback-lines] Behaltene Zeilen
    [standard-marks] Blöcke aus Standardmarken
    [subshell-integration] Sub-Shells integrieren
    [history-enabled] Verlauf aufzeichnen
    [history-max-size-mb] Maximale Größe (MiB)
    [history-max-age-days] Maximales Alter (Tage)
    [blocks-show-duration] Dauer
    [blocks-show-exit-code] Exit-Code
    [blocks-show-start-time] Startzeit
    [blocks-rerun-button] Schaltfläche „Erneut ausführen“
    [blocks-copy-command-button] Schaltfläche „Befehl kopieren“
    [blocks-copy-output-button] Schaltfläche „Ausgabe kopieren“
    [blocks-menu-button] Menü-Schaltfläche
    [blocks-failure-dashes] Gestrichelter Balken
    [cursor-shape] Form
    [cursor-blinking] Blinken
    [effects-cursor] Cursor-Effekt
    [effects-window] Fenstereffekt
    [effects-window-scope] Bereich des Fenstereffekts
    [effects-animated] Eigene Shader animieren
    [effects-reduced-motion] Weniger Bewegung
    [keyboard-ime] Eingabemethode (IME)
    [keyboard-sequence-timeout] Zeit zwischen den Tasten einer Folge (ms)
    [keyboard-key-hints-delay] Verzögerung der Tastenhilfe (ms)
    [word-separators] Worttrennzeichen
    [program-write] Schreiben in die Zwischenablage durch Programme
    [confirm-paste] Mehrzeiliges Einfügen bestätigen
    [tab-position] Position
    [tab-icons] Programmsymbole
    [theme-follow] Dem Erscheinungsbild des Systems folgen
    [theme-name] Design
    [theme-light] Helles Design
    [theme-dark] Dunkles Design
    [theme-minimum-contrast] Mindestkontrast
    [updates-check] Nach Aktualisierungen suchen
    [updates-interval] Suchintervall
    [updates-whats-new] Neuerungen nach einem Update anzeigen
    [notifications-program] Benachrichtigungen von Programmen
    [notifications-command-finished] Benachrichtigen, wenn ein langer Befehl endet
    [notifications-command-threshold] Schwelle für lange Befehle (Sekunden)
    [notifications-bell] Bei der Terminalglocke benachrichtigen
    [notifications-burst-count] Benachrichtigungen in Folge vor der Begrenzung
    [notifications-per-second] Benachrichtigungen pro Sekunde danach (0: unbegrenzt)
    [quick-terminal-enabled] Quick terminal aktivieren
    [quick-terminal-hotkey] Globales Tastenkürzel
    [quick-terminal-edge] Bildschirmrand
    [quick-terminal-size] Größe (% des Bildschirms)
    [quick-terminal-screen] Bildschirm
    [quick-terminal-animation] Dauer des Einblendens (ms)
    [quick-terminal-hide-on-focus-loss] Bei Fokusverlust ausblenden
    [help-tips] Tipps und Erklärungen
    [presentation-text-size] Textgröße (%)
    [presentation-show-keys] Gedrückte Tasten anzeigen
    [presentation-mute-notifications] Benachrichtigungen stummschalten
    [presentation-mask-secrets] Geheimnisse verbergen
    [snippets-project] Snippets der Projekte laden
    [ssh-integration] Integration
    [default-profile] Standardprofil
    [file-paths] Anklickbare Dateipfade
   *[quick-terminal-autostart] Mit der Sitzung starten
    [ai-enabled] Assistenten einschalten
    [ai-provider] Standardanbieter
}
# Title of a group of fields in a section of the settings window.
settings-group = { $group ->
    [layout-list] Layouts
    [profile-list] Profile
    [rules] Regeln
    [built-in-triggers] Mitgelieferte Trigger
    [own-triggers] Ihre Trigger
    [startup] Start
    [appearance] Darstellung
    [effects] Effekte
    [closing] Schließen
    [remote-control] Fernsteuerung
    [clipboard] Zwischenablage
    [triggers] Auslöser
    [limits] Grenzen
    [display] Anzeige
    [hosts] Hosts
    [history-state] Zustand
    [font-faces] Fett und kursiv
    [font-fallback] Ersatzschriften
    [history-hosts] Aufgezeichnete SSH-Hosts
    [history-commands] Ausgeschlossene Befehle
    [history-directories] Ausgeschlossene Ordner
    [open-rules] Öffnungsregeln
    [hint-patterns] Eigene Muster
    [secret-rules] Erkennungsregeln
   *[behavior] Verhalten
    [providers] Anbieter
    [failed-blocks] Fehlgeschlagene Blöcke
}
# Zeile unter jedem Feld des Einstellungsfensters: seine Wirkung und sein Standardwert.
# $default: Standardwert eines Zahlenfelds, im Format der Sprache.
settings-field-hint = { $field ->
    [language] Sprache der Menüs, der Palette und der Einstellungen. Standard: die des Systems.
    [font-family] Schrift des Terminaltexts. Standard: die Monospace-Schrift des Systems.
    [font-size] Größe des Terminaltexts, in Punkt. Standard: { $default }.
    [font-line-height] Höhe einer Zeile als Vielfaches der Schriftgröße, von 1 bis 2. Standard: { $default }.
    [font-letter-spacing] Pixel, die zwischen Zeichen hinzugefügt oder bei negativem Wert entfernt werden, von -2 bis 10. Standard: { $default }.
    [font-ligatures] Zeichnet -> oder === als ein Symbol, bei Schriften mit Ligaturen. Standard: an.
    [font-features] OpenType-Features der Schrift, etwa zero oder ss01. Standard: keine.
    [font-bold-family] Schrift des fetten Texts. Standard: die Terminalschrift.
    [font-bold-style] Stärke und Neigung des fetten Texts. Standard: Bold.
    [font-italic-family] Schrift des kursiven Texts. Standard: die Terminalschrift.
    [font-italic-style] Stärke und Neigung des kursiven Texts. Standard: Italic.
    [font-bold-italic-family] Schrift des fett-kursiven Texts. Standard: die Terminalschrift.
    [font-bold-italic-style] Stärke und Neigung des fett-kursiven Texts. Standard: Bold Italic.
    [startup-mode] Größe eines neuen Fensters. Standard: konfigurierte Größe.
    [window-startup] Was Graphene beim Start öffnet. Standard: leeres Fenster.
    [default-layout] Layout, das beim Start geöffnet wird, wenn Fenster › Beim Start ein Layout verlangt. Standard: keines.
    [window-width] Breite eines neuen Fensters, in Pixeln. Standard: { $default }.
    [window-height] Höhe eines neuen Fensters, in Pixeln. Standard: { $default }.
    [padding] Abstand um den Text, in Pixeln. Standard: { $default }.
    [background-opacity] Von 0 (durchsichtig) bis 1 (deckend). Standard: { $default }.
    [window-progress] Fortschritt in Tabs und Taskleiste. Standard: an.
    [on-close] Was das Schließen eines Fensters mit noch laufenden Programmen macht. Standard: fragen.
    [remote-control] Der Befehl graphene ctl kann Fenster, Tabs und Bereiche auflisten. Standard: an.
    [scrollback-lines] Verlaufszeilen, die jeder Bereich behält. Standard: { $default }.
    [standard-marks] Shells ohne die Integration, auch in einer integrierten (kubectl exec), trennen Blöcke mit ihren OSC-133-Marken und teilen ihr Verzeichnis mit OSC 7 mit. Standard: an.
    [subshell-integration] Eine in einer Shell von Graphene getippte oder mit sudo, su, docker oder podman geöffnete bash, zsh oder fish behält vollständige Befehlsblöcke, Verlauf und Verzeichnis. Standard: an.
    [history-enabled] Befehle und Ausgaben, auf diesem Rechner verschlüsselt, erkannte Geheimnisse verdeckt. Standard: aus.
    [history-max-size-mb] Darüber werden die ältesten Blöcke entfernt. Standard: { $default }.
    [history-max-age-days] Ältere Blöcke werden entfernt. Standard: { $default }.
    [blocks-show-duration] Laufzeit in der Kopfzeile des Blocks, ab 1 s. Standard: an.
    [blocks-show-exit-code] Exit-Code eines fehlgeschlagenen Befehls in der Kopfzeile. Standard: an.
    [blocks-show-start-time] Start des Befehls, mit Datum, wenn nicht heute. Standard: an.
    [blocks-rerun-button] Führt den Befehl des Blocks unter dem Zeiger erneut aus. Standard: an.
    [blocks-copy-command-button] Kopiert den Befehl des Blocks unter dem Zeiger. Standard: an.
    [blocks-copy-output-button] Kopiert die Ausgabe des Blocks unter dem Zeiger. Standard: an.
    [blocks-menu-button] Öffnet das Menü des Blocks unter dem Zeiger. Standard: an.
    [blocks-failure-dashes] Strichelt den Statusbalken eines fehlgeschlagenen Befehls. Standard: an.
    [cursor-shape] Form des Cursors; Programme können sie ändern. Standard: Block.
    [cursor-blinking] Lässt den Cursor blinken; Programme können das ändern. Standard: aus.
    [effects-cursor] Animiert den Textcursor. Standard: aus.
    [effects-window] Ändert das Aussehen des Fensters. Standard: aus.
    [effects-window-scope] Teil des Fensters, den der Effekt abdeckt. Standard: Terminaltext.
    [effects-animated] Zeichnet eigene Shader fortlaufend neu. Standard: aus.
    [effects-reduced-motion] Schaltet alle Animationen aus. Standard: aus.
    [keyboard-ime] Tippt über die Eingabemethode des Systems: CJK-Text, Emoji. Standard: an.
    [keyboard-sequence-timeout] Zeit für die nächste Taste einer Folge; 0 wartet unbegrenzt. Standard: { $default }.
    [keyboard-key-hints-delay] Wartezeit, bevor die nächsten Tasten einer Folge oder eines Modus aufgelistet werden. Standard: { $default }.
    [word-separators] Zeichen, die bei einem Doppelklick ein Wort beenden.
    [program-write] Was ein Programm, das Text kopiert, aus dem aktiven Bereich des Fensters mit dem Fokus tun darf. Standard: erlauben.
    [confirm-paste] Fragt nach, bevor mehrere Zeilen in ein Programm eingefügt werden, das jede sofort ausführen würde. Standard: an.
    [tab-position] Fensterrand, an dem die Tableiste liegt. Standard: oben.
    [tab-icons] Zeigt auf jedem Tab ein Symbol für das Programm seines aktiven Bereichs. Ein für einen Tab gewähltes Symbol wird immer angezeigt. Standard: an.
    [theme-follow] Wechselt mit dem System zwischen einem hellen und einem dunklen Theme. Standard: aus.
    [theme-name] Theme des Terminals und der Oberfläche. Standard: Graphene Night.
    [theme-light] Theme, wenn das System im hellen Modus ist.
    [theme-dark] Theme, wenn das System im dunklen Modus ist.
    [theme-minimum-contrast] Korrigiert Terminaltext, der auf seinem Hintergrund kaum lesbar ist. Standard: aus.
    [updates-check] Sucht auf GitHub nach einer neuen Version; aus, kein Netzwerkzugriff. Standard: an.
    [updates-interval] Zeit zwischen zwei Prüfungen. Standard: automatisch, alle 24 Stunden.
    [updates-whats-new] Zeigt nach einem Update die Änderungen, offline. Standard: an.
    [notifications-program] Zeigt die Benachrichtigungen, die Programme senden. Standard: an.
    [notifications-command-finished] Meldet, wenn ein langer Befehl endet. Standard: an.
    [notifications-command-threshold] Kürzere Befehle melden nichts. Standard: { $default }.
    [notifications-bell] Macht aus der Terminalglocke eine Benachrichtigung. Standard: aus.
    [notifications-burst-count] Benachrichtigungen, die ein Bereich auf einmal senden kann. Standard: { $default }.
    [notifications-per-second] Takt der Benachrichtigungen über diese Zahl hinaus. Standard: { $default }.
    [quick-terminal-enabled] Erlaubt Graphene, das Quick terminal zu starten. Standard: aus.
    [quick-terminal-hotkey] Zeigt oder verbirgt das Quick terminal aus jeder Anwendung. Unter Wayland fragt die Desktopumgebung nach Bestätigung und kann eine andere Taste verwenden. Standard: keines.
    [quick-terminal-edge] Bildschirmrand, von dem es hereingleitet. Standard: oben.
    [quick-terminal-size] Seine Höhe, oder seine Breite von einem Seitenrand. Standard: { $default }.
    [quick-terminal-screen] Bildschirm, auf dem es erscheint. Standard: der Bildschirm unter dem Mauszeiger.
    [quick-terminal-animation] Dauer des Gleitens; 0 für keines. Standard: { $default }.
    [quick-terminal-hide-on-focus-loss] Verbirgt es, wenn ein anderes Fenster den Fokus nimmt. Standard: an.
    [help-tips] Gelegentliche Tipps und Erklärungen zu fehlgeschlagenen Befehlen. Standard: ein.
    [presentation-text-size] Text der Bereiche im Präsentationsmodus; 100 behält die Größe. Standard: { $default }.
    [presentation-show-keys] Kürzel und Sondertasten im Präsentationsmodus, nie der getippte Text. Standard: an.
    [presentation-mute-notifications] Keine Desktop-Benachrichtigung und kein Abzeichen im Präsentationsmodus. Standard: an.
    [presentation-mask-secrets] Erkannte Geheimnisse werden im Präsentationsmodus als Punkte dargestellt. Die Erkennung findet nicht jedes Geheimnis. Standard: an.
    [snippets-project] Liest .graphene/snippets hier und darüber. Standard: an.
    [ssh-integration] Befehlsblöcke auf den per ssh erreichten Hosts. Standard: im Cache.
    [default-profile] Profil der Bereiche, die ohne Profil geöffnet werden, aus dem Ordner profiles. Standard: keines.
    [file-paths] Pfade vorhandener Dateien in der Ausgabe öffnen sich in Ihrem Editor, in der richtigen Zeile. Standardmäßig an.
   *[quick-terminal-autostart] Startet es verborgen bei der Anmeldung. Standard: aus.
    [ai-enabled] Ein Modell einen Befehl erklären, berichtigen oder vorschlagen lassen. Standard: aus.
    [ai-provider] Anbieter, mit dem ein Gespräch beginnt. Standard: der erste.
}
choice-effect = { $effect ->
   *[off] Aus
    [glide] Gleiten
    [fade] Überblenden
    [crt] Röhrenbildschirm
}
choice-window-scope = { $scope ->
   *[terminal] Terminaltext
    [interface] Auch Bereiche und Leisten
    [window] Ganzes Fenster
}
effect-file = Datei…
not-a-shader-file = Gib den Pfad einer .wgsl-Datei ein
effects-guide = Effekte und eigene Shader im Handbuch
system-monospace = Monospace-Schrift des Systems
no-profile = Keines
no-layout = Keines
active-screen = Bildschirm unter dem Mauszeiger
primary-screen = Hauptbildschirm
unknown-keys = Unbekannte Schlüssel
key-at-line = { $key } (Zeile { $line })
fix-file-by-hand = Die Datei kann nicht gelesen werden: Korrigieren Sie sie von Hand. Bis dahin bleiben die Einstellungen deaktiviert.
quick-terminal-unavailable-on-wayland = Das Quick terminal benötigt unter Wayland XWayland, und keines ist verfügbar
quick-terminal-disabled = Aktivieren Sie es, um die Einstellungen unten zu ändern. Wirkt beim nächsten Start von Graphene.
cannot-save = Die Änderung kann nicht gespeichert werden: { $error }
not-a-number = Geben Sie eine Zahl ein
not-a-whole-number = Geben Sie eine ganze Zahl ein
at-least = Muss mindestens { $min } sein
at-most = Darf höchstens { $max } sein

## Keyboard shortcuts

add-shortcut = Hinzufügen
add-shortcut-hint = Tastenkürzel hinzufügen
change-shortcut = Ändern
remove-shortcut = Dieses Tastenkürzel entfernen
no-shortcut = Kein Tastenkürzel
# $value: the default value of the setting, as its control shows it.
reset-to-default = Auf Standard zurücksetzen ({ $value })
modified-only = Nur geänderte
no-modified-settings = Keine Einstellung weicht von ihrem Standardwert ab.
no-modified-shown = In diesem Abschnitt gibt es keine geänderte Einstellung anzuzeigen.
reset-section = Abschnitt zurücksetzen…
# $names: the names of the modified settings of the section, separated by commas.
confirm-reset-section = Diese Einstellungen auf Standard zurücksetzen: { $names }?
reset-section-confirm = Zurücksetzen
default-on = ein
default-off = aus
default-empty = leer
press-shortcut = Drücken Sie ein Tastenkürzel · Esc zum Abbrechen
press-keys = Drücken Sie die Tasten · Eingabe zum Bestätigen · Esc zum Abbrechen
already-used-by = { $shortcut }: Bereits verwendet von { $action }
# $shortcut: the captured keys, $other: the sequence they overlap with.
sequence-conflict = { $shortcut } steht in Konflikt mit { $other }: Ein Tastenkürzel kann nicht zugleich eine Sequenz beginnen
replace = Ersetzen
filter-actions = Aktionen filtern
no-action-matches = Keine Aktion passt
search-shortcut = Tastenkürzel suchen
no-action-for-shortcut = Keine Aktion verwendet dieses Tastenkürzel
action-group = { $group ->
    [tabs] Tabs
    [panes] Bereiche
    [clipboard] Zwischenablage
    [blocks] Blöcke
    [scroll] Scrollen und Suche
    [font] Schrift
   *[application] Anwendung
}
action-group-count = { action-group } ({ $count })
settings-shortcuts-title = Tastenkürzel
unfold-all = Alle ausklappen
fold-all = Alle einklappen

## Theme editor

theme-editor = Design-Editor
theme-editor-intro = Ändern Sie die Farben Ihrer eigenen Designs. Integrierte Designs können nicht geändert werden: Duplizieren Sie eines, um eine bearbeitbare Kopie zu erhalten.
theme-colors-hint = Klicken Sie auf ein Farbfeld, um eine Farbe zu wählen, oder geben Sie ihren #rrggbb-Code ein oder fügen Sie ihn ein. Jede Änderung wird sofort in der Design-Datei gespeichert.
invalid-hex-color = Geben Sie eine Farbe im Format #rrggbb ein
open-themes-folder = Design-Ordner öffnen
import-theme = Design importieren…
theme-import = Design-Import
theme-import-intro = Verwenden Sie eine Design-Datei von iTerm2, Kitty, Alacritty oder Ghostty. Ihre Farben erscheinen unten im Design-Editor, und bis zum Speichern wird nichts geschrieben.
theme-import-preview = Noch nicht gespeichert: Das Terminal zeigt die Farben dieses importierten Designs, bis Sie speichern oder abbrechen.
theme-import-name = Name des Designs
theme-import-save = Speichern
theme-import-colors-hint = Klicken Sie auf ein Farbfeld, um eine Farbe zu wählen, oder geben Sie ihren #rrggbb-Code ein oder fügen Sie ihn ein. Bis zum Speichern wird nichts geschrieben.
theme-import-taken = Sie haben bereits ein Design namens { $name }. Ersetzen Sie es oder geben Sie einen anderen Namen ein.
theme-import-built-in = { $name } ist ein integriertes Design: Geben Sie einen anderen Namen ein.
theme-import-replace = Ersetzen
theme-import-read-error = Die Datei kann nicht gelesen werden: { $error }
theme-import-too-large = Diese Datei ist größer als 1 MiB: Sie ist kein Design.
theme-import-syntax-error = Diese Datei ist kein gültiges Design: { $error }
theme-import-no-colors = Diese Datei hat weder eine Hintergrund- noch eine Textfarbe: Graphene kann sie nicht als Design importieren.
theme-import-unsupported-color = { $key }: Die Farbe { $value } wird nicht unterstützt und wurde ausgelassen.
theme-import-include = Die eingebundene Datei { $file } wird nicht gelesen.
theme-import-more-warnings = { $count ->
    [one] { $count } weiterer Eintrag wurde ausgelassen.
   *[other] { $count } weitere Einträge wurden ausgelassen.
}
edited-theme = Zu bearbeitendes Design
duplicate = Duplizieren
rename = Umbenennen
delete = Löschen
new-theme-name = Neuer Name
confirm = Bestätigen
confirm-delete-theme = Das Design { $name } löschen? Seine Datei wird entfernt.
built-in-theme = Dieses integrierte Design kann nicht geändert werden. Klicken Sie auf Duplizieren, um eine bearbeitbare Kopie zu erstellen.
keep-text-color = Textfarbe beibehalten
theme-color-group = { $group ->
    [terminal] Terminalfarben
    [normal] Normale ANSI-Farben
    [bright] Helle ANSI-Farben
   *[interface] Oberflächenfarben
}
theme-color = { $key ->
    [foreground] Text
    [background] Hintergrund
    [cursor] Cursor
    [cursor-text] Text unter dem Cursor
    [selection-background] Hintergrund der Auswahl
    [selection-foreground] Ausgewählter Text
    [normal-black] Normales Schwarz
    [normal-red] Normales Rot
    [normal-green] Normales Grün
    [normal-yellow] Normales Gelb
    [normal-blue] Normales Blau
    [normal-magenta] Normales Magenta
    [normal-cyan] Normales Cyan
    [normal-white] Normales Weiß
    [bright-black] Helles Schwarz
    [bright-red] Helles Rot
    [bright-green] Helles Grün
    [bright-yellow] Helles Gelb
    [bright-blue] Helles Blau
    [bright-magenta] Helles Magenta
    [bright-cyan] Helles Cyan
    [bright-white] Helles Weiß
    [tab-bar-background] Hintergrund der Tableiste
    [tab-active-background] Hintergrund des aktiven Tabs
    [tab-active-text] Text des aktiven Tabs
    [tab-inactive-text] Text der inaktiven Tabs
    [pane-border] Rahmen der Bereiche
    [pane-broadcast] Titelleiste der Bereiche mit gesendeter Eingabe
    [palette-background] Hintergrund der Befehlspalette
    [palette-text] Text der Befehlspalette
    [palette-match] Treffer in der Befehlspalette
    [palette-selection-background] Auswahl in der Befehlspalette
    [banner-background] Hintergrund des Banners
    [banner-text] Text des Banners
    [search-match-background] Suchtreffer
    [hint-label-foreground] Text der Hinweismarken
    [hint-label-background] Hintergrund der Hinweismarken
    [hint-target-background] Hintergrund der Hinweisziele
    [hint-checked-background] Hintergrund markierter Ziele
   *[search-current-background] Aktueller Suchtreffer
}
theme-name-error = { $error ->
    [empty] Geben Sie einen Namen ein
    [invalid] Ein Name darf weder / noch \ enthalten noch mit einem Punkt beginnen
   *[taken] Ein Design mit diesem Namen existiert bereits
}

## Help panel

help-back = Zurück
help-forward = Vorwärts
help-online = Diese Seite online öffnen
help-search = Im Handbuch suchen
help-no-results = Keine Ergebnisse
help-learn-more = Mehr erfahren
help-light-theme = Zum hellen Design wechseln
help-dark-theme = Zum dunklen Design wechseln
help-clear-search = Suche löschen
# $count: sections the search found, at least 1.
help-results = { $count ->
    [one] 1 Ergebnis
   *[other] { $count } Ergebnisse
}
help-shortcuts-intro = Alle Tastenkürzel, wie sie gerade eingestellt sind, mit Ihren Änderungen.
help-filter-shortcuts = Nach Name oder Taste filtern
help-edit-shortcuts = Bearbeiten
help-no-shortcut = Kein Tastenkürzel
help-or = oder
help-shortcuts-guide = Tastenkürzel im Handbuch
# $group: a group of the cheat sheet whose keys cannot be changed.
help-sheet-group = { $group ->
    [prompt] Am Prompt
   *[palette] In der Befehlspalette
}
# $key: keys of the prompt or of the command palette, in the cheat sheet.
help-sheet-key = { $key ->
    [word] Anfang des vorherigen / nächsten Worts
    [delete-word] Das Wort vor / nach dem Cursor löschen
    [line] Anfang / Ende der Zeile
    [buffer] Anfang / Ende eines mehrzeiligen Befehls
    [select-char] Die Auswahl um ein Zeichen erweitern
    [select-line] Die Auswahl um eine Zeile erweitern
    [select-to-line] Die Auswahl bis zum Anfang / Ende der Zeile erweitern
    [select-word] Die Auswahl bis zum Anfang / Ende eines Worts erweitern
    [select-all] Die ganze Befehlszeile auswählen
    [new-line] Neue Zeile, ohne den Befehl auszuführen
    [palette-choose] Einen Eintrag auswählen
    [palette-run] Den Eintrag ausführen
    [palette-split-host] Den SSH-Host rechts / darunter öffnen
    [palette-help] Die Hilfe des Eintrags öffnen
   *[palette-close] Die Palette schließen
}

## Command palette

palette-placeholder = Befehl, Tab oder Bereich eingeben
# Titel der Gruppen der Befehlspalette, neben denen der Aktionen (action-group).
palette-recent = Zuletzt verwendet
palette-snippets = Snippets
palette-launch = Profile und Layouts
palette-modes = Modi
palette-bookmarks = Lesezeichen
palette-hosts = SSH-Hosts
# $host: a host name of the SSH configuration, or a destination such as user@server.
connect-host = Mit { $host } verbinden
# Foot of the command palette, after the keys opening the selected SSH host.
palette-host-tab = Neuer Tab
palette-host-right = Rechts
palette-host-down = Darunter
secret-answer = Die Antwort auf die endgültige Frage
secret-author = marmotz auf GitHub
secret-graphene = Graphene
tab-entry = Tab { $tab }: { $title }
pane-entry = Tab { $tab } > Bereich { $pane }: { $title }
action-description = { $action ->
    [new-window] Öffnet ein weiteres Fenster im Ordner des aktiven Bereichs.
    [toggle-fullscreen] Lässt das Fenster den Bildschirm füllen oder gibt ihm seine Größe zurück.
    [toggle-presentation-mode] Vergrößert den Text der Bereiche, um das Fenster zu zeigen, oder stellt ihn wieder her.
    [reopen-closed] Öffnet den zuletzt geschlossenen Tab oder Bereich wieder, mit neuen Shells.
    [new-tab] Öffnet einen Tab nach dem letzten, mit einer neuen Shell.
    [close-tab] Schließt den Tab und seine Bereiche, mit Rückfrage, wenn ein Programm läuft.
    [rename-tab] Gibt dem Tab einen eigenen Namen statt seines Titels.
    [tab-color-red] Tönt den Tab mit dem Rot des Designs.
    [tab-color-green] Tönt den Tab mit dem Grün des Designs.
    [tab-color-yellow] Tönt den Tab mit dem Gelb des Designs.
    [tab-color-blue] Tönt den Tab mit dem Blau des Designs.
    [tab-color-magenta] Tönt den Tab mit dem Magenta des Designs.
    [tab-color-cyan] Tönt den Tab mit dem Cyan des Designs.
    [tab-color-custom] Tönt den Tab mit einer als #rrggbb eingegebenen Farbe.
    [tab-color-default] Gibt dem Tab sein Standardaussehen zurück.
    [tab-icon-shell] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Terminal.
    [tab-icon-editor] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Bleistift.
    [tab-icon-ssh] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Globus.
    [tab-icon-docker] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Container.
    [tab-icon-kubernetes] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Würfel.
    [tab-icon-git] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Zweig.
    [tab-icon-python] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: Python.
    [tab-icon-rust] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: Rust.
    [tab-icon-javascript] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: JavaScript.
    [tab-icon-java] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: eine Kaffeetasse.
    [tab-icon-database] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: eine Datenbank.
    [tab-icon-build] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Hammer.
    [tab-icon-packages] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Paket.
    [tab-icon-files] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Ordner.
    [tab-icon-pager] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Buch.
    [tab-icon-monitor] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: eine Messanzeige.
    [tab-icon-network] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Funksignal.
    [tab-icon-assistant] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Roboter.
    [tab-icon-program] Zeigt auf dem Tab immer dieses Symbol, was auch läuft: ein Zahnrad.
    [tab-icon-automatic] Folgt wieder dem Programm des aktiven Bereichs.
    [new-tab-group] Legt den Tab in eine neue Gruppe mit dem eingegebenen Namen.
    [remove-tab-from-group] Nimmt den Tab aus seiner Gruppe.
    [rename-tab-group] Benennt die Gruppe des Tabs um.
    [collapse-tab-group] Verbirgt die Tabs der Gruppe hinter ihrem Etikett.
    [ungroup-tabs] Löst die Gruppe auf; ihre Tabs bleiben.
    [tab-group-color-red] Gibt der Gruppe das Rot des Themes.
    [tab-group-color-green] Gibt der Gruppe das Grün des Themes.
    [tab-group-color-yellow] Gibt der Gruppe das Gelb des Themes.
    [tab-group-color-blue] Gibt der Gruppe das Blau des Themes.
    [tab-group-color-magenta] Gibt der Gruppe das Magenta des Themes.
    [tab-group-color-cyan] Gibt der Gruppe das Cyan des Themes.
    [tab-group-color-custom] Gibt der Gruppe den eingegebenen Wert #rrggbb.
    [close-pane] Schließt den Bereich, mit Rückfrage, wenn ein Programm läuft.
    [split-right] Teilt den Bereich in zwei, der neue rechts.
    [split-down] Teilt den Bereich in zwei, der neue darunter.
    [next-tab] Zeigt den nächsten Tab der Tableiste.
    [previous-tab] Zeigt den vorherigen Tab der Tableiste.
    [next-pane] Gibt die Tastatur an den nächsten Bereich des Tabs.
    [previous-pane] Gibt die Tastatur an den vorherigen Bereich des Tabs.
    [focus-pane-left] Gibt die Tastatur an den linken Bereich.
    [focus-pane-right] Gibt die Tastatur an den rechten Bereich.
    [focus-pane-up] Gibt die Tastatur an den oberen Bereich.
    [focus-pane-down] Gibt die Tastatur an den unteren Bereich.
    [resize-pane-left] Verschiebt den Rand des Bereichs nach links.
    [resize-pane-right] Verschiebt den Rand des Bereichs nach rechts.
    [resize-pane-up] Verschiebt den Rand des Bereichs nach oben.
    [resize-pane-down] Verschiebt den Rand des Bereichs nach unten.
    [toggle-zoom] Zeigt den Bereich über den ganzen Tab, oder stellt ihn wieder her.
    [toggle-broadcast-all] Sendet Ihre Eingabe an alle Bereiche des Tabs, oder hört damit auf.
    [toggle-pane-private] Hält die Befehle des Bereichs aus dem Blockverlauf heraus, oder hört damit auf.
    [toggle-tab-private] Hält die Befehle aller Bereiche des Tabs aus dem Blockverlauf heraus, oder hört damit auf.
    [equalise-panes] Gibt allen Bereichen des Tabs dieselbe Größe.
    [detach-pane] Verschiebt den Bereich in einen eigenen Tab.
    [copy] Kopiert die Auswahl, oder den ausgewählten Block, in die Zwischenablage.
    [paste] Fügt den Text der Zwischenablage in den Bereich ein.
    [copy-command] Kopiert den Befehl des ausgewählten Blocks, oder des letzten.
    [copy-output] Kopiert die Ausgabe des ausgewählten Blocks, oder des letzten.
    [export-block] Öffnet ein Fenster, um die ausgewählten Blöcke oder den letzten als Markdown, HTML, ANSI-Text oder Bild zu kopieren.
    [compare-blocks] Zeigt in einem eigenen Tab, worin sich die Ausgaben der beiden ausgewählten Blöcke unterscheiden.
    [compare-previous] Zeigt, was sich im ausgewählten (oder letzten) Block seit der vorherigen Ausführung desselben Befehls geändert hat, aus dem Blockverlauf, wenn der Bereich keine hat.
    [mark-for-compare] Markiert den ausgewählten (oder letzten) Block, um einen anderen damit zu vergleichen.
    [compare-with-marked] Zeigt, worin sich der markierte und der ausgewählte (oder letzte) Block unterscheiden.
    [previous-block] Wählt den Befehlsblock darüber aus.
    [next-block] Wählt den Befehlsblock darunter aus.
    [select-all-blocks] Wählt alle beendeten Blöcke und den laufenden Befehl aus.
    [clear-block-selection] Hebt die Auswahl der ausgewählten Blöcke auf.
    [toggle-fold] Klappt die Ausgabe des ausgewählten (oder letzten) Blocks ein oder aus.
    [toggle-fold-all] Klappt alle beendeten Blöcke ein, oder alle aus.
    [toggle-structured-view] Zeigt die Ausgabe des ausgewählten (oder letzten) Blocks als Baum oder Tabelle an oder kehrt zum Text zurück.
    [toggle-filter] Filtert die Ausgabe des ausgewählten (oder letzten) Blocks mit Text- oder Regex-Schritten oder kehrt zum Text zurück.
    [watch-block] Führt den Befehl eines Blocks bei jeder Dateiänderung erneut aus.
    [stop-watch] Beendet die erneute Ausführung eines Blocks bei Dateiänderungen.
    [rerun-block] Führt den Befehl des ausgewählten oder letzten Blocks erneut aus.
    [ssh-reconnect] Führt den ssh-Befehl der letzten fehlgeschlagenen oder abgebrochenen Verbindung erneut aus.
    [toggle-bookmark] Markiert den ausgewählten (oder letzten) Block oder entfernt sein Lesezeichen. Markierte Blöcke bleiben, wenn der Verlauf voll ist.
    [name-bookmark] Benennt das Lesezeichen des ausgewählten (oder letzten) Blocks und setzt es bei Bedarf.
    [previous-bookmark] Wählt den markierten Block darüber aus.
    [next-bookmark] Wählt den markierten Block darunter aus.
    [list-bookmarks] Listet die markierten Blöcke des Bereichs auf, um zu einem zu springen.
    [open-search] Sucht einen Text im Verlauf des Bereichs.
    [open-history] Findet frühere Befehle und ihre Ausgabe im Blockverlauf.
    [hints] Beschriftet URLs, Kennungen und Zahlen auf dem Bildschirm, um sie zu kopieren, zu öffnen oder einzufügen.
    [copy-mode] Bewegt mit der Tastatur einen Cursor durch den Verlauf.
    [copy-left] Kopiermodus: bewegt den Cursor ein Zeichen nach links.
    [copy-right] Kopiermodus: bewegt den Cursor ein Zeichen nach rechts.
    [copy-up] Kopiermodus: bewegt den Cursor eine Zeile nach oben.
    [copy-down] Kopiermodus: bewegt den Cursor eine Zeile nach unten.
    [copy-word-next] Kopiermodus: bewegt den Cursor zum nächsten Wort.
    [copy-word-previous] Kopiermodus: bewegt den Cursor zum vorigen Wort.
    [copy-word-end] Kopiermodus: bewegt den Cursor ans Wortende.
    [copy-line-start] Kopiermodus: bewegt den Cursor an den Zeilenanfang.
    [copy-line-end] Kopiermodus: bewegt den Cursor ans Zeilenende.
    [copy-first-non-blank] Kopiermodus: bewegt den Cursor zum ersten Zeichen der Zeile.
    [copy-page-up] Kopiermodus: bewegt den Cursor in seinem Block eine Seite nach oben.
    [copy-page-down] Kopiermodus: bewegt den Cursor in seinem Block eine Seite nach unten.
    [copy-block-start] Kopiermodus: bewegt den Cursor an den Anfang seines Blocks.
    [copy-block-end] Kopiermodus: bewegt den Cursor ans Ende seines Blocks.
    [copy-select] Kopiermodus: beginnt oder verwirft eine Auswahl von Zeichen.
    [copy-select-lines] Kopiermodus: beginnt oder verwirft eine Auswahl ganzer Zeilen.
    [copy-select-block] Kopiermodus: beginnt oder verwirft eine Rechteckauswahl.
    [copy-extend-left] Kopiermodus: wählt beim Bewegen um ein Zeichen nach links aus.
    [copy-extend-right] Kopiermodus: wählt beim Bewegen um ein Zeichen nach rechts aus.
    [copy-extend-up] Kopiermodus: wählt beim Bewegen um eine Zeile nach oben aus.
    [copy-extend-down] Kopiermodus: wählt beim Bewegen um eine Zeile nach unten aus.
    [create-trigger] Erstellt aus dem ausgewählten Text einen Trigger mit dessen erster Zeile als Muster.
    [scroll-page-up] Blättert eine Seite nach oben, im ausgewählten Block oder im Verlauf.
    [scroll-page-down] Blättert eine Seite nach unten, im ausgewählten Block oder im Verlauf.
    [scroll-line-up] Blättert eine Zeile nach oben, im gewählten Block oder im Verlauf.
    [scroll-line-down] Blättert eine Zeile nach unten, im gewählten Block oder im Verlauf.
    [move-tab-left] Verschiebt den aktiven Tab um eine Stelle nach links.
    [move-tab-right] Verschiebt den aktiven Tab um eine Stelle nach rechts.
    [move-tab-to-new-window] Verschiebt den aktiven Tab in ein eigenes Fenster, seine Programme laufen weiter.
    [move-tab-to-window] Verschiebt den aktiven Tab in ein anderes Fenster, seine Programme laufen weiter.
    [scroll-to-top] Springt an den Anfang des Verlaufs.
    [scroll-to-bottom] Springt zurück ans Ende des Verlaufs, zur Eingabeaufforderung.
    [font-size-increase] Vergrößert den Text des Bereichs.
    [font-size-decrease] Verkleinert den Text des Bereichs.
    [font-size-reset] Setzt den Bereich auf die eingestellte Schriftgröße zurück.
    [font-size-reset-all] Setzt alle Bereiche auf die eingestellte Schriftgröße zurück.
    [open-settings] Stellt Graphene in einem eigenen Fenster ein, ohne eine Datei zu bearbeiten.
    [toggle-help] Öffnet das Handbuch neben dem Terminal, oder schließt es.
    [toggle-assistant] Öffnet den Assistenten neben dem Terminal oder schließt ihn.
    [assistant-explain] Lässt den Assistenten die Auswahl oder den ausgewählten bzw. letzten Befehl erklären.
    [assistant-fix] Lässt den Assistenten den fehlgeschlagenen Befehl korrigieren, den ausgewählten oder letzten.
    [assistant-suggest] Fragt den Assistenten nach einem Befehl zu Ihrer Beschreibung.
    [show-shortcuts] Listet alle Tastenkürzel nach Gruppen, wie sie eingestellt sind.
    [show-welcome] Öffnet die Hilfe auf der Willkommensseite: die wichtigsten Funktionen auf einen Blick.
    [show-onboarding] Öffnet das Fenster „Erste Schritte“, das beim ersten Start erscheint.
    [changelog] Öffnet die Hilfe auf dem Versionsprotokoll: was jede Version geändert hat, von der neuesten bis zur ersten.
    [quit] Schließt das Fenster, mit Rückfrage, wenn ein Programm läuft.
    [restart] Startet Graphene mit der installierten Version neu und behält die Programme der Fenster.
   *[quit-quick-terminal] Beendet das Quick terminal, statt es auszublenden.
}
palette-help = Hilfe
mode-resize = Größe ändern
mode-panes = Bereiche
mode-tabs = Tabs
mode-scroll = Blättern
mode-copy = Kopieren
switch-to-mode = Modus: { $name }
enter-mode = In den Modus { $name } wechseln
exit-mode = Modus verlassen
modes-title = Modi
modes-hint = Einzelne Tasten, die bis Escape die Tastenkürzel ersetzen.
new-mode = Neuer Modus
mode-shortcut = Tastenkürzel zum Aktivieren dieses Modus
mode-name = Name
mode-name-error = { $error ->
    [empty] Geben Sie einen Namen ein
    [invalid] Nur Buchstaben ohne Akzente, Ziffern und „_“
   *[taken] Ein Modus mit diesem Namen existiert bereits
}
leave-after = Danach verlassen
add-mode-key = Taste hinzufügen für…
# $name: the name of the mode.
confirm-delete-mode = Den Modus „{ $name }“ löschen? Die Tasten, die ihn aktivieren, werden ebenfalls entfernt.
restore = Wiederherstellen
# Kontextbezogene Tipps: die Marke über dem Titel, Titel und Text jedes Tipps.
tip-badge = Tipp
tip-title = { $tip ->
    [create-split] Zwei Programme nebeneinander
    [split] Bereiche anordnen
    [long] Jeder Befehl ist ein Block
    [tabs] Direkt zu einem Tab
    [search] Suchen statt scrollen
    [hints] Hinweismodus
   *[palette] Alle Aktionen an einem Ort
}
tip-text = { $tip ->
    [create-split] Teile den Bereich, um neben dieser Shell eine weitere zu starten. Ziehe die Trennlinie zwischen ihnen, um den Platz aufzuteilen.
    [split] Ziehe einen Bereich an seiner Titelleiste an eine andere Stelle im Fenster oder auf einen Tab. Maximiere einen kurz auf den ganzen Tab oder tippe in alle zugleich.
    [long] Seine Ausgabe bleibt für sich: springe von Block zu Block, klappe eine lange Ausgabe weg oder kopiere nur, was der Befehl ausgegeben hat.
    [tabs] Die ersten neun Tabs haben jeweils ein eigenes Tastenkürzel. Die Befehlspalette findet einen Tab oder Bereich auch über seinen Namen.
    [search] Die Suche findet jeden Text im Verlauf des Bereichs, hebt jeden Treffer hervor und führt dich von einem zum nächsten.
    [hints] Jede Adresse, jeder Pfad, jede Kennung oder Zahl auf dem Bildschirm hat einen Buchstaben. Tippe ihn und wähle: c kopieren, o öffnen, i einfügen. Die Leertaste markiert mehrere. Esc beendet. Dieser Hinweis erscheint nur einmal.
   *[palette] Die Befehlspalette listet jede Aktion mit ihrem Tastenkürzel: Tippe ein paar Buchstaben, um eine zu finden und auszuführen.
}
# Vor den Tasten der Befehlspalette, für eine Aktion ohne eigenes Tastenkürzel.
tip-via-palette = Palette

## Hinweis unten rechts in den Bereichen
presentation-started = Der Präsentationsmodus ist eingeschaltet.
presentation-started-masked = Der Präsentationsmodus ist eingeschaltet. Geheimnisse werden verborgen, aber die Erkennung findet nicht jedes.
paste-cleaned = Steuerzeichen wurden aus dem eingefügten Text entfernt.
program-copied = Ein Programm hat Text in die Zwischenablage kopiert.
tab-not-moved = Der Tab konnte nicht verschoben werden.
tab-left-detached = Der Tab konnte im anderen Fenster nicht geöffnet werden. Er bleibt in einem abgetrennten Fenster erhalten.
program-copy-refused = Ein Programm durfte nicht in die Zwischenablage schreiben.
copied = Der Text wurde in die Zwischenablage kopiert.
copy-failed = Der Text konnte nicht kopiert werden: { $error }
image-not-copied = Das Bild konnte nicht kopiert werden: { $error }
paste-refused = Nicht eingefügt: Ein Dialog ist über dem Fenster offen.
address-refused = Nicht geöffnet, { $reason ->
    [remote-file] eine Datei auf einem anderen Rechner
    [no-scheme] eine Adresse ohne Schema
   *[scheme] eine nicht unterstützte Art von Adresse
}: { $address }
address-not-opened = Die Adresse wurde nicht geöffnet: Ein Dialog ist über dem Fenster offen.
path-refused = Nicht eingefügt, der Pfad ist kein UTF-8 oder enthält ein Steuerzeichen: { $name }
shell-not-started = Die Shell konnte nicht gestartet werden: { $error }
editor-not-started = Der Editor { $name } konnte nicht gestartet werden: { $error }
file-not-written = { $file } konnte nicht geschrieben werden: { $error }
command-not-inserted = Befehl nicht eingefügt. { $reason }
command-not-run = Befehl nicht ausgeführt. { $reason }

## Version log page of the help panel
whats-new-title = Versionsprotokoll
whats-new-since = Neuigkeiten seit Version { $version }
whats-new-all = Gesamten Verlauf anzeigen
whats-new-all-changes = Alle Änderungen auf GitHub
change-group = { $kind ->
    [feature] Neuerungen
    [breaking] Inkompatible Änderungen
    [removed] Entfernt
    [deprecated] Veraltet
    [change] Änderungen
    [performance] Leistung
    [security] Sicherheit
   *[fix] Fehlerbehebungen
}
fixes-count = { $count ->
    [one] 1 Fehlerbehebung
   *[other] { $count } Fehlerbehebungen
}

## Close confirmation dialog

confirm-close-title = { $target ->
    [pane] Diesen Bereich schließen?
    [tab] Diesen Tab schließen?
    [quick-terminal] Das Quick terminal beenden?
    [restart] Graphene neu starten?
   *[window] Das Fenster schließen?
}
programs-running = { $count ->
    [one] { $programs } läuft noch
   *[other] { $count } Programme laufen noch: { $programs }
}
close = Schließen
# Das Fenster „Erste Schritte“, das beim ersten Start erscheint.
onboarding-title = Erste Schritte
onboarding-theme = Thema
onboarding-theme-hint = Wählen Sie die Farben. Das Terminal dahinter ändert sich sofort.
onboarding-font = Schrift
onboarding-font-hint = Die Schrift des Terminals und ihre Größe.
onboarding-shortcuts = Wichtige Tastenkürzel
onboarding-shortcuts-hint = Genug, um sich zurechtzufinden. Alles Weitere findet die Befehlspalette.
onboarding-help = Tipps und Assistent
onboarding-help-hint = Was Ihnen bei der Arbeit hilft.
onboarding-assistant = Assistent (optional)
onboarding-assistant-hint = Fragen Sie ein Modell zu Ihren Befehlen, in einem Panel neben dem Terminal. Testen Sie Ihren Anbieter und speichern Sie ihn dann, um ihn zu behalten.
onboarding-open-help = Hilfe öffnen
onboarding-previous = Zurück
onboarding-next = Weiter
onboarding-finish = Fertig
onboarding-skip = Überspringen
cancel = Abbrechen
keep-in-background = Im Hintergrund behalten
stop-all = Alle beenden
dont-ask-again = Nicht mehr fragen

## Dialog vor dem Einfügen mehrerer Zeilen

# $count: die Zeilen des Textes.
paste-dialog-title = { $count ->
    [one] { $count } Zeile einfügen?
   *[other] { $count } Zeilen einfügen?
}
paste-dialog-message = Das Programm führt möglicherweise jede Zeile sofort beim Empfang aus.
clipboard-dialog-title = Ein Programm möchte kopieren
clipboard-dialog-message = Dieser Text ersetzt den Inhalt der Zwischenablage.
open-links-dialog-title = { $count ->
    [one] Diese Adresse öffnen?
   *[other] Diese { $count } Adressen öffnen?
}
open-links-dialog-message = Die für diese Art von Adresse festgelegte Anwendung erhält sie.
# $count: die Zeilen, die die Vorschau auslässt.
preview-more-lines = { $count ->
    [one] + { $count } Zeile
   *[other] + { $count } Zeilen
}

ssh-dialog-title = Shell-Integration auf { $host }
ssh-dialog-origin = Angefordert von { $host }
ssh-dialog-message = Befehlsblöcke auf diesem Host. Die Wahl wird gemerkt; Esc verbindet ohne.
ssh-keep-cache = Im Cache behalten
ssh-no-trace = Ohne Spuren
# A host reached by ssh without command blocks. $host: user@host, $detail: a shell name.
ssh-unsupported = Befehlsblöcke auf { $host } nicht verfügbar: { $reason ->
    [shell] Shell { $detail } wird nicht unterstützt
    [base64] base64 fehlt
    [write] die Skripte konnten nicht geschrieben werden
   *[package] ungültige Integrationsskripte
}
ssh-disable = Deaktivieren

## Card of a tmux control pane, the one tmux -CC runs in

# $name: the tmux session.
tmux-session = tmux-Sitzung { $name }
# Title of the card until tmux answers.
tmux-connecting = Verbindung mit tmux…
tmux-host = Host
# Label of the number of windows of the session.
tmux-windows = Fenster
tmux-hint = Beim Trennen laufen die Sitzung und ihre Programme in tmux weiter. Erzwingen Sie das Beenden nur, wenn tmux nicht mehr antwortet.
tmux-detach = Trennen
# The button after a click, until tmux leaves.
tmux-detaching = Wird getrennt…
tmux-force-exit = Beenden erzwingen
# Banner. $version: the version of tmux.
tmux-too-old = tmux { $version } ist zu alt für tmux -CC: Version 3.2 oder neuer ist erforderlich
# Banner of a snippet or a hint not inserted. $text: the part of it showing its hidden characters.
hidden-characters-refused = Nicht eingefügt, versteckte Zeichen: { $text }
tmux-unreadable = Die tmux-Version ist nicht lesbar: tmux -CC erfordert Version 3.2 oder neuer
# Tooltip of a tmux tab. $session: the tmux session, $host: the machine it runs on.
tmux-tab = tmux-Sitzung { $session } auf { $host }
# Written in a pane of tmux where tmux -CC is started again.
tmux-nested = tmux -CC funktioniert nicht in einem tmux-Bereich: starten Sie tmux ohne -CC

## Symbol der im Hintergrund behaltenen Fenster

reopen = Wieder öffnen
windows-in-background = { $count ->
    [one] Ein Fenster im Hintergrund behalten
   *[other] { $count } Fenster im Hintergrund behalten
}

## Update banner

update-available = Graphene { $tag } ist verfügbar
open-release = Version ansehen
ignore-version = Diese Version ignorieren

## Banner of a newer version installed while Graphene runs

version-installed = Graphene { $version } ist installiert
restart = Neu starten

## Banner of a window that runs its programs itself

local-programs = Die Programme dieses Fensters werden beim Schließen beendet
local-programs-refused = Programme enden mit diesem Fenster, { $reason ->
    [symlink] symbolischer Link abgelehnt
    [not-a-directory] kein Ordner
   *[other-owner] Ordner eines anderen Benutzers abgelehnt
}: { $dir }

## Desktop notifications

command-finished = Befehl beendet
command-failed = Befehl fehlgeschlagen (Code { $code })
bell = Glocke
show-pane = Bereich anzeigen
duration-seconds = { $s } s
duration-minutes = { $s ->
    [0] { $min } min
   *[other] { $min } min { $s } s
}
duration-hours = { $min ->
    [0] { $h } h
   *[other] { $h } h { $min } min
}

## Comparison tab

compare-blocks = Ausgaben vergleichen
compare-previous-run = Mit vorheriger Ausführung vergleichen
mark-for-compare = Zum Vergleich markieren
compare-with-marked = Mit markiertem Block vergleichen
compare-no-previous-run = Keine vorherige Ausführung dieses Befehls in diesem Bereich.
compare-no-recorded-run = Keine vorherige Ausführung dieses Befehls in diesem Bereich oder im Blockverlauf.
compare-secrets-hidden = Eine Seite stammt aus dem Blockverlauf, der Geheimnisse unkenntlich macht: Sie sind auf beiden Seiten unkenntlich.
compare-marked = Block zum Vergleich markiert.
compare-tab = Diff: { $command }
compare-tab-unnamed = Diff
compare-older = Älter
compare-newer = Neuer
compare-no-command = Kein Befehl
compare-succeeded = Erfolgreich
compare-computing = Wird verglichen…
compare-identical = Die beiden Ausgaben sind identisch.
compare-identical-noise = Die beiden Ausgaben sind identisch, abgesehen von Datumsangaben, Dauern und Kennungen.
compare-folded = { $count } identische Zeilen
compare-unified = Einspaltig
compare-side-by-side = Nebeneinander
compare-swap = Seiten tauschen
compare-copy = Diff kopieren
compare-ignore-noise = Datum, Dauer und Kennungen ignorieren
compare-previous = Zurück
compare-previous-tip = Vorheriger Unterschied (p)
compare-next = Weiter
compare-next-tip = Nächster Unterschied (n)

## Export window

export-block = Block exportieren…
# $count: selected blocks exported, two or more.
export-blocks = { $count } Blöcke exportieren…
# $count: blocks exported.
export-title = { $count ->
    [one] Einen Block exportieren
   *[other] { $count } Blöcke exportieren
}
# $format: what the blocks are exported as.
export-format = { $format ->
    [html] HTML
    [ansi] ANSI-Text
    [png] PNG-Bild
   *[markdown] Markdown
}
export-mask-secrets = Geheimnisse verbergen
export-mask-identity = Meine Identität verbergen
export-mask-hint = Die Erkennung findet nicht alles: Prüfe die Vorschau vor dem Teilen.
export-mask-selection = Auswahl verbergen
export-mark-restore = Klicken, um ihn anzuzeigen
export-mark-hide = Klicken, um ihn wieder zu verbergen
export-picture-corrections = Zum Korrigieren ein Textformat wählen: Das Bild folgt.
# $max: longest side of a picture, in pixels.
export-too-large = Das Bild wäre größer als die { $max } Pixel, die die Grafikkarte zeichnen kann. Exportiere weniger Blöcke oder wähle ein Textformat.
# $error: what went wrong, from the system.
export-picture-failed = Das Bild konnte nicht gezeichnet werden: { $error }
export-copy-failed = Kopieren fehlgeschlagen: { $error }
export-save = Speichern…
export-save-failed = Die Datei konnte nicht gespeichert werden: { $error }

## History window
history-window-title = Blockverlauf
history-window-search = Befehle und Ausgaben durchsuchen
history-window-failed-only = Nur fehlgeschlagene
history-window-this-folder = Nur dieser Ordner
history-window-all-hosts = Alle Hosts
history-window-local-host = Dieser Rechner
history-window-period = { $period ->
    [day] Letzte 24 Stunden
    [week] Letzte 7 Tage
    [month] Letzte 30 Tage
    [quarter] Letzte 90 Tage
   *[any] Jederzeit
}
history-window-count = { $count ->
    [one] { $count } Block
   *[other] { $count } Blöcke
}
history-window-count-more = Die { $count } neuesten Blöcke
history-window-loading = Der Verlauf wird gelesen…
history-window-empty = Noch nichts aufgezeichnet.
history-window-no-match = Kein Block passt.
history-window-exit = Exit-Status { $code }
history-window-interrupted = unterbrochen
restored-output = ── Ausgabe von vor dem Schließen des Bereichs ──
restored-output-hint = Schalten Sie den Blockverlauf ein, um die Ausgabe wieder geöffneter Tabs und Bereiche aufzubewahren.
history-window-turn-on = Einschalten
history-window-locked = Der Schlüsselbund ist gesperrt: Der Verlauf kann nicht gelesen werden.
history-window-start-over = Löschen und neu beginnen…
history-window-start-over-confirm = Löschen und neu beginnen
history-window-reinsert = Erneut einfügen
history-window-reinsert-hint = Setzt den Befehl an den Prompt, ohne ihn auszuführen (Eingabetaste)
history-window-copy = Kopieren
history-window-copy-command = Befehl
history-window-copy-output = Ausgabe
history-window-copy-both = Befehl und Ausgabe
history-window-export = Exportieren…
history-window-compare = Vergleichen
history-window-erase = Löschen
history-window-erase-block = Diesen Block…
history-window-erase-period = Blöcke dieses Zeitraums…
history-window-erase-block-ask = Diesen Block löschen? Das lässt sich nicht rückgängig machen.
history-window-erase-period-ask = Die Blöcke dieses Zeitraums löschen, die zur Suche und den Filtern passen? Das lässt sich nicht rückgängig machen.
history-window-erase-confirm = Löschen
history-window-erase-failed = Die Blöcke konnten nicht gelöscht werden.

## Program run by -E

program-exited = { $exit ->
    [code] Programm beendet (Code { $value }). Drücken Sie eine Taste zum Schließen.
    [signal] Programm beendet (Signal { $value }). Drücken Sie eine Taste zum Schließen.
   *[unknown] Programm beendet. Drücken Sie eine Taste zum Schließen.
}

## Configuration errors

config-syntax = ungültige Syntax: { $detail }
config-cannot-read = Datei kann nicht gelesen werden: { $detail }
config-cannot-read-theme = Design kann nicht gelesen werden: { $detail }
config-cannot-write = Datei kann nicht geschrieben werden: { $detail }
config-no-config-dir = Pfad der Konfigurationsdatei kann nicht ermittelt werden
config-unknown-key = unbekannter Schlüssel `{ $path }`
config-must-be-table = `{ $path }` muss eine Tabelle sein
config-must-be-table-list = `{ $path }` muss eine Liste von Tabellen sein: schreiben Sie `[[{ $path }]]`
config-unknown-profile = `profiles.default`: kein Profil namens „{ $name }“
config-unknown-profile-theme = kein Theme namens „{ $name }“: die Farben des Fensters bleiben
config-keybindings-moved = Tastenkürzel nach { $file } verschoben
config-invalid-value = ungültiger Wert für `{ $path }`: { $reason ->
    [not-a-number] keine Zahl
    [not-negative] muss eine nicht negative Zahl sein
    [at-least] muss mindestens { $min } sein
    [greater-than-zero] muss größer als 0 sein
    [not-empty] darf nicht leer sein
    [not-string] muss eine Zeichenkette sein
    [direction] "right" oder "down" erwartet
    [ratio] Zahl zwischen 0 und 1 erwartet
    [tab-tables] [[tab]]-Tabellen erwartet
    [group-tables] [[group]]-Tabellen erwartet
    [duplicate-group] eine andere Gruppe hat bereits diesen Namen
    [unknown-group] keine [[group]] heißt „{ $name }“
    [invalid-feature] ungültige Funktion "{ $item }", erwartet "tag", "+tag", "-tag" oder "tag=N" mit einem Tag aus 4 ASCII-Zeichen
    [font-style] unbekannter Stil „{ $style }“, erwartet eine Stärke wie „Regular“ oder „Bold“, gefolgt oder nicht von „Italic“ oder „Oblique“
    [empty-screen] darf nicht leer sein, erwartet "active", "primary" oder einen Bildschirmnamen
    [unknown-modifier] unbekannte Modifikatortaste "{ $modifier }" in "{ $shortcut }"
    [missing-key] fehlende Taste in "{ $shortcut }"
    [unknown-key-name] unbekannte Taste "{ $key }" in "{ $shortcut }"
    [unknown-action] unbekannte Aktion "{ $action }"
    [sequence-prefix] eine Taste kann nicht zugleich ein Kürzel und der Anfang einer Folge sein: „{ $shortcut }“
    [escape-reserved] „Escape“ bricht Folgen und Modi ab und lässt sich dort nicht belegen
    [sequence-in-mode] ein Modus nimmt nur einzelne Tasten an
    [unknown-mode] unbekannter Modus „{ $mode }“
    [mode-name] ein Modusname enthält nur Buchstaben ohne Akzente, Ziffern und „_“
    [color-not-string] Text "#rrggbb" erwartet
    [not-a-color] `{ $text }` ist keine Farbe "#rrggbb"
    [not-a-tab-color] `{ $text }` ist weder red, green, yellow, blue, magenta, cyan noch eine Farbe "#rrggbb"
    [variable-name] kein Variablenname
    [header-name] kein Name eines HTTP-Headers
    [header-reserved] Graphene schreibt diesen Header selbst
    [header-secret] sein Wert ist geheim und darf nicht im Klartext stehen
    [header-value] nur Zeichen ohne Akzente in einer Zeile
    [header-twice] dieser Header ist bereits gesetzt, unabhängig von der Schreibweise
    [model-list] eine Liste von Tabellen, jede mit einem name und bei Bedarf images = true oder false
    [model-twice] dieses Modell steht schon in der Liste
    [header-list] eine Liste von Header-Namen wird erwartet
    [font-size] eine Größe von { $min } bis { $max } oder eine Zeichenkette mit Vorzeichen wie "+2"
    [number-range] eine Zahl von { $min } bis { $max }
    [not-one-of] ungültiger Wert „{ $value }“, möglich sind { $expected }
    [provider-name] ein Anbietername enthält nur Buchstaben ohne Akzente, Ziffern, „-“ und „_“
    [base-url] eine https://-Adresse ohne Benutzernamen, „?“ und „#“ erwartet
    [remote-http] http ist nur zu diesem Computer erlaubt, verwenden Sie https
   *[detail] { $detail }
}
config-out-of-range = `{ $path }`: { $value } liegt außerhalb von { $min } bis { $max }, { $used } wird verwendet
config-above-maximum = `{ $path }`: { $value } überschreitet das Maximum, { $max } wird verwendet
config-unknown-interval = `{ $path }`: ungültiger Wert "{ $value }", mögliche Werte: { $expected }; "{ $used }" wird verwendet
config-effect-shader = `{ $path }`: ungültiger Shader: { $message }; es wird kein Effekt verwendet
config-unknown-effect = `{ $path }`: ungültiger Wert "{ $value }", mögliche Werte: { $expected } oder ein .wgsl-Pfad; "{ $used }" wird verwendet
config-unknown-ssh-mode = `{ $path }`: ungültiger Wert "{ $value }", mögliche Werte: { $expected }; "{ $used }" wird verwendet
config-unknown-ssh-host-mode = `{ $path }`: ungültiger Wert "{ $value }", mögliche Werte: { $expected }; Eintrag wird ignoriert
config-unknown-theme = unbekanntes Design `{ $name }`, `{ $fallback }` wird verwendet
config-theme-not-found = unbekanntes Design `{ $name }`
config-invalid-theme-name = ungültiger Designname `{ $name }`
config-theme-exists = ein Design namens `{ $name }` existiert bereits
config-hotkey-no-key = das globale Tastenkürzel "{ $hotkey }" hat auf diesem System keine Taste
config-hotkey-taken = das globale Tastenkürzel "{ $hotkey }" wird bereits von einer anderen Anwendung verwendet
config-hotkey-failed = globales Tastenkürzel kann nicht registriert werden: { $detail }
config-hotkey-no-portal = diese Desktopumgebung hat kein Portal für globale Tastenkürzel: belege "{ $hotkey }" in ihren Tastenkürzeln mit `graphene --quick-toggle`
config-hotkey-refused = die Desktopumgebung hat das globale Tastenkürzel "{ $hotkey }" nicht gewährt: belege stattdessen `graphene --quick-toggle` in ihren Tastenkürzeln
more-config-errors = { $more ->
    [one] { $first } (+{ $more } weiterer)
   *[other] { $first } (+{ $more } weitere)
}
config-key-ignored = { $error }, wird ignoriert
view-settings = Anzeigen

## Settings lists

language-auto = Systemsprache
choice-cursor-shape = { $shape ->
   *[block] Block
    [beam] Balken
    [underline] Unterstrich
}
choice-side = { $side ->
   *[top] Oben
    [bottom] Unten
    [left] Links
    [right] Rechts
}
choice-startup-mode = { $mode ->
   *[default] Konfigurierte Größe
    [maximized] Maximiert
    [remember] Größe des letzten Fensters
}
choice-window-startup = { $mode ->
    [session] Letzte Sitzung
    [layout] Standardlayout
    [picker] Nachfragen
   *[fresh] Leeres Fenster
}
choice-on-close = { $choice ->
   *[ask] Fragen
    [keep] Programme im Hintergrund behalten
    [stop] Programme beenden
}
choice-minimum-contrast = { $choice ->
   *[off] Aus
    [readable] Lesbar (4,5:1)
    [strong] Stark (7:1)
}
choice-program-write = { $choice ->
   *[allow] Erlauben
    [ask] Fragen
    [deny] Ablehnen
}
choice-update-interval = { $interval ->
   *[auto] Automatisch
    [hours-6] Alle 6 Stunden
    [hours-12] Alle 12 Stunden
    [hours-24] Alle 24 Stunden
    [days-2] Alle 2 Tage
    [days-3] Alle 3 Tage
    [week-1] Jede Woche
}
choice-ssh-mode = { $mode ->
   *[cache] Im Cache des Hosts
    [ephemeral] Ohne Spuren
    [ask] Bei jedem neuen Host fragen
    [off] Aus
}
ssh-host-placeholder = benutzer@host oder host
ssh-host-new = Neue Ausnahme
ssh-host-add = Hinzufügen
ssh-host-remove = Diese Ausnahme entfernen
ssh-hosts-empty = Keine Ausnahme: Alle Hosts folgen dem Modus oben.
ssh-hosts-hint = Ausnahmen vom Modus oben. benutzer@host hat Vorrang vor host.
history-state-off = Aus: Es wird nichts aufgezeichnet.
history-state-starting = Verlauf wird geöffnet…
history-state-active = Ein: abgeschlossene Befehle werden aufgezeichnet.
history-state-paused = Angehalten: Der Schlüsselbund ist gesperrt. { $count ->
    [one] { $count } Block wartet
   *[other] { $count } Blöcke warten
} im Speicher.
history-no-keychain = Nicht verfügbar: kein Schlüsselbund des Systems (GNOME Keyring, KWallet, KeePassXC…). Ohne ihn wird nichts geschrieben.
history-locked = Nicht eingeschaltet: Der Schlüsselbund blieb gesperrt.
history-key-missing = Nicht verfügbar: Der Schlüsselbund hat keinen Schlüssel für den aufgezeichneten Verlauf. Alles löschen, um neu zu beginnen.
history-failed = Nicht verfügbar: { $detail }
history-size = Belegte Größe: { $size } MiB
history-unlock = Entsperren
history-retry = Erneut versuchen
history-erase-ask = Alles löschen…
history-erase-all = Alles löschen
history-erase-confirm = Alle aufgezeichneten Blöcke löschen? Das lässt sich nicht rückgängig machen.
history-erase-cancel = Abbrechen
terminal-font = Terminalschrift
default-style = Standard ({ $style })
font-fallback-hint = Werden in dieser Reihenfolge für die Zeichen versucht, die der Terminalschrift fehlen, vor den Schriften des Systems.
font-fallback-empty = Keine Ersatzschrift: Das System wählt eine für fehlende Zeichen.
font-fallback-add = Schrift hinzufügen
font-fallback-remove = Diese Schrift entfernen
history-hosts-hint = Lokale Befehle werden aufgezeichnet. Füge einen entfernten Host hinzu, um auch seine aufzuzeichnen, so geschrieben, wie seine Blöcke ihn zeigen.
history-hosts-empty = Kein Host: aus einer entfernten Shell wird nichts aufgezeichnet.
history-host-add = Host hinzufügen
history-host-invalid = Nicht gespeichert: schreibe ihn als user@host.
history-commands-hint = Befehlszeilen, die nicht aufgezeichnet werden. * steht für beliebigen Text.
history-commands-empty = Kein Befehl ist ausgeschlossen.
history-command-add = Befehl hinzufügen
history-directories-hint = In diesen Ordnern samt Unterordnern ausgeführte Befehle werden nicht aufgezeichnet. ~ ist dein persönlicher Ordner.
history-directories-empty = Kein Ordner ist ausgeschlossen.
history-directory-add = Ordner hinzufügen
history-directory-invalid = Nicht gespeichert: gib einen vollständigen Pfad ein oder einen, der mit ~/ beginnt.
history-entry-remove = Diesen Eintrag entfernen
open-rules-hint = Befehl, der eine Datei nach ihrer Endung öffnet; die erste passende Regel gewinnt. {"{file}"}, {"{line}"} und {"{column}"} werden ersetzt.
open-rules-empty = Keine Regel: Graphene wählt die Anwendung.
open-rule-extensions = Endungen
open-rule-command = Befehl
open-rule-mode = Wo
open-rule-add = Regel hinzufügen
open-rule-remove = Diese Regel entfernen
open-rule-needs-extensions = Nicht gespeichert: Geben Sie mindestens eine Endung an.
open-rule-needs-command = Nicht gespeichert: Geben Sie einen Befehl an.
open-rule-open-quote = Nicht gespeichert: Ein Anführungszeichen ist nicht geschlossen.
hint-patterns-hint = Auch Text, auf den ein Muster passt, erhält eine Marke. Gleiche Syntax wie die Suche mit regulären Ausdrücken.
hint-patterns-empty = Kein Muster: Nur die eingebauten Ziele erhalten eine Marke.
hint-pattern-name = Name
hint-pattern-regex = Regulärer Ausdruck
hint-pattern-add = Muster hinzufügen
hint-pattern-remove = Muster entfernen
hint-pattern-needs-name = Geben Sie dem Muster einen Namen.
hint-pattern-needs-regex = Geben Sie dem Muster einen regulären Ausdruck.
hint-pattern-invalid = Ungültiger regulärer Ausdruck.
hint-pattern-matches-empty = Dieser Ausdruck passt auf leeren Text.
secret-rules-hint = Was diese Regeln erkennen, wird in Exporten, im Verlauf und in dem, was an den Assistenten gesendet wird, unkenntlich gemacht. Das Geheimnis ist die Gruppe namens v, d, s, od oder os, sonst der ganze Treffer. Keine Regel findet alles.
secret-rules-own = Eigene Regeln
secret-rules-built-in = Eingebaute Regeln
secret-rule-new = Neue Regel
secret-rule-name = Name
secret-rule-ignore = Zu ignorierende Werte
secret-rule-ignore-hint = Ein Geheimnis, das dieser Ausdruck findet, bleibt lesbar. Leer, um keines zu ignorieren.
secret-rule-ignore-invalid = Ungültiger Ausdruck für die zu ignorierenden Werte.
secret-rule-regex = Regulärer Ausdruck
secret-rule-add = Regel hinzufügen
secret-rule-remove = Regel entfernen
secret-rule-reset = Zurücksetzen
secret-rule-needs-name = Gib der Regel einen Namen.
secret-rule-name-taken = Eine andere Regel hat diesen Namen.
secret-rule-needs-regex = Gib der Regel einen regulären Ausdruck.
secret-rule-invalid = Ungültiger regulärer Ausdruck.
secret-rule-matches-empty = Dieser Ausdruck trifft auf einen leeren Text zu.
choice-open-mode = { $mode ->
    [pane] In einem geteilten Bereich
    [external] Außerhalb von Graphene
   *[auto] Automatisch
}
save-as-layout = Als Layout speichern
open-layout-named = Layout öffnen: { $name }
new-tab-with-profile = Neuer Tab: { $name }
split-right-with-profile = Rechts teilen: { $name }
split-down-with-profile = Unten teilen: { $name }
default-profile-entry = { $name } (Standard)
layouts-and-profiles = Layouts und Profile
replace-layout-title = Layout „{ $name }“ ersetzen?
replace-layout-message = Seine Datei wird mit den Tabs dieses Fensters neu geschrieben.
config-unknown-layout = kein Layout namens „{ $name }“
config-unknown-layout-profile = kein Profil namens „{ $name }“: Der Bereich wird ohne es geöffnet
config-layout-not-opened = das Layout „{ $name }“ konnte keinen Bereich öffnen
config-invalid-layout-name = „{ $name }“ kann kein Layout benennen: kein /, kein \\, kein Punkt am Anfang
config-rule-expected-condition = { $path }, Spalte { $column }: Bedingung erwartet. Die Regel wird ignoriert
config-rule-unknown-field = { $path }, Spalte { $column }: unbekanntes Feld „{ $name }“: user, host, dir oder command. Die Regel wird ignoriert
config-rule-expected-operator = { $path }, Spalte { $column }: ==, !=, ~ oder !~ erwartet. Die Regel wird ignoriert
config-rule-expected-string = { $path }, Spalte { $column }: Zeichenkette in Anführungszeichen erwartet. Die Regel wird ignoriert
config-rule-unterminated-string = { $path }, Spalte { $column }: schließendes Anführungszeichen fehlt. Die Regel wird ignoriert
config-rule-expected-parenthesis = { $path }, Spalte { $column }: ) erwartet. Die Regel wird ignoriert
config-rule-unexpected = { $path }, Spalte { $column }: unerwartetes „{ $character }“. Die Regel wird ignoriert
config-rule-too-deep = { $path }, Spalte { $column }: zu viele verschachtelte Klammern. Die Regel wird ignoriert
config-rule-missing-key = { $path }: der Regel fehlt „{ $key }“, sie wird ignoriert
config-open-rule-extensions = `{ $path }`: eine nicht leere Liste von Dateiendungen wird erwartet; die Regel wird ignoriert
config-open-rule-command = `{ $path }`: ein Befehl wird erwartet; die Regel wird ignoriert
config-open-rule-quote = `{ $path }`: ein Anführungszeichen ist nicht geschlossen; die Regel wird ignoriert
config-open-rule-mode = `{ $path }`: ungültiger Wert „{ $value }“, erwartet wird { $expected }; die Regel wird ignoriert
config-hint-pattern-missing-key = { $path }: dem Muster fehlt „{ $key }“, es wird ignoriert
config-hint-pattern-name = `{ $path }`: ein Name wird erwartet; das Muster wird ignoriert
config-hint-pattern-regex = `{ $path }`: ungültiger regulärer Ausdruck; das Muster wird ignoriert
config-hint-pattern-empty = `{ $path }`: der reguläre Ausdruck passt auf leeren Text; das Muster wird ignoriert
config-secret-rule-missing-key = { $path }: Die Geheimnisregel hat kein „{ $key }“ und wird ignoriert
config-secret-rule-name = `{ $path }`: Ein Name wird erwartet; die Geheimnisregel wird ignoriert
config-secret-rule-regex = `{ $path }`: Ungültiger regulärer Ausdruck; die Geheimnisregel wird ignoriert
config-secret-rule-empty = `{ $path }`: Der reguläre Ausdruck trifft auf einen leeren Text zu; die Geheimnisregel wird ignoriert
config-secret-rule-ignore = `{ $path }`: Ungültiger Ausdruck; die Geheimnisregel wird ignoriert
config-secret-rule-enabled = `{ $path }`: true oder false wird erwartet; die Geheimnisregel wird ignoriert
config-unknown-provider = `ai.provider`: kein Anbieter namens „{ $name }“
config-provider-missing-key = `{ $path }`: dem Anbieter fehlt „{ $key }“, er wird ignoriert
config-provider-unused-key = `{ $path }`: ein Anbieter vom Typ „{ $type }“ verwendet diesen Schlüssel nicht; er wird ignoriert
config-api-key-in-file = `{ $path }`: ein API-Schlüssel gehört nicht in diese Datei und wird ignoriert; speichern Sie ihn im Schlüsselbund des Systems oder geben Sie in `api_key_env` den Namen einer Umgebungsvariable an
config-no-default-layout = kein Standardlayout festgelegt

layout-editor = { $label ->
    [new] Neues Layout
    [save-window] Fenster speichern…
    [no-layouts] Noch kein Layout. Erstellen Sie eines oder speichern Sie das geöffnete Fenster.
    [broken] Diese Datei enthält Fehler: Korrigieren Sie sie von Hand, um sie hier zu bearbeiten.
    [name-taken] Ein Layout mit diesem Namen existiert bereits
    [add-tab] Tab hinzufügen
    [remove-tab] Tab entfernen
    [move-tab-left] Tab nach links verschieben
    [move-tab-right] Tab nach rechts verschieben
    [tab-title] Tab-Titel
    [tab-title-example] z. B. api
    [tab-shown] Beim Öffnen des Layouts angezeigt
    [hint] Klicken Sie auf einen Bereich, um ihn zu bearbeiten, ziehen Sie einen Rand, um seine Größe zu ändern.
    [split-right] Rechts teilen
    [split-down] Unten teilen
    [remove-pane] Bereich entfernen
    [pane-profile] Profil
    [default-pane-profile] Standardprofil
    [pane-active] Aktiver Bereich
    [no-group] Keine Gruppe
    [new-group-name] Name einer neuen Gruppe
    [group-name] Gruppenname
    [group-color] Gruppenfarbe
    [group-collapsed] Beim Öffnen eingeklappt
   *[shell] Shell
}
confirm-delete-layout = Layout „{ $name }“ löschen?

profile-editor = { $label ->
    [command] Befehl
    [command-example] z. B. ssh prod
    [command-unterminated] Ein Anführungszeichen wird nicht geschlossen
    [directory] Verzeichnis
    [directory-example] z. B. ~/work
    [environment] Umgebungsvariablen
    [variable-name] Name
    [variable-value] Wert
    [theme] Theme
    [window-theme] Theme des Fensters
    [font-family] Schriftart
    [global-font] Schrift der Einstellungen
    [font-size] Schriftgröße
    [line-height] Zeilenhöhe
    [letter-spacing] Zeichenabstand
    [fallback-fonts] Ersatzschriften
    [global-value] Wert aus den Einstellungen
    [custom-value] Eigener Wert
    [line-height-invalid] Gib eine Zahl von 1 bis 2 ein
    [letter-spacing-invalid] Gib eine Zahl von -2 bis 10 ein
    [global-size] Größe der Einstellungen
    [points] Punkte
    [relative] Relativ zur Größe
    [size-invalid] Geben Sie eine Größe von 6 bis 72 oder eine Änderung wie +2 oder -1 ein
    [colors] Farben
    [add-color] Farbe hinzufügen
    [tab-color] Tab-Farbe
    [no-tab-color] Keine Farbe
    [tab-color-hint] Tönt die Tabs, deren aktiver Bereich dieses Profil verwendet. Eine dem Tab gegebene Farbe hat Vorrang.
    [remove] Entfernen
    [add] Hinzufügen
    [new] Neues Profil
    [new-name] Profilname
    [no-profiles] Noch kein Profil. Legen Sie eines an, um festzulegen, was seine Bereiche starten und wie sie aussehen.
    [rules-hint] Ändern Sie das Aussehen eines Bereichs je nach dem, was darin läuft. Alle zutreffenden Regeln gelten; die höhere gewinnt, wenn zwei denselben Wert setzen.
    [no-rules] Keine Regel.
    [condition-example] z. B. user == "root"
    [new-rule] Neue Regel
    [add-rule] Hinzufügen
    [move-up] Nach oben
    [move-down] Nach unten
   *[remove-rule] Diese Regel entfernen
}
confirm-delete-profile = Profil „{ $name }“ löschen?
profile-name-error = { $error ->
    [empty] Geben Sie einen Namen ein
    [invalid] Ein Name darf weder / noch \ enthalten und nicht mit einem Punkt beginnen
   *[taken] Ein Profil mit diesem Namen existiert bereits
}
trigger-preset-errors = Fehler
trigger-preset-warnings = Warnungen
trigger-preset-build-finished = Build oder Tests beendet
trigger-preset-password = Passwortabfrage
trigger-preset-description = { $preset ->
    [errors] Hebt Fehlerzeilen rot hervor.
    [warnings] Hebt Warnzeilen gelb hervor.
    [build-finished] Benachrichtigt Sie, wenn ein Build oder ein Testlauf endet.
   *[password] Benachrichtigt Sie, wenn ein Befehl ein Passwort verlangt.
}
trigger-highlights-match = Hebt den Treffer hervor ({ $color ->
    [red] rot
    [yellow] gelb
    [green] grün
    [blue] blau
    [magenta] magenta
   *[cyan] cyan
})
trigger-highlights-line = Hebt die Zeile hervor ({ $color ->
    [red] rot
    [yellow] gelb
    [green] grün
    [blue] blau
    [magenta] magenta
   *[cyan] cyan
})
trigger-notifies = Benachrichtigt
trigger-bookmarks = Setzt ein Lesezeichen auf den Block
trigger-does-nothing = Tut nichts
triggers-empty = Noch keine eigenen Trigger.
triggers-guide = So schreiben Sie einen Trigger
confirm-delete-trigger = Trigger „{ $name }“ löschen?
trigger-add = Trigger hinzufügen
trigger-edit = Bearbeiten
trigger-customize = Anpassen
trigger-editor-new = Neuer Trigger
trigger-editor-existing = Trigger bearbeiten
trigger-name = Name
trigger-pattern = Muster
trigger-regex = Regex
trigger-case-sensitive = Groß-/Kleinschreibung
trigger-invalid-regex = Ungültiger regulärer Ausdruck
trigger-highlight = Hervorheben
trigger-notify = Benachrichtigen
trigger-bookmark = Lesezeichen setzen
trigger-save = Speichern
trigger-preview-title = Vorschau
trigger-preview-none = Keine Ausgabe für die Vorschau
trigger-highlight-mode = { $mode ->
    [match] Treffer
   *[line] Ganze Zeile
}
trigger-color = { $color ->
    [red] Rot
    [yellow] Gelb
    [green] Grün
    [blue] Blau
    [magenta] Magenta
   *[cyan] Cyan
}
trigger-preview-count = { $count ->
    [one] { $count } Treffer in den letzten Blöcken
   *[other] { $count } Treffer in den letzten Blöcken
}
trigger-preview-capped = Mehr als { $count } Treffer in den letzten Blöcken
config-trigger-missing-key = { $path }: dem Trigger fehlt „{ $key }“, er wird ignoriert
config-trigger-text = `{ $path }`: ein nicht leerer Text wird erwartet; der Trigger wird ignoriert
config-trigger-boolean = `{ $path }`: true oder false wird erwartet; der Trigger wird ignoriert
config-trigger-regex = `{ $path }`: ungültiger regulärer Ausdruck; der Trigger wird ignoriert
config-trigger-preset-key = `{ $path }`: ein integrierter Trigger behält seinen eigenen; der Schlüssel wird ignoriert
config-trigger-unknown = `{ $path }`: ungültiger Wert „{ $value }“, erwartet wird einer von { $expected }; der Trigger wird ignoriert

## Assistant

toggle-assistant = Assistent
assistant-explain = Vom Assistenten erklären lassen
assistant-fix = Vom Assistenten korrigieren lassen
assistant-suggest = Befehl vorschlagen
assistant-ask-about = Dem Assistenten eine Frage stellen
assistant-title = Assistent
assistant-local = lokal
assistant-remote = entfernt
assistant-checking = wird geprüft…
assistant-no-provider = Kein Anbieter eingerichtet. Fügen Sie einen in den Einstellungen unter KI-Assistent hinzu.
assistant-you = Du
assistant-default-model = Standardmodell
assistant-sent = Gesendeter Inhalt
assistant-will-send = Zu sendender Inhalt
assistant-history = Frühere Nachrichten, ebenfalls gesendet
assistant-send-clear = [secret { $number }] im Klartext senden
assistant-secrets-hint = Die Erkennung findet nicht jedes Geheimnis.
assistant-also-sends = Der Befehl sendet außerdem: { $list }.
assistant-addition-email = die E-Mail-Adresse deines Kontos
assistant-addition-directory = ein Arbeitsverzeichnis
assistant-addition-system = das System
assistant-addition-shell = die Shell
assistant-addition-model = das Modell
assistant-addition-date = das Datum
assistant-addition-codex = eigene Anweisungen (mehrere tausend Token)
assistant-image-not-accepted = Dieses Modell akzeptiert keine Bilder. Entferne sie oder wähle ein anderes Modell („Nimmt Bilder an“ in den Einstellungen).
assistant-image-too-many = Zu viele Bilder: höchstens 4 pro Frage und 16 pro Unterhaltung.
assistant-image-too-large = Dieses Bild ist zu groß.
assistant-image-unreadable = Diese Datei kann nicht gelesen werden: nur PNG-Bilder werden unterstützt.
assistant-image-hint = Füge ein Bild ein, um es anzuhängen
assistant-images-not-masked = Geheimnisse in Bildern werden nicht verdeckt: prüfe sie vor dem Senden.
assistant-remove-image = Dieses Bild entfernen
assistant-remove-images = Bilder entfernen
assistant-placeholder = Stelle eine Frage
assistant-send = Senden
assistant-waiting = Warte auf die Antwort…
assistant-cancelled = Anfrage abgebrochen.
assistant-error-missing-key = Kein API-Schlüssel: speichere einen im Schlüsselbund des Systems oder setze api_key_env.
assistant-error-missing-variable = Die Variable { $name } ist nicht gesetzt.
assistant-error-keychain-unavailable = Es ist kein Schlüsselbund verfügbar.
assistant-error-keychain-locked = Der Schlüsselbund ist gesperrt.
assistant-error-keychain = Der Schlüsselbund meldet einen Fehler: { $detail }
assistant-error-network = Der Server hat nicht geantwortet: { $detail }
assistant-error-redirected = Der Server hat die Anfrage umgeleitet, was nicht befolgt wird.
assistant-error-no-model-list = Der Server hat nicht mit einer Modellliste geantwortet.
assistant-error-status = HTTP-Fehler { $code }: { $detail }
assistant-error-server = Der Server meldet einen Fehler: { $detail }
assistant-error-interrupted = Die Antwort wurde unterbrochen.
assistant-error-refused = Das Modell hat die Antwort abgelehnt.
assistant-error-truncated = Die Antwort wurde bei ihrer Höchstlänge abgeschnitten.
assistant-error-not-found = Der Befehl { $name } wurde nicht gefunden. Gib seinen Pfad mit dem Schlüssel command an.
assistant-error-missing-header = Der Schlüsselbund hat keinen Wert für den Header { $name }. Gib ihn in den Einstellungen des Anbieters ein.
assistant-error-old-version = Version { $found } des Befehls ist zu alt: nötig ist { $needed } oder neuer.
assistant-error-unrestricted = Der Befehl war nicht auf das Antworten beschränkt und wurde beendet.
assistant-error-unsupported = Dieser Befehl wird auf diesem System nicht unterstützt.
assistant-error-command = Der Befehl ist fehlgeschlagen: { $detail }
assistant-insert = Einfügen
assistant-insert-hidden-character = Dieser Befehl enthält versteckte Zeichen, als <U+…> angezeigt: Er lässt sich nur kopieren.
assistant-insert-not-at-prompt = Die Shell muss an ihrem Prompt warten, mit Shell-Integration.
assistant-insert-control-character = Dieser Befehl enthält Steuerzeichen: Kopieren und prüfen Sie ihn.
assistant-insert-several-lines = Mehrere Zeilen: Ohne „Bracketed Paste“ würden sie ausgeführt.
assistant-execute = Ausführen
assistant-execute-cannot-keep-line = Diese Shell kann die Eingabe nicht zurücklegen: Öffnen Sie einen neuen Bereich mit Shell-Integration und Bracketed Paste.

## Assistant section of the settings

choice-ai-type = { $kind ->
   *[claude-code] Claude Code
    [codex] Codex
    [openai] OpenAI-kompatible API
    [anthropic] Anthropic-API
}
choice-ai-auth = { $auth ->
   *[bearer] Authorization: Bearer
    [x-api-key] x-api-key
}
choice-ai-preview = { $preview ->
   *[auto] Vor dem Senden an einen entfernten Anbieter
    [always] Vor jedem Senden
}
settings-ai-first-provider = Der erste in der Liste
settings-ai-last-used-provider = Der zuletzt verwendete
settings-ai-providers-hint = Die Modelle, die der Assistent fragen kann: ein bereits installierter Befehl oder eine API.
settings-ai-no-providers = Noch kein Anbieter.
settings-ai-new-provider = Neuer Anbieter
settings-ai-name = Name
settings-ai-name-hint = Buchstaben, Ziffern, - und _. Er lässt sich später nicht ändern.
settings-ai-name-taken = Ein Anbieter heißt bereits so.
settings-ai-type = Typ
settings-ai-type-hint = Ein Befehl nutzt sein eigenes Konto; eine API braucht einen Schlüssel, außer sie ist lokal.
settings-ai-model = Modell
settings-ai-model-hint = Erforderlich. Geben Sie einen Namen ein oder laden Sie die Liste des Servers.
settings-ai-model-hint-claude = Leer für das Standardmodell des Befehls, ein Alias wie sonnet oder opus oder ein vollständiger Name wie claude-sonnet-5-6.
settings-ai-model-hint-codex = Leer für das Standardmodell des Befehls oder der vollständige Name eines Modells.
settings-ai-models-load = Modelle laden
settings-ai-models-loading = Modelle werden geladen…
settings-ai-models-filter = Modelle filtern
settings-ai-models-empty = Der Server listet kein Modell auf.
settings-ai-models-no-match = Kein Modell passt.
settings-ai-address = Adresse
settings-ai-address-hint = Standard: die öffentliche Adresse der API. http nur zu diesem Rechner.
settings-ai-key-variable = Schlüsselvariable
settings-ai-key-variable-hint = Umgebungsvariable mit dem Schlüssel. Ist sie angegeben, wird der Schlüsselbund nicht gelesen.
settings-ai-auth = Header für den Schlüssel
settings-ai-auth-hint = Wie der Schlüssel gesendet wird. Jedes Format hat seinen üblichen.
settings-ai-headers = HTTP-Header
settings-ai-headers-hint = Werden mit jeder Anfrage gesendet. {"{session_id}"} steht für eine Kennung der Unterhaltung. Der Wert eines geheimen Headers liegt im Schlüsselbund des Systems, nicht in der Datei, und wird nie wieder angezeigt.
settings-ai-header-name = Name
settings-ai-header-value = Wert
settings-ai-header-add = Header hinzufügen
settings-ai-header-remove = Entfernen
settings-ai-header-secret = Geheim
settings-ai-header-stored = Im Schlüsselbund gespeichert
settings-ai-offered = Angebotene Modelle
settings-ai-offered-hint = Werden im Panel zusammen mit dem Standardmodell aufgeführt. Geben Sie ihre Namen ein, oder laden Sie die Liste des Servers und haken Sie sie an.
settings-ai-offered-add = Modell hinzufügen
settings-ai-offered-images = Nimmt Bilder an
settings-ai-key = API-Schlüssel
settings-ai-key-hint = Wird im Schlüsselbund des Systems gespeichert und nie wieder angezeigt.
settings-ai-key-placeholder = Schlüssel zum Speichern eingeben
settings-ai-key-remove = Schlüssel entfernen
settings-ai-key-stored = Im Schlüsselbund gespeichert.
settings-ai-key-removed = Aus dem Schlüsselbund entfernt.
settings-ai-use-variable = Ohne Schlüsselbund legen Sie den Schlüssel in eine Umgebungsvariable und nennen sie oben.
settings-ai-command = Befehl
settings-ai-command-hint = Pfad des Befehls. Standard: wird in PATH gesucht.
settings-ai-preview = Inhalt anzeigen
settings-ai-preview-hint = Eine lokale API erhält ihn sofort, außer bei „vor jedem Senden“.
settings-ai-save = Speichern
settings-ai-delete = Löschen
settings-ai-delete-confirm = Diesen Anbieter und das, was der Schlüsselbund für ihn speichert, löschen?
settings-ai-cancel = Abbrechen
settings-ai-test = Testen
settings-ai-test-hint = Sendet einen festen Satz, nichts aus Ihrem Terminal.
settings-ai-testing = Test läuft…
settings-ai-test-ok = Der Anbieter hat geantwortet.
