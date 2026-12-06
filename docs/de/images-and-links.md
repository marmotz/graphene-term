[English](../en/images-and-links.md) · [Français](../fr/images-and-links.md) · [Español](../es/images-and-links.md) · [Italiano](../it/images-and-links.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Bilder und Links

- [Bilder im Terminal](#bilder-im-terminal)
- [Anklickbare Links](#anklickbare-links)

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

| Aktion                                     | Mit                                         |
|--------------------------------------------|---------------------------------------------|
| Einen Link öffnen                          | Darauf klicken (ohne die Maus zu bewegen)   |
| Einen Link öffnen, wo ein Programm die Maus verwendet | `Ctrl` + Klick                   |
| Text in einem Link auswählen               | Ziehen, Doppel- oder Dreifachklick oder `Shift` + Klick |

Links öffnen sich mit der Standardanwendung Ihres Desktops dafür: Ihrem Browser für
Weblinks, Ihrem E-Mail-Programm für `mailto:`, Ihrem Dateimanager oder der passenden
Anwendung für `file:`.

Aus Sicherheitsgründen wird ein `file://`-Link, der einen anderen Rechner nennt
(`file://other-host/...`), nicht geöffnet: Nur Dateien auf Ihrem eigenen Rechner werden
geöffnet. Von Programmen gesetzte Links können jedes andere Schema verwenden (`ssh:`,
`vscode:`...), sofern Ihr Desktop es öffnen kann; erkannte URLs sind auf die vier
obigen Schemata beschränkt.
