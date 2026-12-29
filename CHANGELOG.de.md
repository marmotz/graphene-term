# Changelog

_Diese Datei wird aus `changelog.toml` erzeugt: bitte nicht von Hand bearbeiten._

## 0.10.0 - 2026-12-28

### Inkompatible Änderungen

- Unter macOS verwenden die Standard-Tastenkürzel `Cmd` statt `Ctrl`, und die freigewordenen `Ctrl`-Tasten gehen an das Programm im Terminal. Ihre eigenen Kürzel gelten weiter: Wenn Sie die `Ctrl`-Kürzel bevorzugen, tragen Sie sie wieder in `keybindings.toml` ein, wo `Cmd` statt `Super` stehen kann.
- Unter macOS verwenden die Mausgesten `Cmd` statt `Ctrl` (Links in Programmen, die die Maus verwenden, Schriftgröße mit dem Mausrad, Klicks für Broadcast und Blockauswahl), und `Wahltaste` + Ziehen wählt ein Rechteck aus.

### Neuerungen

- tmux-Integration: Mit `tmux -CC` werden die Fenster und Bereiche einer Sitzung zu Tabs und Bereichen von Graphene, auch über `ssh`, mit ihrem Verlauf, den üblichen Tastenkürzeln und der Maus. Nach einem Absturz oder einem Update kommen sie von selbst zurück, und beim Schließen des Fensters läuft die Sitzung weiter.
- Optionaler KI-Assistent, standardmäßig ausgeschaltet, in einem Panel neben dem Terminal (`Ctrl+Shift+A`): Er zeigt, was gesendet wird, mit verborgenen Geheimnissen. Er kann einen Befehl von seinem Block aus erklären oder korrigieren, vorgeschlagene Befehle ausführen oder einfügen und Screenshots lesen. Anbieter und Schlüssel werden in den Einstellungen eingerichtet.
- Befehlsblöcke haben eine Kopfzeile mit der Startzeit, der Laufzeit (die während der Ausführung mitzählt) und dem Exit-Code eines fehlgeschlagenen Befehls sowie Schaltflächen zum Kopieren des Befehls oder seiner Ausgabe.
- Verschieben Sie einen Tab in ein neues oder ein anderes Fenster, durch Herausziehen oder über sein Menü, während seine Programme weiterlaufen. Öffnen Sie neue Fenster, stellen Sie geschlossene Tabs und Bereiche wieder her und wechseln Sie mit `F11` (`Ctrl+Cmd+F` unter macOS) in den Vollbildmodus; `F11` erreicht das Programm im Terminal nicht mehr.
- Das Schnellterminal funktioniert unter Wayland. Sein globales Tastenkürzel wirkt über den Desktop auch aus Wayland-Anwendungen; dieser fragt möglicherweise nach einer Bestätigung und verwendet eventuell eine andere Taste.
- Mehr Wege zum Installieren und Aktualisieren: signierte apt- und dnf-Paketquellen, ein Homebrew-Cask unter macOS und Linux-Pakete für ARM64. Downloads lassen sich prüfen (signierte `.rpm`-Pakete, Herkunftsnachweis).

### Änderungen

- Unter macOS werden Tastenkürzel mit den Mac-Tastensymbolen angezeigt, und Textfelder sowie die Befehlszeile am Prompt verwenden die Bearbeitungstasten des Systems; deren `Ctrl`-Tasten werden nicht mehr abgefangen.
- Unbekannte Einstellungen werden in den Einstellungen mit einer Schaltfläche zum Löschen aufgelistet und ihr Banner ist jetzt neutral.

### Sicherheit

- Besser abgesicherte SSH-Integration: Jede Verbindung hat jetzt ein eigenes Token, das auf diese Verbindung beschränkt ist. Verbinden Sie vor der Aktualisierung geöffnete SSH-Sitzungen neu.
- Eingefügter Text kann nicht mehr wie ein Tastendruck auf die Shell wirken: Steuerzeichen, außer Tabulatoren und Zeilenumbrüchen, werden entfernt. Das Einfügen mehrerer Zeilen in ein Programm, das jede sofort ausführen würde, verlangt jetzt eine Bestätigung mit Vorschau.
- Snippets, die Aktion Einfügen der Hinweise und der Assistent fügen keinen Text mit versteckten Zeichen (bidirektionalen oder unsichtbaren) mehr ein und führen ihn nicht aus, da er anders zu lesen sein könnte, als er wirkt. Der Assistent verbirgt außerdem vor dem Senden mehr Geheimnisse.
- In der Ausgabe einer entfernten Sitzung oder eines integrierten ssh-Befehls sind weder Dateipfade noch `file:`-Links anklickbar. Ein Link mit ungewöhnlichem Schema zeigt seine ganze Adresse und fragt vor dem Öffnen nach; eine Adresse ohne Schema wird nie geöffnet.
- Ein Programm kann nur aus dem aktiven Bereich des Fensters mit dem Fokus in die Zwischenablage kopieren, und eine Meldung zeigt es an; eine Einstellung kann auch vorher nachfragen oder immer ablehnen.
- Behebt eine Schwachstelle, durch die eine einzige über D-Bus empfangene Nachricht Graphene von den Diensten des Linux-Desktops trennen konnte.

### Fehlerbehebungen

- Das Ablegen einer Datei oder eines Ordners auf dem Terminal fügt den Pfad ein, für die Shell in Anführungszeichen gesetzt, auch unter Wayland.
- Programme können Graphene und seine Version erkennen, auch über SSH (XTVERSION und `TERM_PROGRAM_VERSION`).
- Die letzte Ausgabe eines Programms, das sich beendet, geht nicht mehr verloren, ein Absturz bei manchen animierten Bildern ist behoben, und unter macOS fragt **Quit** nach, wenn noch ein Programm läuft.

<details>
<summary>Alle Änderungen</summary>

### Inkompatible Änderungen

