[English](../en/assistant.md) · [Français](../fr/assistant.md) · [Español](../es/assistant.md) · [Italiano](../it/assistant.md)

# Assistent

Der Assistent beantwortet Fragen neben dem Terminal, mit dem Modell deiner Wahl. Er ist
optional und standardmäßig ausgeschaltet: Solange er aus ist, erscheint außerhalb der
Einstellungen nichts von ihm, und es wird nie etwas gesendet.

Die auf dieser Seite genannten Tastenkürzel der Anwendung sind die von Linux. Unter macOS verwenden sie `Cmd`: siehe [Tastenkürzel unter macOS](keybindings.md#tastenkürzel-unter-macos).

- [Einschalten](#einschalten)
- [Das Panel](#das-panel)
- [Von einem Block aus](#von-einem-block-aus)
- [Was gesendet wird](#was-gesendet-wird)
- [Antworten und Befehle](#antworten-und-befehle)
- [Mit dem Hilfe-Panel](#mit-dem-hilfe-panel)

## Einschalten

Der dritte Schritt im [Fenster „Erste Schritte“](getting-started.md#das-fenster-erste-schritte)
bietet dasselbe Formular, und dort einen Anbieter zu speichern schaltet den Assistenten ein. Sonst öffne die Einstellungen, Abschnitt
**KI-Assistent** (unter *Automatisierung*):

1. Schalte **Assistenten einschalten** ein.
2. Klicke auf **Neuer Anbieter** und fülle sein Formular aus: einen Befehl, den du schon nutzt
   (Claude Code, Codex), eine lokale API wie Ollama oder eine entfernte API mit deinem
   Schlüssel.
3. Klicke auf **Testen**, dann auf **Speichern**. Der Test sendet einen festen Satz, nichts aus
   deinem Terminal.

Ein API-Schlüssel wird im Schlüsselbund des Systems gespeichert und nie wieder angezeigt. Ohne
Schlüsselbund legst du ihn in eine Umgebungsvariable und nennst sie unter
**Schlüsselvariable**. Bei mehreren Anbietern bestimmt **Standardanbieter**, mit welchem ein
Gespräch beginnt. **Löschen** entfernt einen Anbieter und was der Schlüsselbund für ihn
speichert, nach einer Bestätigung.

Eine API erhält ihn im üblichen Header ihres Formats; **Header für den Schlüssel** wählt den
anderen, für einen Dienst, der ihn erwartet.

Bei einer API fragt **Modelle laden** neben **Modell** den Server nach seinen Modellen, mit dem
eingegebenen Schlüssel und den Headern: Wählen Sie eines aus der Liste, die ein Filter
einschränkt, oder tippen Sie den Namen selbst. Nichts wird angefragt, bevor Sie die
Schaltfläche drücken.

Ein Befehl hat keine solche Liste: Lassen Sie **Modell** für seinen Standard leer. Claude Code
akzeptiert auch einen Alias wie `sonnet` oder `opus` oder einen vollständigen Namen wie
`claude-sonnet-5-6`.

Das **Modell** eines Anbieters ist das standardmäßig angefragte. **Angebotene Modelle** fügt
weitere zur Auswahl im Panel hinzu, ohne den Anbieter erneut einzurichten: Klicken Sie in dieser Zeile auf
**Modelle laden** und haken Sie sie an, oder tippen Sie ihre Namen mit **Modell hinzufügen** ein (bei einem Befehl der
einzige Weg). Haken Sie bei einem Modell, das Bilder lesen kann, **Nimmt Bilder an** an.

**HTTP-Header** fügt jeder Anfrage Header hinzu, für einen Dienst, der sie verlangt. Ihre Werte
stehen im Klartext in der Konfigurationsdatei.
`{session_id}` in einem Wert steht für eine Kennung, die während einer Unterhaltung gleich bleibt
und sich mit jeder neuen ändert.

Aktiviere **Geheim** für einen Header, dessen Wert niemand lesen soll, etwa ein Token: Sein
Wert liegt im Schlüsselbund des Systems statt in der Datei und wird nie wieder angezeigt.
Ein Header, der allein authentifiziert (`authorization`, `x-api-key` oder `api-key`), macht
den API-Schlüssel optional.

Dasselbe lässt sich in die Konfigurationsdatei schreiben:

```toml
[ai]
enabled = true

[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "<model>"
```

Alle Schlüssel sind in [Konfiguration](configuration.md) beschrieben. Codex ist unter macOS
nicht verfügbar.

## Das Panel

`Ctrl+Shift+A` öffnet das Panel rechts im Fenster oder schließt es; die Befehlspalette
führt **Assistent** ebenfalls auf. Die Bereiche werden schmaler und machen ihm Platz. Ziehe
an seinem linken Rand, um die Breite zu ändern.

- Jeder Bereich hat sein eigenes Gespräch: Das Panel zeigt das des aktiven Bereichs, und mit
  dem Schließen des Bereichs geht es verloren.
- Die Liste oben wählt den Anbieter, angezeigt als **lokal** oder **entfernt**.
- Hat der Anbieter angebotene Modelle, wählt eine zweite Liste das Modell. Die Wahl gehört zum
  Gespräch; nach einem Wechsel erscheint vor dem Senden an ein entferntes Modell wieder die
  Vorschau, mit dem Verlauf.
- Tippe eine Frage und drücke `Enter`, um sie zu senden; `Shift+Enter` fügt eine Zeile ein.
- **Abbrechen** stoppt die Antwort, die gerade eintrifft.
- `Escape` oder ein Klick in einen Bereich gibt die Tastatur an das Terminal zurück.

## Von einem Block aus

Ist der Assistent eingeschaltet, können Sie ihn zum Inhalt des Terminals befragen:

- Das Kontextmenü eines Blocks oder einer Auswahl hat ein Untermenü **Assistent** mit **Vom Assistenten erklären
  lassen**, **Dem Assistenten eine Frage stellen** und bei einem fehlgeschlagenen Befehl
  **Vom Assistenten korrigieren lassen**.
- Ein fehlgeschlagener Befehl hat rechts auf seiner Karte, unter dem Einklapp-Pfeil, eine
  Schaltfläche `?`: Sie fragt nach einer Korrektur.
- Die Befehlspalette listet **Vom Assistenten erklären lassen**, **Vom Assistenten
  korrigieren lassen** und **Befehl vorschlagen**. Sie haben kein Standardkürzel: siehe
  [Tastenkürzel](keybindings.md).

Ohne Auswahl nehmen die Palette und die Kürzel den letzten Befehl. Eine Anfrage sendet
einen Block oder eine Auswahl, nie die anderen Blöcke. **Befehl vorschlagen** sendet nur
Ihre Beschreibung, das Verzeichnis, die Shell und das System.

## Was gesendet wird

Der Entwurf unter dem Gespräch ist die Vorschau: Er zeigt genau, was gesendet wird, und an
einen entfernten Anbieter geht nichts vor **Senden**. Ein Anbieter ist lokal, wenn seine
Adresse dieser Rechner ist, außer bei den entfernten Modellen, die ein lokales Ollama
bereitstellt. Ein Befehl gilt immer als entfernt, und das Panel führt auf, was er selbst
hinzufügt, etwa die E-Mail-Adresse deines Kontos und das Datum.

Erkannte Geheimnisse (Schlüssel, Token, Passwörter) werden durch `[secret N]` ersetzt.
Graphene sucht nach privaten Schlüsseln, den Token von GitHub, GitLab, AWS, Slack, Stripe,
OpenAI, Anthropic, Google, npm und Hugging Face, JWTs, `Authorization`-Headern, Passwörtern
in einer URL oder für `curl -u`, Werten, die einem Namen wie `API_KEY` oder `DB_PASS`
zugewiesen werden, und dem Wert nach einer Option wie `--password` oder `--token`.
Das sind die eingebauten Regeln: Du kannst sie in [`[secrets]`](configuration.md#secrets) ändern und eigene hinzufügen.

Wurde eines irrtümlich erkannt, kannst du es nur für diese Anfrage im Klartext senden. Die
Erkennung findet nicht jedes Geheimnis: Lies die Vorschau.

Nach einem Wechsel des Anbieters zeigt die Vorschau auch die früheren Nachrichten, die der
neue nie erhalten hat.

## Bilder

Sie können einer Frage Bildschirmfotos oder andere Bilder anhängen:

- Kopieren Sie das Bild und fügen Sie es mit `Ctrl+V` (oder Ihrem Einfügekürzel) ein,
  während das Panel die Tastatur hat.
- Oder legen Sie eine PNG-Datei auf dem Fenster ab, während das Panel die Tastatur hat.
  Hat sie das Terminal, wird dort stattdessen der
  [Pfad der Datei](selection-and-clipboard.md#dateien-ablegen) eingefügt.

Jedes Bild erscheint als Miniatur über der Frage; `×` entfernt es. Eine Frage nimmt
höchstens 4 Bilder und eine Unterhaltung 16. Bilder über 2576 Pixel werden verkleinert.

Ein Modell erhält Bilder nur, wenn in den Einstellungen **Nimmt Bilder an** für es angekreuzt
ist. Bei einem anderen Modell wird nichts angehängt, und eine Unterhaltung mit Bildern kann
erst an es gesendet werden, wenn Sie **Bilder entfernen** wählen oder zurückwechseln.

**Geheimnisse in Bildern werden nicht verdeckt**: sehen Sie sie vor dem Senden an. Eine
Frage mit Bildern wird nie von selbst gesendet, und die Vorschau zeigt sie. Sie werden mit
jeder folgenden Frage der Unterhaltung erneut gesendet.

Graphene behält Bilder nur im Speicher und verliert sie mit dem Bereich. Codex liest Bilder
nur aus Dateien: sie werden in das private, leere Verzeichnis der Anfrage geschrieben, nur
für Sie lesbar, und am Ende gelöscht.

## Antworten und Befehle

Antworten werden formatiert angezeigt: Text, Listen und Code. Bilder und HTML bleiben Text,
und nichts wird heruntergeladen. Die Adresse eines Links steht unter seinem Absatz und wird
erst beim Klicken geöffnet.

Jeder vorgeschlagene Befehl hat drei Schaltflächen. Es sind deine Aktionen: Der Assistent
führt nichts aus.

- **Ausführen** fügt ihn am Prompt des aktiven Bereichs ein, und nur dort, und startet
  ihn, auf deinen Klick und ohne Rückfrage. Was du dort getippt, aber nicht abgeschickt
  hattest, wird zurückgelegt und erscheint beim nächsten Prompt wieder.
- **Einfügen** schreibt ihn an den Cursor des Prompts des aktiven Bereichs, und nur in
  diesen, auch wenn die Eingabe an mehrere Bereiche geht. Er wird nicht ausgeführt: Lies ihn
  und drücke dann selbst `Enter`.
- **Kopieren** legt ihn in die Zwischenablage.

**Einfügen** ist ausgegraut, mit dem Grund beim Überfahren, wenn der Befehl von selbst etwas
ausführen könnte: Die Shell wartet nicht an ihrem Prompt (oder hat keine
[Shell-Integration](command-blocks.md#shell-integration)), der Befehl enthält Steuerzeichen, oder er hat
mehrere Zeilen, die die Shell nicht als Einfügung entgegennimmt.

Für **Ausführen** gelten dieselben Regeln, und die Shell muss deine Eingabe zurücklegen
können: zsh, fish oder bash ab 4.4 mit Bracketed Paste, mit einer
[Shell-Integration](command-blocks.md#shell-integration), die von dieser Version von Graphene gestartet wurde
(nach einem Update einen neuen Bereich öffnen). In einem unfertigen Befehl
(Fortsetzungszeile) oder in der Suche der Shell wird nichts ausgeführt, und die Glocke
ertönt.

Ein Befehl mit versteckten Zeichen (bidirektionale Steuerzeichen, die den angezeigten Text
umordnen, oder unsichtbare Zeichen) ist vielleicht nicht der, den du liest: Er wird weder
eingefügt noch ausgeführt, in welchem Zustand die Shell auch ist. Jedes dieser Zeichen wird
als `<U+202E>` angezeigt, mit dem Grund unter dem Befehl, und **Kopieren** kopiert den Befehl
so, wie er angezeigt wird. Emoji und Schriften, die ihre Zeichen verbinden oder variieren,
werden angenommen. Flaggen von Unterteilungen, etwa die Schottlands, und ein Verbinder am
Wortende werden abgelehnt.

## Mit dem Hilfe-Panel

Ist auch das [Hilfe-Panel](getting-started.md#das-hilfe-panel) geöffnet, zeigt das Fenster
das Terminal, den Assistenten und dann die Hilfe. Blieben dem Terminal weniger als 60 Spalten,
teilen sie sich einen Platz mit je einem Reiter; beim Wechseln geht nichts verloren.
