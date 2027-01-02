[English](../en/command-blocks.md) · [Français](../fr/command-blocks.md) · [Español](../es/command-blocks.md) · [Italiano](../it/command-blocks.md)

# Befehlsblöcke

Mit zsh, bash oder fish fasst Graphene jeden Befehl und seine Ausgabe zu einem
**Block** zusammen: einer Karte mit einem farbigen Balken, der zeigt, ob der Befehl
erfolgreich war, und die Sie auswählen, kopieren und einklappen können.

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

- [Shell-Integration](#shell-integration)
- [In einer integrierten Shell getippte Shells](#in-einer-integrierten-shell-getippte-shells)
- [Shells ohne die Integration](#shells-ohne-die-integration)
- [SSH-Sitzungen](#ssh-sitzungen)
- [Blöcke](#blöcke)
- [Kopfzeile](#kopfzeile)
- [Einen Block auswählen](#einen-block-auswählen)
- [Einen Befehl oder seine Ausgabe kopieren](#einen-befehl-oder-seine-ausgabe-kopieren)
- [Einklappen](#einklappen)
- [Lesezeichen](#lesezeichen)
- [Blättern](#blättern)
- [Im Verlauf suchen](#im-verlauf-suchen)

## Shell-Integration

Blöcke müssen wissen, wo jeder Befehl beginnt und endet. Graphene erfährt das aus einem
kleinen Integrationsskript, das es beim Start in Ihre Shell lädt.

- **Unterstützte Shells**: zsh, bash und fish, gelesen aus der Umgebungsvariable
  `SHELL`.
- **Nichts zu installieren**: Ihre Dotfiles (`.zshrc`, `.bashrc`, `config.fish`...)
  werden nicht verändert und wie gewohnt geladen. Prompt-Themes wie powerlevel10k
  funktionieren weiter.
- **Die Shell, die Graphene startet**, ist integriert, ebenso die Hosts, die Sie von
  dort mit `ssh` erreichen (siehe [SSH-Sitzungen](#ssh-sitzungen)), die
  [Shells, die Sie dort tippen](#in-einer-integrierten-shell-getippte-shells), und jene, die
  Sie [mit `sudo`](#mit-sudo-geöffnete-shells),
  [`su`](#mit-su-geöffnete-shells) oder
  [in einem Container](#in-einem-container-geöffnete-shells) öffnen. Eine andere darin
  gestartete Shell (etwa `kubectl exec`) bekommt Blöcke, wenn sie die Standardmarken
  sendet (siehe
  [Shells in einer integrierten Shell](#shells-in-einer-integrierten-shell)).
- **macOS**: Die Shell startet als Login-Shell, wie in Terminal.app. Die Bash des
  Systems (3.2) bekommt Blöcke, aber nicht den [Eingabeeditor](input-editor.md); zsh,
  der Standard von macOS, wird voll unterstützt.
- Andere Shells (nushell, xonsh...) laufen normal. Sie bekommen Blöcke, wenn sie die
  Standardmarken senden (siehe [Shells ohne die Integration](#shells-ohne-die-integration)).

Um die Shell ohne die Integration zu starten, setzen Sie
`GRAPHENE_SHELL_INTEGRATION=0` in der Umgebung von Graphene:

```bash
GRAPHENE_SHELL_INTEGRATION=0 graphene
```

## In einer integrierten Shell getippte Shells

Tippen Sie `bash`, `zsh` oder `fish` in einer integrierten Shell: Die neue Shell ist
ebenfalls integriert, ohne dass etwas einzurichten ist. Ihre Befehle bilden vollständige
Blöcke mit Befehlszeile, Status, Verzeichnis, Kopieren, erneutem Ausführen, Suche im
Verlauf und dem [Eingabeeditor](input-editor.md). Das gilt auch für die Shells, die Sie von
dort aus starten, und auf einem mit `ssh` erreichten Host.

- **Was integriert wird**: eine Shell, die Sie selbst benutzen, allein oder mit `-i`, `-l`
  oder `--login` (bei fish auch `-P` und `--private`). Mit allem anderen (ein Skript, `-c`,
  eine andere Option), in einer Pipe oder in einem Skript läuft der Befehl so, wie Sie ihn
  getippt haben.
- **Der erste Block** ist der des getippten Befehls (`bash`): Er endet, wenn die neue Shell
  startet. Die folgenden Blöcke sind die dieser Shell, bis sie sich beendet.
- **Ihre Einrichtung hat Vorrang**: Eine eigene Funktion namens `bash`, `zsh` oder `fish`
  bleibt unangetastet, und `command bash` startet eine gewöhnliche Shell. Eine anders
  gestartete Shell (über ihren Pfad, etwa `/bin/bash`, oder mit `exec`) ist eine
  gewöhnliche.
- **Benachrichtigung**: Keine meldet das Ende der getippten Shell.
- **Abschalten**: Entfernen Sie den Haken bei **Sub-Shells integrieren** im Abschnitt
  **Verlauf** des [Einstellungsfensters](configuration.md#einstellungsfenster), oder
  setzen Sie [`scrollback.subshell_integration`](configuration.md#scrollback) auf `false`.
  Das gilt ab dem nächsten Befehl, auch in bereits offenen Shells.

Eine Startdatei der neuen Shell, die sie ersetzt (`exec fish` am Ende der `~/.bashrc`),
lässt sie ohne Blöcke: Tippen Sie dort `command bash`, oder schalten Sie die Einstellung
ab.

### Mit sudo geöffnete Shells

Eine in einer integrierten Shell mit `sudo` geöffnete Shell ist ebenfalls integriert, ohne
dass etwas einzurichten ist: `sudo -i`, danach bildet jeder getippte Befehl einen
vollständigen Block, ebenso eine dort getippte `bash`.

- **Was integriert wird**: `sudo -i`, `sudo -s`, `sudo bash` (oder `zsh`, `fish`),
  `sudo su` und `sudo su -`, auch für einen anderen Benutzer (`sudo -u benutzer -i`,
  `sudo su - benutzer`), wenn die zu öffnende Shell bash, zsh oder fish ist. Jede andere
  Verwendung von `sudo` (ein Befehl, `-l`, `-v`, `-k`, `-e`, `-b`, eine andere Option,
  eine Pipe, ein Skript) läuft so, wie Sie sie getippt haben. `sudo su` braucht das `su`
  von util-linux, wie `su` unten, und `sudo -u benutzer su` wird nicht integriert.
- **Passwort**: `sudo` fragt wie gewohnt danach, einmal.
- **Ihre sudoers-Regeln gelten**: `sudo` soll dieselbe Shell oder dasselbe `su` wie
  getippt ausführen, mit Argumenten, die die Integration starten. Eine Regel, die auch
  diese Argumente festlegt (etwa `/bin/bash ""`), lehnt sie ab: Tippen Sie dort
  `command sudo`. Die Protokolle von `sudo` zeigen diese längere Befehlszeile.
- **Nichts bleibt zurück**: Die Skripte werden in Ordner unter `/tmp` kopiert, die beim
  Ende der Shell entfernt werden. Weder in Ihrem persönlichen Ordner noch in dem des
  anderen Benutzers wird etwas geschrieben.
- **Als Login-Shell**: `sudo -i` startet im persönlichen Ordner des Benutzers und liest
  dessen Login-Dateien. In bash verlassen Sie sie mit `exit` oder `Ctrl+D`: `logout` und
  `~/.bash_logout` funktionieren dort nicht, und es gilt der PAM-Dienst von `sudo` statt
  `sudo-i`.
- **Ihre Einrichtung hat Vorrang**: Eine eigene Funktion oder ein eigener Alias namens
  `sudo` wird so verwendet, wie Sie ihn geschrieben haben (`alias sudo='sudo '` behält die
  Integration), und `command sudo` öffnet eine gewöhnliche Shell. Dieselbe Einstellung
  schaltet es ab.

### Mit su geöffnete Shells

Eine in einer integrierten Shell mit `su` geöffnete Shell ist ebenfalls integriert, ohne
dass etwas einzurichten ist: `su -`, danach bildet jeder getippte Befehl einen
vollständigen Block.

- **Was integriert wird**: `su`, `su -` (oder `su -l`, `su --login`), `su benutzer` und
  `su - benutzer`, wenn die Shell dieses Benutzers bash, zsh oder fish ist. Alles andere
  (`-c`, `-s`, `-p`, eine andere Option, eine Pipe, ein Skript) läuft so, wie Sie es
  getippt haben.
- **Nur Linux**: das `su` von util-linux, das die meisten Distributionen mitliefern. Mit
  einem anderen (macOS, BSD, BusyBox, shadow) läuft `su` so, wie Sie es getippt haben;
  siehe [Shells in einer integrierten Shell](#shells-in-einer-integrierten-shell).
- **Passwort**: `su` fragt wie gewohnt danach, einmal.
- **Nichts bleibt zurück**: Wie bei `sudo` werden die Skripte in Ordner unter `/tmp`
  kopiert, die am Ende der Shell entfernt werden.
- **Login-Dateien**: Mit `su -` werden die Login-Dateien des Benutzers (etwa
  `/etc/profile` oder `~/.bash_profile`) unter Umständen zweimal gelesen.
- **Ihre Einrichtung hat Vorrang**: Eine eigene Funktion oder ein eigener Alias namens
  `su` wird so verwendet, wie Sie ihn geschrieben haben, und `command su` öffnet eine
  gewöhnliche Shell. Dieselbe Einstellung schaltet es ab.

### In einem Container geöffnete Shells

Eine aus einer integrierten Shell mit `docker` oder `podman` in einem Container geöffnete
Shell ist ebenfalls integriert, ohne etwas einzurichten: `docker exec -it mein-container
bash`, und jeder getippte Befehl bildet einen vollständigen Block.

- **Was integriert wird**: `exec -it`, `run -it` und `compose exec` (auch als
  `container exec` und `container run` geschrieben), mit `docker` oder `podman`, wenn Sie
  `bash`, `zsh` oder `fish` nennen, allein oder mit Pfad, höchstens mit `-i`, `-l` oder
  `--login`. Die üblichen Optionen (`-u`, `-w`, `-e`, `--name`, `-v`, `--rm`, `--context`,
  `-f`...) bleiben erhalten.
- **Was so läuft, wie Sie es getippt haben**: ein anderer Befehl oder eine andere Shell
  (`sh`), ein Skript oder `-c`, ohne Terminal (`-t` fehlt, `compose exec -T`), ein
  abgekoppelter Container (`-d`), eine Pipe, ein Skript, eine Option, die Graphene nicht
  kennt, und `compose run`.
- **Images mit Entrypoint**: `run` wird nur für ein bereits auf Ihrem Rechner vorhandenes
  Image ohne `ENTRYPOINT` integriert, und ohne `--entrypoint` oder `--pull=always`: Ein
  Entrypoint bekäme die für die Integration hinzugefügten Argumente. `exec` auf dem
  laufenden Container ist integriert.
- **Im Container**: Seine Blöcke sind die eines anderen Rechners: Sie zeigen den Namen des
  Containers oder Dienstes, und ihre Pfade sind nicht anklickbar.
- **Was der Container braucht**: `sh`, `base64` und ein beschreibbares `/tmp`, in dem die
  Skripte bleiben, solange die Shell läuft. Sonst bekommen Sie die einfache Shell.
- **Befehlszeile des Containers**: Die Engine startet die von Ihnen genannte Shell, mit
  Argumenten, die die Integration starten. `docker ps` und `docker inspect` zeigen sie bei
  einem Container von `run`.
- **Ihre Einrichtung hat Vorrang**: Eine eigene Funktion oder ein eigener Alias namens
  `docker` oder `podman` wird so benutzt, wie Sie sie geschrieben haben, ebenso
  `sudo docker`. `command docker` öffnet eine einfache Shell. Dieselbe Einstellung schaltet
  die Integration ab.

## Shells ohne die Integration

Viele Shells können mit den Standardsequenzen OSC 133 markieren, wo ein Befehl beginnt und
endet. In einer Shell, die Graphene ohne seine Integration startet, trennt Graphene die
Blöcke an diesen Marken.

- **nushell**: nichts einzurichten, es sendet die Marken standardmäßig.
- **bash oder zsh ohne die Integration**: Senden Sie die Marken selbst, wie unten.
- **Was ein solcher Block hat**: die Trennung zwischen den Befehlen, Status und Dauer,
  Einklappen, Kopieren, [Lesezeichen](#lesezeichen), Export,
  [strukturierte Ansicht](#strukturierte-ansicht), [Filtern](#eine-ausgabe-filtern) und
  Trigger.
- **Was er nicht hat**: den [Eingabeeditor](input-editor.md), den
  [Blockverlauf](#blockverlauf) und das [erneute Ausführen](#einen-befehl-erneut-ausführen).
  Beim Kopieren des Befehls wird die letzte Zeile des Blockkopfs genommen.
- Gelesen werden nur der Beginn (`133;C`) und das Ende (`133;D`) eines Befehls, nie die
  Marken des Prompts, die Prompt-Themes umschreiben.
- In einer Shell mit der Integration, die ihre Blöcke selbst trennt, werden die Marken,
  die sie sendet, ignoriert. Gelesen werden sie in den
  [darin gestarteten Shells](#shells-in-einer-integrierten-shell).
- Die Marken sind nicht authentifiziert: Eine Datei, die sie enthält und angezeigt wird,
  trennt ebenfalls Blöcke.

Für bash 4.4 oder neuer, in `~/.bashrc`:

```bash
PS0='\e]133;C\a'
PROMPT_COMMAND='printf "\033]133;D;%s\007" "$?"'
```

Für zsh, in `~/.zshrc`:

```zsh
preexec() { print -n '\e]133;C\a' }
precmd() { print -n "\e]133;D;$?\a" }
```

Zum Abschalten deaktivieren Sie **Blöcke aus Standardmarken** im Abschnitt **Verlauf** des
[Einstellungsfensters](configuration.md#einstellungsfenster) oder setzen Sie
[`scrollback.standard_marks`](configuration.md#scrollback) auf `false`. Ein bereits offener
Block endet weiterhin an seiner Marke.

### Shells in einer integrierten Shell

Auch eine Shell, die ein Befehl einer integrierten Shell startet, etwa
`kubectl exec`, wird in Blöcke geteilt, wenn sie die Marken sendet. Das funktioniert auch in
einer [SSH-Sitzung](#ssh-sitzungen). Die
[Shells, die Sie tippen](#in-einer-integrierten-shell-getippte-shells), und die
mit [`sudo`](#mit-sudo-geöffnete-shells),
[`su`](#mit-su-geöffnete-shells) oder [in einem Container](#in-einem-container-geöffnete-shells)
geöffneten brauchen nichts davon.

- **Ab ihrem ersten Befehl**: Der Block des äußeren Befehls (`su`) endet dort, und die
  folgenden Blöcke sind die der inneren Shell, bis der äußere Befehl endet.
- **Was die inneren Blöcke haben**: dasselbe wie in einer
  [Shell ohne die Integration](#shells-ohne-die-integration).
- **Benachrichtigung**: Die des äußeren Befehls meldet sein Ende, mit Status und
  Gesamtdauer.
- **Vor der ersten Trennung**: Bei einem mehrzeiligen Prompt bleiben seine oberen Zeilen am
  Ende des Blocks des äußeren Befehls, nur beim ersten inneren Befehl.
- Ein Befehl, der vor der ersten Marke nichts ausgegeben hat, wird nicht geteilt.

nushell und fish 4 senden die Marken standardmäßig. Ein bash oder zsh braucht dort die oben
angegebenen Zeilen in seiner eigenen Startdatei, da Graphene sie nicht ändert:

- nach `su` in der `~/.bashrc` oder `~/.zshrc` des Benutzers, zu dem Sie wechseln;
- in einem auf anderem Weg erreichten Container in der `~/.bashrc` des Benutzers des Images, in dessen `Dockerfile`
  ergänzt oder für eine einzelne Sitzung am Prompt eingegeben:

  ```bash
  kubectl exec -it my-pod -- bash
  PS0='\e]133;C\a'
  PROMPT_COMMAND='printf "\033]133;D;%s\007" "$?"'
  ```


### Aktuelles Verzeichnis

Graphene liest das aktuelle Verzeichnis von der Shell, die es gestartet hat. Eine darin
gestartete Shell kann anderswo sein: Sie teilt ihr Verzeichnis mit der Standardsequenz
OSC 7 mit, `file://host/pfad`, die nushell standardmäßig sendet (außer unter Windows).
Dieses Verzeichnis gilt dann für die Titel der Bereiche und Tabs, für neue Tabs und
Bereiche und für die Pfade der Blöcke.

- **Wo es gelesen wird**: in einer Shell ohne die Integration und in einer
  [Shell in einer integrierten Shell](#shells-in-einer-integrierten-shell), von ihrem
  ersten Schnitt bis zu ihrem Ende.
- **Nur dieser Rechner**: Der Host muss leer, `localhost` oder der Name dieses Rechners
  sein, das Verzeichnis eines Containers oder eines entfernten Hosts wird also ignoriert.
- **Verzeichnis, das Sie nicht betreten können** (`/root` nach `sudo -i`): Es gilt weder
  für die Titel noch für neue Tabs, die das Verzeichnis der von Graphene gestarteten Shell
  behalten.
- Wird zusammen mit den Blöcken aus Standardmarken abgeschaltet.

Damit eine bash oder zsh ihr Verzeichnis mitteilt, ersetzen Sie die Zeile, die die
Endemarke sendet:

```bash
PROMPT_COMMAND='printf "\033]133;D;%s\007\033]7;file://%s%s\007" "$?" "$HOSTNAME" "$PWD"'
```

```zsh
precmd() { print -n "\e]133;D;$?\a\e]7;file://$HOST$PWD\a" }
```

## SSH-Sitzungen

Tippen Sie in einer integrierten Shell wie gewohnt `ssh host`: Die Befehle, die Sie auf
dem Host ausführen, bilden Blöcke mit Status, Einklappen, Kopieren und Suche im Verlauf,
und der [Eingabeeditor](input-editor.md) funktioniert dort. Auf dem Host muss nichts
installiert werden. Auch ein vom Host aus gestartetes `ssh` behält die Integration.

- **Auf dem Host**: Die Login-Shell muss zsh, bash oder fish sein, und `base64` muss
  vorhanden sein. Die Shell startet als Login-Shell.
- **Host-Kennzeichnung**: Ein auf einem Host ausgeführter Block zeigt `benutzer@host`
  rechts in seiner [Kopfzeile](#kopfzeile), ohne diese in seiner ersten Zeile, außer
  der Befehl reicht bis dorthin. Die Titel des
  Bereichs und des Tabs werden zu `benutzer@host:verzeichnis`, außer ein Programm setzt
  seinen eigenen Titel.
- **Ohne Blöcke**: Mit einer anderen Shell (sh, ash, nushell...), ohne `base64` oder
  wenn die Skripte nicht geschrieben werden können, meldet ein Hinweis in der Ecke der
  Bereiche **Befehlsblöcke auf benutzer@host nicht verfügbar** mit dem Grund, und die
  Sitzung läuft normal weiter. Ein Klick schließt den Hinweis.
- **Abgebrochene Verbindung**: Geht die Verbindung an der Eingabeaufforderung des Hosts
  verloren (`ssh` endet mit dem Code 255), wird der Block dieser Eingabeaufforderung als
  fehlgeschlagen markiert und behält die Meldung von `ssh`. Von dort aus können Sie [neu verbinden](#neu-verbinden).
- **Reines `ssh`**: `command ssh host` umgeht die Integration für eine Verbindung. Eine
  eigene Funktion `ssh` hat Vorrang vor der von Graphene. Eine Verbindung mit einem
  entfernten Befehl, ohne Terminal (`-T`, `-N`, `-W`, `-f`...) oder so in
  `~/.ssh/config` eingestellt (`RemoteCommand`, `RequestTTY no`) bleibt unverändert,
  ebenso `graphene -e ssh host`.

Was an den Host gesendet wird, hängt vom Modus ab, der für alle Hosts oder je Host im
[Abschnitt `[ssh]`](configuration.md#ssh) der Konfiguration eingestellt wird:

| Modus | Wert | Wirkung |
|---|---|---|
| Im Cache (Standard) | `"cache"` | Die Skripte werden einmal nach `~/.cache/graphene/shell-integration` auf dem Host kopiert und wiederverwendet. Seit 30 Tagen unbenutzte Versionen werden entfernt. |
| Ohne Spuren | `"ephemeral"` | Die Skripte werden bei jeder Verbindung in einen temporären Ordner gesendet, der beim Beenden der Shell entfernt wird. |
| Fragen | `"ask"` | Bei der ersten Verbindung zu einem `benutzer@host` öffnet sich ein Dialog. |
| Aus | `"off"` | Keine Integration: ein reines `ssh`. |

Der Modus und die Ausnahmen je Host lassen sich auch im Abschnitt **SSH** des [Einstellungsfensters](configuration.md#einstellungsfenster) festlegen.

Der Dialog bietet **Im Cache behalten** (`Enter`), **Ohne Spuren** und **Deaktivieren**
an und merkt sich die Wahl in der Konfiguration. `Escape` verbindet ohne Integration und
merkt sich nichts.

Wurde das `ssh` von einem Host aus gestartet, sagt das eine Zeile unter dem Titel:
**Angefordert von user@host**.

### Hosts in der Befehlspalette

Die [Befehlspalette](tabs-and-panes.md#befehlspalette) listet die Hosts aus
`~/.ssh/config` als Einträge **Mit … verbinden** in der Gruppe **SSH-Hosts**; tippen Sie
`ssh`, um nur diese zu sehen.

- Die Namen sind die der `Host`-Zeilen, auch aus eingebundenen Dateien (`Include`).
  Muster (`*`, `?`, `!`) werden nicht aufgelistet. Die Datei wird bei jedem Öffnen der
  Palette gelesen und nie geschrieben.
- Ein Ziel, das nicht in der Liste steht, lässt sich nach `ssh ` eintippen, etwa
  `ssh user@server` oder `ssh ssh://user@server:2222`: Sein Eintrag steht an erster
  Stelle. Es ist ein einzelnes Wort, Optionen werden also nicht angenommen.
- `Enter` oder ein Klick öffnet den Host in einem neuen Tab, mit `Shift` in einem Bereich
  rechts, mit `Alt` (`Option` unter macOS) in einem Bereich darunter. Die Fußzeile der
  Palette nennt diese Tasten. In einem tmux-Tab, oder wenn der Bereich zum Teilen zu
  klein ist, öffnet sich stattdessen ein neuer Tab.
- Der Bereich startet die Shell des Standardprofils ohne den Befehl dieses Profils und
  tippt dort `ssh host` ein: Die oben beschriebene Integration gilt, die Zeile steht im
  Verlauf der Shell, und der Bereich bleibt nach dem Trennen offen.
- Die Regeln des [automatischen Wechsels](profiles-and-layouts.md#automatischer-wechsel)
  gelten wie bei einem eingetippten `ssh`: `host` passt auf den aufgelisteten Namen und auf
  seinen `HostName`, sodass `host ~ "prod*"` Ihren Produktionsrechnern ein eigenes Aussehen
  geben kann.

### Neu verbinden

Wenn `ssh` fehlschlägt oder die Verbindung abbricht (Exit-Code 255), erhält der Block unter seinem
Pfeil zum Einklappen eine Schaltfläche **SSH neu verbinden**. Sie führt dieselbe `ssh`-Befehlszeile
erneut aus, ob Sie sie getippt oder den Host aus der Befehlspalette geöffnet haben. Von selbst wird
nichts erneut versucht.

- Die Schaltfläche sitzt nur am letzten solchen Block und verschwindet, sobald Sie eine andere
  SSH-Verbindung starten.
- Dieselbe Aktion steht in der Befehlspalette, und Sie können ihr als `ssh_reconnect` ein
  Tastenkürzel zuweisen (siehe [Tastenkürzel](keybindings.md)).
- Der Befehl läuft nur an einem Prompt der Shell, in der Sie ihn getippt haben: der lokalen oder der
  des Hosts, von dem aus Sie ein weiteres `ssh` gestartet haben. Wie beim
  [erneuten Ausführen eines Befehls](#einen-befehl-erneut-ausführen) wird das Getippte beiseitegelegt, und eine Meldung
  nennt den Grund, wenn nichts ausgeführt werden kann.
- Ein Block, der für die Schaltfläche zu niedrig ist, hat keine: Nutzen Sie die Befehlspalette oder
  Ihr Tastenkürzel.
- Ein entfernter Befehl, der selbst mit dem Code 255 endet, gefolgt vom Verlassen des Hosts, wird
  für eine abgebrochene Verbindung gehalten.
- Eine Verbindung, die wegen ihrer Optionen ohne Integration läuft (entfernter Befehl, `-N`,
  `-T`...), wird nicht angeboten.

## Blöcke

Jeder Block ist eine Karte mit dem Prompt und dem eingegebenen Befehl, dann seiner
Ausgabe. Der Balken am linken Rand zeigt seinen Status:

| Balkenfarbe | Bedeutung                            |
|-------------|--------------------------------------|
| Gelb        | Der Befehl läuft                     |
| Grün        | Er endete erfolgreich (Exit-Status 0) |
| Rot         | Er schlug fehl (jeder andere Exit-Status) |

Solange sich der Zeiger im linken Rand eines Blocks befindet, wird dessen Balken breiter, auch
bei einem Block ohne Statusfarbe, der Zeiger wird zur Hand und ein Tooltip sagt, was ein
Klick dort bewirkt (siehe [Einen Block auswählen](#einen-block-auswählen)).

Ein fehlgeschlagener Befehl ist auch ohne Farben zu erkennen: Sein Balken ist gestrichelt.
Ein Schalter unter **Fehlgeschlagene Blöcke** im Abschnitt **Blöcke** des
[Einstellungsfensters](configuration.md#einstellungsfenster) schaltet die Striche ab, ebenso
der [Abschnitt `[blocks]`](configuration.md#blocks) der Konfiguration.

Während der Befehl läuft, wird ein von ihm gemeldeter Fortschritt (siehe
[Tabs und Bereiche](tabs-and-panes.md#fortschritt)) auch am unteren Rand seiner Karte
gezeichnet.

Vollbildprogramme (`vim`, `htop`, `less`...) laufen wie gewohnt; ihr Bildschirm wird
nicht in Blöcke geteilt.

## Kopfzeile

Über dem Befehl hat jeder Block, der einen ausführt oder ausgeführt hat, eine Kopfzeile.
Eine leere Eingabezeile und eine mit `Ctrl+C` verworfene Befehlszeile haben keine.

| Element   | Angezeigt                                                           |
|-----------|---------------------------------------------------------------------|
| Exit-Code | Wenn der Befehl fehlgeschlagen ist, als `✗ 1`, links                |
| Dauer     | Wenn er 1 s oder länger lief, etwa `42 s` oder `2 min 13 s`; sie zählt hoch, solange der Befehl läuft |
| Startzeit | Wann der Befehl gestartet wurde, nach der Dauer, etwa `14:32`, mit Datum, wenn es nicht heute war |

Der Einklapp-Pfeil, Symbol und Name des [Lesezeichens](#lesezeichen) und der
[Host](#ssh-sitzungen) eines entfernten Blocks stehen rechts in dieser Zeile. Ist das
Fenster zu schmal, entfällt zuerst die Startzeit, dann die Dauer, und der Exit-Code
bleibt. Ein Block, der höher als das Fenster ist, behält seine Kopfzeile und seinen Befehl
im Blick, während seine Ausgabe blättert.

Solange der Zeiger über einem Block steht, erscheinen rechts in dieser Zeile außerdem
Schaltflächen, jede mit einem Tooltip:

| Schaltfläche                        | Wirkung                                         |
|-------------------------------------|-------------------------------------------------|
| **Block erneut ausführen**          | [Führt den Befehl](#einen-befehl-erneut-ausführen) dieses Blocks erneut aus; verblasst, wenn das nicht geht, der Tooltip nennt den Grund, und fehlt, solange der Befehl läuft |
| **Befehl des Blocks kopieren**      | Kopiert den Befehl dieses Blocks                |
| **Ausgabe des Blocks kopieren**     | Kopiert die Ausgabe dieses Blocks; fehlt, solange der Befehl läuft, und bei einem Befehl ohne Ausgabe |
| **Blockmenü** (`⋯`)                 | Öffnet unter der Schaltfläche nur die Aktionen dieses Blocks; der Rechtsklick bietet auch die des Bereichs |

Rechts davon [wählt ein Kästchen den Block aus](#einen-block-auswählen).

Solange ein Block [überwacht](#bei-jeder-änderung-erneut-ausführen) wird, steht in seiner Kopfzeile
**Überwacht**, rechts mit einer quadratischen Schaltfläche, die die Überwachung beendet und mit wie
ohne Zeiger zu sehen ist. Die Zeile ist für diesen Block auch dann da, wenn alle ihre Elemente
abgeschaltet sind.

Die Kopier-Schaltflächen nehmen nur diesen Block, was auch immer ausgewählt ist.

Die Startzeit liefert die Shell, sie bleibt also erhalten, wenn ein Fenster zurückgeholt
wird; auf einem entfernten Host folgt sie dessen Uhr. Ohne sie (Bash älter als 4.2)
verwendet Graphene die eigene Uhr, und ein in einem zurückgeholten Fenster noch laufender Befehl zeigt keine Laufzeit.

Jedes Element hat einen Schalter im Abschnitt **Blöcke** des
[Einstellungsfensters](configuration.md#einstellungsfenster) und im
[Abschnitt `[blocks]`](configuration.md#blocks) der Konfiguration. Sind alle aus,
verschwindet die Kopfzeile, und Pfeil, Lesezeichen und Host stehen in der ersten Zeile
des Befehls.

## Fehlgeschlagene Befehle

Stoppt einer der häufigsten Fehler einen Befehl, sagen ein oder zwei Sätze unter seinem
Block, was passiert ist, ohne den Assistenten und ohne etwas irgendwohin zu senden. Hilft
ein Befehl bei der Suche nach der Ursache, steht er darunter mit zwei Schaltflächen:
**Einfügen** setzt ihn an die Eingabezeile, wo nichts läuft, bevor Sie `Enter` drücken, und
**Ausführen** startet ihn sofort; das bereits Getippte wird beiseitegelegt und kehrt an der
nächsten Eingabezeile zurück. **Ausführen** fehlt, wenn der Befehl nicht in den Bereich
passt oder verborgene Zeichen enthält und wenn die Shell die getippte Zeile nicht
beiseitelegen kann.

| Fehler                           | Vorgeschlagener Befehl                                     |
|----------------------------------|------------------------------------------------------------|
| Befehl nicht gefunden            | Eine Paketsuche mit `apt`, `dnf`, `pacman`, `zypper` oder `brew`, je nachdem, was Sie haben |
| Zugriff verweigert               | `chmod +x` für ein über seinen Pfad gestartetes Skript, sonst `ls -l` |
| Datei oder Ordner fehlt          | `ls -la` des Ordners, der sie enthalten sollte             |
| Port bereits belegt              | `ss` unter Linux, `lsof` unter macOS, um das Programm zu finden, das ihn nutzt |
| Datenträger voll                 | `df -h`                                                    |

Die Erklärung erscheint nur unter dem letzten fehlgeschlagenen Befehl und verschwindet,
sobald ein weiterer Befehl gelaufen ist (eine leere Zeile oder `Ctrl+C` lassen sie
stehen). Sie ist ausgeblendet, solange ihr Block [eingeklappt](#einklappen) ist, und unter
Vollbildprogrammen. Ihr Text gehört nicht zur Ausgabe: Er lässt sich nicht auswählen, und
Kopien, Exporte und `graphene ctl` lassen ihn weg. Die Schaltflächen lassen sich nur an der Eingabezeile betätigen.

- Fehler werden am Exit-Status und an den Meldungen der Shell und des Systems auf Englisch,
  Französisch, Spanisch, Deutsch und Italienisch erkannt. Ohne Gewissheit wird nichts
  angezeigt.
- Nach einem Befehl auf einem [entfernten Host](#ssh-sitzungen) werden weder Paketsuche
  noch Port-Befehl angeboten, da dieses System unbekannt ist.
- Nötig ist die [Shell-Integration](#shell-integration), wie für die Blöcke selbst.
- `help.tips = false` oder **Tipps und Erklärungen** in den Einstellungen
  schaltet sie aus (siehe [Konfiguration](configuration.md#help)).

## Einen Block auswählen

| Aktion                                    | Mit                                                                           |
|-------------------------------------------|-------------------------------------------------------------------------------|
| Einen Block auswählen                     | Klick auf seine Kopfzeile oder seinen Statusbalken                            |
| Eine Reihe von Blöcken auswählen          | `Shift` + Klick auf eine Kopfzeile oder einen Statusbalken                    |
| Einen Block hinzufügen oder entfernen     | `Ctrl` + Klick (`Cmd` unter macOS) auf eine Kopfzeile oder einen Statusbalken |
| Einen Block hinzufügen oder entfernen     | Klick auf sein Kästchen; `Shift` + Klick wählt eine Reihe aus                 |
| Den vorherigen / nächsten Block auswählen | `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown`                                   |
| Einen Block hinzufügen oder entfernen | **Block auswählen** / **Block abwählen** im Untermenü **Block** des Kontextmenüs |
| Eine Reihe von Blöcken auswählen | **Bis hierher auswählen** im Untermenü **Block** |
| Alle Blöcke auswählen | **Alle Blöcke auswählen** in der Befehlspalette |
| Die Auswahl aufheben | **Auswahl aufheben** im Untermenü **Block**, im Kontextmenü außerhalb eines Blocks oder in der Befehlspalette |

Die Kopfzeile ist außerhalb ihres Kästchens, ihrer Schaltflächen und Symbole anklickbar. Wird von ihr aus
gezogen, wird stattdessen ihr Text ausgewählt, auch mit `Shift`, das die Textauswahl
erweitert.

Auf der Kopfzeile des Blocks unter dem Zeiger erscheint an ihrem rechten Ende, direkt vor
dem Faltpfeil, ein Kästchen. Sobald ein Block ausgewählt ist, zeigen alle Blöcke ihr Kästchen, angehakt bei den
ausgewählten. Ein Klick darauf fügt den Block der Auswahl hinzu oder entfernt ihn, und
`Shift` + Klick wählt alle Blöcke vom zuletzt angeklickten bis zu diesem aus. Ohne
Kopfzeile erscheinen die Kästchen nur, solange Blöcke ausgewählt sind, am Ende der ersten
Zeile jedes Blocks, über deren letzten drei Spalten. Der Prompt und Vollbildprogramme haben
keines, und ein Fenster, das zu schmal für das Kästchen neben dem Exit-Code ist, lässt es
weg.

Solange Blöcke ausgewählt sind, zeigt eine Leiste unten im Bereich ihre Anzahl mit drei
Schaltflächen. **Kopieren** kopiert den Text der ausgewählten Blöcke, **Exportieren**
öffnet das [Exportfenster](#blöcke-exportieren) für sie und ist ausgegraut, solange keiner einen
beendeten Befehl hat, und **Abbrechen** hebt die Auswahl auf. Die Leiste schwebt über den
letzten Zeilen, ohne sie zu verschieben, und ein Programm, das die Maus nutzt, erhält
keinen ihrer Klicks.

Der aktuelle Block, der letzte des Bereichs (der laufende Befehl oder der Prompt, der auf
eine Eingabe wartet), kann ebenfalls ausgewählt werden: `Ctrl+Shift+PageDown` springt
vom letzten beendeten Block zu ihm und wählt ihn direkt aus, wenn kein Block ausgewählt
ist. Auf dem aktuellen Block tut `Ctrl+Shift+PageDown` nichts weiter. Während sein Befehl
läuft, kann der Befehl kopiert werden, seine Ausgabe aber erst, wenn der Befehl beendet
ist. Am Prompt gibt es nichts zu kopieren.

`Shift` + Klick wählt alle Blöcke vom zuletzt (ohne `Shift`) angeklickten bis zu diesem
aus. `Ctrl` + Klick (`Cmd` unter macOS) fügt einen Block der Auswahl hinzu oder entfernt ihn. Ein einfacher
Klick wählt wieder nur einen Block aus, ebenso ein Navigationskürzel, das vom zuletzt
angeklickten Block ausgeht.

Das Kontextmenü eines Blocks und das Menü der Schaltfläche seiner Kopfzeile bieten
dasselbe ohne Tastatur. Beide beginnen bei einem beendeten Block mit **Befehl des Blocks
kopieren**, **Ausgabe des Blocks kopieren** und **Block kopieren** (Befehl, dann Ausgabe) und fassen den Rest in Untermenüs zusammen:
**Block** (erneut ausführen, kopieren, exportieren, einklappen, strukturierte Ansicht,
Filter, Lesezeichen und Auswahl), **Daten** (die Kopien einer [strukturierten
Ansicht](#strukturierte-ansicht)) und **Assistent**. **Block auswählen** fügt ihn der
Auswahl hinzu. **Bis hierher auswählen** wählt ab dem zuletzt angeklickten oder über das
Menü ausgewählten Block aus und ist ausgegraut, solange es keinen gibt. **Alle Blöcke
auswählen** nimmt die beendeten Blöcke und den laufenden Befehl. Diese beiden Aktionen
haben kein Tastenkürzel: Sie können eines als `select_all_blocks` und
`clear_block_selection` belegen (siehe [Tastenkürzel](keybindings.md)).

Die Tastenkürzel zum Kopieren und Einklappen wirken auf die ausgewählten Blöcke. Ohne
ausgewählten Block wirken sie auf den letzten beendeten Block. Bei mehreren Blöcken
werden die kopierten Texte aneinandergehängt, vom ältesten zum neuesten, und das
Einklappen klappt alle ein, oder alle aus, wenn keiner mehr einzuklappen ist. Ein
Rechtsklick auf einen ausgewählten Block wendet das Menü auf die ganze Auswahl an, auf
einen anderen Block nur auf diesen.

## Einen Befehl oder seine Ausgabe kopieren

| Kopieren                               | Mit                                                 |
|----------------------------------------|-----------------------------------------------------|
| Den Befehl des Blocks                  | `Ctrl+Shift+Alt+C` oder **Befehl des Blocks kopieren** im Kontextmenü |
| Die Ausgabe des Blocks                 | `Ctrl+Shift+Alt+O` oder **Ausgabe des Blocks kopieren** im Kontextmenü |
| Der Befehl und seine Ausgabe           | **Block kopieren** im Kontextmenü                                      |

Auch die [Schaltflächen der Kopfzeile](#kopfzeile) kopieren beides, mit der Maus.

Der Text geht in die Zwischenablage, bereinigt wie jede Kopie (siehe
[Auswahl und Zwischenablage](selection-and-clipboard.md#was-kopiert-wird)).

Zu einem Block kann der Assistent befragt werden: siehe [Von einem Block aus](assistant.md#von-einem-block-aus).

## Einen Befehl erneut ausführen

**Block erneut ausführen** im Untermenü **Block** des Rechtsklickmenüs, in der Befehlspalette oder bei den
[Schaltflächen der Kopfzeile](#kopfzeile) führt den Befehl eines Blocks erneut am Prompt aus. Es gibt
dafür kein Tastenkürzel: Sie können eines an `rerun_block` binden (siehe
[Tastenkürzel](keybindings.md)). Die Aktion betrifft einen Block: Sind mehrere ausgewählt, den
neuesten; ohne Auswahl den letzten fertigen Block.

Was Sie am Prompt getippt haben, wird beiseitegelegt und kommt beim nächsten zurück, und der Befehl
landet im Verlauf der Shell, als hätten Sie ihn getippt.

Sie ist nicht verfügbar, Menü und Schaltfläche nennen den Grund, wenn:

- die Shell nicht am Prompt wartet oder keine Integration hat, die das Getippte beiseitelegen kann;
- der Block keinen Befehl hat: ein leerer Prompt oder eine mit `Ctrl+C` abgebrochene Zeile;
- der Prompt auf einem anderen [Host](#ssh-sitzungen) liegt als dem, auf dem der Befehl lief;
- der Befehl versteckte Zeichen oder Steuerzeichen enthält oder mehrere Zeilen, die die Shell einzeln
  ausführen würde.

Die Befehlspalette führt die Aktion nur auf, wenn sie ausgeführt werden kann.

### Im Verzeichnis des Blocks

Ist der Prompt nicht mehr in dem Verzeichnis, in dem der Befehl lief, fragt ein Dialog, wo er
ausgeführt werden soll:

- **Ursprüngliches Verzeichnis** (`Enter`) führt ihn dort aus. Kein `cd` erscheint, weder im Terminal
  noch im Verlauf der Shell, und beim nächsten Prompt ist die Shell wieder im aktuellen Verzeichnis,
  mit ihrem vorherigen Verzeichnis (`cd -`) und dem Exit-Code des Befehls. Ein `cd` des Befehls selbst
  wird damit rückgängig gemacht.
- **Hier ausführen** führt ihn im aktuellen Verzeichnis aus.
- **Abbrechen** (`Escape`) führt nichts aus.

Lässt sich das Verzeichnis nicht betreten, etwa weil es gelöscht wurde, wird nichts ausgeführt und
eine Meldung sagt es.

Eine Shell, die vor dieser Version von Graphene gestartet wurde oder bei der das geklammerte Einfügen
abgeschaltet ist, kann nicht für einen einzelnen Befehl in ein anderes Verzeichnis wechseln: Der
Dialog bietet dann nur **Hier ausführen** an. Bei bash wird der Prompt nach dem Verzeichniswechsel
nicht neu gezeichnet, vor dem Befehl steht also noch das aktuelle Verzeichnis; der Block speichert das
richtige. zsh führt Ihre Hooks beim Verzeichniswechsel (`chpwd`, und `direnv` damit) für diesen
Wechsel nicht aus.

## Bei jeder Änderung erneut ausführen

**Block bei jeder Änderung erneut ausführen** im Untermenü **Block** des Rechtsklickmenüs oder in der Befehlspalette führt
den Befehl eines Blocks jedes Mal erneut aus, wenn sich eine Datei ändert, damit das Ergebnis von
Tests oder eines Builds aktuell bleibt. Es gibt dafür kein Tastenkürzel: Sie können eines an
`watch_block` binden, und an `stop_watch` zum Beenden.

Ein Dialog fragt nach:

- dem **überwachten Verzeichnis**, dem, in dem der Befehl lief, sofern Sie kein anderes eingeben. Ein
  relativer Pfad beginnt dort, und `~` ist Ihr persönliches Verzeichnis;
- dem, was **außerdem zu ignorieren** ist: Muster wie in einer `.gitignore`, eines pro Zeile, etwa
  `*.md` und dann `dist/`.

`Tab` wechselt zwischen den Feldern und `Esc` bricht ab. `Enter` startet aus dem Verzeichnisfeld; in
den Mustern fügt es eine Zeile ein, und `Ctrl+Enter` (`Cmd+Enter` unter macOS) startet. Der Befehl läuft sofort und
danach bei jeder Änderung, sobald die Dateien eine Fünftelsekunde lang unverändert sind. Änderungen
während eines Laufs ergeben danach genau einen weiteren. Jeder Lauf findet im Verzeichnis des Blocks
statt, wie bei [**Ursprüngliches Verzeichnis**](#im-verzeichnis-des-blocks), und ist ein Befehl wie
jeder andere: Er landet im Verlauf der Shell.

Unter dem Ausgangsblock, der bleibt, gibt es für die Läufe nur einen einzigen Block: Jeder ersetzt
den Block des vorherigen Laufs, sobald er startet, und bleibt eingeklappt, wenn jener es war. Ein
Lauf mit [Lesezeichen](#lesezeichen) bleibt erhalten. Die ersetzten Läufe kommen nicht zurück, wenn
das Fenster abgetrennt und wiederhergestellt wird; der [Blockverlauf](#blockverlauf) zeichnet jedoch
jeden von ihnen auf, wenn er eingeschaltet ist.

Von den `.gitignore`-Dateien ausgeschlossene Dateien werden ignoriert, ebenso alles in `.git`.

Ein Befehl, der in eine überwachte Datei schreibt, etwa ein Formatierer oder ein Build, dessen
Ausgabe nicht ignoriert wird, läuft immer wieder. Beenden Sie die Überwachung und starten Sie sie mit
dieser Datei unter **Außerdem ignorieren**.

Die Angabe **Überwacht** steht am Block des letzten Laufs. Die Überwachung endet:

- mit ihrer Schaltfläche, **Überwachung beenden** oben im Rechtsklickmenü, wo immer Sie im Bereich klicken, oder in der Befehlspalette;
- sobald Sie tippen, einfügen, eine Datei ablegen oder Tasten an den Bereich senden;
- wenn der Bildschirm gelöscht wird (`clear`, `Ctrl+L` oder ein überwachter Befehl, der ihn selbst
  löscht);
- wenn die Shell den Host wechselt, mit `ssh` oder zurück;
- wenn der Bereich geschlossen oder das Fenster abgekoppelt oder wiederhergestellt wird;
- wenn das überwachte Verzeichnis entfernt wird oder die Dateien nicht mehr überwacht werden können;
  unter Linux kann ein großer Verzeichnisbaum die Systemgrenze für überwachte Dateien erreichen
  (`fs.inotify.max_user_watches`).

Nur lokale Blöcke lassen sich überwachen, von einem lokalen Prompt aus. Ein Lauf wartet, bis die
Shell am Prompt ist.

Die Benachrichtigung zu einem langen Befehl (siehe [Benachrichtigungen](configuration.md#notifications)) wird bei
einem überwachten Lauf nur gesendet, wenn aus einem Erfolg ein Fehlschlag wird oder umgekehrt.

## Blöcke exportieren

`Ctrl+Shift+Alt+S` oder **Block exportieren…** im Untermenü **Block** des Kontextmenüs (**N Blöcke exportieren…** bei mehreren ausgewählten) öffnet ein Fenster, das die
ausgewählten Blöcke oder den letzten beendeten in der Reihenfolge des Terminals kopiert
oder speichert.
Jeder Block enthält seinen Befehl nach einem `$` (nie den Prompt), seine ganze Ausgabe,
sonst nichts, außer dem, was es [verbirgt](#geheimnisse-verbergen). Ein noch
laufender Befehl wird nicht exportiert.
In einem Bild behält der Balken jedes Blocks die Farbe seines Status.

| Format                                 | Was in die Zwischenablage geht                      |
|----------------------------------------|-----------------------------------------------------|
| **Markdown**                           | Der Text in Codeblöcken                             |
| **HTML**                               | Formatierter Text in den Farben des Designs; ein Texteditor erhält den reinen Text |
| **ANSI-Text**                          | Der Text mit seinen Farbsequenzen                   |
| **PNG-Bild**                           | Ein Bild der Blöcke in den Farben des Designs       |

Das Fenster zeigt eine Vorschau des gewählten Formats und öffnet sich mit dem zuletzt
kopierten oder gespeicherten Format, beim ersten Mal mit Markdown. **Kopieren** schließt
es. **Speichern…** fragt im Systemdialog nach einer Datei, vorgeschlagen als
`graphene-export.md`, `.html`, `.ansi` oder `.png`, schreibt das angezeigte Format hinein
und schließt das Fenster; kann die Datei nicht geschrieben werden, meldet das Fenster es.
`Escape` oder **Schließen** lässt die Zwischenablage und Ihre Dateien unverändert. Ein für
die Grafikkarte zu großes Bild wird nicht gezeichnet: Exportieren Sie weniger Blöcke oder
wählen Sie ein Textformat.

### Geheimnisse verbergen

**Geheimnisse verbergen**, beim ersten Mal angehakt, ersetzt Token, Schlüssel und Passwörter der
Befehle und ihrer Ausgabe durch `[secret 1]`, `[secret 2]`…, mit derselben Nummer für denselben
Wert. Das gilt für die Vorschau und für alle Formate, auch für das Bild, und das Fenster merkt
sich Ihre Wahl wie das Format. Der Inhalt der in einer Ausgabe angezeigten Bilder wird nicht
verborgen. Die [Regeln](configuration.md#secrets), die Geheimnisse erkennen, lassen sich ändern und ergänzen.

**Meine Identität verbergen**, beim ersten Mal nicht angehakt und auf dieselbe Weise gemerkt,
ersetzt Ihren Benutzernamen durch `[user]`, den Namen des Rechners durch `[host]` und Ihr
persönliches Verzeichnis durch `~`. Bei den Blöcken eines entfernten Hosts werden auch dessen
Benutzer, Rechner und persönliches Verzeichnis verborgen; ein aus dem
[Verlauf](#blockverlauf) exportierter Block hat kein entferntes persönliches Verzeichnis, da
es nicht aufgezeichnet wird. Namen werden als ganze Wörter mit derselben Groß- und
Kleinschreibung gesucht; `root` und Namen mit weniger als drei Zeichen bleiben stehen.

Die Vorschau der Textformate unterstreicht, was verborgen ist, und Sie können es korrigieren:

| Um                                               | Tun Sie dies                                      |
|--------------------------------------------------|---------------------------------------------------|
| Den ursprünglichen Wert zu lesen                 | Auf eine unterstrichene Stelle zeigen             |
| Den Wert anzuzeigen, dann gestrichelt unterstrichen | Darauf klicken                                 |
| Ihn wieder zu verbergen                          | Auf den gestrichelt unterstrichenen Wert klicken  |
| Eine Passage zu verbergen                        | Sie markieren, dann **Auswahl verbergen**         |

Eine Korrektur gilt für jedes Vorkommen des Werts, in allen Formaten und nur für den laufenden
Export: Der nächste beginnt wieder mit den beiden Kästchen. Das Bild lässt sich nicht
korrigieren: Korrigieren Sie in einem Textformat und wählen Sie dann **PNG-Bild**.

Die Erkennung findet nicht alles: Prüfen Sie die Vorschau vor dem Teilen. Das Kopieren eines
Befehls oder seiner Ausgabe außerhalb dieses Fensters verbirgt nichts.

## Blöcke vergleichen

Um zu sehen, was sich zwischen zwei Ausführungen geändert hat, etwa zwischen zwei Testläufen
oder zwei Plänen, wählen Sie die beiden Blöcke aus (`Ctrl` + Klick auf ihre Kopfzeilen, `Cmd`
unter macOS) und dann **Ausgaben vergleichen** im Untermenü **Block** des Kontextmenüs oder in
der Befehlspalette. Nur zwei beendete Befehle desselben Bereichs lassen
sich zusammen auswählen.

Ein einzelner beendeter Block lässt sich auf zwei weitere Arten vergleichen, von denselben
Stellen aus:

- **Mit vorheriger Ausführung vergleichen** vergleicht ihn mit der letzten früheren
  Ausführung desselben Befehls im selben Bereich, im selben Ordner und auf demselben Host.
  Hat der Bereich keine, wird sie im [Blockverlauf](#blockverlauf) gesucht, sofern er
  eingeschaltet ist, und eine Nachricht meldet, wenn es auch dort keine gibt. Ohne den
  Verlauf ist der Eintrag im Menü ausgegraut, wenn der Bereich keine vorherige Ausführung
  hat; mit einem Kürzel meldet es eine Nachricht.
- **Zum Vergleich markieren** auf einem Block und dann **Mit markiertem Block vergleichen**
  auf einem anderen vergleicht die beiden, auch aus einem anderen Bereich oder Tab des
  Fensters. Ein Fenster hält eine einzige Markierung: Einen anderen Block zu markieren
  ersetzt sie, und sie verschwindet mit ihrem Block (Bereich geschlossen, Block aus dem
  Verlaufspuffer verdrängt oder im Verlaufsfenster gelöscht).

Ausführungen früherer Sitzungen werden auch im [Verlaufsfenster](#verlaufsfenster) markiert
und verglichen.

Aus der Befehlspalette oder über ein Kürzel wirken diese Aktionen auf den ausgewählten Block,
sonst auf den zuletzt beendeten. Keine von ihnen hat ein Standardkürzel: Weisen Sie
`compare_blocks`, `compare_previous`, `mark_for_compare` und `compare_with_marked` eines zu
(siehe [Tastenkürzel](keybindings.md)).

Der Vergleich öffnet sich in einem eigenen Tab namens `Diff:` mit dem Befehl des neueren
Blocks. Der ältere Block steht links in der Kopfzeile, der neuere rechts, jeweils mit Befehl,
Verzeichnis, Host, Startzeit, Exit-Status und Laufzeit. Darunter zeigt eine Leiste die
hinzugefügten (`+`) und entfernten (`−`) Zeilen und die Schaltflächen, danach folgt der
Unterschied der beiden Ausgaben:

- Eine entfernte Zeile beginnt mit `-`, eine hinzugefügte mit `+`; in einer geänderten Zeile
  sind die geänderten Zeichen hervorgehoben.
- Gleiche Abschnitte sind eingeklappt, bis auf drei Zeilen um jeden Unterschied: Klicken Sie
  auf „n identische Zeilen“, um einen auszuklappen.
- Nur die Ausgaben werden verglichen, ohne ihre Farben und ihre Leerzeichen am Zeilenende.
  Zeilen werden nicht umbrochen: Scrollen Sie seitwärts oder nutzen Sie die Pfeiltasten,
  `PageUp`, `PageDown`, `Home` und `End`.

Die Leiste bietet außerdem:

| Schaltfläche | Wirkung |
|-----------------------------|-----------------------------------------------------------------|
| **Zurück** / **Weiter** | Springt zum vorherigen oder nächsten Unterschied, der links markiert wird, wie `p` und `n`. Die Zahl daneben zeigt, bei welchem Sie sind |
| **Einspaltig** / **Nebeneinander** | Zeigt die entfernten Zeilen über den hinzugefügten in einer Spalte, oder die ältere Ausgabe links und die neuere rechts, die gemeinsam seitwärts scrollen. Ihre Wahl wird gemerkt |
| **Seiten tauschen** | Setzt jede Ausgabe an die Stelle der anderen: Hinzugefügtes erscheint als entfernt |
| **Datum, Dauer und Kennungen ignorieren** | Lässt beim Vergleich weg, was sich von einem Lauf zum nächsten ändert. Anfangs aus; Ihre Wahl wird gemerkt |
| **Diff kopieren** | Kopiert den ganzen Vergleich als Unified Diff, von der linken zur rechten Seite, jede mit ihrem Befehl und ihrer Startzeit benannt. Bei identischen Ausgaben gibt es nichts zu kopieren |

Ist **Datum, Dauer und Kennungen ignorieren** angehakt, werden die Zeilen verglichen ohne:

- Datumsangaben (`2027-01-31`, `31/01/2027`, Syslog `Jan  3 08:09:10`) und Uhrzeiten, samt
  Sekundenbruchteil und Zeitzone;
- Dauern wie `450ms`, `1.23s`, `2m 3s` oder `4.5 seconds`;
- Kennungen: UUIDs, `0x…`-Adressen, Hashes aus mindestens sieben Hexadezimalzeichen mit
  Ziffern und Buchstaben sowie Prozesskennungen (`pid=123` oder drei und mehr Ziffern in
  eckigen Klammern wie `sshd[1234]`).

Zeilen, die sich nur darin unterscheiden, erscheinen als identisch (die einspaltige Ansicht
zeigt den Text der neueren Seite), und in einer geänderten Zeile werden diese Werte nicht
hervorgehoben. Die Erkennung ist fest eingebaut: Sie hat keine Einstellung, und ein Wert, den
sie nicht erkennt, bleibt ein Unterschied.

Der kopierte Diff enthält die Zeilen so, wie sie ausgegeben wurden, mit drei identischen Zeilen
um jeden Unterschied, ob sie auf dem Bildschirm eingeklappt sind oder nicht. Mit ignoriertem
Rauschen enthält er nur die angezeigten Unterschiede, `patch` kann ihn also nicht anwenden.

Der [Verlauf](#blockverlauf) macht die Geheimnisse, die er erkennt, vor dem Schreiben
unkenntlich. Stammt eine Seite aus ihm, werden sie auch auf der anderen Seite unkenntlich
gemacht, damit sie nicht als Unterschiede zählen, und der Tab sagt es.

Dieselben zwei Blöcke erneut zu vergleichen, zeigt ihren Tab. Ein Vergleich behält eine Kopie
beider Blöcke, das Schließen ihres Bereichs ändert ihn also nicht. Schließen Sie ihn wie jeden
Tab, mit seinem `×`, einem Mittelklick oder dem Kürzel zum Schließen eines Tabs; er wird nicht
mit dem Fenster wieder geöffnet.

## Einklappen

Ein eingeklappter Block verbirgt seine Ausgabe hinter einer einzigen Zeile
"n Zeilen ausgeblendet".

| Aktion                                 | Mit                                                 |
|----------------------------------------|-----------------------------------------------------|
| Einen Block ein- / ausklappen          | Klick auf das Winkelsymbol oben rechts auf seiner Karte, `Ctrl+Shift+Z` oder **Block einklappen** / **Block ausklappen** im Untermenü **Block** |
| Einen eingeklappten Block ausklappen   | Klick auf seine Zeile "n Zeilen ausgeblendet"       |
| Alle beendeten Blöcke einklappen oder alle ausklappen | `Ctrl+Shift+Alt+Z`                   |

Eine Ausgabe, die höher als das Fenster ist, wird beim Ende ihres Befehls automatisch
eingeklappt. Klappen Sie sie aus, um sie zu lesen.

## Lesezeichen

Setzen Sie ein Lesezeichen auf einen Block, um ihn in einem langen Verlauf wiederzufinden und zu behalten, wenn der Verlauf voll ist.

| Aktion                                 | Mit                                                 |
|----------------------------------------|-----------------------------------------------------|
| Einen Block markieren oder sein Lesezeichen entfernen | Klick auf das Bandsymbol links vom Winkelsymbol, `Ctrl+Shift+M` oder **Lesezeichen setzen** / **Lesezeichen entfernen** im Untermenü **Block** |
| Den vorherigen / nächsten markierten Block auswählen | `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown` |
| Die markierten Blöcke auflisten                      | `Ctrl+Alt+B`                            |
| Ein Lesezeichen benennen | **Lesezeichen benennen** im Untermenü **Block** oder in der Befehlspalette, oder Doppelklick auf den Namen |

Die Liste zeigt die markierten Blöcke des Bereichs, den neuesten zuerst: den Namen
oder den Befehl, mit seinem Status. Tippen filtert nach Name oder Befehl, `Enter`
springt zum Block.

Das Symbol erscheint auf der Karte unter dem Zeiger und bleibt, ausgefüllt, auf einem markierten Block. Ohne ausgewählten Block wirkt `Ctrl+Shift+M` auf den letzten beendeten Block. Der laufende Befehl wird über sein Symbol markiert oder sobald er ausgewählt ist; sein Lesezeichen bleibt, wenn er endet. An einer leeren Eingabezeile gibt es nichts zu markieren.

Ohne ausgewählten Block wählt `Ctrl+Alt+PageUp` den jüngsten markierten Block aus. Beim letzten markierten Block in einer Richtung bewirkt das Tastenkürzel nichts.

Markierte Blöcke zählen nicht zum Verlauf: Sie haben ein eigenes Limit in Höhe von [`scrollback.lines`](configuration.md#scrollback), eine große Ausgabe kann sie also nicht verdrängen. Über diesem Limit wird der älteste markierte Block verworfen. Das Entfernen eines Lesezeichens verwirft nicht sofort etwas. Lesezeichen, ihre Namen und ihre Blöcke kommen zurück, wenn ein Fenster wieder übernommen wird (siehe [Tabs und Bereiche](tabs-and-panes.md)), und verschwinden mit ihrem Bereich. Ein Lesezeichen, das weniger als eine Sekunde vor einem Absturz gesetzt wurde, kann verloren gehen, ebenso die ältesten markierten Blöcke eines Bereichs jenseits von 32 MiB Ausgabe (vor allem Bilder) und ein Bild, das zuerst in einem entfernten Block gesendet wurde.

Ein Lesezeichen kann einen Namen tragen, muss aber nicht: Beim Markieren wird nie danach gefragt. Der Name wird in einem Feld wie beim Umbenennen eines Tabs eingegeben und erscheint oben rechts auf der Karte neben dem Symbol, auch bei einem eingeklappten Block; fehlt der Platz, wird er mit `…` gekürzt. Einen unmarkierten Block zu benennen markiert ihn. Ein leerer Name lässt das Lesezeichen ohne Namen, und das Entfernen des Lesezeichens löscht ihn.

Ein [Trigger](triggers.md#lesezeichen) kann einen Block auch markieren, wenn die Ausgabe seines Befehls auf ein Muster passt.

## Strukturierte Ansicht

Ist die Ausgabe eines Befehls JSON, JSON Lines, YAML, TOML, CSV, TSV oder eine
in Spalten ausgerichtete Tabelle (`ps`, `docker ps`, `kubectl get`), zeigt seine
Befehlszeile ein Etikett mit dem Format. Die Ansicht ersetzt die Ausgabe im Block und folgt
den Farben des Themes: ein Baum für Dokumente, mit der ersten Ebene ausgeklappt, eine
Tabelle für Zeilen. Einklappen, Blättern, Auswählen und Suchen funktionieren wie im Text.

| Aktion | Womit |
|---|---|
| Die strukturierte Ansicht anzeigen | Klicken Sie auf das Etikett (`JSON`, `CSV`, `Tabelle`...), `Ctrl+Shift+J` oder **Als JSON anzeigen** im Untermenü **Block** |
| Zum Text zurückkehren | Klicken Sie auf das Etikett **Text**, `Ctrl+Shift+J` oder **Text anzeigen** im Untermenü **Block** |
| Knoten ein- oder ausklappen | Klick auf seine Zeile `▸` / `▾` |
| Spalte sortieren: aufsteigend, absteigend, gar nicht | Klick auf ihre Überschrift |
| Zeilen oder Knoten filtern | Klick auf die Zeile **Filter:** oben in der Ansicht, dann tippen |

Ohne ausgewählten Block wirkt `Ctrl+Shift+J` auf den letzten beendeten Block. Jeder Block
öffnet sich als Text. Bei einer Ausgabe von mehr als 1 MiB trägt das Etikett `⚠`: Die
Ansicht kann langsam sein.

### Während der Befehl läuft

CSV, TSV, JSON Lines und ausgerichtete Tabellen werden Zeile für Zeile gelesen: Ihr Etikett
erscheint, sobald zwei vollständige Zeilen ausgegeben sind, und eine offene Ansicht folgt
der Ausgabe, höchstens viermal pro Sekunde. JSON-, YAML- und TOML-Dokumente werden erst
angeboten, wenn der Befehl endet. Die Ansicht bleibt dann mit ihren eingeklappten Knoten,
ihrer Sortierung und ihrem Filter offen, wenn die gesamte Ausgabe dasselbe Format hat;
sonst schließt sie sich. Klicken Sie auf das Etikett des laufenden Befehls, oder wählen Sie
seinen Block aus, um `Ctrl+Shift+J` zu verwenden.

Zahlen werden nach Wert sortiert, Text ohne Beachtung der Groß- und Kleinschreibung, leere
Zellen zuletzt. Der Filter ignoriert die Groß- und Kleinschreibung: Eine Tabelle behält die
Zeilen, bei denen eine Zelle den Text enthält, ein Baum die Knoten, deren Schlüssel oder
Wert ihn enthält, unter ihren ausgeklappten Eltern. Solange der Filter die Tastatur hat,
geht nichts Getipptes an die Shell; `Esc`, `Enter` oder ein Klick anderswo geben sie ihr
zurück. Sonst wählt ein Klick in der Ansicht wie gewohnt Text aus. Beim Schließen der
Ansicht gehen Faltung, Sortierung und Filter verloren.

Ein Rechtsklick in der Ansicht und dann **Daten** kopiert, was unter dem Zeiger liegt, oder die ganze Ausgabe:

| Eintrag | In einem Baum | In einer Tabelle |
|---|---|---|
| Wert kopieren | Der Wert des Knotens, bei Objekten und Arrays als kompaktes JSON | Die Zelle |
| Zeile kopieren | - | Der Datensatz, wie er in der Ausgabe steht |
| Teilbaum kopieren | Das Objekt oder Array als eingerücktes JSON | - |
| Pfad kopieren | Sein Pfad in `jq`-Syntax (`.items[0].name`) | - |
| Alles kopieren | Die Ausgabe, wie geschrieben | Die Ausgabe, wie geschrieben |
| Daten exportieren | JSON, YAML, TOML, CSV oder Markdown, in die Zwischenablage | Ebenso |

Daten exportieren zeigt nur die möglichen Umwandlungen: TOML braucht ein Objekt an der
Wurzel und kein `null`, CSV eine Tabelle oder eine Liste flacher Objekte oder Listen. Mit
Sortierung oder Filter werden die letzten beiden Einträge verdoppelt: **wie angezeigt** (die
gefilterten Zeilen in der sortierten Reihenfolge oder die gefilterten Knoten, im Format der
Ausgabe) und **vollständig** (in der Reihenfolge der Ausgabe). Eine Ausgabe über 1 MiB wird
im Hintergrund umgewandelt und liegt dann in der Zwischenablage.

## Eine Ausgabe filtern

Grenzen Sie die Ausgabe eines Befehls ein, ohne ihn mit `| grep` oder `| jq` erneut
auszuführen: Seine Befehlszeile trägt ein Etikett **Filter**, wenn die Ausgabe mindestens
zwei Zeilen hat oder JSON ist. Der Filter ersetzt die Ausgabe im Block, mit einer Zeile je Schritt und
danach den Zeilen, die alle Schritte passieren, in ihren Farben. Die Ausgabe selbst bleibt
unverändert.

| Aktion | So geht es |
|---|---|
| Den Filter öffnen | Klick auf das Etikett **Filter**, `Ctrl+Shift+L` oder **Ausgabe filtern** im Untermenü **Block** |
| Zum Text zurückkehren | Klick auf das Etikett **Text**, `Ctrl+Shift+L` oder **Text anzeigen** im Untermenü **Block** |
| Einen Textschritt hinzufügen | `Enter` oder Klick auf **+ Text** |
| Einen jq-Schritt hinzufügen, bei JSON oder JSON Lines | Klick auf **+ jq** |
| Einen Schritt entfernen | Klick auf sein `×` |
| Treffer behalten oder ausschließen | Klick auf **behalten** / **ausschließen** |
| Das Muster als Regex lesen | Klick auf `.*` |
| Groß- und Kleinschreibung beachten | Klick auf `Aa` |
| Zeilen um jeden Treffer anzeigen | Klick auf **davor** oder **danach**, dann eine Zahl eingeben |
| Zum nächsten oder vorherigen Feld | `Tab`, `Shift+Tab` |
| Die Tastatur an die Shell zurückgeben | `Escape` oder Klick an eine andere Stelle |
| Die angezeigten Zeilen kopieren | **Ergebnis kopieren** im Untermenü **Block** des Blocks |
| Den entsprechenden Shell-Befehl kopieren | **Als Befehl kopieren** im Untermenü **Block** des Blocks |

Jeder Schritt filtert, was der vorherige übrig lässt, wie eine Kette von `grep`. Ein
Schritt sucht den Text wie eingegeben, ohne Groß- und Kleinschreibung zu beachten, außer
wenn `.*` oder `Aa` eingeschaltet ist; ein eingeschalteter Schalter ist hervorgehoben.
**davor** und **danach** entsprechen `-B` und `-A` von `grep`: Zeilengruppen, die sich
nicht berühren, werden durch `--` getrennt. Eine vom Terminal umgebrochene Zeile zählt als
eine Zeile. Ein Schritt mit leerem Muster wird ignoriert, ebenso einer mit ungültiger
Regex; der Grund steht in seiner Zeile. Der Zähler unter den Schritten nennt die
verbleibenden Zeilen.

Der Filter eines laufenden Befehls (`tail -f`, ein Build) folgt seiner Ausgabe: Die
passenden Zeilen erscheinen, sobald sie geschrieben werden, ohne die Zeile, die gerade noch
geschrieben wird, und der Filter bleibt, wenn der Befehl endet. Ein Block an seinem Ende
folgt den neuen Zeilen; nach oben gescrollt, bleibt er stehen. Eine Änderung an einem
Schritt springt zurück ans Ende. Es gibt keinen Filter, solange ein Vollbildprogramm den
alternativen Bildschirm nutzt (`vim`, `less`), und keinen ohne
[Shell-Integration](#shell-integration), die die Befehle unterscheidet.

Ohne ausgewählten Block wirkt `Ctrl+Shift+L` auf den letzten beendeten Block, oder auf den
laufenden Befehl, wenn es keinen gibt. Solange ein
Feld des Filters die Tastatur hat, geht nichts Getipptes an die Shell. Auswahl und Suche
arbeiten auf den angezeigten Zeilen; das Kopieren der Blockausgabe, der Export und der
Assistent verwenden weiterhin die ganze Ausgabe. Die Schritte bleiben so lange wie der
Block, auch bei geschlossenem Filter, und nichts davon wird auf die Festplatte
geschrieben. Ein Block zeigt seinen Filter oder eine
[strukturierte Ansicht](#strukturierte-ansicht), nicht beides.

**Als Befehl kopieren** liefert den Befehl des Blocks, gefolgt von einem `grep` oder `jq` je Schritt,
um ihn erneut auszuführen oder in ein Skript zu setzen:
`make 2>&1 | grep -F -i error | grep -F -v -i warning`. Ein wörtlicher Schritt wird als
`grep -F` geschrieben, eine Regex als `grep -E`, ein jq-Schritt als `jq '...'`. Mehrere Befehle (`;`, `&&`, `||`, `&`,
mehrere Zeilen) werden zuerst gruppiert, mit `{ ...; }` oder `begin; ...; end`, wenn die
Shell des Bereichs fish ist. Der Eintrag ist ausgegraut, wenn der Befehl nicht bekannt ist.
Prüfen Sie eine Regex, bevor Sie sich darauf verlassen: Der Filter liest nicht genau die
Syntax von `grep -E` (`\d` zum Beispiel ist im Filter eine Ziffer, für `grep -E` aber
nicht).

### jq-Schritte

Bei einer als JSON oder JSON Lines erkannten Ausgabe fügt **+ jq** einen Schritt hinzu, der
ein [jq](https://jqlang.org/manual/)-Programm ausführt, etwa
`.items[] | select(.size > 10) | .name`. jq selbst muss nicht installiert sein. Der Schritt
liest, was die Schritte davor übrig lassen, als Folge von JSON-Werten, und schreibt
eingerücktes JSON ohne die Farben der Ausgabe; die Textschritte danach filtern diesen Text.
Die Programme laufen beim Tippen erneut: Ein unvollständiges oder ungültiges wird
ignoriert, mit dem Grund in seiner Zeile, ebenso eines, das fehlschlägt, ohne etwas zu
schreiben.

Solange das Ergebnis JSON ist, öffnet das Format-Etikett der Befehlszeile (`JSON`,
`JSON lines`) es in der [strukturierten Ansicht](#strukturierte-ansicht); mehrere Werte
erscheinen als Liste. Ein erneuter Klick auf das Etikett oder `Ctrl+Shift+J` führt zum
Filter zurück.

Bei einem laufenden Befehl wartet ein jq-Schritt, solange das JSON unvollständig ist: Er
behält sein letztes Ergebnis und sagt dies in seiner Zeile. **+ jq** wird erst angeboten,
wenn die Ausgabe als JSON erkannt ist: bei einem einzelnen JSON-Dokument, wenn der Befehl
endet.

Die Programme führt [jaq](https://gedenkt.at/jaq/manual/) aus, das sich in einigen Punkten
von jq unterscheidet:

- eine Definition kann sich nicht selbst aufrufen (`def f: ... f ...;`): die eingebauten
  `recurse`, `while`, `until` und `repeat` funktionieren;
- `input`, `inputs`, `import` und `include` stehen nicht zur Verfügung;
- einige Filter und Fehlermeldungen weichen ab, siehe das Handbuch von jaq.

Ein Schritt schreibt höchstens 10 000 Werte, 20 000 Zeilen oder 1 MiB und meldet dann, dass
seine Ausgabe gekürzt wurde; eine Eingabe mit mehr als 256 Verschachtelungsebenen wird
abgelehnt. Ein Programm, das in einer Schleife läuft, ohne etwas zu schreiben
(`repeat(empty)`), oder einen riesigen Wert aufbaut (`[range(1e12)]`), lässt sich nicht
unterbrechen: Die jq-Schritte und laufenden Befehle des Fensters werden bis zu seinem Ende
nicht mehr gefiltert, und es kann viel Speicher belegen. Schließen Sie das Fenster, um es
zu beenden.

## Blättern

Ein Block zeigt höchstens eine Fensterhöhe; eine längere Ausgabe scrollt innerhalb
seiner Karte. Am Anfang oder Ende dieser Ausgabe geht das Scrollen im Verlauf weiter.

| Aktion                                          | Mit                                      |
|-------------------------------------------------|------------------------------------------|
| Den Block unter dem Zeiger oder den Verlauf scrollen | Mausrad                             |
| Den ausgewählten Block oder den Verlauf scrollen | `Shift+PageUp` / `Shift+PageDown`       |
| Anfang / Ende des Verlaufs                      | `Shift+Home` / `Shift+End` (nicht am Prompt) |

## Im Verlauf suchen

`Ctrl+Shift+F` öffnet oben rechts im aktiven Bereich eine Suchleiste. Sie durchsucht
während der Eingabe den ganzen Verlauf des Bereichs und hebt jeden Treffer hervor; der
aktuelle Treffer sticht in einer anderen Farbe hervor (zwei [Designfarben](themes.md),
**Suchtreffer** und **Aktueller Suchtreffer**).

[Trigger](triggers.md#hervorhebung) heben eigene Muster dauerhaft in der Ausgabe hervor,
ohne die Suche zu öffnen.

| Aktion                                 | Mit                                                 |
|----------------------------------------|-----------------------------------------------------|
| Die Suchleiste öffnen oder ihr die Tastatur zurückgeben | `Ctrl+Shift+F` oder **Im Verlauf des Bereichs suchen** in der Befehlspalette |
| Zum älteren / neueren Treffer gehen    | `Enter` / `Shift+Enter` oder die Schaltflächen `↑` / `↓` |
| Die Leiste schließen                   | `Escape` oder die Schaltfläche `×`                  |
| Die Tastatur der Shell zurückgeben, Leiste bleibt offen | Klick in den Inhalt des Bereichs    |
| Die Tastatur der Leiste zurückgeben    | Klick auf die Leiste oder `Ctrl+Shift+F`            |

Das Feld der Leiste wird wie die anderen
[Textfelder](keybindings.md#textfelder) bearbeitet: Cursor bewegen, einen Teil des Textes
markieren, kopieren, ausschneiden und einfügen.

**Treffer.** Die Suche ignoriert standardmäßig Groß- und Kleinschreibung. Drei Schalter
neben dem Feld ändern das:

| Schalter | Wenn aktiv                                                     |
|----------|----------------------------------------------------------------|
| `Aa`     | Groß- und Kleinschreibung werden unterschieden                 |
| `.*`     | Der Text ist ein regulärer Ausdruck (`Ungültiger regulärer Ausdruck` wird angezeigt, solange er nicht gelesen werden kann) |
| `ab`     | Nur ganze Wörter passen                                        |

Ein Treffer kann über eine vom Terminal umgebrochene Zeile reichen.

**Filter.** Zwei Auswahlfelder behalten einen Teil des Verlaufs; klicken Sie auf eines,
um zu seinem nächsten Wert zu gehen:

| Auswahl  | Werte                                                         |
|----------|---------------------------------------------------------------|
| Bereich  | **Alles**, **Befehle** (der Befehlstext, ohne den Prompt), **Ausgaben** |
| Status   | **Alle**, **Erfolge**, **Fehlschläge** (noch laufende Blöcke fehlen in den letzten beiden) |

Ohne [Shell-Integration](#shell-integration) sind sie ausgegraut: Die Suche umfasst dann
den ganzen Verlauf, der nicht in Blöcke geteilt ist.

**Zähler.** Die Leiste zeigt den aktuellen Treffer und die Zahl der Treffer, zum
Beispiel `2/7`. Treffer werden von unten gezählt: `1` ist der neueste. `Enter` geht nach
oben, zu älteren Treffern, und beginnt nach dem ältesten wieder von vorn. Ab 10.000
Treffern zeigt der Zähler `10000+`.

**Zu einem Treffer gehen.** Beim Öffnen der Leiste ist der aktuelle Treffer der neueste
oberhalb des unteren Rands der Ansicht. Das Gehen zu einem Treffer scrollt den Verlauf
oder die Ausgabe seines Blocks, um ihn zu zeigen; ein eingeklappter Block klappt aus,
wenn ein Treffer in seiner Ausgabe zum aktuellen wird. Ausgabe, die bei offener Leiste
hinzukommt, schließt sich den Treffern an, ohne die Ansicht zu bewegen. `Escape` lässt
die Ansicht auf dem zuletzt gezeigten Treffer.

**Das Feld.** `Left` / `Right`, `Home` / `End`, `Backspace`, `Delete` und
`Ctrl+Backspace` (ein Wort löschen; `Alt+Backspace` unter macOS) bearbeiten den Text; `Ctrl+Shift+V` fügt ein, wobei
Zeilenumbrüche zu Leerzeichen werden. Solange die Leiste die Tastatur hat, geht nichts
von Ihrer Eingabe an die Shell, aber die anderen Tastenkürzel von Graphene funktionieren
weiter. Ein schmaler Bereich blendet zuerst die Auswahlfelder aus, dann die Schalter.

**Nicht durchsucht:** die Befehlszeile, die Sie gerade eingeben, und der Bildschirm
eines Vollbildprogramms (`vim`, `less`, `htop`...). Solange ein solches Programm läuft,
tut `Ctrl+Shift+F` nichts, und eine offene Leiste schließt sich.

Tastenkürzel können geändert werden: siehe [Tastenkürzel](keybindings.md).

## Blockverlauf

Graphene kann die beendeten Befehle und ihre Ausgabe aufbewahren, nachdem ihr Bereich
geschlossen wurde. Der Verlauf ist **standardmäßig aus**: Nichts wird auf die Festplatte
geschrieben, bevor Sie ihn einschalten, mit **Verlauf aufzeichnen** im Abschnitt
**Blockverlauf** des [Einstellungsfensters](configuration.md#einstellungsfenster) oder mit
`enabled` in [`[history]`](configuration.md#history).

Für jeden ausgeführten und beendeten Befehl werden aufgezeichnet: die Befehlszeile, ihr
Prompt und ihre ganze Ausgabe mit Farben, der Exit-Code, die Startzeit, die Dauer und das
Verzeichnis. Die Ausgabe ist die, die der Block am Ende des Befehls noch enthält, höchstens
die Zeilen des [Scrollbacks](configuration.md#scrollback); Bilder werden ausgelassen.

**Ein Befehl, der beim Schließen seines Bereichs noch läuft,** wird ebenfalls aufgezeichnet,
als **unterbrochen**: seine bisherige Ausgabe, die bis dahin verstrichene Zeit und kein
Exit-Code, mit derselben Verdeckung und denselben Ausschlüssen. Das betrifft die
Schließvorgänge, die sich [rückgängig machen](tabs-and-panes.md#geschlossene-tabs-und-bereiche-wieder-öffnen) lassen; das Schließen des
Fensters oder seines letzten Bereichs zeichnet nichts weiter auf, ebenso wenig ein Befehl, der
seine Shell beendet (`exit`).

**Ein wieder geöffneter Tab oder Bereich** bekommt seine frühere Ausgabe aus dem Verlauf
zurück: siehe
[geschlossene Tabs und Bereiche wieder öffnen](tabs-and-panes.md#geschlossene-tabs-und-bereiche-wieder-öffnen). Ein Befehl, der noch
lief, ist an seinem Block als **unterbrochen** markiert.

**Erkannte Geheimnisse werden vor dem Schreiben verdeckt.** Schlüssel, Token und
Passwörter, die Graphene in der Befehlszeile, ihrem Prompt und der Ausgabe erkennt, werden
als `[secret 1]`, `[secret 2]`... aufgezeichnet, mit derselben Nummer für denselben Wert in
einem Block. Es sind dieselben, die der [Assistent verdeckt](assistant.md#was-gesendet-wird).

**Die Erkennung ist nicht vollständig**: Ein Geheimnis in einer Form, die Graphene nicht
erkennt, wird unverändert aufgezeichnet.

Nicht aufgezeichnet werden:

- leere und abgebrochene Befehlszeilen;
- die Befehle eines entfernten Hosts in einer [SSH-Sitzung](#ssh-sitzungen), sofern er nicht
  aufgeführt ist (der auf Ihrem Rechner getippte Befehl `ssh` wird aufgezeichnet);
- die Befehle, die Sie ausschließen, siehe unten;
- Befehle, die endeten, während kein Fenster offen war, wenn die Shell keine Startzeit liefert
  (Bash älter als 4.2);
- die Befehle eines [privaten Bereichs oder Tabs](#private-bereiche-und-tabs);
- Befehle einer Shell ohne [Shell-Integration](#shell-integration).

**Befehle, die endeten, während kein Fenster offen war** (ein Fenster, das im
[Multiplexer-Server](tabs-and-panes.md#schließen-und-bestätigung) weiterläuft), werden beim
Zurückholen des Fensters aufgezeichnet, mit denselben Ausschlüssen, wenn sie nach dem
letzten Einschalten des Verlaufs und nach dem letzten **Alles löschen** gestartet wurden und
innerhalb der Altersgrenze liegen. Jeder Befehl wird nur einmal aufgezeichnet, wie oft sein
Fenster auch zurückgeholt wird; ein gelöschter Befehl kommt nicht wieder, und die eines
privaten Bereichs bleiben außen vor. Aufgezeichnet werden kann nur, was Graphene von der
Ausgabe des Bereichs noch behält, und nichts, wenn verloren ging, was sich das Fenster zu
dem Bereich gemerkt hatte.

**Entfernte Hosts werden einzeln hinzugefügt.** Schreiben Sie unter **Aufgezeichnete
SSH-Hosts** oder in `hosts` jeden als `user@host`, genau so, wie die
[Kopfzeile](#kopfzeile) seiner Blöcke ihn zeigt (Benutzer und Host, die `ssh` aus seiner
Konfiguration auflöst, kein Alias). Nur Blöcke einer [SSH-Sitzung](#ssh-sitzungen) mit
Integration haben einen Host.

**Ausschlüsse** halten bestimmte Befehle heraus:

- **Ausgeschlossene Befehle** (`exclude_commands`): Muster, die mit der ganzen Befehlszeile
  verglichen werden, `*` steht für beliebigen Text. `vault *` schließt `vault kv get api` aus,
  aber nicht `sudo vault status`; `*--password*` schließt jede Zeile mit `--password` aus.
- **Ausgeschlossene Ordner** (`exclude_directories`): die in diesen Ordnern oder ihren
  Unterordnern ausgeführten Befehle. Schreiben Sie einen vollständigen Pfad oder einen, der
  mit `~/` beginnt; `~` ist Ihr persönlicher Ordner auf diesem Rechner, schreiben Sie für
  einen Ordner eines entfernten Hosts also den vollständigen Pfad.

Ohne Integration (`command ssh host`, ein Host mit einer anderen Shell, **Deaktivieren** im
Dialog) bleibt alles, was eine `ssh`-Sitzung ausgibt, in einem einzigen **lokalen** Block, dem
des Befehls `ssh`, der aufgezeichnet wird. Schließen Sie `ssh *` aus, um ihn herauszuhalten.

Ausschlüsse und Hosts gelten für die ab dann beendeten Befehle: Bereits Aufgezeichnetes
bleibt erhalten.

Die Datenbank ist `history/history.db` im Zustandsordner von Graphene
(`~/.local/state/graphene/` oder `$XDG_STATE_HOME/graphene/`), nur für Sie lesbar und
verschlüsselt. Ihr Schlüssel liegt im Schlüsselbund Ihres Systems (GNOME Keyring, KWallet,
KeePassXC, der Schlüsselbund von macOS). Ohne Schlüsselbund lässt sich der Verlauf nicht
einschalten: Nichts wird je im Klartext geschrieben.

Der Abschnitt **Blockverlauf** der Einstellungen zeigt, ob aufgezeichnet wird oder warum
nicht, und wie viel Platz belegt ist:

- **Angehalten**: Der Schlüsselbund ist gesperrt. Die letzten 100 Befehle warten im
  Speicher und werden geschrieben, sobald er entsperrt ist (**Entsperren**); wird das
  Fenster geschlossen, gehen sie verloren.
- **Nicht verfügbar**: Es gibt keinen Schlüsselbund, oder er hat den Schlüssel des
  aufgezeichneten Verlaufs nicht mehr. **Alles löschen** entfernt ihn dann und beginnt neu.

Die ältesten Blöcke werden entfernt, sobald sie älter als 90 Tage sind oder der Verlauf
mehr als 500 MiB belegt; beide Grenzen lassen sich ändern. **Alles löschen…** entfernt nach
einer Bestätigung alle aufgezeichneten Blöcke. Das Ausschalten beendet die Aufzeichnung und
behält den Bestand.

### Verlaufsfenster

**Im Blockverlauf suchen** (`open_history`) in der
[Befehlspalette](tabs-and-panes.md#befehlspalette) öffnet die aufgezeichneten Blöcke über dem
Fenster; die [Tastenkombination](keybindings.md) ist `Ctrl+Alt+F` (`Cmd+Alt+F` unter macOS). Die Liste zeigt die
neuesten Blöcke zuerst, jeden mit seinem Befehl, wann und wo er lief, wie lange er dauerte
mit dem Exit-Status, wenn er fehlschlug, und mit **unterbrochen**, wenn sein Bereich geschlossen wurde, während er lief. Die Vorschau daneben zeigt den ausgewählten
Block: Prompt, Befehl und Ausgabe in den Farben des Themes. Eine Zeile, die länger als die Vorschau ist, wird in der nächsten fortgesetzt. Ziehen Sie an der rechten unteren Ecke des Fensters, um seine Größe zu ändern und so die Vorschau zu verbreitern; ein Doppelklick dort stellt die ursprüngliche Größe wieder her.

- Die **Suche** findet einen Text in Befehlen und Ausgaben, unabhängig von der
  Groß- und Kleinschreibung. Maskierte Geheimnisse werden nicht gefunden: Sie werden nicht
  aufgezeichnet.
- **Nur fehlgeschlagene** behält die Befehle, die mit einem Status ungleich null endeten.
- **Nur dieser Ordner** behält die Befehle aus dem Ordner des Bereichs, aus dem das Fenster
  geöffnet wurde.
- **Alle Hosts** beschränkt auf lokale Befehle oder auf einen entfernten Host, sobald entfernte
  Blöcke aufgezeichnet sind.
- **Jederzeit** beschränkt auf die letzten 24 Stunden oder die letzten 7, 30 oder 90 Tage.

`Auf` und `Ab` verschieben die Auswahl, `Bild auf` und `Bild ab` um zehn Blöcke, die
`Eingabetaste` fügt den Befehl erneut ein und `Esc` schließt das Fenster. Ältere Blöcke
werden geladen, wenn Sie das Ende der Liste erreichen.

Die Schaltflächen unter der Liste wirken auf den ausgewählten Block:

- **Erneut einfügen** setzt seinen Befehl an den Prompt des aktiven Bereichs, ohne ihn
  auszuführen: Bereits Getipptes bleibt stehen. Die Shell muss an ihrem Prompt warten, mit
  [Shell-Integration](#shell-integration). Ein mehrzeiliger Befehl braucht eine Shell mit
  Bracketed Paste; ohne sie würden seine Zeilenumbrüche ihn ausführen, daher wird er
  abgelehnt. Befehle mit verborgenen Zeichen oder Steuerzeichen werden ebenfalls abgelehnt.
  Das Fenster sagt warum.
- **Kopieren** legt den Befehl, seine Ausgabe oder beides als reinen Text in die
  Zwischenablage.
- **Vergleichen** markiert den Block (**Zum Vergleich markieren**) oder
  [vergleicht](#blöcke-vergleichen) ihn mit dem markierten, aus einem Bereich oder dem Verlauf
  (**Mit markiertem Block vergleichen**), was das Fenster schließt. Die Fußzeile zeigt an, wenn
  der ausgewählte Block der markierte ist. Ein unterbrochener Befehl lässt sich nicht
  vergleichen.
- **Exportieren…** öffnet das [Exportfenster](#blöcke-exportieren) für den Block, gezeichnet
  in den Farben des Themes und in der Breite des aktiven Bereichs, um ihn als Markdown, HTML,
  ANSI-Text oder PNG zu kopieren oder zu speichern.
- **Löschen** entfernt diesen Block, die Blöcke des in den Filtern gewählten Zeitraums (nur
  die, die auch zur Suche und den anderen Filtern passen) oder alles. Jedes Löschen verlangt
  eine Bestätigung und lässt sich nicht rückgängig machen. Ein gelöschter Block kommt nicht
  zurück, wenn sein Fenster wieder übernommen wird.

**Maskierte Geheimnisse bleiben maskiert**: Was kopiert, erneut eingefügt oder exportiert
wird, enthält an ihrer Stelle `[secret 1]`, da der Wert nie aufgezeichnet wurde. Ersetzen Sie
ihn, bevor Sie den Befehl ausführen.

Wenn nichts gelesen oder aufgezeichnet werden kann, sagt das Fenster warum und bietet den
Ausweg an: **Einschalten**, wenn der Verlauf aus ist (die aufgezeichneten Blöcke bleiben
lesbar), **Entsperren**, wenn der Schlüsselbund gesperrt ist, **Erneut versuchen**, wenn er
nicht verfügbar ist, und **Löschen und neu beginnen**, wenn der Schlüsselbund den Schlüssel
des Verlaufs nicht mehr hat.

### Private Bereiche und Tabs

Ein privater Bereich zeichnet nichts im Verlauf auf. **Privater Bereich**
(`toggle_pane_private`) schaltet diesen Modus für den aktiven Bereich ein oder aus, und
**Privater Tab** (`toggle_tab_private`) für alle Bereiche des Tabs: Alle werden privat, oder
keiner mehr, wenn es alle schon waren. Beide stehen in der
[Befehlspalette](tabs-and-panes.md#befehlspalette), mit den [Tastenkombinationen](keybindings.md) `Ctrl+Alt+P` für den Bereich und `Ctrl+Shift+Alt+P` für den Tab (unter macOS `Cmd` statt `Ctrl`). Ein großes, blasses Schloss erscheint hinter dem Text eines privaten Bereichs, und ein kleines auf seiner Titelleiste und auf dem Tab, der ihn enthält.

Ein Befehl wird nicht aufgezeichnet, wenn sein Bereich zu irgendeinem Zeitpunkt seiner
Ausführung privat war, auch wenn der Modus vor seinem Ende beendet wurde. Ein Bereich, der
durch Teilen eines privaten entsteht, ist ebenfalls privat; ein neuer Tab oder ein neues
Fenster nicht. Der Modus bleibt erhalten, wenn das Fenster abgelöst und wieder geöffnet wird,
wenn die letzte Sitzung wiederhergestellt wird und wenn ein geschlossener Tab oder Bereich
wieder geöffnet wird.

Der private Modus betrifft nur den Blockverlauf: Bildschirm, Zurückblättern, die Blöcke des
Bereichs und der Verlauf Ihrer Shell ändern sich nicht.
