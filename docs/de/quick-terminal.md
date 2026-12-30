[English](../en/quick-terminal.md) · [Français](../fr/quick-terminal.md) · [Español](../es/quick-terminal.md) · [Italiano](../it/quick-terminal.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Quick terminal

Das Quick terminal ist ein Terminalfenster an einem Bildschirmrand, das Sie mit einem
einzigen Befehl ein- und ausblenden. Es bleibt zwischen zwei Verwendungen resident:
Seine Shell läuft weiter, während es ausgeblendet ist, und es kommt sofort zurück, so
wie Sie es verlassen haben.

## Das Quick terminal aktivieren

Das Quick terminal ist standardmäßig deaktiviert. Schalten Sie es mit **Quick terminal
aktivieren** ein, oben im Abschnitt **Quick terminal** des
[Einstellungsfensters](configuration.md#einstellungsfenster), oder mit dem Schlüssel `enabled`
des Abschnitts [`[quick_terminal]`](configuration.md#quick_terminal):

```toml
[quick_terminal]
enabled = true
```

Solange es aus ist, sind die anderen Einstellungen dieses Abschnitts deaktiviert, mit
einem Hinweis, der den Grund erklärt; sie können wieder geändert werden, sobald Sie es
einschalten.

Solange es deaktiviert ist, startet Graphene das Quick terminal nie: weder das erste
Fenster, das Sie öffnen, noch das globale Tastenkürzel, noch der Anmeldeeintrag, und
`graphene --quick-toggle` schlägt mit einer Meldung fehl, die erklärt, wie man es
einschaltet. Die Änderung gilt beim nächsten Start von Graphene: Ein bereits laufendes
Quick terminal bleibt, bis Sie [es beenden](#das-quick-terminal-beenden) oder bis zum
Ende Ihrer Sitzung, aber `graphene --quick-toggle` verweigert sich, sobald die
Einstellung aus ist.

## Anzeigen und ausblenden

```bash
graphene --quick-toggle
```

Der Befehl zeigt das Quick terminal an, wenn es ausgeblendet ist, und blendet es aus,
wenn es angezeigt wird. Er erfordert `enabled = true` (siehe
[Das Quick terminal aktivieren](#das-quick-terminal-aktivieren)): Andernfalls gibt er aus, wie man es einschaltet, und beendet sich mit dem Code 1. Beim ersten Mal startet er den Prozess des Quick terminal, der dann
bis zum Ende Ihrer grafischen Sitzung im Hintergrund bleibt, oder bis Sie
[es beenden](#das-quick-terminal-beenden). Legen Sie den Befehl in Ihrem
Fenstermanager oder in den Tastenkürzeln Ihres Systems auf eine Taste (zum Beispiel
`F12`).

Es gibt immer nur ein Quick terminal pro Benutzer: Den Befehl mehrmals gleichzeitig
auszuführen öffnet nie ein zweites.

Um es unabhängig von seinem Zustand ein- oder auszublenden, zum Beispiel aus einem Skript,
verwenden Sie
[`graphene ctl show` und `graphene ctl hide`](remote-control.md#das-quick-terminal-ein--und-ausblenden).

## Globales Tastenkürzel

Statt den Befehl in Ihrem System zu belegen, können Sie dem Quick terminal ein eigenes
globales Tastenkürzel geben, mit dem Schlüssel `hotkey` des Abschnitts
[`[quick_terminal]`](configuration.md#quick_terminal), geschrieben wie ein
[Tastenkürzel](configuration.md#tastenkürzel):

```toml
[quick_terminal]
hotkey = "Ctrl+`"
```

Das Tastenkürzel erfordert `enabled = true` (siehe
[Das Quick terminal aktivieren](#das-quick-terminal-aktivieren)). Es funktioniert aus
jeder Anwendung. Solange es gesetzt ist, startet das erste Graphene-Fenster, das Sie
öffnen, auch das Quick terminal im Hintergrund, ausgeblendet, damit das Tastenkürzel
sofort funktioniert, vor jedem `graphene --quick-toggle`. Das Setzen des Tastenkürzels
in einem laufenden Graphene, über die Konfigurationsdatei oder das Einstellungsfenster,
startet es auf dieselbe Weise, ebenso das Einschalten von `enabled`, während das
Tastenkürzel gesetzt ist.
Eine Änderung ersetzt das vorherige ohne Neustart.

Wenn das Tastenkürzel nicht registriert werden kann, weil eine andere Anwendung es schon
verwendet, weil die Taste auf Ihrem System keine Entsprechung hat oder weil die
Desktopumgebung es nicht gewährt, wird der Fehler
protokolliert und beim nächsten Erscheinen des Quick terminal im Konfigurationshinweis
angezeigt. Das Quick terminal funktioniert weiter mit `graphene --quick-toggle`.

- **Linux unter X11**: Die Taste wird über das Zeichen erkannt, das sie in Ihrer
  Tastaturbelegung tippt (`Alt` mit einer Ziffer über die physische Taste der
  Ziffernreihe).
- **Linux unter Wayland**: Das Tastenkürzel läuft über die Desktopumgebung, mit dem
  [Portal für globale Tastenkürzel](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)
  (`xdg-desktop-portal`), damit es auch aus Wayland-Anwendungen funktioniert. Die
  Desktopumgebung kann eine Bestätigung verlangen und ihm eine andere Taste geben:
  `hotkey` ist dann eine Vorliebe, und die Taste wird in den Tastatureinstellungen der
  Desktopumgebung geändert. Hat die Desktopumgebung dieses Portal nicht (zum Beispiel
  Sway) oder gewährt sie das Tastenkürzel nicht, sagt es der Konfigurationshinweis:
  Belegen Sie dann `graphene --quick-toggle` in den Tastenkürzeln Ihres Desktops oder
  Compositors. Das Portal erkennt Graphene an seinem Desktop-Eintrag
  (`graphene.desktop`), den die Pakete installieren: ohne ihn, etwa bei einem nicht in
  den Desktop eingebundenen AppImage, kann die Desktopumgebung das Tastenkürzel
  ablehnen.
- **macOS**: Die Taste wird über ihre Position auf einer US-Tastatur erkannt. `Super`
  ist die Befehlstaste. `F21` bis `F24`, `PrintScreen`, `Pause`, `ScrollLock` und die
  Tasten `Copy`, `Paste` und `Cut` haben keine Entsprechung.

## Mit der Sitzung starten

Mit `autostart = true` im Abschnitt [`[quick_terminal]`](configuration.md#quick_terminal)
oder mit aktiviertem **Mit der Sitzung starten** im Einstellungsfenster startet das Quick
terminal bei der Anmeldung ausgeblendet, ohne ein Graphene-Fenster zu öffnen. Graphene
legt den Eintrag sofort an und entfernt ihn, wenn die Einstellung ausgeschaltet wird,
und stellt ihn bei jedem Start wieder her, falls er gelöscht wurde oder die
ausführbare Datei von Graphene verschoben wurde. Der Eintrag existiert nur, solange das
Quick terminal aktiviert ist (`enabled = true`): Es auszuschalten entfernt den Eintrag,
ohne `autostart` zu ändern.

- **Linux**, unter X11 und Wayland: `graphene-quick-terminal.desktop` in
  `$XDG_CONFIG_HOME/autostart/` (standardmäßig `~/.config/autostart/`). Bei einem
  AppImage startet er die AppImage-Datei.
- **macOS**: `dev.marmotz.graphene.quick-terminal.plist` in `~/Library/LaunchAgents/`.

Das residente Quick terminal ist nur über ein Tastenkürzel erreichbar: Setzen Sie ein
[globales Tastenkürzel](#globales-tastenkürzel) oder belegen Sie
`graphene --quick-toggle` in Ihrem System. Unter Wayland ohne XWayland, wo das
Quick terminal nicht verfügbar ist, tut die Einstellung nichts.

## Einblenden, Fokus und Schließen

Das Quick terminal gleitet beim Anzeigen von seinem Rand herein und beim Ausblenden
wieder hinaus, standardmäßig in 150 ms (`animation_ms`, `0`, um es auf einmal anzuzeigen
und auszublenden). Es erneut umzuschalten, während es gleitet, kehrt es von seiner
aktuellen Position aus um.

Wenn es den Fokus an eine andere Anwendung verliert, blendet es sich nach einer kurzen
Verzögerung aus (`hide_on_focus_loss`, standardmäßig an). Es bleibt sichtbar, solange das
[Einstellungsfenster](configuration.md#einstellungsfenster) den Fokus hat.

Es zu schließen, durch seinen letzten Bereich, durch das Ende der Shell oder durch das
Fenster-Tastenkürzel, beendet das Quick terminal nicht: Es blendet sich aus und kommt
beim nächsten Mal mit einem einzigen neuen Tab zurück, mit seiner Shell in Ihrem
Home-Verzeichnis. Die Bestätigung, wenn noch ein Programm läuft, ist dieselbe wie bei
einem gewöhnlichen Fenster.

Im [Vollbild](tabs-and-panes.md#fenster) bleibt das Quick terminal so, wenn Sie es ausblenden
und wieder anzeigen, und gleitet nicht.

## Das Quick terminal beenden

Um den Prozess des Quick terminal selbst zu beenden, ohne auf das Ende Ihrer Sitzung zu
warten:

```bash
graphene --quick-quit
```

Sie können auch **Quick terminal beenden** in der Befehlspalette oder im Kontextmenü des
Quick terminal ausführen, oder die [Aktion](keybindings.md#aktionsnamen)
`quit_quick_terminal` auf ein Tastenkürzel legen. **Graphene beenden** im selben Menü
schließt es nur wie oben beschrieben.

Seine Programme werden beendet. Läuft noch eines, zeigt sich das Quick terminal und
fragt zuerst nach einer Bestätigung, wie beim Schließen
([`window.on_close`](configuration.md#window) auf `"stop"` überspringt sie).

Der Befehl tut nichts, wenn kein Quick terminal läuft, startet nie eines und
funktioniert auch, während das Quick terminal deaktiviert ist. Das Quick terminal kommt
mit dem nächsten `graphene --quick-toggle` zurück, bei Ihrer nächsten Anmeldung mit
`autostart` oder mit dem nächsten Graphene-Fenster, solange ein globales Tastenkürzel
gesetzt ist. Bis dahin tut das globale Tastenkürzel nichts.

## Neustart nach einer Aktualisierung

Das Quick terminal läuft bis zum Ende Ihrer Sitzung und führt daher nach einer
Aktualisierung weiter die vorherige Version aus. Sein
[Hinweis](configuration.md#neustart-nach-einer-aktualisierung) bietet dann an, es neu
zu starten: Es kommt mit der neuen Version zurück, mit seinen Tabs und deren Programmen.
Es tut das auch von selbst, ausgeblendet, falls es das war, sobald sich ein Fenster der
neuen Version öffnet.

## Wiederherstellung der Sitzung

Mit [`window.startup = "session"`](configuration.md#window) speichert das
Quick terminal seine Tabs wie ein gewöhnliches Fenster und öffnet sie beim nächsten
Start seines Prozesses wieder, mit `graphene --quick-toggle`, dem globalen Tastenkürzel
oder bei der Anmeldung. Jeder Bereich startet eine neue Shell in seinem gespeicherten
Verzeichnis. Seine Position und Größe kommen weiterhin aus dem Abschnitt
[`[quick_terminal]`](configuration.md#quick_terminal).

Das Quick terminal und die gewöhnlichen Fenster werden getrennt wiederhergestellt: Das
Starten des Quick terminal öffnet nie ein gewöhnliches Fenster wieder, und ein
residentes Quick terminal hindert die gewöhnlichen Fenster nicht daran, beim nächsten
Start wieder geöffnet zu werden. Nach dem Schließen wird der einzelne neue Tab, mit dem
es neu beginnt, sofort gespeichert: Ein Neustart bringt die geschlossenen Tabs nicht
zurück.

## Wo es erscheint

Das Quick terminal bedeckt einen Teil des Bildschirms an einem seiner Ränder, festgelegt
im Abschnitt [`[quick_terminal]`](configuration.md#quick_terminal) der Konfiguration
oder im Abschnitt **Quick terminal** des Einstellungsfensters:

- `edge`: der Rand, an dem es sitzt, standardmäßig `top`;
- `size`: der Anteil des Bildschirms, den es bedeckt, standardmäßig 40%;
- `screen`: der Bildschirm, auf dem es erscheint, standardmäßig der unter dem
  Mauszeiger. Das Einstellungsfenster bietet den Bildschirm unter dem Zeiger, den
  Hauptbildschirm und die beim Öffnen angeschlossenen Bildschirme an.

Diese Einstellungen gelten beim nächsten Anzeigen. Es hat keine Titelleiste, bleibt über
den anderen Fenstern und erscheint auf jedem Desktop. Es fehlt in der Taskleiste unter
Linux, im Dock und im Anwendungsumschalter unter macOS.

## Plattformen

- **macOS**: Das Quick terminal erscheint im aktuellen Space, über
  Vollbildanwendungen, unter der Menüleiste.
- **Linux unter X11**: Das Quick terminal bedeckt den ganzen Bildschirmrand, über den
  Desktop-Panels. Es ist ein Dock-Fenster: Der Fenstermanager spielt keinen
  Öffnungseffekt darauf ab und lässt es von außerhalb des Bildschirms hereingleiten.
- **Linux unter Wayland**: Das Quick terminal läuft über XWayland, den X-Server der
  Wayland-Sitzung, ohne dass etwas einzurichten ist. Die anderen Fenster von Graphene
  bleiben native Wayland-Fenster, und im Quick terminal gestartete Programme behalten die
  Wayland-Sitzung. Sein [globales Tastenkürzel](#globales-tastenkürzel) läuft über das
  Portal der Desktopumgebung. Ohne XWayland (`DISPLAY` leer) gibt `graphene --quick-toggle`
  `the quick terminal needs XWayland under Wayland, and no X server is available (DISPLAY is empty)`
  aus und beendet sich mit dem Code 1.
