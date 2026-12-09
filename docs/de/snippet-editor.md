[English](../en/snippet-editor.md) · [Français](../fr/snippet-editor.md) · [Español](../es/snippet-editor.md) · [Italiano](../it/snippet-editor.md)

> Von einer KI aus der englischen Fassung übersetzt, nicht geprüft.

# Snippet-Editor

Der Abschnitt **Snippets** des [Einstellungs-Tabs](configuration.md#einstellungs-tab)
legt die [Snippet](snippets.md)-Dateien an und bearbeitet sie, ohne dass Sie TOML von Hand
schreiben müssen. Öffnen Sie ihn mit `Ctrl+,` und klicken Sie in der Seitenleiste auf
**Snippets**.

- [Der Baum](#der-baum)
- [Ordner und Projekte hinzufügen](#ordner-und-projekte-hinzufügen)
- [Ordner, Dateien und Snippets](#ordner-dateien-und-snippets)
- [Das Snippet-Formular](#das-snippet-formular)
- [Parameter](#parameter)
- [Warnungen](#warnungen)
- [Ein vollständiges Beispiel](#ein-vollständiges-beispiel)

## Der Baum

Unter dem Schalter und dem Feld zum Hinzufügen eines Ordners zeigt der Abschnitt ein Feld
für jeden Ort, an dem Snippets liegen, in der Reihenfolge, in der Graphene sie liest:

1. der globale Ordner (`snippets/` im [Konfigurationsordner](configuration.md#speicherorte-der-dateien));
2. die Projekte, die vom aktuellen Ordner jedes Panes des Fensters aus gefunden werden;
3. die Ordner, die Sie hinzugefügt haben.

Ein Feld listet seine Ordner, seine Dateien und unter jeder Datei ihre Snippets. Der Baum
wird beim Öffnen des Abschnitts und nach jeder Ihrer Änderungen neu gelesen. Wenn Sie eine
Datei von Hand ändern, während der Abschnitt offen ist, ändern Sie hier etwas oder öffnen
Sie den Abschnitt erneut, um es zu sehen.

**Snippets der Projekte laden**, ganz oben, ist die Einstellung `snippets.project`: Sie
schaltet die Ordner `.graphene/snippets/` ein oder aus.

## Ordner und Projekte hinzufügen

**Ordner hinzufügen** nimmt den Pfad eines Ordners; `~` steht für Ihren Home-Ordner. Der
Ordner muss existieren. Ein Ordner, der `.graphene/snippets/` enthält, wird als Projekt
hinzugefügt, jeder andere als Snippet-Ordner. Er wird in `snippets.folders` geschrieben.

Die Schaltfläche **Entfernen** eines hinzugefügten Ordners nimmt ihn aus der Liste und
lässt seine Dateien unberührt.

**.graphene/snippets im aktuellen Ordner anlegen** erscheint, wenn der aktuelle Ordner des
aktiven Panes noch keinen Projektordner hat. Es legt den Ordner an, bereit für die
Snippets, die Sie mit diesem Projekt aufbewahren.

## Ordner, Dateien und Snippets

Jeder Ordner und jede Datei hat eigene Schaltflächen:

- bei einem Ordner **Neuer Ordner**, **Neue Datei**, **Umbenennen** und **Löschen**;
- bei einer Datei **Neues Snippet**, **Umbenennen** und **Löschen**;
- bei einem Snippet **Bearbeiten** und **Löschen**.

Ein neuer Ordner oder eine neue Datei fragt zuerst nach einem Namen: ein Name ohne
Schrägstrich, der an dieser Stelle noch nicht verwendet wird. Dateinamen erhalten die
Endung `.toml` automatisch.

Ein Löschen verlangt eine Bestätigung. Das Löschen eines Ordners löscht alles darin, und
das Löschen des letzten Snippets einer Datei löscht die Datei. Nichts davon lässt sich
rückgängig machen.

## Das Snippet-Formular

**Neues Snippet** und **Bearbeiten** öffnen das Formular unter der Datei. **Speichern**
schreibt die Datei, behält ihre Kommentare und ihr Layout und setzt `updated` auf das
heutige Datum. **Abbrechen** oder `Escape` schließt das Formular, ohne etwas zu schreiben.

| Feld | Was einzutragen ist |
|---|---|
| Name | Der Name, der in der Befehlspalette angezeigt wird. Eindeutig in seiner Datei. |
| Befehl | Der einzufügende Text. `Enter` beginnt eine neue Zeile: ein mehrzeiliger Befehl wird unverändert eingefügt. Schreiben Sie `{{name}}`, wo ein Wert abgefragt werden soll. |
| Beschreibung | Ein Satz, der neben dem Namen angezeigt und mit ihm durchsucht wird. |
| Tags | Durch Kommas getrennte Wörter, um das Snippet nach Thema zu finden. |
| Autor, URL, E-Mail | Wer das Snippet geschrieben hat und wie man ihn erreicht. Optional, nützlich in einem geteilten Ordner. |
| Parameter | Eine Zeile pro im Befehl gefundenem Parameter: siehe unten. |

Wird einer Datei, die ein Snippet enthält, ein zweites hinzugefügt, wird sie zu einer
`[[snippets]]`-Datei, wobei das erste Snippet seinen Namen behält.

## Parameter

Ein Parameter ist ein Name in doppelten geschweiften Klammern im Befehl, etwa
`{{container}}`. Das Formular listet sie auf, während Sie den Befehl eingeben, Sie
deklarieren sie also nicht selbst. Für jeden können Sie festlegen:

- einen **Standardwert**, der im [Formular, das die Werte abfragt](snippets.md#die-parameter-ausfüllen),
  beim Einfügen des Snippets markiert ist, sodass `Enter` ihn übernimmt;
- einen **Hilfetext**, der in diesem Formular unter dem Feld angezeigt wird.

Ein Name besteht aus Buchstaben, Ziffern, `_` und `-` und beginnt nicht mit einer Ziffer.
Leerzeichen um den Namen sind erlaubt (`{{ container }}`). Derselbe Name, der zweimal
vorkommt, wird nur einmal abgefragt. Alles andere zwischen doppelten geschweiften Klammern
bleibt Text.

## Warnungen

Unter einer Datei weist eine Zeile auf das Problem hin:

- ein Syntaxfehler: die Datei wird übersprungen, bis Sie ihn beheben;
- ein Snippet ohne `name`, das ignoriert wird;
- ein Name, den eine frühere Datei desselben Feldes bereits definiert: dieses Snippet wird
  ignoriert;
- ein in der Datei deklarierter Parameter (ein Standardwert oder ein Hilfetext), der im
  Befehl nicht verwendet wird.

Lesefehler werden auch ins [Protokoll](configuration.md#protokolle) geschrieben.

## Ein vollständiges Beispiel

So speichern Sie einen Befehl, der eine Shell in einem Container öffnet:

1. Klicken Sie beim globalen Ordner auf **Neue Datei** und nennen Sie sie `docker`.
2. Klicken Sie bei dieser Datei auf **Neues Snippet**.
3. Tragen Sie den Namen `Shell in einem Container` ein.
4. Tragen Sie den Befehl `docker exec -it {{container}} {{shell}}` ein. Die beiden
   Parameter erscheinen darunter.
5. Geben Sie `shell` den Standardwert `sh` und `container` den Hilfetext `Name oder ID`.
6. Klicken Sie auf **Speichern**.

Öffnen Sie dann die Snippet-Palette mit `Ctrl+Shift+S`, wählen Sie das Snippet, füllen
Sie den Container aus und drücken Sie `Enter`: Der Befehl wird am Prompt eingefügt, nicht
ausgeführt.
