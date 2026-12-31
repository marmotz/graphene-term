[English](../en/snippet-editor.md) · [Français](../fr/snippet-editor.md) · [Español](../es/snippet-editor.md) · [Italiano](../it/snippet-editor.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Snippet-Editor

Der Abschnitt **Snippets** des [Einstellungsfensters](configuration.md#einstellungsfenster)
legt die [Snippet](snippets.md)-Dateien an und bearbeitet sie, ohne dass Sie TOML von Hand
schreiben müssen. Öffnen Sie ihn mit `Ctrl+,` und klicken Sie in der Seitenleiste auf
**Snippets**.

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

- [Der Speicherort](#der-speicherort)
- [Speicherorte hinzufügen](#speicherorte-hinzufügen)
- [Kategorien und Snippets](#kategorien-und-snippets)
- [Suchen](#suchen)
- [Das Snippet-Formular](#das-snippet-formular)
- [Parameter](#parameter)
- [Warnungen](#warnungen)
- [Ein vollständiges Beispiel](#ein-vollständiges-beispiel)

## Der Speicherort

Unter dem Schalter wählt eine Auswahl den Speicherort, dessen Snippets Sie sehen, in der
Reihenfolge, in der Graphene sie liest:

1. **Globale Snippets**, der globale Ordner (`snippets/` im [Konfigurationsordner](configuration.md#speicherorte-der-dateien));
2. **Aktueller Ordner:** gefolgt vom Pfad des aktuellen Ordners des aktiven Panes;
3. **Projekt** gefolgt vom Namen seines Ordners, für jedes Projekt, das vom aktuellen
   Ordner jedes Panes des Fensters aus gefunden wird;
4. die Ordner, die Sie hinzugefügt haben, benannt nach ihrem Ordner.

Zwei Speicherorte mit demselben Namen zeigen daneben ihren Pfad. Der Pfad des gewählten
Speicherorts steht unter der Auswahl, mit **Entfernen**, wenn Sie ihn hinzugefügt haben.

**Globale Snippets** ist der Speicherort, der beim Öffnen des Abschnitts angezeigt wird. Wählen
Sie **Aktueller Ordner**, um Snippets bei dem Ordner aufzubewahren, in dem Sie arbeiten:
`.graphene/snippets/` muss nicht existieren, es wird mit dem ersten Snippet oder der ersten
Kategorie erstellt. Der Eintrag folgt dem aktiven Pane, solange die Einstellungen offen sind:
Ein Wechsel des Ordners oder Panes ändert die angezeigten Snippets. Während Sie ein Snippet
oder einen Namen eingeben, eine Kategorie verschieben oder ein Löschen bestätigen, bleibt der
Abschnitt bei dem Ordner, in dem Sie begonnen haben. Auch ein Ordner innerhalb eines Projekts
wird angeboten, neben dem Projekt selbst. Der Eintrag fehlt, wenn der aktuelle Ordner schon
selbst ein Speicherort ist (der globale Ordner oder ein von Ihnen hinzugefügter
Snippet-Ordner) oder wenn das aktive Pane keinen lokalen Ordner hat.

Darunter folgen ein Suchfeld und die Schaltflächen **Neue Kategorie** und **Neues
Snippet**, dann der Baum: Jede Kategorie ist eine Kopfzeile, die ihre Snippets auflistet
(den Namen, die erste Zeile des Befehls, **Bearbeiten** und **Löschen**), und die Snippets,
die in keiner Kategorie liegen, stehen unter **Ohne Kategorie**. Dateien werden nie
angezeigt: Eine Kategorie ist ein Ordner, und jedes Snippet liegt in einer eigenen Datei.

Der Baum wird beim Öffnen des Abschnitts und nach jeder Ihrer Änderungen neu gelesen. Wenn
Sie eine Datei von Hand ändern, während der Abschnitt offen ist, ändern Sie hier etwas
oder öffnen Sie den Abschnitt erneut, um es zu sehen.

**Snippets der Projekte laden**, ganz oben, ist die Einstellung `snippets.project`: Sie
schaltet die Ordner `.graphene/snippets/` ein oder aus.

## Speicherorte hinzufügen

**Speicherort hinzufügen** öffnet ein Feld, das den Pfad eines Ordners nimmt; `~` steht für
Ihren Home-Ordner. Der Ordner muss existieren. Ein Ordner, der `.graphene/snippets/`
enthält, wird als Projekt hinzugefügt, jeder andere als Snippet-Ordner. Er wird in
`snippets.folders` geschrieben.

Die Schaltfläche **Entfernen** eines hinzugefügten Speicherorts nimmt ihn aus der Liste und
lässt seine Dateien unberührt.

## Kategorien und Snippets

Eine Kategorie ist ein Ordner des Speicherorts und kann weitere Kategorien enthalten.
Jede hat eigene Schaltflächen:

- **Neues Snippet**, um ein Snippet in dieser Kategorie zu schreiben;
- **Unterkategorie**, um darin eine Kategorie anzulegen;
- **Umbenennen**;
- **Verschieben**, um sie mit allem, was sie enthält, in eine andere Kategorie oder in
  die Wurzel des Speicherorts zu legen. Es wird nicht angeboten, wenn es kein Ziel gibt,
  und es wird abgelehnt, wenn das Ziel schon eine Kategorie dieses Namens hat;
- **Löschen**.

**Neue Kategorie**, neben dem Suchfeld, legt eine Kategorie in der Wurzel des Speicherorts
an. Ein Snippet hat **Bearbeiten** und **Löschen**.

Eine neue Kategorie fragt zuerst nach einem Namen: ein Name ohne Schrägstrich, der an
dieser Stelle noch nicht verwendet wird. Ein Snippet-Name ist im ganzen Speicherort
eindeutig, in welcher Kategorie es auch liegt.

Ein Löschen verlangt eine Bestätigung. Das Löschen einer Kategorie löscht alles darin, und
das Löschen eines Snippets löscht seine Datei. Nichts davon lässt sich rückgängig machen.

## Suchen

Das Suchfeld filtert den Baum nach Name, Befehl, Beschreibung und Tags der Snippets, ohne
Beachtung der Groß- und Kleinschreibung. Während Sie suchen, sind die Kategorien ohne
Treffer ausgeblendet und die anderen geöffnet.

## Das Snippet-Formular

**Neues Snippet** und **Bearbeiten** öffnen das Formular: bei **Bearbeiten** an der Stelle
des Snippets, bei einem neuen am Ende der Kategorie (oder von **Ohne Kategorie**).
**Speichern** schreibt die Datei, behält ihre Kommentare und ihr Layout und setzt `updated`
auf das heutige Datum. **Abbrechen** oder `Escape` schließt das Formular, ohne etwas zu
schreiben.

| Feld | Was einzutragen ist |
|---|---|
| Name | Der Name, der in der Befehlspalette angezeigt wird. Eindeutig in seinem Speicherort. |
| Kategorie | **Ohne Kategorie** oder eine Kategorie des Speicherorts, geschrieben als `docker / compose`. Eine andere zu wählen verschiebt das Snippet. |
| Befehl | Der einzufügende Text. `Enter` beginnt eine neue Zeile: ein mehrzeiliger Befehl wird unverändert eingefügt. Schreiben Sie `{{name}}`, wo ein Wert abgefragt werden soll. |
| Beschreibung | Ein Satz, der neben dem Namen angezeigt und mit ihm durchsucht wird. |
| Parameter | Eine Zeile pro im Befehl gefundenem Parameter: siehe unten. |

Die **Erweiterten Optionen**, standardmäßig eingeklappt, enthalten die optionalen Felder:
die Tags (durch Kommas getrennte Wörter, um das Snippet nach Thema zu finden) sowie Autor,
URL und E-Mail, die sagen, wer das Snippet geschrieben hat und wie man ihn erreicht,
nützlich in einem geteilten Ordner.

Ein neues Snippet wird in einer eigenen Datei gespeichert, benannt nach ihm, im Ordner
seiner Kategorie. Ein Snippet, das in einer von Hand geschriebenen Datei mit mehreren
Snippets liegt, wird an Ort und Stelle bearbeitet, die anderen bleiben unberührt.

## Parameter

Ein Parameter ist ein Name in doppelten geschweiften Klammern im Befehl, etwa
`{{container}}`. Das Formular listet sie auf, während Sie den Befehl eingeben, Sie
deklarieren sie also nicht selbst. Für jeden können Sie festlegen:

- einen **Standardwert**, der im [Popup, das die Werte abfragt](snippets.md#die-parameter-ausfüllen),
  beim Einfügen des Snippets markiert ist, sodass `Enter` ihn übernimmt;
- einen **Hilfetext**, der in diesem Formular unter dem Feld angezeigt wird.

Ein Name besteht aus Buchstaben, Ziffern, `_` und `-` und beginnt nicht mit einer Ziffer.
Leerzeichen um den Namen sind erlaubt (`{{ container }}`). Derselbe Name, der zweimal
vorkommt, wird nur einmal abgefragt. Alles andere zwischen doppelten geschweiften Klammern
bleibt Text.

## Warnungen

Unter dem Baum listet ein Block auf, was in den Dateien des Speicherorts nicht stimmt, eine
Zeile pro Eintrag mit dem Pfad der Datei. Es ist die einzige Stelle, an der ein Dateiname
erscheint, denn eine unlesbare Datei hat kein Snippet, das sich anzeigen ließe:

- ein Syntaxfehler: die Datei wird übersprungen, bis Sie ihn beheben;
- ein Snippet ohne `name`, das ignoriert wird;
- ein Name, den eine frühere Datei desselben Speicherorts bereits definiert: dieses Snippet
  wird ignoriert;
- ein in der Datei deklarierter Parameter (ein Standardwert oder ein Hilfetext), der im
  Befehl nicht verwendet wird.

Lesefehler werden auch ins [Protokoll](configuration.md#protokolle) geschrieben.

## Ein vollständiges Beispiel

So speichern Sie einen Befehl, der eine Shell in einem Container öffnet:

1. Klicken Sie auf **Neue Kategorie** und nennen Sie sie `docker`.
2. Klicken Sie bei der Kategorie `docker` auf **Neues Snippet**.
3. Tragen Sie den Namen `Shell in einem Container` ein.
4. Tragen Sie den Befehl `docker exec -it {{container}} {{shell}}` ein. Die beiden
   Parameter erscheinen darunter.
5. Geben Sie `shell` den Standardwert `sh` und `container` den Hilfetext `Name oder ID`.
6. Klicken Sie auf **Speichern**.

Öffnen Sie dann die Snippet-Palette mit `Ctrl+Shift+S`, wählen Sie das Snippet, füllen
Sie den Container aus und drücken Sie `Enter`: Der Befehl wird am Prompt eingefügt, nicht
ausgeführt.
