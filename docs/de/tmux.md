[English](../en/tmux.md) · [Français](../fr/tmux.md) · [Español](../es/tmux.md) · [Italiano](../it/tmux.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# tmux-Sitzungen

Starten Sie `tmux -CC`, und jedes Fenster der tmux-Sitzung wird zu einem Tab von Graphene, jeder
tmux-Bereich zu einem Bereich, mit seinem Verlauf, seinen Farben und der Maus. Die Sitzung läuft
in tmux weiter, wenn Sie sie verlassen.

- [Eine Sitzung öffnen](#eine-sitzung-öffnen)
- [Tabs und Bereiche von tmux](#tabs-und-bereiche-von-tmux)
- [Die Sitzung verlassen](#die-sitzung-verlassen)
- [Grenzen](#grenzen)

## Eine Sitzung öffnen

Erforderlich ist tmux 3.2 oder neuer auf dem Rechner, auf dem es läuft: Ihrem eigenen oder einem
per `ssh` erreichten Host.

```bash
tmux -CC new-session -s work
```

```bash
tmux -CC attach-session -t work
```

```bash
ssh -t host tmux -CC attach-session -t work
```

Der Bereich, in dem Sie den Befehl eingeben, wird zum **Steuerbereich**: Er zeigt eine Karte mit
dem Namen der Sitzung, ihrem Host und der Zahl ihrer Fenster. Lassen Sie ihn offen, er ist die
Verbindung zu tmux. Die Tabs der Sitzung öffnen sich hinter seinem Tab.

## Tabs und Bereiche von tmux

- Ein Symbol im Tab unterscheidet einen tmux-Tab von den anderen. Zeigen Sie auf den Tab, um
  Sitzung und Host zu sehen. Sein Titel ist der Name des tmux-Fensters.
- Jeder Bereich öffnet sich mit dem Verlauf, den tmux behalten hat, höchstens so lang wie der
  [Verlauf](configuration.md#scrollback) von Graphene.
- Tippen, einfügen, auswählen, suchen und [Broadcast](tabs-and-panes.md#broadcast) gehen wie in
  jedem anderen Bereich. Ein Klick in einen Bereich gibt ihm auch in tmux den Fokus.
- tmux bestimmt die Bereiche und ihre Größen: Was in tmux geteilt, geschlossen, umbenannt oder
  gezoomt wird, erscheint sofort in Graphene. tmux passt seine Fenster an das von Graphene an.
- Die Titelleiste eines tmux-Bereichs ist eine Zeile hoch.

## Die Sitzung verlassen

- **Trennen** auf der Karte des Steuerbereichs schließt die Tabs der Sitzung. tmux behält die
  Sitzung und ihre Programme.
- Das Schließen des Steuerbereichs bewirkt dasselbe.
- **Beenden erzwingen** ist für ein tmux gedacht, das nicht mehr antwortet.

`tmux -CC attach-session` bringt die Tabs mit ihrem Verlauf zurück.

## Grenzen

- Teilen, schließen, umbenennen, verschieben, vergrößern und zoomen Sie einen Bereich oder Tab
  von tmux in tmux: Graphene ignoriert diese Aktionen dort vorerst. Ein neuer Tab öffnet sich
  außerhalb von tmux.
- Die Schriftgröße eines tmux-Bereichs ist die des Fensters.
- Die [Befehlsblöcke](command-blocks.md) und der [Eingabeeditor](input-editor.md) funktionieren
  in den Bereichen von tmux nicht.
- Ein in einem tmux-Bereich gestartetes `tmux -CC` wird sofort verlassen: Verwenden Sie dort
  `tmux` ohne `-CC`.
- Die Tabs von tmux gehören nicht zur wiederhergestellten Sitzung: Verbinden Sie sich erneut.
- Mit tmux 3.6 oder älter erhält ein Programm, das beim Verbinden schon auf eingefügten Text
  wartet, diesen wie getippt, bis es seine Eingabezeile neu zeichnet.