- Unter macOS verwenden die Standard-Tastenkürzel jetzt `Cmd` statt `Ctrl` (`Cmd+C`, `Cmd+V`, `Cmd+T`, `Cmd+W`...), und die freigewordenen `Ctrl`-Tasten gehen an das Programm im Terminal. Deine eigenen Kürzel gelten weiter: Wer die `Ctrl`-Kürzel bevorzugt, trägt sie wieder in `keybindings.toml` ein. Dort kann `Cmd` statt `Super` stehen. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- Unter macOS verwenden die Mausgesten Cmd statt Ctrl (Link in einem Programm, das die Maus verwendet, Schriftgröße mit dem Mausrad, Klicks für Broadcast und Blockauswahl), und Wahltaste + Ziehen wählt ein Rechteck aus. ([#694](https://github.com/marmotz/graphene-term/pull/694))

### Neuerungen

- Öffnen Sie eine tmux-Sitzung mit `tmux -CC`: Ihre Fenster und Bereiche werden zu Tabs und Bereichen von Graphene, mit ihrem Verlauf, auch über `ssh`. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- Teilen, schließen, verschieben, vergrößern, zoomen und benennen Sie die Tabs und Bereiche einer tmux-Sitzung in Graphene um, mit den üblichen Tastenkürzeln und der Maus. Ihre Schriftgröße ändert sich für die ganze Sitzung. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- Die Tabs einer tmux-Sitzung kommen nach einem Absturz, einem Update von Graphene oder einem im Hintergrund behaltenen Fenster von selbst zurück. Das Schließen des Fensters verlässt die Sitzung, deren Programme weiterlaufen. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- Ein vom Assistenten vorgeschlagener Befehl lässt sich mit einem Klick ausführen; die Eingabe am Prompt erscheint danach wieder. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Lassen Sie den Assistenten einen Befehl von seinem Block aus erklären oder korrigieren: Kontextmenü, Befehlspalette und eine Schaltfläche bei fehlgeschlagenen Befehlen. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Hängen Sie Bildschirmfotos an eine Frage an den Assistenten an: einfügen oder PNG-Dateien ablegen, für Modelle, die Bilder annehmen ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Lege fest, wie eine API des KI-Assistenten ihren Schlüssel erhält: Authorization: Bearer oder x-api-key. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Wähle das Modell des KI-Assistenten in seinem Panel, unter denen, die du für einen Anbieter auflistest. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Richte den KI-Assistenten in den Einstellungen ein: einschalten, Anbieter hinzufügen, ändern oder entfernen, einen API-Schlüssel im Schlüsselbund des Systems speichern und einen Anbieter testen. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Laden Sie in den Einstellungen die Modelle eines API-Anbieters des Assistenten und wählen Sie eines aus einer filterbaren Liste. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Markieren Sie einen HTTP-Header eines Anbieters des Assistenten als geheim: Sein Wert liegt im Schlüsselbund des Systems statt in der Konfigurationsdatei. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Optionaler KI-Assistent: Stelle einem Modell Fragen in einem Panel neben dem Terminal (Ctrl+Shift+A), mit Vorschau des Gesendeten und maskierten Geheimnissen. Standardmäßig aus. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Senden Sie eigene HTTP-Header an einen API-Anbieter des Assistenten, mit {session_id} für eine Kennung der Unterhaltung. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Die Antworten des Assistenten werden formatiert, und jeder vorgeschlagene Befehl lässt sich kopieren oder an den Prompt einfügen, ohne ihn auszuführen. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Werden Steuerzeichen aus eingefügtem Text entfernt, weist ein kleiner Hinweis unten rechts in den Bereichen darauf hin; er schließt sich nach 5 Sekunden oder per Klick. ([#569](https://github.com/marmotz/graphene-term/pull/569))
- Debian und Ubuntu: Ein signiertes apt-Repository liefert neue Versionen von Graphene Term mit den Systemaktualisierungen. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Fedora und RHEL: Ein signiertes dnf-Repository liefert neue Versionen von Graphene Term mit den Systemaktualisierungen. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Linux-Pakete für ARM64-Rechner: `.deb`, `.rpm`, AppImage und `.tar.gz`, neben denen für x86_64. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- macOS: Graphene Term lässt sich mit Homebrew installieren (`brew install --cask marmotz/tap/graphene-term`), neue Versionen kommen mit `brew upgrade`. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Das AUR-Paket `graphene-term-bin` lässt sich auch auf ARM64-Rechnern (aarch64) installieren. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Die `.rpm`-Pakete sind mit dem Repository-Schlüssel von Graphene Term signiert: `rpm --checksig` zeigt, dass ein Download echt ist. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Jeder Befehlsblock hat eine Kopfzeile mit der Laufzeit des Befehls und dem Exit-Code eines fehlgeschlagenen. Der Abschnitt **Blöcke** der Einstellungen schaltet beides einzeln ab. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- Der Block unter dem Zeiger bietet Schaltflächen, um seinen Befehl oder seine Ausgabe zu kopieren und sein Menü zu öffnen. Der Abschnitt **Blöcke** der Einstellungen schaltet jede einzeln ab. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- Die Kopfzeile eines laufenden Befehls zählt seine Laufzeit mit, ab 1 s. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- Die Kopfzeile eines Befehlsblocks zeigt nun, wann der Befehl gestartet wurde, mit Datum, wenn es nicht heute war. Der Abschnitt **Blöcke** der Einstellungen schaltet das ab. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- Ziehen Sie einen Tab aus dem Fenster, um ihn in ein neues Fenster zu verschieben: seine Programme laufen weiter. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Verschieben Sie einen Tab über sein Menü oder die Befehlspalette in ein neues oder ein anderes Fenster: seine Programme laufen weiter. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Ein neues Fenster lässt sich mit `Ctrl+Shift+N` (`Cmd+N` unter macOS) oder über die Befehlspalette im Ordner des aktiven Bereichs öffnen. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Die zuletzt geschlossenen Tabs und Bereiche mit `Ctrl+Alt+U` (`Cmd+Shift+T` unter macOS) oder über die Befehlspalette wieder öffnen, mit Anordnung, Verzeichnissen und Namen, in neuen Shells. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Vollbild mit `F11` (`Ctrl+Cmd+F` unter macOS) oder über die Befehlspalette umschalten. `F11` erreicht das im Terminal laufende Programm nicht mehr. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Das Quick terminal funktioniert jetzt unter Wayland, über XWayland: `graphene --quick-toggle` blendet es ein und aus, ohne dass etwas einzurichten ist. ([#757](https://github.com/marmotz/graphene-term/pull/757))
- Unter Wayland funktioniert das globale Tastenkürzel des Quick terminal jetzt auch aus Wayland-Anwendungen, über die Desktopumgebung: sie kann eine Bestätigung verlangen und eine andere Taste verwenden. ([#757](https://github.com/marmotz/graphene-term/pull/757))

### Änderungen

- Der Einstellungs-Tab listet die unbekannten Einstellungen aller Konfigurations-, Design- und Profildateien mit ihrer Datei auf, und jede hat eine Schaltfläche **Löschen**. ([#540](https://github.com/marmotz/graphene-term/pull/540))
- Sind die einzigen Konfigurationsprobleme unbekannte Einstellungen, ist der Hinweis jetzt neutral, sagt, dass sie ignoriert werden, und bietet **Anzeigen** zum Öffnen der Einstellungen und **×** zum Ausblenden. ([#540](https://github.com/marmotz/graphene-term/pull/540))
- Der Dialog zur SSH-Integration nennt den Host, von dem die Anfrage kommt, wenn ssh von einem entfernten Host aus gestartet wurde. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- Unter macOS werden Tastenkürzel in Befehlspalette, Menüs, Einstellungen, Tastenhilfe und Spickzettel mit den Mac-Tastensymbolen angezeigt. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- Unter macOS verwenden die Textfelder und die Befehlszeile am Prompt die Bearbeitungstasten des Systems: `Cmd+A`, `Cmd+Left` / `Right`, `Option+Left` / `Right` wortweise und in Textfeldern `Cmd+C`, `Cmd+X`, `Cmd+V`. Ihre `Ctrl`-Tasten werden nicht mehr abgefangen. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- Unter X11 wird ein aus seinem Fenster gezogener Tab zu einem Fenster, das der Desktop bewegt und andockt; auf einer Tableiste losgelassen, wandert er dorthin oder der Vorgang wird abgebrochen. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Im Design graphene-night hebt sich der angezeigte Tab stärker von der Tableiste ab. ([#759](https://github.com/marmotz/graphene-term/pull/759))
- Die Titelleisten der Bereiche sind schmaler und heben sich leicht vom Hintergrund des Terminals ab: Bei mehreren Bereichen erkennt man den aktiven an seinem Rahmen und seinem kontrastreicheren Titel. Bereiche im Broadcast behalten ihre farbige Leiste. ([#759](https://github.com/marmotz/graphene-term/pull/759))

### Sicherheit

- Steuerzeichen, außer Tabulatoren und Zeilenumbrüchen, werden aus eingefügtem Text entfernt, sodass er nicht mehr wie ein Tastendruck auf die Shell wirken kann. ([#569](https://github.com/marmotz/graphene-term/pull/569))
- Snippets und die Aktion Einfügen der Hinweise fügen keinen Text mit versteckten Zeichen (bidirektionalen oder unsichtbaren) mehr ein, da er anders zu lesen sein könnte, als er wirkt; ein Banner zeigt, wo sie stehen. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- Der Assistent fügt keinen Befehl mit versteckten Zeichen (bidirektionalen oder unsichtbaren) mehr ein und führt ihn nicht aus, da er anders zu lesen sein könnte, als er wirkt; er zeigt sie mit ihrem Code an, etwa U+202E. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- Der Assistent verbirgt vor dem Senden mehr Geheimnisse: die Token von Google, npm und Hugging Face, die Werte von Optionen wie `--password` und von Namen wie `DB_PASS` sowie das Passwort für `curl -u`. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- Die SSH-Integration ist besser abgesichert: Jede Verbindung hat jetzt ein eigenes Token, das auf diese Verbindung beschränkt ist. Verbinden Sie vor der Aktualisierung geöffnete SSH-Sitzungen neu. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- Weder in der Ausgabe einer entfernten Sitzung noch im Block eines integrierten ssh-Befehls sind Dateipfade oder file:-Links anklickbar, auch wenn er über einen Alias gestartet wird. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- Ein von einem Programm gesetzter Link mit einem ungewöhnlichen Schema wie `ssh:` zeigt jetzt seine ganze Adresse und fragt vor dem Öffnen nach. Eine Adresse ohne Schema wird nie geöffnet. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- Wer Text mit einem Zeilenumbruch in ein Programm einfügt, das jede Zeile sofort ausführen würde, wird jetzt mit einer Vorschau um Bestätigung gebeten. **Nicht mehr fragen** schaltet das ab, und **Mehrzeiliges Einfügen bestätigen** in den Einstellungen schaltet es wieder ein. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- Ein Programm kann Text jetzt nur noch aus dem aktiven Bereich des Fensters mit dem Fokus in die Zwischenablage kopieren, und eine Meldung zeigt jede Kopie oder Ablehnung an. **Schreiben in die Zwischenablage durch Programme** in den Einstellungen kann auch vorher nachfragen oder immer ablehnen. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- Behebt eine Schwachstelle, durch die eine einzige über D-Bus empfangene Nachricht Graphene von den Diensten des Linux-Desktops trennen konnte. ([#657](https://github.com/marmotz/graphene-term/pull/657))
- Eine Sicherheitsrichtlinie erklärt, wie eine Schwachstelle vertraulich auf GitHub gemeldet wird. Nur die neueste Version erhält Sicherheitskorrekturen. ([#750](https://github.com/marmotz/graphene-term/pull/750))
- Die Dateien der Veröffentlichungen haben einen Herkunftsnachweis: `gh attestation verify` zeigt, dass ein Download vom Veröffentlichungs-Workflow des Projekts gebaut wurde. ([#750](https://github.com/marmotz/graphene-term/pull/750))

### Fehlerbehebungen

- Die Fehlermeldung, wenn `links.open`, `profiles.rules`, `hints.patterns` oder `trigger` keine Liste von Tabellen ist, sagt jetzt, was zu schreiben ist, zum Beispiel `[[links.open]]`. ([#566](https://github.com/marmotz/graphene-term/pull/566))
- Graphene beantwortet jetzt die XTVERSION-Abfrage mit seinem Namen und seiner Version, damit über SSH laufende Programme es erkennen. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- Unter Linux gibt sich das Fenster jetzt gegenüber dem Desktop zu erkennen, sodass das Dock das Symbol von Graphene anzeigen und seine Fenster gruppieren kann. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- Programme können jetzt die Version von Graphene in der Umgebungsvariable TERM_PROGRAM_VERSION lesen, um ihr Verhalten daran anzupassen. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- Wird eine Datei oder ein Ordner auf dem Terminal abgelegt, wird der für die Shell maskierte Pfad eingefügt, auch unter Wayland, wo der Assistent nun ebenfalls abgelegte Bilder erhält. ([#570](https://github.com/marmotz/graphene-term/pull/570))
- Eine Aktion aus der Befehlspalette, die im Einstellungs-Tab geöffnet wurde, wirkt nicht mehr auf das dahinter verborgene Terminal: Zuerst werden die Einstellungen verlassen, damit Sie sehen, was passiert. ([#571](https://github.com/marmotz/graphene-term/pull/571))
- Die Tab-Tastenkürzel und die Befehlspalette funktionieren aus dem Einstellungs-Tab, statt in sein Suchfeld zu schreiben. ([#571](https://github.com/marmotz/graphene-term/pull/571))
- Die letzte Ausgabe eines Programms, das sich beendet, geht nicht mehr verloren. ([#573](https://github.com/marmotz/graphene-term/pull/573))
- Ein zurückgeholtes Fenster behält die Integration seiner SSH-Sitzungen, und deren Blöcke behalten ihren Host, auch wenn die älteste Ausgabe nicht mehr vorhanden ist. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- Das Banner, das meldet, dass auf einem Host keine Befehlsblöcke verfügbar sind, zeigt in seiner Begründung keine unsichtbaren Zeichen mehr an. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- Unter macOS fragt **Quit** im Programmmenü jetzt nach, wenn noch ein Programm läuft, wie beim Schließen des Fensters, und `Cmd+Q` folgt deinen Tastenkürzeln. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- Behebt einen Absturz bei manchen animierten Bildern. ([#750](https://github.com/marmotz/graphene-term/pull/750))
- Ein graphene-ctl-Befehl, der beim erneuten Verbinden eines Fensters gesendet wird, wird nicht mehr abgelehnt ([#753](https://github.com/marmotz/graphene-term/pull/753))
- Ein unbekannter Wert für einen Effekt, das Aktualisierungsintervall oder die SSH-Integration behält den bisherigen Wert, und eine Einstellung mit falschem Typ wird verständlich gemeldet ([#753](https://github.com/marmotz/graphene-term/pull/753))
- Die Banner oben im Fenster werden jetzt über dem Einstellungs-Tab angezeigt, statt einen leeren Streifen zu hinterlassen ([#753](https://github.com/marmotz/graphene-term/pull/753))
- Ein entlang der Leiste gezogener Tab verdeckt jetzt die überfahrenen Titel, statt sich mit ihnen zu vermischen. ([#756](https://github.com/marmotz/graphene-term/pull/756))

</details>

## 0.9.0 - 2026-12-25

### Neuerungen

- Steuern Sie Graphene mit `graphene ctl` von der Befehlszeile und aus Skripten: Fenster, Tabs und Bereiche auflisten, öffnen, teilen und schließen, darin tippen, ihre Ausgabe lesen und Ereignisse verfolgen. Auch in Fenstern, die im Hintergrund behalten werden, lässt sich lesen, tippen und schließen. Die Einstellung **Fernsteuerung erlauben** schaltet das ab.
- Strukturierte Ansicht: Zeigen Sie eine JSON-, YAML-, TOML-, CSV- oder spaltenweise ausgerichtete Ausgabe als Baum oder Tabelle an und sortieren, filtern, falten, kopieren oder exportieren Sie sie. CSV, TSV, JSON Lines und ausgerichtete Tabellen lassen sich schon während der Ausführung verfolgen.
- Der Hinweismodus (`Ctrl+Shift+Space`) beschriftet URLs, Dateipfade, Kennungen, Zahlen und eigene Muster auf dem Bildschirm, um sie per Tastatur zu kopieren, zu öffnen oder einzufügen. Ein Klick auf einen Dateipfad wie `src/main.rs:12:5` öffnet ihn an seiner Zeile in Ihrem Editor.
- Setzen Sie Lesezeichen auf Befehlsblöcke (`Ctrl+Shift+M`), benennen und listen Sie sie auf und springen Sie zwischen ihnen. Markierte Blöcke bleiben erhalten, wenn der Verlauf voll ist.
- Trigger: Heben Sie Text in der Ausgabe hervor, erhalten Sie eine Desktop-Benachrichtigung oder setzen Sie ein Lesezeichen auf den Block, wenn Ihre Muster zutreffen. Erstellen Sie sie in den Einstellungen oder aus einer Auswahl.
- Belegen Sie Aktionen mit Tastenfolgen wie `Ctrl+A V` und nutzen Sie Modi, in denen einzelne Tasten Bereiche vergrößern, zwischen ihnen wechseln, Tabs verwalten oder scrollen, mit einer Liste der nächsten Tasten auf dem Bildschirm.
- Durchsuchen Sie die Einstellungen (`Ctrl+Shift+F`), mit hervorgehobenen Treffern; ihre Abschnitte sind jetzt in Gruppen mit Überschriften sortiert.

### Änderungen

- `file:`-Links werden jetzt wie Dateipfade geöffnet: eine Textdatei in Ihrem Editor, andere nach Ihrer Regel für die Dateiendung.

### Fehlerbehebungen

- In Textfeldern (Befehlspalette, Namensfeld, Suchleiste, Snippet-Werte) können Sie den Cursor setzen, markieren, kopieren und einfügen.
- Über den Anfang einer langen Ausgabe hinaus scrollt es zu den vorherigen Befehlen weiter, ein regulärer Ausdruck mit `^` am Anfang findet jede Zeile, und ANSI-Exporte behalten die Unterstreichungsstile.

<details>
<summary>Alle Änderungen</summary>

### Neuerungen

- Klicken Sie auf einen Dateipfad in der Ausgabe, etwa `src/main.rs:12:5`, um ihn in seiner Zeile in Ihrem Editor zu öffnen, bei einem Terminal-Editor in einem geteilten Bereich. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Die Einstellungen haben einen neuen Abschnitt **Links**: Schalten Sie anklickbare Dateipfade ein oder aus und bearbeiten Sie die Regeln, die je nach Endung wählen, wie Dateien geöffnet werden. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Beschrifte URLs, Kennungen, Zahlen und eigene Muster auf dem Bildschirm mit Ctrl+Shift+Space und kopiere, öffne oder füge eines oder mehrere per Tastatur ein. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- Der Hinweismodus beschriftet auch die vorhandenen Dateipfade auf dem Bildschirm, um sie zu kopieren, einzufügen oder an ihrer Zeile zu öffnen. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- Eigene Hint-Muster lassen sich im neuen Bereich Hints der Einstellungen bearbeiten. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- Lesezeichen für Befehlsblöcke: mit ihrem Symbol oder Ctrl+Shift+M setzen, mit Ctrl+Alt+PageUp/PageDown zwischen ihnen wechseln und sie behalten, wenn der Verlauf voll ist. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Lesezeichen, ihre Namen und ihre Blöcke kommen zurück, wenn ein Fenster nach einem Absturz, einem Schließen mit erhaltenen Programmen oder einer Aktualisierung wieder übernommen wird. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Die markierten Blöcke eines Bereichs mit Ctrl+Alt+B oder der Befehlspalette auflisten, filtern und anspringen. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Benennen Sie ein Lesezeichen: über das Rechtsklickmenü oder die Befehlspalette oder per Doppelklick auf den Namen, der oben rechts am Block steht. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- In der strukturierten Ansicht Knoten eines Baums einklappen, eine Tabelle per Klick auf eine Spaltenüberschrift sortieren und Zeilen oder Knoten in der Zeile oben in der Ansicht filtern. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Per Rechtsklick in der strukturierten Ansicht einen Wert, eine Zeile, einen Teilbaum, einen jq-Pfad oder die ganze Ausgabe kopieren oder als JSON, YAML, TOML, CSV oder Markdown exportieren, wie angezeigt oder vollständig. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Zeigt eine JSON-, YAML-, TOML-, CSV- oder in Spalten ausgerichtete Ausgabe als Baum oder Tabelle in ihrem Block an, über das Etikett der Befehlszeile, das Kontextmenü oder Ctrl+Shift+J. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Zeigt die strukturierte Ansicht eines laufenden Befehls für CSV, TSV, JSON Lines und ausgerichtete Tabellen; sie folgt der Ausgabe. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Aus dem ausgewählten Text lässt sich ein Trigger erstellen, über das Rechtsklickmenü oder die Befehlspalette. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Erhalten Sie eine Benachrichtigung, wenn die Ausgabe eines laufenden Befehls zu einem Trigger passt, etwa bei einer Passwortabfrage oder am Ende eines Builds. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Heben Sie die Treffer eigener Muster, oder ihre ganze Zeile, in der Ausgabe von Befehlen hervor. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Trigger können auf dem Befehlsblock, dessen Ausgabe passt, ein Lesezeichen mit ihrem Namen setzen. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Im Abschnitt Trigger der Einstellungen schalten Sie die mitgelieferten Trigger ein und aus und deaktivieren oder löschen Ihre eigenen. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Schreiben Sie eigene Trigger in den Einstellungen, mit einer Live-Vorschau der passenden Zeilen des aktiven Bereichs, oder passen Sie einen mitgelieferten an. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Belegen Sie Aktionen mit Tastenfolgen wie Ctrl+A V und wechseln Sie in Modi, in denen einzelne Tasten Bereiche vergrößern, zwischen ihnen wechseln, Tabs verwalten oder scrollen (keybindings.toml). ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Erfassen Sie Tastensequenzen in den Einstellungen: Klicken Sie auf +, tippen Sie die Tasten und dann die Eingabetaste. Ein Kürzel, das zugleich eine Sequenz beginnen würde, wird abgelehnt. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Verwalten Sie die Modi im Abschnitt Tastatur der Einstellungen: Ändern Sie ihre Tasten, legen Sie fest, welche den Modus verlassen, erstellen, benennen und löschen Sie eigene Modi und stellen Sie die eingebauten wieder her. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Neue Aktionen zum Belegen mit einer Taste: eine Zeile nach oben oder unten blättern und den Tab nach links oder rechts verschieben. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Die Befehlspalette bietet an, in jeden Modus zu wechseln, mit dem dafür belegten Tastenkürzel. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Während einer Tastenfolge oder in einem Modus zeigt eine Markierung, wo Sie sind, und nach kurzer Wartezeit erscheint die Liste der nächsten Tasten. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Finden Sie eine Aktion oder einen Modus über die Suche der Einstellungen: Die Liste der Tastenkürzel behält nur die gefundenen Aktionen, und die gefundenen Modi klappen mit ihren Tasten aus. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Finden Sie Ihre Profile, Layouts, Snippets und Trigger über die Suche der Einstellungen nach Namen, ebenso die Farben des Design-Editors, die mitgelieferten Trigger, die Felder eines Profils oder Layouts und die Texte der anderen Listen. Ein gefundenes Snippet erscheint an seinem Speicherort mit geöffneten Ordnern. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Durchsuchen Sie die Einstellungen: Das Feld über der Seitenleiste behält die Abschnitte, die einen Namen, eine Einstellung oder einen Schlüssel der Konfigurationsdatei enthalten. Es hat beim Öffnen der Einstellungen die Tastatur, und `Ctrl+Shift+F` führt dorthin zurück. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Sehen Sie, was eine Suche in den Einstellungen findet: Der Text wird auf der Seite hervorgehoben, die zum ersten Treffer rollt. Auch die Titel der Rahmen werden durchsucht. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Die Seitenleiste der Einstellungen ordnet ihre Abschnitte in betitelte Gruppen: Darstellung, Terminal, Tastatur und Automatisierung, Sitzungen und Anwendung. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Steuern Sie Graphene von der Befehlszeile aus: `graphene ctl list` listet Fenster, Tabs und Bereiche mit ihren Kennungen, Verzeichnissen und laufenden Befehlen auf, als Baum oder als JSON für Ihre Skripte, und grenzt die Liste mit `--match` ein. Die neue Einstellung **Fernsteuerung erlauben** schaltet es aus. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Steuern Sie ein geschlossenes Fenster, dessen Programme im Hintergrund weiterlaufen: `graphene ctl` liest seine Bereiche (`get-text`), schreibt in sie (`send-text`, `send-key`) und schließt sie (`close`), ohne es zu öffnen, und `graphene ctl show` öffnet es wieder. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Steuern Sie Ihre Fenster aus einem Skript: `graphene ctl` öffnet Tabs (`new-tab`), teilt, schließt und fokussiert Bereiche (`split`, `close`, `focus`) und schreibt Text oder Tasten in sie (`send-text`, `send-key`). Wählen Sie das Ziel per Kennung oder mit `--match`; die neuen Kennungen werden ausgegeben, als JSON mit `--json`. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Verfolgen Sie aus einem Skript, was in Ihren Fenstern geschieht: `graphene ctl watch` gibt eine Zeile aus, oder mit `--json` ein JSON-Objekt, wenn ein Befehl endet, wenn ein Fenster, ein Tab oder ein Bereich geöffnet oder geschlossen wird und wenn der Fokus wechselt. `--event` behält nur die gewünschten Typen. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Öffnen Sie ein Fenster aus einem Skript: `graphene ctl new-window` startet Graphene bei Bedarf, führt Ihr Programm im gewählten Ordner aus und gibt die Kennungen von Fenster, Tab und Bereich aus. `graphene ctl new-tab` öffnet ebenfalls ein Fenster, wenn keines offen ist. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Öffnen Sie Ihre Profile und Layouts aus einem Skript: `graphene ctl new-window`, `new-tab` und `split` nehmen `--profile <Name>` an, `new-window --layout <Name>` öffnet ein Fenster mit einem Layout, und `open-layout <Name>` fügt dessen Tabs einem offenen Fenster hinzu. Die Kennungen aller geöffneten Tabs und Bereiche werden ausgegeben. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Lesen Sie einen Bereich aus einem Skript: `graphene ctl get-text` gibt seinen Bildschirm, seinen ganzen Verlauf (`--history`) oder einen Befehlsblock mit Ausgabe und Exit-Code aus (`--block 1` für den letzten), mit Farben über `--ansi` oder als JSON mit `--json`. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Blenden Sie das Quick terminal aus einem Skript ein oder aus: `graphene ctl show --match kind:quick` zeigt es an und startet es bei Bedarf, `graphene ctl hide --match kind:quick` blendet es aus, unabhängig von seinem Zustand. ([#526](https://github.com/marmotz/graphene-term/pull/526))

### Änderungen

- `file:`-Links auf eine Datei öffnen sich jetzt wie Dateipfade: bei Textdateien in Ihrem Editor oder nach Ihrer Regel für die Endung. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Das Musterfeld im Trigger-Editor nutzt die ganze Breite und bricht über mehrere Zeilen um. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Die Seitenleiste des Einstellungs-Tabs ist breiter. ([#518](https://github.com/marmotz/graphene-term/pull/518))

### Fehlerbehebungen

- Ein Klick in das Feld der Befehlspalette, des Namensdialogs, der Suchleiste oder in einen Snippet-Wert setzt den Cursor an diese Stelle. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- In der Befehlspalette und im Fenster, das einen Tab, ein Lesezeichen oder ein Layout benennt, lässt sich der getippte Text korrigieren: Cursor bewegen, markieren, kopieren, ausschneiden und einfügen. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- In der Suchleiste lässt sich der Suchtext korrigieren: einen Teil markieren, wortweise bewegen, kopieren und ausschneiden. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- In den Werten eines Snippets lässt sich ein Teil markieren, wortweise bewegen, kopieren, ausschneiden und einfügen. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- Am Anfang einer langen Befehlsausgabe scrollt man weiter zu den vorherigen Befehlen. ([#517](https://github.com/marmotz/graphene-term/pull/517))
- Die Verlaufssuche nach einem regulären Ausdruck, der mit ^ beginnt, findet jetzt alle Zeilen und nicht nur die ersten. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Die Benachrichtigung eines Triggers wird nicht mehr durch die des beendeten Befehls ersetzt. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Der Export von Befehlsblöcken als ANSI-Text behält doppelte, gewellte, gepunktete und gestrichelte Unterstreichungen, statt sie durch einfache zu ersetzen. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Beim Beenden des sichtbaren Quick terminals gleitet es vor der Rückfrage nicht mehr erneut herein. ([#526](https://github.com/marmotz/graphene-term/pull/526))

</details>

## 0.8.0 - 2026-12-14

### Neuerungen

- Befehlsblöcke und der Eingabeeditor funktionieren in SSH-Sitzungen, ohne etwas auf dem entfernten Rechner zu installieren.
- Profile legen Befehl, Verzeichnis, Variablen, Farben und Schrift eines Bereichs fest, und Regeln können Farben und Schrift selbsttätig umschalten, etwa solange Sie root sind oder auf einem bestimmten ssh-Host.
- Layouts beschreiben Tabs, Teilungen und was jeder Bereich startet; öffnen Sie sie beim Start oder aus dem Fenster. Profile und Layouts werden in den Einstellungen bearbeitet.
- Exportieren Sie Befehlsblöcke als Markdown, farbiges HTML, ANSI-Text oder PNG-Bild und wählen Sie mehrere Blöcke aus, um sie gemeinsam zu kopieren oder einzuklappen.

### Änderungen

- Die Einstellung `window.startup` ersetzt `window.restore_session`; eine bestehende Konfiguration wird beim Start angepasst.

### Fehlerbehebungen

- Konfigurationsdateien, die symbolische Links sind, bleiben beim Speichern durch Graphene Links und werden neu geladen, wenn sich ihr Ziel ändert.

<details>
<summary>Alle Änderungen</summary>

### Neuerungen

- Befehlsblöcke und der Eingabeeditor funktionieren jetzt auch in SSH-Sitzungen, ohne auf dem entfernten Host etwas zu installieren. Modus und Ausnahmen je Host werden im Abschnitt SSH der Einstellungen festgelegt. ([#501](https://github.com/marmotz/graphene-term/pull/501))
- Ein Abschnitt Layouts in den Einstellungen erstellt, benennt und bearbeitet Layouts in einer maßstäblichen Vorschau oder speichert das geöffnete Fenster als Layout. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Bearbeiten Sie Profile und ihre Regeln für den automatischen Wechsel in den Einstellungen: Profile anlegen, duplizieren, umbenennen und löschen, Befehl, Verzeichnis, Variablen, Theme, Schrift und Farben festlegen und die Regeln ordnen. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Layouts: Beschreiben Sie Tabs, Teilungen und was jeder Bereich startet in einer Datei des Ordners `layouts`, um sie in neuen Tabs zu öffnen oder aus dem Fenster zu erfassen. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Öffnen Sie beim Start ein Layout mit `graphene --layout <name>`, oder wählen Sie, was ein Start öffnet: ein Standardlayout, eine Auswahlliste, die letzte Sitzung oder ein leeres Fenster. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Öffnen Sie ein Layout oder einen Bereich eines Profils über das Menü neben dem + der Tableiste, die Befehlspalette oder ein eigenes Tastenkürzel. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Profile können ein eigenes Design und eigene Farben festlegen: Ihre Bereiche übernehmen sie, zum Beispiel einen roten Hintergrund für die Produktion. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Profile: Benennen Sie Befehl, Verzeichnis und Umgebungsvariablen in einer Datei des Ordners `profiles` und wählen Sie in den Einstellungen das Profil neuer Bereiche. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Profile können eine eigene Schrift und Größe festlegen: Ihre Bereiche verwenden sie, und der Zoom eines Bereichs kommt obendrauf. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Regeln können Farben und Schrift eines Bereichs selbst umschalten, je nach Benutzer, ssh-Rechner, Verzeichnis oder laufendem Befehl: zum Beispiel ein roter Hintergrund, solange Sie root sind. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Exportiere die ausgewählten Befehlsblöcke oder den letzten als Markdown, farbiges HTML, ANSI-Text oder PNG-Bild aus einem Fenster mit Vorschau (Ctrl+Shift+Alt+S oder Kontextmenü). ([#504](https://github.com/marmotz/graphene-term/pull/504))
- Speichere exportierte Befehlsblöcke aus dem Exportfenster in einer Datei. ([#504](https://github.com/marmotz/graphene-term/pull/504))
- Wählen Sie mit Shift oder Ctrl + Klick auf die Statusbalken mehrere Befehlsblöcke aus und kopieren oder klappen Sie sie gemeinsam ein. ([#504](https://github.com/marmotz/graphene-term/pull/504))

### Änderungen

- Mehrere Hinweise können gleichzeitig erscheinen, oben im Fenster gestapelt: ein Konfigurationsfehler verdeckt den Neustart- oder Update-Hinweis nicht mehr. ([#499](https://github.com/marmotz/graphene-term/pull/499))
- Die Einstellung `window.startup` ersetzt `window.restore_session`; eine vorhandene Konfiguration wird beim Start angepasst. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Die Befehlspalette und das Snippet-Popup haben breitere Ränder, und visuelle Effekte verzerren das Snippet-Popup nicht mehr. ([#504](https://github.com/marmotz/graphene-term/pull/504))

### Fehlerbehebungen

- Korrigiert einige Gruppenbezeichnungen in den Einstellungen auf britischem Englisch. ([#503](https://github.com/marmotz/graphene-term/pull/503))
- Konfigurationsdateien, die symbolische Verknüpfungen sind, etwa in ein Dotfiles-Repository, bleiben beim Speichern durch Graphene Verknüpfungen und werden neu geladen, wenn sich ihr Ziel ändert. ([#505](https://github.com/marmotz/graphene-term/pull/505))

</details>

## 0.7.0 - 2026-12-11

### Neuerungen

- Snippets: Speichern Sie Ihre Befehle, ordnen Sie sie in den Einstellungen und fügen Sie sie mit `Ctrl+Shift+S` oder über die Befehlspalette ein, wobei Sie ihre Parameter `{{name}}` ausfüllen.
- Visuelle Effekte: die Optik eines alten Röhrenbildschirms, ein gleitender oder weich blinkender Cursor oder eigene WGSL-Shader.
- Nach einem Update listet ein **Versionsprotokoll** im Hilfe-Panel die Änderungen auf; Sie können es jederzeit erneut öffnen oder in den Einstellungen abschalten.
- Starten Sie Graphene neu, ohne Ihre Programme zu beenden, mit `graphene --restart` oder über die Befehlspalette.

### Änderungen

- Die Einstellungen sind übersichtlicher, mit Symbolen, gruppierten Kästen und kürzeren Erklärungen; die Tastenkürzel stehen jetzt im Abschnitt **Tastatur**.

### Fehlerbehebungen

- Nach einem Neustart oder beim Zurückholen eines abgelösten Fensters erscheint der Terminalinhalt wieder wie zuvor, einschließlich Fortschrittsbalken und anderer an Ort und Stelle neu gezeichneter Ausgaben.
- Am Prompt wählt `Ctrl+A` nur Ihren Befehl aus, beim Kopieren eines mehrzeiligen Befehls in fish entstehen keine zusätzlichen Leerzeichen mehr, und der Einstellungen-Tab merkt sich Ihre Position.

<details>
<summary>Alle Änderungen</summary>

### Neuerungen

- Nach einem Update öffnet sich das Hilfe-Panel im **Versionsprotokoll**, das auflistet, was sich seit der zuletzt gestarteten Version geändert hat: zuerst die Neuerungen, inkompatible Änderungen auf einem hervorgehobenen Banner, jede Gruppe mit eigenem Symbol, und ein Link zum gesamten Verlauf. Die Seite steht auch im Seitenmenü des Hilfe-Panels. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Neue Einstellung **Neuerungen nach einem Update anzeigen** (`updates.whats_new`, standardmäßig an): Schalten Sie sie aus, damit Graphene beim ersten Start einer neueren Version die Liste der Änderungen nicht mehr öffnet. Sie benötigt kein Netzwerk, auch wenn die Update-Suche ausgeschaltet ist. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Öffnen Sie das gesamte Versionsprotokoll jederzeit erneut: mit der Aktion **Versionsprotokoll** der Befehlspalette (kein Standardkürzel), über das Seitenmenü des Hilfe-Panels oder mit einer Schaltfläche unter den Einstellungen **Aktualisierungen**. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Starten Sie Graphene auf Wunsch neu, ohne Ihre Programme zu beenden: Führen Sie `graphene --restart` in einem beliebigen Terminal aus oder die neue Aktion „Restart Graphene“ der Befehlspalette. Die verbundenen Fenster öffnen sich mit ihren Tabs, Bereichen und laufenden Programmen wieder. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Legen Sie Ihre Snippets im neuen Abschnitt Snippets des Einstellungs-Tabs an und bearbeiten Sie sie: Snippet-Ordner hinzufügen, Ordner, Dateien und Snippets anlegen und ein Formular mit Befehl, Parametern und Details ausfüllen. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Fügen Sie gespeicherte Befehle, die Snippets, über die Befehlspalette ein: Ctrl+Shift+S listet die Snippets des aktuellen Verzeichnisses, und Enter setzt eines an den Prompt. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Snippets mit {{name}}-Parametern öffnen vor dem Einfügen ein Popup: Füllen Sie jeden Wert (er beginnt mit seinem Standardwert) im Befehl selbst aus und drücken Sie Enter. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Wählen Sie Cursor- und Fenstereffekte in den Einstellungen, im neuen Abschnitt Effekte ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Geben Sie dem Fenster das Aussehen eines alten Röhrenbildschirms oder wenden Sie Ihren eigenen WGSL-Shader darauf an: Setzen Sie window im Abschnitt [effects]. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Zwei Cursor-Effekte, standardmäßig aus (cursor im Abschnitt [effects]): glide lässt den Cursor an seine neue Stelle gleiten, fade macht sein Blinken weich. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Schreiben Sie einen eigenen Cursor-Effekt als WGSL-Shader: Geben Sie seinen Pfad im Abschnitt [effects] an, beim Speichern wird er neu geladen. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Die Befehlspalette hat einen Eintrag «Snippet einfügen», der die Liste Ihrer Snippets öffnet. ([#498](https://github.com/marmotz/graphene-term/pull/498))

### Änderungen

- In den Einstellungen hat jeder Abschnitt der Liste ein Symbol, und die Liste hebt sich mit eigenem Hintergrund ab. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- Der Cursor-Effekt lässt sich auch im Abschnitt Cursor der Einstellungen wählen, der Fenster-Effekt und sein Bereich im Abschnitt Fenster. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- Die Tastenkürzel gehören jetzt zum Abschnitt **Tastatur** der Einstellungen, unter den Einstellungen der Tastatur. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- Die Einstellungen jedes Abschnitts stehen in Rahmen, mit Titeln bei Fenster, Benachrichtigungen und Quick terminal, und kürzeren Erklärungen. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- Der Abschnitt Snippets des Einstellungs-Tabs zeigt Kategorien statt Dateien: Wählen Sie einen Speicherort, suchen Sie, ordnen Sie Snippets in Kategorien und Unterkategorien ein, verschieben Sie sie und klappen Sie die optionalen Felder in den Erweiterten Optionen ein. ([#496](https://github.com/marmotz/graphene-term/pull/496))
- Die Parameter eines Snippets werden jetzt im Befehl selbst ausgefüllt, in einem einzigen Popup, das die Werte farbig, den aktiven Parameter und seine Hilfe zeigt. ([#498](https://github.com/marmotz/graphene-term/pull/498))
- Das Snippet-Popup übernimmt die visuellen Effekte des Terminals: Der Fenstereffekt bedeckt es und der Cursoreffekt folgt seinem Textcursor. ([#498](https://github.com/marmotz/graphene-term/pull/498))

### Fehlerbehebungen

- Nach einem Neustart (Update, Absturz) oder dem Zurückholen eines abgetrennten Fensters kehrt der Terminalinhalt so zurück, wie er war, einschließlich dessen, was Programme an Ort und Stelle neu zeichnen (Fortschrittsbalken, Download-Anzeigen). ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Der Einstellungs-Tab merkt sich Ihre Position: Bei der Rückkehr sehen Sie denselben Abschnitt, dieselbe Bildlaufposition, den Filter der Tastenkürzel, die aufgeklappten Gruppen und die eingeklappten Snippet-Ordner. ([#493](https://github.com/marmotz/graphene-term/pull/493))
- Strg+A am Prompt wählt jetzt nur den eingegebenen Befehl aus, ohne den Prompt-Text davor. ([#495](https://github.com/marmotz/graphene-term/pull/495))
- In fish enthält das Kopieren eines mehrzeiligen Befehls nicht mehr die Leerzeichen, die fish vor den folgenden Zeilen zeichnet. ([#495](https://github.com/marmotz/graphene-term/pull/495))

</details>

## 0.6.1 - 2026-12-07

### Sicherheit

- Ein Programm unter Ihrem Benutzerkonto kann Graphene nicht mehr mit einer manipulierten JSON-Nachricht auf dem Multiplexing-Socket zum Absturz bringen (serde_json 1.0.157, Sicherheitshinweise RUSTSEC-2026-0649 und RUSTSEC-2026-0650).

### Fehlerbehebungen

- Nach einer falsch gestellten Systemuhr sucht Graphene beim nächsten Start wieder nach Updates.

<details>
<summary>Alle Änderungen</summary>

### Fehlerbehebungen

- Nach einer falschen Systemuhr sucht Graphene beim nächsten Start wieder nach Updates, statt zu schweigen, bis das gespeicherte Datum verstrichen ist. ([#456](https://github.com/marmotz/graphene-term/pull/456))
- Sicherheit: Ein Programm, das das Benutzerkonto teilt, kann Graphene nicht mehr mit einer manipulierten JSON-Nachricht auf dem Multiplexing-Socket zum Absturz bringen, die bisher die Verschachtelungsgrenze des Parsers umging, bis der Stack überlief. Der JSON-Parser wird auf serde_json 1.0.157 aktualisiert, womit die Advisories RUSTSEC-2026-0649 und RUSTSEC-2026-0650 behoben sind. ([#458](https://github.com/marmotz/graphene-term/pull/458))

</details>

## 0.6.0 - 2026-12-06

### Neuerungen

- Hilfe direkt in Graphene: das durchsuchbare Benutzerhandbuch (`Ctrl+Shift+F1`), eine Übersicht Ihrer Tastenkürzel (`Ctrl+Shift+?`), eine Willkommensseite, gelegentliche Tipps und eine Beschreibung jeder Einstellung.
- Das Benutzerhandbuch gibt es jetzt auf Spanisch, Deutsch und Italienisch, von einer KI übersetzt und noch nicht geprüft.
- Unter Arch Linux lässt sich Graphene aus dem AUR installieren (`graphene-term-bin`).

### Änderungen

- Nach einem Update bietet ein Banner den Neustart an, und alle Fenster sowie das Schnellterminal kehren mit ihren Tabs und laufenden Programmen in der neuen Version zurück.
- Das Linux-Archiv einer Version heißt jetzt `graphene-v<version>-x86_64-linux-gnu.tar.gz`, ohne `unknown`.

### Fehlerbehebungen

- Unter Linux lassen sich nach einem Update, das das laufende Programm ersetzt hat, wieder neue Fenster und das Schnellterminal öffnen; das Öffnen eines Fensters übernimmt nicht mehr die Tabs des Schnellterminals und hinterlässt kein leeres Fenster.
- Der Einstellungen-Tab zeigt den richtigen Mauszeiger, und die Schaltflächen des Banners sowie `Ctrl+Shift+Q` funktionieren dort. Texte der Oberfläche verlieren keine von der Schrift verbundenen Buchstaben mehr, etwa das i in „fi“.

<details>
<summary>Alle Änderungen</summary>

### Neuerungen

- Beenden Sie das Schnellterminal mit `graphene --quick-quit` oder mit **Quit the quick terminal** in seiner Befehlspalette und seinem Kontextmenü. Es fragt nach einer Bestätigung, wenn noch ein Programm läuft. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Starten Sie Graphene aus dem Fenster neu, sobald eine neuere Version installiert ist: Ein Banner bietet das in jedem Fenster und im Schnellterminal an, und die Tabs kehren mit ihren weiterlaufenden Programmen in der neuen Version zurück. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Arch-Linux-Nutzer können Graphene mit `paru -S graphene-term-bin` (oder `yay`) aus dem AUR installieren und neue Versionen mit ihren Systemupdates erhalten. ([#450](https://github.com/marmotz/graphene-term/pull/450))
- Die Tastenkürzelliste der Einstellungen ist nach Kategorien gruppiert (Tabs, Bereiche, Zwischenablage, Blöcke, Scrollen und Suche, Schrift, Anwendung): Jede Gruppe lässt sich über ihre Überschrift, die ihre Anzahl zeigt, auf- und zuklappen, „Alle aufklappen“ und „Alle zuklappen“ stehen neben dem Filter, und ein Filter klappt die Gruppen auf, in denen er Aktionen findet. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- Beim ersten Start öffnet sich das Hilfefenster mit einer kurzen Willkommensseite zu den wichtigsten Funktionen und ihren Tastenkürzeln. Öffnen Sie sie erneut mit Willkommensseite in der Befehlspalette oder schalten Sie sie mit dem neuen Hilfe-Abschnitt der Einstellungen (help.tips) ab. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Jede Einstellung im Einstellungs-Tab sagt jetzt, was sie bewirkt, und nennt ihren Standardwert, mit einem Link Mehr erfahren, der das Hilfefenster bei dieser Einstellung öffnet. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Hin und wieder erscheint unten rechts im Fenster ein kurzer Tipp, wenn eine Funktion nützlich wird, etwa nach Ihrer ersten Teilung, einem langen Befehl oder einem langen Hochscrollen: was sie bewirkt, ihre Tastenkürzel und ein Link zu ihrer Hilfe. Jeder Tipp erscheint nur einmal; schalten Sie sie mit help.tips = false ab. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Drücken Sie Strg+Umschalt+?, um im Hilfefenster eine Übersicht aller Tastenkürzel zu öffnen, mit Ihren eigenen Änderungen, gruppiert und filterbar, und einer Schaltfläche Bearbeiten, die die Tastenkürzel-Einstellungen öffnet. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Lesen Sie das Benutzerhandbuch, ohne Graphene zu verlassen: Strg+Umschalt+F1 oder Hilfe in der Befehlspalette öffnet es in einem in der Größe veränderbaren Bereich rechts im Fenster, auf der zuletzt gelesenen Seite. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Durchsuchen Sie das Hilfefenster: Das Feld unter seinen Schaltflächen findet einen Text auf allen Seiten des Handbuchs, unabhängig von Groß-/Kleinschreibung und Akzenten, und öffnet den gewählten Abschnitt mit hervorgehobenen Treffern. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Die Befehlspalette zeigt jetzt unter ihrem Namen an, was die ausgewählte Aktion bewirkt, und F1 öffnet ihren Abschnitt des Benutzerhandbuchs im Hilfefenster. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Das Hilfefenster ist besser lesbar, mit klareren Überschriften, Code, Tabellen und Links, und eine Schaltfläche in seiner Kopfzeile wechselt zwischen hellem und dunklem Design. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Das Benutzerhandbuch ist jetzt auf Spanisch, Deutsch und Italienisch verfügbar, im Hilfefenster und online, von einer KI übersetzt und noch nicht geprüft. ([#454](https://github.com/marmotz/graphene-term/pull/454))

### Änderungen

- Nach einem Update kehren jedes geöffnete Fenster und das Schnellterminal mit ihren Tabs und laufenden Programmen in der neuen Version zurück, sobald eines davon neu startet oder ein Fenster der neuen Version geöffnet wird. Sie verlieren ihre Bereiche nicht mehr. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Das Linux-Archiv einer Version heißt jetzt `graphene-v<version>-x86_64-linux-gnu.tar.gz`, ohne `unknown`. ([#453](https://github.com/marmotz/graphene-term/pull/453))

### Fehlerbehebungen

- Unter Linux kann ein Graphene, das lief, als ein Update seine ausführbare Datei ersetzte, wieder neue Fenster öffnen und das Schnellterminal starten. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Das Öffnen eines Fensters nimmt nicht mehr die Tabs eines laufenden Schnellterminals mit, und ein im Hintergrund gehaltenes Fenster, das bereits zurückgeholt wurde, öffnet an seiner Stelle kein leeres Fenster mehr. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Über dem Einstellungs-Tab nimmt der Zeiger sofort die Form dessen an, was darunter liegt (Pfeil, Hand, Textcursor in einem Feld), statt den Textcursor des Terminals dahinter verborgen zu halten, bis das Fenster den Fokus verliert. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- Der Einstellungs-Tab zeigt über seinen Titeln und Beschriftungen den Pfeilzeiger statt des Textcursors; ihr Text lässt sich weiterhin auswählen. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- Strg+Umschalt+Q (Beenden) funktioniert jetzt, während der Einstellungs-Tab angezeigt wird. ([#451](https://github.com/marmotz/graphene-term/pull/451))
- Oberflächentexte verlieren keine von der Schrift verbundenen Buchstaben mehr, etwa das i von „fi“ in einem Tab-Titel oder einem Menü. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Die Schaltflächen des Banners funktionieren, während der Einstellungs-Tab angezeigt wird. ([#454](https://github.com/marmotz/graphene-term/pull/454))

</details>

## 0.5.1 - 2026-12-04

### Änderungen

- Wenn Graphene seinen Laufzeitordner ablehnt, nennt das Banner den Ordner und den Grund, und bei einem zu langen Banner bleiben die Schaltflächen erreichbar.

### Fehlerbehebungen

- Strengerer Umgang mit Dateien: Ein Ordner für Sockets und Skripte, der ein symbolischer Link ist oder einem anderen Benutzer gehört, wird abgelehnt, ein zu offener wird für andere Benutzer geschlossen, und Fehler zu Kitty-Bildern beschreiben keine lokalen Dateien mehr.
- Desktop-Benachrichtigungen sind in ihrer Häufigkeit begrenzt, damit ein Programm in einer Schleife den Desktop nicht mehr überflutet; die Grenze lässt sich in den Einstellungen ändern.
- Ein großes Einfügen hält die anderen Fenster nicht mehr auf, und das Zurückholen eines Fensters mit langer Ausgabe behält den Übertragungsspeicher nicht mehr belegt.

<details>
<summary>Alle Änderungen</summary>

### Änderungen

- Wenn Graphene seinen Laufzeitordner ablehnt (ein symbolischer Link, kein Ordner oder ein Ordner eines anderen Benutzers), nennt das Banner der Fenster, die ihre Programme selbst ausführen, den Ordner und den Grund. Ein für das Fenster zu langes Banner wird jetzt mit einer Ellipse abgeschnitten, sodass seine Schaltflächen erreichbar bleiben. ([#323](https://github.com/marmotz/graphene-term/pull/323))

### Fehlerbehebungen

- Kitty-Bilder: Wenn die Datei oder der gemeinsame Speicher eines Bildes nicht verwendet werden kann, erhalten Programme immer denselben Fehler, wie es das Protokoll verlangt, sodass er keine lokalen Dateien mehr beschreibt. Ein Pfad, der während des Ladens des Bildes durch einen symbolischen Link ersetzt wird, wird abgelehnt. ([#319](https://github.com/marmotz/graphene-term/pull/319))
- Der Ordner der Sockets und der Shell-Integrationsskripte wird jetzt abgelehnt, wenn er ein symbolischer Link ist oder einem anderen Benutzer gehört, und ein eigener, zu offener Ordner wird für andere Benutzer geschlossen, statt die Shell-Integration zu deaktivieren. ([#323](https://github.com/marmotz/graphene-term/pull/323))
- Ein Fenster, das auf einmal viel sendet, etwa beim Einfügen großer Texte, hält die anderen Fenster und ihre Programme nicht mehr auf. ([#324](https://github.com/marmotz/graphene-term/pull/324))
- Das Zurückholen eines abgelösten Fensters mit langer Ausgabe lässt Graphene nicht mehr den für die Übertragung genutzten Speicher festhalten. ([#324](https://github.com/marmotz/graphene-term/pull/324))
- Begrenzung der an den Desktop gesendeten Benachrichtigungen: Ein Programm, das in einer Schleife Benachrichtigungen oder das Klingeln auslöst, überflutet ihn nicht mehr. Jeder Bereich kann 5 Benachrichtigungen hintereinander senden, danach eine pro Sekunde, und die letzte geht nie verloren, solange der Bereich geöffnet und ungesehen bleibt. Der Zähler am Fenstersymbol und die Aufmerksamkeitsanfragen folgen derselben Grenze. Ändern Sie sie im Abschnitt Benachrichtigungen des Einstellungs-Tabs oder mit `burst_count` und `per_second` in `[notifications.rate_limit]`; `per_second = 0` schaltet sie ab. ([#325](https://github.com/marmotz/graphene-term/pull/325))
- Fehler, die keine Spur hinterließen, werden jetzt im Protokoll festgehalten: ein abgelehnter Designwechsel oder ein Terminal, das nicht geweckt werden kann, als Warnungen, und nebensächliche (ein nicht lesbarer Designordner, eine nicht löschbare temporäre Datei, der nicht antwortende Hintergrundserver) auf der Debug-Stufe. ([#329](https://github.com/marmotz/graphene-term/pull/329))
- Wenn ein Programm nicht in die Zwischenablage schreiben kann (OSC 52) oder die Zwischenablage für ein Einfügen nicht gelesen werden kann, schreibt Graphene jetzt eine Warnung in sein Protokoll, statt stillschweigend zu scheitern. ([#329](https://github.com/marmotz/graphene-term/pull/329))
- Eine aus dem Quellcode gebaute Version teilt ihren Hintergrundprozess nicht mehr mit einer installierten Version: Ihre Programme laufen weiter, wenn ihr Fenster schließt, statt dass das Banner meldet, sie würden beendet. ([#330](https://github.com/marmotz/graphene-term/pull/330))

</details>

## 0.5.0 - 2026-11-28

### Neuerungen

- Abgelöste Fenster: Ein Multiplexing-Server erlaubt es, sie später zurückzuholen.
- Tastatur und Eingabe: das kitty-Tastaturprotokoll, modifyOtherKeys und Unterstützung für Eingabemethoden (IME).
- Die Oberfläche gibt es auf Spanisch, Deutsch und Italienisch, mit regionalen Varianten und Formaten.
- Durchsuchen Sie den Verlauf eines Bereichs, stellen Sie die Schriftgröße je Bereich ein und halten Sie das Fenster mit `-E` nach einem Programm offen.
- Das Schnellterminal lässt sich ein- oder ausschalten und wird mit der Sitzung wiederhergestellt; eine Schaltfläche „+“ fügt in den Einstellungen ein Tastenkürzel hinzu.

### Fehlerbehebungen

- Die Blocknavigation kann den aktuellen Block auswählen, und das Schnellterminal stürzt nach einer Größenänderung in den Einstellungen nicht mehr ab.

<details>
<summary>Alle Änderungen</summary>

### Neuerungen

- **mux:** Multiplexing-Server, abgelöste Fenster und erneutes Anbinden ([#286](https://github.com/marmotz/graphene-term/pull/286))
- **keyboard:** Kitty-Tastaturprotokoll und modifyOtherKeys ([#285](https://github.com/marmotz/graphene-term/pull/285))
- **input:** Unterstützung für Eingabemethoden (IME) ([#284](https://github.com/marmotz/graphene-term/pull/284))
- **i18n:** Fluent-Dateien, regionale Varianten und Formate, Spanisch, Deutsch und Italienisch ([#283](https://github.com/marmotz/graphene-term/pull/283))
- **quick-terminal:** Schalter zum Aktivieren des Schnellterminals hinzugefügt ([#282](https://github.com/marmotz/graphene-term/pull/282))
- **search:** Suche im Verlauf des Bereichs ([#278](https://github.com/marmotz/graphene-term/pull/278))
- **settings:** Inline-Schaltfläche „+“ zum Hinzufügen eines Tastenkürzels ([#274](https://github.com/marmotz/graphene-term/pull/274))
- **cli:** hält das Fenster nach dem Programm mit -E offen ([#272](https://github.com/marmotz/graphene-term/pull/272))
- **pane-font-size:** Schriftgröße pro Bereich ([#271](https://github.com/marmotz/graphene-term/pull/271))
- **quick-terminal:** stellt das Schnellterminal mit der Sitzung wieder her ([#270](https://github.com/marmotz/graphene-term/pull/270))

### Änderungen

- **input:** verlinkt die Verlaufssuche aus dem Abschnitt der Eingabemethoden ([#287](https://github.com/marmotz/graphene-term/pull/287))
- **agents:** verlangt, bei jeder Änderung die Dokumentation und die READMEs zu aktualisieren ([3246bcd](https://github.com/marmotz/graphene-term/commit/3246bcdad6d477e96fcfdfb16980de2c7a68abdc))

### Fehlerbehebungen

- **blocks:** die Blocknavigation wählt den aktuellen Block aus ([#281](https://github.com/marmotz/graphene-term/pull/281))
- **quick-terminal:** stürzt nach einer Größenänderung in den Einstellungen nicht mehr ab ([#269](https://github.com/marmotz/graphene-term/pull/269))

</details>

## 0.4.0 - 2026-11-26

### Neuerungen

- Stellen Sie die Sitzung beim Start wieder her und starten Sie das Schnellterminal mit der Sitzung.
- Die Einstellungen erscheinen in einem Tab des Fensters, und Befehlsblöcke sind durchscheinende Karten.

### Fehlerbehebungen

- `--help` zeigt die Hilfe, unbekannte Argumente werden abgelehnt; das Schnellterminal in voller Höhe bleibt neben den Desktop-Leisten, und sein Bildschirm wird aus einer Liste gewählt.

<details>
<summary>Alle Änderungen</summary>

### Neuerungen

- **blocks:** durchscheinende Blockkarten ([#253](https://github.com/marmotz/graphene-term/pull/253))
- **quick-terminal-autostart:** startet das Schnellterminal mit der Sitzung ([#254](https://github.com/marmotz/graphene-term/pull/254))
- **session-restore:** stellt die Sitzung beim Start wieder her ([#241](https://github.com/marmotz/graphene-term/pull/241))
- **settings:** zeigt die Einstellungen in einem Tab des Fensters ([#264](https://github.com/marmotz/graphene-term/pull/264))

### Fehlerbehebungen

- **cli:** zeigt die Hilfe mit --help und lehnt unbekannte Argumente ab ([#265](https://github.com/marmotz/graphene-term/pull/265))
- **quick-terminal:** hält das Schnellterminal in voller Höhe neben den Desktop-Leisten ([#262](https://github.com/marmotz/graphene-term/pull/262))
- **settings:** Bildschirm des Schnellterminals aus einer Liste wählen ([#242](https://github.com/marmotz/graphene-term/pull/242))

</details>

## 0.3.0 - 2026-11-22

### Neuerungen

- Aufklappbares Schnellterminal.
- Desktop-Benachrichtigungen, Zähler für Ungesehenes und eine Fortschrittsanzeige (OSC 9;4).
- Ligaturen und OpenType-Funktionen der Schrift sowie eine Suche in der Liste der Tastenkürzel.

<details>
<summary>Alle Änderungen</summary>

### Neuerungen

- **quick-terminal:** ausklappbares Schnellterminal ([#240](https://github.com/marmotz/graphene-term/pull/240))
- **progress:** Fortschrittsanzeige OSC 9;4 ([#239](https://github.com/marmotz/graphene-term/pull/239))
- **font:** Ligaturen und OpenType-Funktionen ([#238](https://github.com/marmotz/graphene-term/pull/238))
- **notifications:** Desktop-Benachrichtigungen und Zähler für Ungesehenes ([#237](https://github.com/marmotz/graphene-term/pull/237))
- **settings:** Suche in der Tastenkürzelliste nach Name oder Kürzel ([#235](https://github.com/marmotz/graphene-term/pull/235))

</details>

## 0.2.1 - 2026-11-21

### Änderungen

- Schnellere Darstellung und schnellerer Start.

<details>
<summary>Alle Änderungen</summary>

### Änderungen

- schnelleres Rendern und Starten, große Module aufgeteilt ([#168](https://github.com/marmotz/graphene-term/pull/168))

</details>

## 0.2.0 - 2026-11-20

### Neuerungen

- Editor für eigene Themes.
- Senden Sie Ihre Eingaben an mehrere Bereiche (`Ctrl+Shift+B`) und bewahren Sie Ihre Tastenkürzel in einer eigenen Datei `keybindings.toml` auf.

<details>
<summary>Alle Änderungen</summary>

### Neuerungen

- Editor für eigene Designs ([#167](https://github.com/marmotz/graphene-term/pull/167))
- Eingabe an alle Bereiche (Strg+Umschalt+B) ([#158](https://github.com/marmotz/graphene-term/pull/158))
- eigene Datei keybindings.toml ([#157](https://github.com/marmotz/graphene-term/pull/157))

### Änderungen

- öffentliche Dokumentation und Terminalvergleich ([#151](https://github.com/marmotz/graphene-term/pull/151))

### Fehlerbehebungen

- **update:** benachrichtigt Entwicklungsbuilds nicht mehr über ihre eigene veröffentlichte Version ([bb8bdaa](https://github.com/marmotz/graphene-term/commit/bb8bdaa7fb61ebc45f67923af69358876255a211))

</details>

## 0.1.3 - 2026-11-18

### Neuerungen

- Bereiche mit der Maus neu anordnen.

<details>
<summary>Alle Änderungen</summary>

### Neuerungen

- Bereiche mit der Maus neu anordnen ([#138](https://github.com/marmotz/graphene-term/pull/138))

</details>

## 0.1.2 - 2026-11-18

### Fehlerbehebungen

- Abgebrochene und leere Befehlszeilen erhalten einen eigenen Block, und Bereiche am Rand lassen sich über den gegenüberliegenden Trenner in der Größe ändern.
- Verbesserte Paketierung der App und verbesserter Shell-Start unter macOS.

<details>
<summary>Alle Änderungen</summary>

### Neuerungen

- animierter Faltpfeil in der Karte ([#131](https://github.com/marmotz/graphene-term/pull/131))

### Änderungen

- Shell-Injection-Tests plattformunabhängig gemacht ([#123](https://github.com/marmotz/graphene-term/pull/123))

### Fehlerbehebungen

- abgebrochene und leere Befehlszeilen erhalten einen eigenen Block ([#132](https://github.com/marmotz/graphene-term/pull/132))
- Randbereiche vom gegenüberliegenden Teiler aus in der Größe ändern ([#122](https://github.com/marmotz/graphene-term/pull/122))
- **macos:** verbessert das Verpacken der App und den Shell-Start ([706d569](https://github.com/marmotz/graphene-term/commit/706d569da57474b3c09c9ffcd303d39c450c6a1e))

</details>

## 0.1.1 - 2026-11-16

### Fehlerbehebungen

- Die veröffentlichten Linux-Pakete sind korrigiert: Sie werden unter Ubuntu 24.04 gebaut, und das Arch-Paket akzeptiert Prüfsummen mit Pfaden.

<details>
<summary>Alle Änderungen</summary>

### Fehlerbehebungen

- **release:** baut Linux-Pakete auf ubuntu-24.04 ([#121](https://github.com/marmotz/graphene-term/pull/121))
- **arch:** akzeptiert Release-Prüfsummen mit Pfaden ([#120](https://github.com/marmotz/graphene-term/pull/120))

</details>

## 0.1.0 - 2026-11-15

### Neuerungen

- Erste Version: ein Terminalemulator mit GPU-Darstellung, mit Tabs, geteilten Bereichen, Befehlspalette und Kontextmenüs.
- Befehlsblöcke und ein komfortabler Eingabeeditor am Prompt.
- Bilder im Terminal, anklickbare Links, Mausmeldungen an Programme sowie Mausauswahl mit Kopieren und Einfügen.
- Ein Einstellungsfenster mit sofortigem Neuladen und Systemdarstellung, ein Update-Banner und Builds für macOS.

<details>
<summary>Alle Änderungen</summary>

### Neuerungen

- **release:** macOS-Builds und kategorisierte Release-Notes hinzugefügt ([1eadb44](https://github.com/marmotz/graphene-term/commit/1eadb44782498233919d775dac61af8d2f1966e9))
- Kontextmenüs für Bereiche und Tabs hinzugefügt ([#111](https://github.com/marmotz/graphene-term/pull/111))
- **settings:** schließt das Einstellungsfenster mit Escape ([#110](https://github.com/marmotz/graphene-term/pull/110))
- **palette:** listet nur die Befehle auf, die der aktuelle Kontext erlaubt ([#108](https://github.com/marmotz/graphene-term/pull/108))
- **settings:** bearbeitbares Einstellungsfenster hinzugefügt ([#106](https://github.com/marmotz/graphene-term/pull/106))
- Konfigurationseinstellungen, Hot-Reload und Systemdarstellung ([#91](https://github.com/marmotz/graphene-term/pull/91))
- Inline-Bilder und anklickbare Links ([#84](https://github.com/marmotz/graphene-term/pull/84))
- Tabs, geteilte Bereiche und Befehlspalette ([#83](https://github.com/marmotz/graphene-term/pull/83))
- reicher Eingabeeditor an der Eingabeaufforderung ([#82](https://github.com/marmotz/graphene-term/pull/82))
- **blocks:** Befehlsblöcke, ein Terminal pro Block ([#81](https://github.com/marmotz/graphene-term/pull/81))
- Mausberichte ([#61](https://github.com/marmotz/graphene-term/pull/61))
- Banner für Update-Benachrichtigungen ([#60](https://github.com/marmotz/graphene-term/pull/60))
- **selection:** löscht die Auswahl nur, wenn sich ihr Text wirklich ändert ([4f78a86](https://github.com/marmotz/graphene-term/commit/4f78a8638043f0c839bd13cac6559a01733e46b9))
- **selection:** automatisches Scrollen beim Ziehen über die Rasterränder hinaus ([2797e76](https://github.com/marmotz/graphene-term/commit/2797e76c84b9121f81f99909db54f62f75cc3b67))
- **selection:** Mausauswahl, Kopieren und Einfügen der primären Auswahl hinzugefügt ([c8b4b83](https://github.com/marmotz/graphene-term/commit/c8b4b8397b0a2bd7d3275bdf37e1c0b76a9cdee2))
- **selection:** hebt ausgewählte Zellen im Frame hervor ([56bed15](https://github.com/marmotz/graphene-term/commit/56bed1553f8df1037ae2a52c12825575af56dc5c))
- **selection:** Auswahlhilfen und Pixel-zu-Zelle-Geometrie hinzugefügt ([99296e1](https://github.com/marmotz/graphene-term/commit/99296e10106250b6ac5143e2d115c018b2aeae1a))
- erster GPU-Terminalemulator ([20b0585](https://github.com/marmotz/graphene-term/commit/20b0585f3ad1c4b6ca0bd9ab25827d9654a43d94))

</details>
