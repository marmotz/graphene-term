[English](../en/input-editor.md) · [Français](../fr/input-editor.md) · [Español](../es/input-editor.md) · [Deutsch](../de/input-editor.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Editor di input

Al prompt della shell, Graphene ti permette di modificare la riga di comando come in un
editor di testo: fai clic per spostare il cursore, seleziona con la tastiera,
sostituisci una selezione digitando.

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

- [Quando è disponibile](#quando-è-disponibile)
- [Scorciatoie al prompt](#scorciatoie-al-prompt)
- [Scorciatoie del prompt su macOS](#scorciatoie-del-prompt-su-macos)
- [Selezionare e sostituire](#selezionare-e-sostituire)
- [Metodi di input (IME)](#metodi-di-input-ime)
- [Limiti](#limiti)

## Quando è disponibile

L'editor di input funziona al prompt di zsh, bash o fish avviati da Graphene con la sua
[integrazione con la shell](command-blocks.md#integrazione-con-la-shell). È disattivato
mentre un comando è in esecuzione, dentro i programmi a schermo intero, e nelle shell
senza l'integrazione: lì, ogni tasto va al programma come in qualsiasi terminale.

La tua shell mantiene il pieno controllo della riga di comando: il completamento
(`Tab`), la cronologia (`Up` / `Down`) e le tue associazioni di tasti funzionano come
al solito.

## Scorciatoie al prompt

| Tasti                           | Azione                                        |
|---------------------------------|-----------------------------------------------|
| Clic sinistro nella riga di comando | Spostare lì il cursore                    |
| `Ctrl+Left` / `Ctrl+Right`      | Inizio della parola precedente / successiva   |
| `Ctrl+Backspace` / `Ctrl+Delete` | Cancellare la parola prima / dopo il cursore |
| `Home` / `End`                  | Inizio / fine della riga                      |
| `Ctrl+Home` / `Ctrl+End`        | Inizio / fine di un comando su più righe      |
| `Shift+Left` / `Shift+Right`    | Estendere la selezione di un carattere        |
| `Shift+Up` / `Shift+Down`       | Estendere la selezione di una riga            |
| `Shift+Home` / `Shift+End`      | Estendere la selezione fino all'inizio / alla fine della riga |
| `Ctrl+Shift+Left` / `Ctrl+Shift+Right` | Estendere la selezione fino all'inizio / alla fine di una parola |
| `Ctrl+A`                        | Selezionare tutta la riga di comando          |
| `Shift+Enter`                   | Nuova riga, senza eseguire il comando         |

Con più riquadri nella scheda, `Ctrl+Shift+Left` / `Right` spostano invece il focus tra
i riquadri (vedi [Schede e riquadri](tabs-and-panes.md#riquadri)).

Al prompt, `Ctrl+A` seleziona la riga di comando invece di andare al suo inizio come
fanno di solito le shell: usa `Home` per questo. Queste scorciatoie del prompt non si
possono cambiare nella configurazione.

## Scorciatoie del prompt su macOS

Su macOS il prompt segue i tasti di modifica del sistema. I tasti `Ctrl` (`Ctrl+A`,
`Ctrl+Left`...) non vengono intercettati: vanno alla shell. Il clic, `Home` / `End`,
`Shift` con le frecce, `Home` o `End`, e `Shift+Enter` funzionano come sopra.

| Tasti                                       | Azione                                             |
|---------------------------------------------|----------------------------------------------------|
| `Alt+Left` / `Alt+Right`                    | Inizio della parola precedente / successiva        |
| `Alt+Backspace` / `Alt+Delete`              | Cancellare la parola prima / dopo il cursore       |
| `Cmd+Left` / `Cmd+Right`                    | Inizio / fine della riga                           |
| `Cmd+Up` / `Cmd+Down`                       | Inizio / fine di un comando su più righe           |
| `Alt+Shift+Left` / `Alt+Shift+Right`        | Estendere la selezione fino all'inizio / alla fine di una parola |
| `Cmd+Shift+Left` / `Cmd+Shift+Right`        | Estendere la selezione fino all'inizio / alla fine della riga |
| `Cmd+A`                                     | Selezionare tutta la riga di comando               |

`Alt` è il tasto Opzione. `Cmd+Shift+Up` / `Down` selezionano i blocchi di comando, come
ovunque nel riquadro.

## Selezionare e sostituire

Una selezione nella riga di comando è una selezione normale: `Ctrl+Shift+C` la copia,
e su Linux riempie anche la selezione primaria (incolla con il clic centrale). In fish, gli
spazi che disegna davanti alle righe successive di un comando su più righe non vengono
copiati.

Digitare, `Backspace`, `Delete`, `Ctrl+Backspace`, `Ctrl+Delete` o `Shift+Enter` su
una selezione nella riga di comando la sostituisce, come in un editor. Una selezione
che arriva all'output sopra il prompt non viene sostituita: viene annullata e il tasto
va alla shell come al solito.

## Metodi di input (IME)

Graphene digita attraverso il metodo di input del tuo sistema (fcitx5 o IBus su Linux,
sorgenti di input su macOS): testo cinese, giapponese e coreano, emoji, caratteri
composti.

- **In un riquadro**, il testo in composizione viene disegnato al cursore, sottolineato.
  Al prompt, il testo alla sua destra si sposta per fargli posto; nei programmi a
  schermo intero viene disegnato sopra lo schermo. La finestra dei candidati si apre
  dove inizia la composizione.
- **Il testo confermato** va al riquadro attivo, o a tutti i riquadri durante il
  [broadcast](tabs-and-panes.md#broadcast). Al prompt sostituisce una selezione nella
  riga di comando, come quando si digita. Non attiva mai una scorciatoia da tastiera.
- **Nella tavolozza dei comandi**, il testo in composizione è mostrato dopo la tua
  ricerca, sottolineato, e filtra l'elenco una volta confermato.
- **Nel campo della [ricerca nella cronologia](command-blocks.md#cercare-nella-cronologia)**,
  il testo in composizione è mostrato nel campo, sottolineato, e vi entra una volta
  confermato. La finestra dei candidati si apre lì.
- **Nella finestra che chiede un nome** (scheda, segnalibro, disposizione), il testo in
  composizione è mostrato nel campo, sottolineato, e vi entra una volta confermato.
- **Nella finestra delle impostazioni**, anche i campi di testo usano il metodo di input.

Spostare il focus (un altro riquadro, la tavolozza, la barra di ricerca, un'altra
finestra) scarta il testo in composizione. Per digitare senza il metodo di input,
disattiva **Metodo di input (IME)** nella sezione **Tastiera** della finestra delle
impostazioni, o imposta `ime = false` in [`[keyboard]`](configuration.md#keyboard).

## Limiti

- A un prompt di continuazione (`>`, dopo una riga terminata da `\` o con una virgoletta
  aperta in zsh o bash), le righe già inserite non sono più modificabili: `Ctrl+A`
  seleziona solo la riga corrente.
- Un suggerimento automatico in grigio (fish, zsh-autosuggestions) non fa ancora parte
  della riga di comando: una selezione trascinata sopra di esso può cancellare più di
  quanto selezionato. L'annullamento della tua shell ripristina la riga.
- Su macOS, la Bash di sistema (3.2) non può usare l'editor di input: il prompt si
  comporta come in un terminale semplice. Usa zsh (la shell predefinita di macOS) o una
  Bash più recente.
- Il testo in composizione non viene mostrato nel campo della ricerca nella cronologia,
  solo il testo confermato. La casella per rinominare una scheda, le finestre di dialogo
  e i menu contestuali ignorano il metodo di input.
- Nella tavolozza dei comandi, il cursore di testo resta dopo il testo in composizione.
