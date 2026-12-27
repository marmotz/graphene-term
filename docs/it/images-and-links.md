[English](../en/images-and-links.md) · [Français](../fr/images-and-links.md) · [Español](../es/images-and-links.md) · [Deutsch](../de/images-and-links.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Immagini e link

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

- [Immagini nel terminale](#immagini-nel-terminale)
- [Link cliccabili](#link-cliccabili)
- [Percorsi di file](#percorsi-di-file)

## Immagini nel terminale

I programmi possono disegnare immagini direttamente nel terminale. Graphene supporta i
due formati comuni:

- il **kitty graphics protocol**, immagini fisse e animazioni, compresa la modalità a
  segnaposto usata da `tmux` e da alcuni editor;
- le immagini **sixel**.

Per provarlo, usa un programma che supporti uno dei due formati, come `chafa` o
`img2sixel` (libsixel):

```bash
chafa picture.png
img2sixel picture.png
```

Come si comportano le immagini:

- Un'immagine sta nel testo come un blocco di caratteri: scorre con l'output, resta
  nella cronologia, e viene cancellata quando il programma pulisce quella parte dello
  schermo.
- Il testo stampato sopra un'immagine ne sostituisce quella parte.
- Ingrandire il carattere (`Ctrl+=` / `Ctrl+-`) ridimensiona le immagini con il testo.
- Restringere la finestra può tagliare un'immagine; riallargarla la ripristina.
- Ogni riquadro conserva fino a 256 MiB di dati di immagine. Un'immagine o
  un'animazione molto grande oltre quel limite viene rifiutata.
- Selezionare e copiare una parte dello schermo che contiene un'immagine copia anche
  l'immagine (vedi [Selezione e appunti](selection-and-clipboard.md#cosa-viene-copiato)).

## Link cliccabili

Graphene rende cliccabili due tipi di link:

- i **link impostati dai programmi**, che marcano un pezzo di testo come link (la
  sequenza di escape OSC 8; `ls --hyperlink`, `gcc`, gli strumenti di `systemd` e altri
  possono emetterli);
- gli **URL rilevati nel testo**, che iniziano con `http://`, `https://`, `file:` o
  `mailto:`. La punteggiatura subito dopo un URL (un punto finale, una virgoletta o una
  parentesi di chiusura) ne resta fuori.

Un link sotto il puntatore del mouse è sottolineato.

| Per fare questo                               | Con                                                |
|-----------------------------------------------|----------------------------------------------------|
| Aprire un link                                | Farci clic (senza muovere il mouse)                |
| Aprire un link dove un programma usa il mouse | `Ctrl` + clic (`Cmd` su macOS)                     |
| Selezionare del testo dentro un link          | Trascinare, doppio o triplo clic, o `Shift` + clic |

I link si aprono con l'applicazione predefinita del tuo desktop: il browser per i link
web, il programma di posta per `mailto:`. Un link `file:` a un file si apre come un
[percorso di file](#percorsi-di-file); a una cartella, nel gestore di file.

Per sicurezza, un programma non può far fare qualsiasi cosa a un clic:

- i link `http`, `https`, `mailto` e `file` si aprono direttamente;
- un link impostato da un programma con un altro schema (`ssh:`, `vscode:`...) chiede
  prima conferma. Il riquadro mostra l'indirizzo completo, su più righe se necessario, uno
  molto lungo con la parte centrale tagliata. Gli spazi e tutti i caratteri fuori
  dall'ASCII semplice sono scritti come `%XX`, perché nessuno passi per un altro;
  l'indirizzo aperto è quello originale. **Annulla** ha il focus: fai clic su **Apri**, o
  premi `Tab` e poi `Invio`;
- un indirizzo senza schema non viene mai aperto;
- un link `file://` che nomina un'altra macchina (`file://other-host/...`) non viene
  aperto: si aprono solo i file della tua macchina.

Gli URL rilevati sono limitati ai quattro schemi di sopra.

Nell'output di un'altra macchina (una sessione SSH, o il blocco di un
[`ssh` integrato](command-blocks.md#sessioni-ssh)), un link `file:` non è un link:
aprirebbe un file della tua macchina scelto dall'altra. Gli altri link funzionano.

## Percorsi di file

Il percorso di un file esistente mostrato nell'output, come `src/main.rs:12:5` nel
messaggio di un compilatore, di un linter, di un test o di `grep -n`, è anch'esso
cliccabile: è sottolineato sotto il puntatore e si apre alla sua riga. Valgono gli stessi
clic dei link.

- È riconosciuto un percorso con o senza `:riga` o `:riga:colonna`. Le cartelle no.
- Un percorso relativo è cercato nella cartella in cui il comando è iniziato, poi in quella
  in cui è terminato (per `cd x && make`). Senza
  l'[integrazione con la shell](command-blocks.md#integrazione-con-la-shell), nella
  cartella corrente della shell.
- Un percorso con spazi è riconosciuto tra virgolette, o con gli spazi preceduti da `\`.
- Non viene rilevato nulla in una sessione SSH (`ssh`, `mosh`...), dove il percorso indica
  un file di un'altra macchina, né nella riga di comando che stai scrivendo. Lo stesso
  vale per ciò che l'[`ssh` integrato](command-blocks.md#sessioni-ssh) stampa nel proprio
  blocco, come il messaggio di benvenuto dell'host, anche se avviato tramite un alias.
- Altre forme come `file(12,5)` aprono il file senza andare alla riga.

Graphene sceglie l'applicazione in quest'ordine, per i percorsi e i link `file:`:

1. la tua regola per l'estensione del file (vedi la
   [configurazione](configuration.md#links));
2. per un file che non è di testo (immagine, PDF, archivio): l'applicazione predefinita del
   desktop;
3. per un file di testo: `$VISUAL`, altrimenti `$EDITOR`, come impostati nella shell del
   riquadro;
4. senza nessuno dei due: l'applicazione predefinita del desktop, senza andare alla riga.

Gli editor con una finestra propria (VS Code, Zed, JetBrains, Kate, Sublime Text,
Emacs...) si avviano da soli. Gli altri (Vim, Neovim, nano, Helix, micro, Kakoune...) si
aprono in un nuovo riquadro, a destra di un riquadro largo o sotto uno alto. Se il
riquadro è troppo piccolo, si prova l'altro lato, poi una nuova scheda. Il riquadro si
chiude quando l'editor termina, e chiuderlo chiede conferma come per ogni programma in
esecuzione. Per disattivare il rilevamento, imposta
[`links.file_paths`](configuration.md#links) a `false`. Puoi anche disattivarlo, e modificare le regole, nella sezione **Collegamenti** delle impostazioni.
