[English](../en/remote-control.md) · [Français](../fr/remote-control.md) · [Español](../es/remote-control.md) · [Italiano](../it/remote-control.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Fernsteuerung

Der Befehl `graphene ctl` spricht das laufende Graphene aus einer Shell oder einem Skript
an. Er listet die Fenster, Tabs und Bereiche auf, öffnet und schließt sie, gibt ihnen den
Fokus, schreibt in sie, liest ihren Text und meldet, was in ihnen geschieht.

`graphene ctl --help` listet die Aktionen auf, `graphene ctl <Aktion> --help` die Optionen
einer Aktion.

## Fenster, Tabs und Bereiche auflisten

```bash
graphene ctl list
```

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  build  [focused]
├─ tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  build  [active]
│  ├─ pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  build  cwd:/home/ada/app  cmd:cargo build  [active]
│  └─ pane 0197a3c4-08d7-7e42-b6c1-5a4b3c2d1e0f  ~/app  cwd:/home/ada/app
└─ tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60  ~
   └─ pane 0197a3c5-91a9-7d14-8e9f-7c6b5a493827  ~  cwd:/home/ada  [active]
```

Jede Zeile nennt eine Kennung, einen Titel und bei einem Bereich sein Verzeichnis (`cwd:`)
und den darin laufenden Befehl (`cmd:`). Ohne die
[Shell-Integration](command-blocks.md#shell-integration) ist der Befehl nur der Name des Programms.
Die Angaben in eckigen Klammern zeigen Besonderheiten:

| Angabe                    | Bedeutung                                                            |
|---------------------------|----------------------------------------------------------------------|
| `focused`                 | Das Fenster hat den Tastaturfokus                                    |
| `active`                  | Der Tab, den das Fenster zeigt, der Bereich mit dem Fokus in seinem Tab |
| `quick terminal`          | Das Fenster ist das [Quick terminal](quick-terminal.md)              |
| `hidden`                  | Das Quick terminal läuft, ist aber nicht auf dem Bildschirm          |
| `detached`                | Das Fenster ist geschlossen, seine Programme laufen im Hintergrund weiter |
| `not responding`          | Das Fenster hat nicht binnen 2 Sekunden geantwortet: seine Tabs fehlen |
| `too old to be controlled` | Das Fenster hat eine Version ohne Fernsteuerung: seine Tabs fehlen   |

Eine Kennung bleibt gleich, solange ihr Fenster, Tab oder Bereich besteht, auch wenn das
Fenster geschlossen wird, seine Programme behält und später übernommen wird. Die Programme
eines Bereichs finden seine Kennung in der Variablen `GRAPHENE_PANE_ID`.

## Ein Ziel auswählen

| Option            | Ziel                                                                    |
|-------------------|-------------------------------------------------------------------------|
| `--window <id>`   | Das Fenster mit dieser Kennung                                          |
| `--tab <id>`      | Den Tab mit dieser Kennung                                              |
| `--pane <id>`     | Den Bereich mit dieser Kennung                                          |
| `--match <Filter>` | Die passenden Bereiche; mehrfach angegeben müssen alle Bedingungen zutreffen |

| Filter         | Passt auf                                                                  |
|----------------|----------------------------------------------------------------------------|
| `title:<Text>` | Einen Titel des Bereichs oder seines Tabs, der den Text enthält            |
| `cwd:<Text>`   | Ein Verzeichnis, das den Text enthält; `~` am Anfang ist Ihr persönlicher Ordner |
| `cmd:<Text>`   | Einen laufenden Befehl, der den Text enthält                               |
| `kind:<Art>`   | `quick` für das Quick terminal, `normal` für die anderen Fenster           |

```bash
graphene ctl list --match cwd:~/app
graphene ctl list --match title:build --match cmd:cargo
graphene ctl list --match kind:quick
graphene ctl list --pane "$GRAPHENE_PANE_ID"
```

Der Text wird unverändert gesucht, Groß- und Kleinschreibung zählen. Passt nichts, zeigt der
Befehl einen Fehler und endet mit dem Code 1.

`list` zeigt alles, was passt, und ohne Ziel alles. Die folgenden Aktionen nehmen ein
einziges Ziel, außer `new-window` und `watch`, die keines nehmen:

- Ohne Ziel gelten sie für den Bereich, in dem der Befehl läuft, oder außerhalb von Graphene
  für den aktiven Bereich des Fensters, das zuletzt den Fokus hatte. Ein ausgeblendetes
  [Quick terminal](quick-terminal.md) kommt nach den Fenstern auf dem Bildschirm.
- Ein Fenster steht für seinen aktiven Tab, ein Tab für seinen aktiven Bereich.
- Findet `--match` mehrere Ziele, geschieht nichts: Der Fehler listet sie mit ihren
  Kennungen auf.

## Fenster, Tabs und Bereiche öffnen

```bash
graphene ctl new-window --cwd ~/app
graphene ctl new-tab --title logs --cwd /var/log -- tail -f syslog
graphene ctl split --direction down --ratio 0.3
graphene ctl new-tab --profile prod
graphene ctl open-layout dev
```

`new-window` öffnet ein Fenster, `new-tab` einen Tab im Zielfenster, und `split` teilt den
Zielbereich in zwei. Der neue Bereich nimmt das
[Standardprofil](profiles-and-layouts.md#standardprofil) oder das von `--profile`. Er führt
das nach `--` geschriebene Programm aus, sonst das seines Profils oder Ihre Shell, und erhält
den Fokus. `open-layout` öffnet die Tabs eines
[Layouts](profiles-and-layouts.md#layoutdateien) nach denen des Zielfensters.

`new-window` startet Graphene, wenn es nicht läuft. Ebenso `new-tab` und `open-layout` ohne
Ziel, die ein Fenster öffnen, wenn keines auf dem Bildschirm ist, auch bei ausgeblendetem
Quick terminal. Das Fenster öffnet sich neben den abgetrennten, ohne sie zurückzuholen, und
bleibt außerhalb der [gespeicherten Sitzung](configuration.md#window).

| Option                | Aktion             | Wirkung                                                                               |
|-----------------------|--------------------|---------------------------------------------------------------------------------------|
| `--cwd <Ordner>`      | `new-window`, `new-tab`, `split` | Startet in diesem Ordner statt in dem des Profils, sonst des aktiven Bereichs oder, bei `new-window`, des Befehls |
| `--title <Text>`      | `new-window`, `new-tab` | Benennt den Tab                                                                  |
| `--profile <Name>`    | `new-window`, `new-tab`, `split` | Verwendet dieses [Profil](profiles-and-layouts.md); `--cwd` und das Programm nach `--` haben Vorrang vor seinen eigenen |
| `--layout <Name>`     | `new-window`       | Öffnet die Tabs dieses Layouts. Nur `--cwd` passt dazu, für die Bereiche, denen das Layout keinen Ordner gibt |
| `--direction <Seite>` | `split`            | Setzt den neuen Bereich nach rechts (`right`, Standard) oder nach unten (`down`)      |
| `--ratio <Zahl>`      | `split`            | Gibt dem neuen Bereich diesen Anteil des geteilten, zwischen 0 und 1 (Standard `0.5`) |

Sie geben die Kennungen des Fensters, des Tabs und des neuen Bereichs aus:

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04
tab 0197a3c8-22b1-7c40-a5d6-4e3f2a1b0c9d
pane 0197a3c8-22b0-7f12-91c3-8d7e6f5a4b3c
```

Ein Layout gibt die Kennungen aller geöffneten Tabs aus, jeweils gefolgt von ihren Bereichen.

Ein Profil oder Layout, das es nicht gibt, oder eine Layoutdatei, die nichts zu öffnen gibt,
ist ein Fehler: Nichts öffnet sich. Bei einem kleineren Fehler in der Datei öffnet sich der
Rest, und der Hinweisbalken des Fensters sagt, was nicht stimmt.

## Fokus geben und schließen

```bash
graphene ctl focus --match title:logs
graphene ctl close --tab 0197a3c8-22b1-7c40-a5d6-4e3f2a1b0c9d
```

Beide gelten für das Fenster von `--window` (oder von `--match kind:`), für den Tab von
`--tab`, sonst für einen Bereich.

- `focus` zeigt das Ziel und holt sein Fenster nach vorn. Unter Wayland kann der Desktop das
  Fenster hinter den anderen lassen: Der Befehl sagt es.
- `close` fragt nie nach, auch wenn ein Programm läuft. Ein Fenster folgt
  [`on_close`](tabs-and-panes.md#schließen-und-bestätigung): Seine Programme laufen mit
  `keep` im Hintergrund weiter und enden mit `stop` ebenso wie mit `ask`.

## In einen Bereich schreiben

```bash
graphene ctl send-text --match cwd:~/app $'cargo test\n'
graphene ctl send-text --stdin --pane "$pane" < commands.txt
graphene ctl send-key --match title:build ctrl+c up enter
```

`send-text` tippt den Text unverändert, mit `--stdin` den der Standardeingabe (höchstens
1 MiB). Ein Zeilenumbruch drückt die `Eingabetaste`: Ohne ihn wartet die Shell mit dem Text
an ihrer Eingabeaufforderung. `send-key` drückt Tasten nacheinander, geschrieben wie in den
[Tastenkürzeln](keybindings.md). Schreiben Sie `--` vor einen Text, der mit einem Strich
beginnt.

Nur der Zielbereich erhält sie, auch wenn die Eingabe an mehrere Bereiche geht.

## Einen Bereich lesen

```bash
graphene ctl get-text --match title:build
graphene ctl get-text --pane "$pane" --history > history.txt
graphene ctl get-text --pane "$pane" --block 1 --ansi
```

`get-text` gibt den Text des Zielbereichs aus:

| Option            | Text                                                                             |
|-------------------|----------------------------------------------------------------------------------|
| `--screen`        | Die letzten Zeilen, so viele wie der Bildschirm hat, ab dem letzten Löschen (Standard) |
| `--history`       | Alles, was der Bereich behält, auch [eingeklappte Blöcke](command-blocks.md)      |
| `--block <Zahl>`  | Ein beendeter Befehlsblock: `1` ist der letzte, `2` der davor                     |
| `--ansi`          | Behält Farben und Attribute als ANSI-Sequenzen; mit den anderen Optionen kombinierbar |

- Zeilen, die an der Breite des Bereichs umbrechen, werden wieder zusammengefügt, und die
  Leerzeichen an ihrem Ende entfallen, wie beim Kopieren.
- Die Zeilen hängen nicht davon ab, was Sie im Fenster gescrollt oder eingeklappt haben. Ein
  Vollbildprogramm, etwa ein Editor, liefert seinen eigenen Bildschirm.
- Ein Block besteht aus seinem Befehl, seiner Ausgabe und der Art, wie er endete. Der
  laufende Befehl zählt nicht: Seine Ausgabe steht im Bildschirm und im Verlauf. Die Ausgabe
  ist die, die Sie kopieren würden, ohne die allen Zeilen gemeinsame Einrückung; `--ansi`
  behält sie.

```text
cargo test
error: could not compile `app`
[exit code 101]
```

Blöcke brauchen die [Shell-Integration](command-blocks.md#shell-integration).

## Auf ein abgetrenntes Fenster einwirken

Auch ein Fenster, das geschlossen wurde und dessen Programme im Hintergrund weiterlaufen,
antwortet, ohne sich zu öffnen:

```bash
graphene ctl get-text --match title:build
graphene ctl show --match title:build
```

- `send-text`, `send-key` und `get-text` funktionieren wie in einem offenen Fenster.
- `close` beendet die Programme des Bereichs, des Tabs oder des Fensters, unabhängig von
  `on_close`.
- `show` öffnet das Fenster wieder, seine Programme laufen weiter. Ein bereits offenes
  Fenster bleibt, wie es ist.
- `new-tab`, `open-layout`, `split` und `focus` werden abgelehnt: Öffnen Sie das Fenster zuerst mit `show`.

`get-text` und `send-key` gehen die gesamte für den Bereich behaltene Ausgabe durch: Nach
einer sehr langen Ausgabe kann das einige Sekunden dauern. Nach 10 Sekunden werden sie mit
einem Fehler aufgegeben.

## Das Quick terminal ein- und ausblenden

```bash
graphene ctl show --match kind:quick
graphene ctl hide --match kind:quick
```

Das [Quick terminal](quick-terminal.md) antwortet wie jedes andere Fenster, `kind:quick`
bezeichnet es. Zwei Aktionen blenden es ein und aus:

- `show` lässt es hereingleiten und gibt ihm den Fokus. Läuft es nicht, startet `show` es,
  und Graphene mit ihm. Es muss
  [aktiviert](quick-terminal.md#das-quick-terminal-aktivieren) sein.
- `hide` lässt es hinausgleiten; seine Programme laufen weiter. Die Aktion schlägt fehl,
  wenn das Quick terminal nicht läuft, und bei jedem anderen Fenster.

Anders als `graphene --quick-toggle` lassen sie sich wiederholen: `show` blendet ein
sichtbares Quick terminal nie aus, und `hide` blendet es nie ein. Solange es ausgeblendet
ist, wirken die anderen Aktionen darin, ohne es einzublenden, außer `focus`.

## Verfolgen, was geschieht

```bash
graphene ctl watch
graphene ctl watch --event command-finished --event pane-exited
```

`watch` gibt für jedes Ereignis sofort eine Zeile aus, bis Sie `Ctrl+C` drücken. `--event`
behält nur die Ereignisse eines Typs; wiederholen Sie die Option für mehrere.

```text
tab-opened  window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60
command-finished  window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  [exit code 101]  4.2s  cargo test
```

| Ereignis                     | Wann                                                                                                      | Felder mit `--json`, neben `type` und `window` |
|------------------------------|-----------------------------------------------------------------------------------------------------------|------------------------------------------------|
| `window-opened`              | Ein Fenster wurde geöffnet, oder ein abgetrenntes wieder geöffnet                                         | Keine |
| `window-detached`            | Ein Fenster wurde geschlossen, seine Programme laufen im Hintergrund weiter                               | Keine |
| `window-closed`              | Ein Fenster wurde geschlossen, oder das letzte Programm eines abgetrennten endete                         | Keine |
| `tab-opened`, `tab-closed`   | Ein Tab wurde geöffnet oder geschlossen                                                                   | `tab` |
| `pane-opened`, `pane-closed` | Ein Bereich wurde geöffnet oder geschlossen                                                               | `tab`, `pane` |
| `pane-exited`                | Das Programm eines Bereichs endete von selbst                                                             | `pane`, `exit_code` (`null`, wenn ein Signal es beendete) |
| `command-finished`           | Ein Befehl endete in einem Bereich (braucht die [Shell-Integration](command-blocks.md#shell-integration)) | `tab`, `pane`, `command`, `exit_code` (`null`, wenn unbekannt), `duration_ms` |
| `focus-changed`              | Ein anderer Bereich erhielt den Tastaturfokus                                                             | `tab`, `pane` |

- Ein Fenster, das sich mit seinen Tabs und Bereichen öffnet oder schließt, ergibt nur das
  Ereignis des Fensters.
- `pane-exited` kommt vor dem `pane-closed` seines Bereichs oder dem `window-closed` seines
  Fensters. Ein Bereich, den Sie schließen, ergibt kein `pane-exited`.
- Das Einblenden des Quick terminal ergibt `focus-changed`, sobald es den Fokus hat; das
  Ausblenden ergibt kein eigenes Ereignis.
- Ein in einen anderen Tab verschobener Bereich wird weder geöffnet noch geschlossen; nur
  sein Tab kann es werden.
- In einem abgetrennten Fenster werden die Befehle nicht verfolgt: Gemeldet werden nur die
  Programme, die enden, und was geschlossen wird.

Mit `--json` ist jede Zeile ein JSON-Objekt:

```bash
graphene ctl watch --event command-finished --json | jq -r '"\(.exit_code) \(.command)"'
```

`watch` startet Graphene nicht und endet mit dem Exit-Code 3, wenn Graphene endet oder sein
Hintergrundprozess aktualisiert oder neu gestartet wird: Führen Sie es erneut aus, um
fortzufahren. Ist das Programm, das seine Ausgabe liest, zu langsam, endet es mit einem
Fehler, statt Ereignisse auszulassen. Solange es läuft, läuft auch der Hintergrundprozess
weiter, selbst ohne Fenster.

## In einem Skript verwenden

`--json` gibt ein JSON-Objekt aus. Das von `list` enthält `windows`, jedes mit seinen
`tabs`, jeder mit seinen `panes`.

```bash
graphene ctl list --json
```

| Objekt  | Felder                                                                            |
|---------|-----------------------------------------------------------------------------------|
| Fenster | `id`, `kind` (`normal` oder `quick`), `title`, `attached` (`false`, wenn es abgetrennt ist), `hidden` (`true` bei einem ausgeblendeten Quick terminal), `focused`, `focused_at_ms` (letzter Fokus, in Millisekunden seit 1970, oder `null`), `controllable`, `responding`, `tabs` |
| Tab     | `id`, `title`, `active`, `panes`                                                  |
| Bereich | `id`, `title`, `cwd` und `command` (`null`, wenn unbekannt), `active`             |

`new-window`, `new-tab`, `open-layout` und `split` geben die Kennungen `window`, `tab` und
`pane` aus; ein Layout gibt die angezeigten an, und in `tabs` alle geöffneten Tabs, mit ihrer
Kennung `tab` und denen ihrer `panes`. `focus` gibt `raised` aus, `false`, wenn das Fenster
hinter den anderen geblieben sein kann; `get-text` gibt `text` aus oder bei einem Block
`command` (`null`, wenn leer), `output`, `status` (`success`, `failure`, `unknown`,
`cancelled` oder `empty`) und `exit_code` (`null`, wenn unbekannt); die anderen Aktionen geben
ein leeres Objekt aus.

```bash
pane=$(graphene ctl split --json | jq -r .pane)
graphene ctl send-text --pane "$pane" $'make\n'
graphene ctl get-text --pane "$pane" --block 1 --json | jq .exit_code
```

`send-text` wartet nicht auf das Ende des Befehls: Bis dahin ist Block 1 der vorherige.

Fehler gehen auf die Standardfehlerausgabe, und der Exit-Code unterscheidet sie:

| Code | Bedeutung                                                                            |
|------|--------------------------------------------------------------------------------------|
| 0    | Erledigt                                                                             |
| 1    | Abgelehnt: kein oder mehrere Ziele passen, oder die Aktion ist nicht möglich         |
| 2    | Falsche Argumente                                                                    |
| 3    | Graphene läuft nicht, und nur `new-window`, `new-tab`, `open-layout` und `show --match kind:quick` starten es; oder es endete während `watch` |
| 4    | Die Fernsteuerung ist ausgeschaltet                                                  |

## Ausschalten

Nur Ihr eigener Benutzer kann `graphene ctl` mit Ihren Fenstern verwenden. Um es auch Ihren
Programmen zu verweigern, schalten Sie **Fernsteuerung erlauben** im Abschnitt **Fenster**
des [Einstellungsfensters](configuration.md#einstellungsfenster) aus, oder schreiben Sie in
`config.toml`:

```toml
[window]
remote_control = false
```

Die Änderung gilt ab dem nächsten Befehl, ohne Neustart von Graphene. Ein laufendes `watch`
endet beim nächsten Ereignis.

## Grenzen

- Ein Verlauf von mehr als etwa 80 MB, Farben eingeschlossen, wird abgelehnt: Lesen Sie den
  Bildschirm oder einen Block.
- Ein Fenster, das nicht innerhalb von 2 Sekunden antwortet, wird mit einem Fehler
  aufgegeben, kann die Aktion aber später noch ausführen. Für das Senden des Textes eines
  Bereichs (`get-text`) gelten 10 Sekunden, ebenso für das Öffnen eines neuen oder wieder
  geöffneten Fensters.
- Ein Fenster, das seine Programme selbst ausführt, wie der Hinweis an seinem oberen Rand
  sagt (siehe [Schließen](tabs-and-panes.md#schließen-und-bestätigung)), wird nicht
  aufgelistet.
- Nach einem Update von Graphene bringt das erste `graphene ctl` den Hintergrundprozess auf
  die neue Version, wie das Öffnen eines Fensters: Die Fenster der vorherigen Version
  schließen und öffnen sich wieder, ihre Programme laufen weiter.
- `send-text` und `send-key` werden im Steuerbereich einer [tmux-Sitzung](tmux.md)
  abgelehnt, die das Getippte als ihre Befehle ausführen würde: Verwenden Sie
  `tmux send-keys`.
