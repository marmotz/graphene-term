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
per `ssh` erreichten Host. Bei einer älteren Version verlässt Graphene den Kontrollmodus sofort, und
eine Meldung in der Ecke der Bereiche nennt den Grund, bis du darauf klickst.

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
- Teilen, schließen, verschieben, vergrößern, zoomen, angleichen und umbenennen Sie mit den
  [üblichen Tastenkürzeln und Gesten](tabs-and-panes.md): Graphene bittet tmux darum. Ein neuer
  Tab, der aus einem tmux-Tab geöffnet wird, ist ein neues Fenster der Sitzung. Was sich in tmux
  ändert, erscheint ebenfalls sofort in Graphene.
- Das Schließen eines Bereichs oder Tabs von tmux **beendet seine Programme**, nach einer
  Rückfrage, wenn eines läuft. Damit sie weiterlaufen,
  [verlassen Sie stattdessen die Sitzung](#die-sitzung-verlassen).
- Ein gezogener Bereich bleibt in seiner Sitzung: auf einem anderen Bereich, auf einem anderen Tab
  der Sitzung oder auf `+`, um ein eigenes Fenster zu erhalten. Die Reihenfolge der Tabs ist nur
  die von Graphene.
- Ein leerer Name wird wieder zum automatischen Namen von tmux.
- Die Schriftgröße eines tmux-Bereichs ändert sich für die ganze Sitzung, und tmux passt seine
  Fenster an den vorhandenen Platz an.
- Die Titelleiste eines tmux-Bereichs ist eine Zeile hoch.

## Die Sitzung verlassen

- **Trennen** auf der Karte des Steuerbereichs schließt die Tabs der Sitzung. tmux behält die
  Sitzung und ihre Programme.
- Das Schließen des Steuerbereichs, oder des Fensters mit **Alle beenden**, bewirkt dasselbe.
- **Beenden erzwingen** ist für ein tmux gedacht, das nicht mehr antwortet, etwa nach einer
  verlorenen `ssh`-Verbindung.

`tmux -CC attach-session` bringt die Tabs mit ihrem Verlauf zurück.

Sie müssen es nicht eingeben, wenn der Steuerbereich
[im Hintergrund](tabs-and-panes.md#schließen-und-bestätigung) weiterläuft: Nach einem Absturz,
einem mit **Im Hintergrund behalten** geschlossenen Fenster oder einem Update von Graphene kommen
die Tabs der Sitzung von selbst zurück, so wie tmux sie dann hat, mit ihrer bisherigen
Schriftgröße.

## Grenzen

- Ein Bereich wechselt weder von einer Sitzung in eine andere noch zwischen tmux und den anderen
  Tabs.
- Ein mit einem Profil oder Layout geöffneter neuer Tab und die mit
  [`graphene ctl`](remote-control.md) geöffneten Bereiche liegen außerhalb von tmux. Ein tmux-Tab
  lässt sich nicht mit einem Profil teilen, und `graphene ctl` sieht die Tabs von tmux nicht.
- **Bereiche angleichen** gleicht den aktiven Bereich und seine direkten Nachbarn an, nicht den
  ganzen Tab.
- Die [Befehlsblöcke](command-blocks.md) und der [Eingabeeditor](input-editor.md) funktionieren
  in den Bereichen von tmux nicht.
- Ein in einem tmux-Bereich gestartetes `tmux -CC` wird sofort verlassen: Verwenden Sie dort
  `tmux` ohne `-CC`.
- Sind die Programme des Fensters beendet, öffnet eine
  [wiederhergestellte Sitzung](configuration.md#window) eine Shell anstelle des Steuerbereichs:
  Verbinden Sie sich erneut.
- In einigen verschachtelten Anordnungen hat tmux keinen Befehl, um einen bestimmten Rand zu
  verschieben: Er bleibt, wo er ist. Verschieben Sie einen anderen Rand des Fensters oder ändern
  Sie die Anordnung.
- Ein Bereich, der schneller schreibt, als Graphene liest, und mehr als 10 Sekunden im Rückstand
  ist, springt zu dem, was er jetzt zeigt, und zum Verlauf, den tmux behalten hat.
- [`graphene ctl`](remote-control.md) tippt nichts in einen Steuerbereich: Verwenden Sie
  `tmux send-keys`.
- Mit tmux 3.6 oder älter erhält ein Programm, das beim Verbinden schon auf eingefügten Text
  wartet, diesen wie getippt, bis es seine Eingabezeile neu zeichnet.
