[English](../en/images-and-links.md) · [Français](../fr/images-and-links.md) · [Español](../es/images-and-links.md) · [Italiano](../it/images-and-links.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Bilder und Links

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

- [Bilder im Terminal](#bilder-im-terminal)
- [Anklickbare Links](#anklickbare-links)
- [Dateipfade](#dateipfade)

## Bilder im Terminal

Programme können Bilder direkt im Terminal zeichnen. Graphene unterstützt die beiden
gängigen Formate:

- das **kitty graphics protocol**, Standbilder und Animationen, einschließlich des
  Platzhaltermodus, den `tmux` und einige Editoren verwenden;
- **sixel**-Bilder.

Zum Ausprobieren verwenden Sie ein Programm, das eines der beiden Formate unterstützt,
etwa `chafa` oder `img2sixel` (libsixel):

```bash
chafa picture.png
img2sixel picture.png
```

Wie sich Bilder verhalten:

- Ein Bild sitzt im Text wie ein Block aus Zeichen: Es scrollt mit der Ausgabe, bleibt
  im Verlauf und wird gelöscht, wenn das Programm diesen Teil des Bildschirms leert.
- Über ein Bild geschriebener Text ersetzt diesen Teil davon.
- Das Vergrößern der Schrift (`Ctrl+=` / `Ctrl+-`) skaliert Bilder mit dem Text.
- Ein schmaleres Fenster kann ein Bild abschneiden; es wieder zu verbreitern stellt es
  wieder her.
- Jeder Bereich behält bis zu 256 MiB Bilddaten. Ein sehr großes Bild oder eine
  Animation über dieser Grenze wird abgelehnt.
- Das Auswählen und Kopieren eines Bildschirmteils, der ein Bild enthält, kopiert auch
  das Bild (siehe
  [Auswahl und Zwischenablage](selection-and-clipboard.md#was-kopiert-wird)).

## Anklickbare Links

Graphene macht zwei Arten von Links anklickbar:

- **von Programmen gesetzte Links**, die ein Stück Text als Link markieren (die
  Escape-Sequenz OSC 8; `ls --hyperlink`, `gcc`, `systemd`-Werkzeuge und andere können
  sie ausgeben);
- **im Text erkannte URLs**, die mit `http://`, `https://`, `file:` oder `mailto:`
  beginnen. Satzzeichen direkt nach einer URL (ein abschließender Punkt, ein
  schließendes Anführungszeichen oder eine schließende Klammer) gehören nicht dazu.

Ein Link unter dem Mauszeiger wird unterstrichen.

| Aktion                                                | Mit                                                     |
|-------------------------------------------------------|---------------------------------------------------------|
| Einen Link öffnen                                     | Darauf klicken (ohne die Maus zu bewegen)               |
| Einen Link öffnen, wo ein Programm die Maus verwendet | `Ctrl` + Klick (`Cmd` unter macOS)                      |
| Text in einem Link auswählen                          | Ziehen, Doppel- oder Dreifachklick oder `Shift` + Klick |

Links öffnen sich mit der Standardanwendung Ihres Desktops dafür: Ihrem Browser für
Weblinks, Ihrem E-Mail-Programm für `mailto:`. Ein `file:`-Link auf eine Datei öffnet sich
wie ein [Dateipfad](#dateipfade), einer auf einen Ordner in Ihrem Dateimanager.

Aus Sicherheitsgründen kann ein Programm mit einem Klick nicht beliebige Dinge auslösen:

- Links mit `http`, `https`, `mailto` und `file` öffnen sich direkt;
- ein von einem Programm gesetzter Link mit einem anderen Schema (`ssh:`, `vscode:`...)
  fragt zuerst nach. Das Fenster zeigt die ganze Adresse, bei Bedarf über mehrere Zeilen,
  bei einer sehr langen ist die Mitte gekürzt. Leerzeichen und alle Zeichen außerhalb des
  einfachen ASCII erscheinen als `%XX`, damit keines als ein anderes durchgeht; geöffnet
  wird die ursprüngliche Adresse. **Abbrechen** hat den Fokus: Klicken Sie auf **Öffnen**
  oder drücken Sie `Tab` und dann `Enter`;
- eine Adresse ohne Schema wird nie geöffnet;
- ein `file://`-Link, der einen anderen Rechner nennt (`file://other-host/...`), wird nicht
  geöffnet: Nur Dateien auf Ihrem eigenen Rechner werden geöffnet.

Erkannte URLs sind auf die vier obigen Schemata beschränkt.

In der Ausgabe eines anderen Rechners (eine SSH-Sitzung oder der Block eines
[integrierten `ssh`](command-blocks.md#ssh-sitzungen)) ist ein `file:`-Link kein Link:
Er würde eine Datei Ihres Rechners öffnen, die der andere auswählt. Andere Links
funktionieren dort.

## Dateipfade

Der Pfad einer vorhandenen Datei in der Ausgabe, etwa `src/main.rs:12:5` in der Meldung
eines Compilers, Linters, Tests oder von `grep -n`, ist ebenfalls anklickbar: Er wird
unter dem Mauszeiger unterstrichen und öffnet sich in seiner Zeile. Es gelten dieselben
Klicks wie bei Links.

- Erkannt wird ein Pfad mit oder ohne `:Zeile` oder `:Zeile:Spalte`. Ordner nicht.
- Ein relativer Pfad wird im Ordner gesucht, in dem der Befehl begann, dann in dem, in dem
  er endete (für `cd x && make`). Ohne die
  [Shell-Integration](command-blocks.md#shell-integration) im aktuellen Ordner der Shell.
- Ein Pfad mit Leerzeichen wird in Anführungszeichen erkannt oder mit durch `\`
  maskierten Leerzeichen.
- In einer SSH-Sitzung (`ssh`, `mosh`...), wo der Pfad eine Datei eines anderen Rechners
  nennt, und in der Befehlszeile, die Sie tippen, wird nichts erkannt. Das gilt auch für
  das, was das [integrierte `ssh`](command-blocks.md#ssh-sitzungen) in seinem eigenen
  Block ausgibt, etwa die Begrüßung des Hosts, selbst wenn es über einen Alias startet.
- Andere Formen wie `datei(12,5)` öffnen die Datei, ohne zur Zeile zu springen.

Graphene wählt die Anwendung in dieser Reihenfolge, für Pfade und `file:`-Links:

1. Ihre Regel für die Endung der Datei (siehe [Konfiguration](configuration.md#links));
2. bei einer Datei, die kein Text ist (Bild, PDF, Archiv): die Standardanwendung Ihres
   Desktops;
3. bei einer Textdatei: `$VISUAL`, sonst `$EDITOR`, wie in der Shell des Bereichs
   gesetzt;
4. ohne beide: die Standardanwendung Ihres Desktops, ohne zur Zeile zu springen.

Editoren mit eigenem Fenster (VS Code, Zed, JetBrains, Kate, Sublime Text, Emacs...)
starten für sich. Andere (Vim, Neovim, nano, Helix, micro, Kakoune...) öffnen sich in
einem neuen Bereich, rechts neben einem breiten oder unter einem hohen. Ist der Bereich zu
klein, wird die andere Seite versucht, dann ein neuer Tab. Der Bereich schließt sich, wenn
der Editor endet, und das Schließen fragt wie bei jedem laufenden Programm nach
Bestätigung. Um die Erkennung abzuschalten, setzen Sie
[`links.file_paths`](configuration.md#links) auf `false`. Sie lässt sich auch im Abschnitt **Links** der Einstellungen abschalten, wo Sie die Regeln bearbeiten.
