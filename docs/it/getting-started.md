[English](../en/getting-started.md) · [Français](../fr/getting-started.md) · [Español](../es/getting-started.md) · [Deutsch](../de/getting-started.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Primi passi

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

## Primo avvio

Avvia **Graphene Term** dal menu delle applicazioni, oppure esegui `graphene` da un
altro terminale.

Si apre una finestra con la tua shell abituale (quella di `$SHELL`). Al primo avvio,
Graphene scrive anche il suo file di configurazione con tutte le impostazioni
commentate (vedi [Configurazione](configuration.md)); non serve modificarlo per
iniziare.

Se la tua shell è zsh, bash o fish, Graphene imposta da solo la sua
[integrazione con la shell](command-blocks.md#integrazione-con-la-shell): i tuoi
dotfile non vengono modificati.

## Cinque cose da provare

1. **Blocchi di comando.** Esegui alcuni comandi, per esempio `ls` e poi `false`. Ogni
   comando e il suo output formano un blocco con una barra colorata a sinistra: verde
   in caso di successo, rossa in caso di errore, gialla mentre è in esecuzione. Fai
   clic sulla barra per selezionare il blocco, poi premi `Ctrl+Shift+Alt+O` per
   copiarne l'output, o `Ctrl+Shift+Z` per comprimerlo. Vedi
   [Blocchi di comando](command-blocks.md).
2. **La tavolozza dei comandi.** Premi `Ctrl+Shift+P`, digita qualche lettera
   (`dividi`, `tema`, `scheda`...) e premi `Enter`. Ci sono tutte le azioni, con la loro
   scorciatoia. Vedi [Schede e riquadri](tabs-and-panes.md#tavolozza-dei-comandi).
3. **Dividere la finestra.** Premi `Ctrl+Shift+E` per dividere a destra,
   `Ctrl+Shift+O` per dividere in basso. Fai clic su un riquadro o usa
   `Ctrl+Shift+Freccia` per spostarti tra loro, e trascina la barra del titolo di un
   riquadro per spostarlo. Vedi [Schede e riquadri](tabs-and-panes.md).
4. **La finestra delle impostazioni.** Premi `Ctrl+,` per cambiare il carattere, il
   cursore, le scorciatoie da tastiera e altro. Le modifiche si applicano subito. Vedi
   [Configurazione](configuration.md#finestra-delle-impostazioni).
5. **Un tema.** Fai clic destro nella finestra, apri **Temi** e scegline uno; oppure
   impostalo nella finestra delle impostazioni. Vedi [Temi](themes.md).

Al prompt puoi anche fare clic nella riga di comando per spostare il cursore, e
selezionare il testo con `Shift+Freccia` come in un editor: vedi
[Editor di input](input-editor.md).

## Il pannello di aiuto

Questa guida è integrata in Graphene. Premi `Ctrl+Shift+F1`, o esegui **Aiuto** dalla
tavolozza dei comandi, per aprirla in un pannello a destra della finestra; premilo di
nuovo per chiuderla. Il pannello si apre sull'ultima pagina letta, l'indice la prima
volta.

- La barra delle schede e i riquadri gli fanno posto alla sua sinistra, come per una
  finestra più stretta. Trascina il suo bordo sinistro per cambiarne la larghezza: tra
  280 punti e il 60 % della finestra, lasciando sempre 20 colonne al terminale. La
  larghezza viene ricordata per la volta successiva.
- Le frecce in alto vanno avanti e indietro tra le pagine lette; il menu accanto elenca
  tutte le pagine, dopo il [promemoria delle scorciatoie](keybindings.md#promemoria)
  (`Ctrl+Shift+?`) e il [registro delle versioni](#il-registro-delle-versioni). Il link in basso apre la pagina su GitHub.
- Il pulsante sole o luna accanto al menu passa il pannello da un tema chiaro a uno
  scuro, solo per il pannello. Segue il tema del terminale finché non ne scegli uno; la
  tua scelta viene ricordata.
- Il campo sotto di esse cerca in tutte le pagine della guida mentre scrivi, senza
  badare a maiuscole o accenti (`ecran` trova `écran`), codice compreso. Le sezioni
  trovate sostituiscono la pagina, ciascuna sotto il titolo della sua pagina: fai clic
  su una per aprirla al suo titolo, con le corrispondenze evidenziate. Fai di nuovo clic
  nel campo per riavere l'elenco; svuotalo per vedere la pagina.
  La croce in fondo al campo lo svuota.
- I link a un'altra pagina della guida si aprono nel pannello. I link a qualsiasi altra
  cosa (la guida in un'altra lingua, la documentazione per chi contribuisce, un sito
  web) si aprono nel browser.
- Il pannello prende la tastiera solo quando ci fai clic: fino ad allora la tiene il
  terminale. Dopo il clic, `Escape` lo chiude e restituisce la tastiera al riquadro; anche
  un clic in un riquadro la restituisce. Le scorciatoie di Graphene continuano a
  funzionare.
- **Scopri di più** nella [finestra delle impostazioni](configuration.md#finestra-delle-impostazioni)
  lo apre nell'ultimo terminale usato. Funziona anche nel
  [quick terminal](quick-terminal.md).
- Nella [tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi), `F1` lo apre
  alla sezione dell'azione selezionata.

La guida segue la lingua dell'interfaccia: inglese, francese, spagnolo, tedesco o
italiano (francese per `fr-CA`). Le guide in spagnolo, tedesco e italiano sono tradotte
da un'IA e non ancora revisionate.

## La finestra dei primi passi

Al primo avvio, una finestra **Primi passi** si apre sopra il terminale, in quattro passi:

- **Tema**: seguire o no l'aspetto del sistema, e scegliere il tema, oppure quelli chiaro
  e scuro.
- **Carattere**: la famiglia di caratteri e la dimensione.
- **Suggerimenti e assistente**: tenere o no i [suggerimenti](#suggerimenti) e le
  [spiegazioni dei comandi falliti](command-blocks.md#comandi-falliti) e, se vuoi
  l'[assistente](assistant.md), configurare un fornitore con lo stesso modulo della sezione
  **Assistente IA** delle impostazioni. Premere **Prova**, poi **Salva**: salvare un
  fornitore attiva l'assistente, e ciò che è digitato e non salvato va perso alla chiusura
  della finestra.
- **Scorciatoie principali**: i tasti da conoscere, così come sono impostati sul tuo
  computer: la tavolozza dei comandi, la divisione, una nuova scheda, la ricerca nella
  cronologia e l'aiuto.

I passi del tema e del carattere sono le stesse impostazioni della finestra delle
impostazioni. Ogni modifica viene scritta subito in `config.toml` e applicata al
terminale dietro la finestra, e alcune righe di esempio mostrano i colori e il carattere.
Saltare la finestra conserva ciò che hai cambiato.

- **Indietro** e **Avanti** percorrono i passi, e **Fine** chiude la finestra all'ultimo.
  **Salta** o `Escape` la chiudono a qualsiasi passo.
- **Apri la guida**, nell'ultimo passo, chiude la finestra e apre la
  [pagina di benvenuto](welcome.md) nel pannello di aiuto.

Si apre una sola volta, nella prima finestra o alla prima comparsa del
[quick terminal](quick-terminal.md), non quando il quick terminal si avvia nascosto. Se è
già aperta una finestra di dialogo, come la scelta di una disposizione all'avvio, attende
che si chiuda. Dopo l'aggiornamento che la introduce, si apre una volta anche per te.

Tutti la vedono una volta, e nessuna impostazione la disattiva. Riaprila con
**Primi passi** nella tavolozza dei comandi.

## La pagina di benvenuto

La [pagina di benvenuto](welcome.md) riassume in poche righe le funzioni principali di
Graphene, ciascuna con la sua scorciatoia e la sua pagina. Aprila dalla
[finestra dei primi passi](#la-finestra-dei-primi-passi), dal menu delle pagine del
pannello di aiuto, o con **Pagina di benvenuto** nella tavolozza dei comandi.

## Il registro delle versioni

Dopo un aggiornamento, il pannello di aiuto si apre da solo sul **Registro delle
versioni**, intitolato «Novità dalla versione X»: ciò che la nuova versione porta
rispetto all'ultima che hai avviato. Si apre una volta per aggiornamento, nella prima
finestra (o la prima volta che il [quick terminal](quick-terminal.md) compare), e non al
primo avvio, quando non c'è una versione precedente con cui confrontare. Non usa la rete.
Disattivalo con `updates.whats_new = false`, o con **Mostra le novità dopo un
aggiornamento** nella sezione **Aggiornamenti** delle impostazioni (vedi
[Configurazione](configuration.md#updates)).

Ogni versione mostra un riepilogo di ciò che è cambiato: le modifiche affini sono riunite
in una riga e quelle minori sono omesse. **Tutte le modifiche su GitHub ›**, sotto una
versione, apre la pagina della sua release, che le elenca tutte (in inglese).

Le modifiche sono raggruppate per tipo, le novità per prime, ogni gruppo con la sua icona
e il suo colore: novità, modifiche incompatibili, rimozioni, funzioni obsolete,
modifiche, prestazioni, sicurezza e correzioni. Le modifiche incompatibili stanno su un
banner colorato con un bordo rosso, perché le legga prima di proseguire. Più di cinque
correzioni sono ripiegate sul loro numero: fai clic sulla riga per aprirle. **Scopri di
più ›** sotto una voce apre la pagina della guida che la spiega.

**Mostra tutta la cronologia**, sotto le modifiche, mostra tutte le versioni: quella
corrente aperta, le altre ripiegate su una riga con la data e il numero di modifiche di
ogni tipo; fai clic su una riga per aprirla. Riapri il registro delle versioni, completo,
dal menu delle pagine del pannello di aiuto, con **Registro delle versioni** nella
tavolozza dei comandi (l'azione `changelog`, senza scorciatoia predefinita), o con il
pulsante **Registro delle versioni** sotto le impostazioni **Aggiornamenti**. Il suo link
in basso apre il registro completo, in inglese, su GitHub.

## Suggerimenti

Ogni tanto, un breve suggerimento appare in basso a destra dei riquadri quando una
funzione diventa utile: cosa fa, le sue scorciatoie come sono impostate ora, e
**Scopri di più ›**, che apre la sua pagina nel pannello di aiuto. Ogni suggerimento
appare una sola volta, per tutte le finestre e il quick terminal; resta finché non lo
chiudi con **×** o ne segui il link.

| Suggerimento                     | Appare quando                                                                       |
|----------------------------------|-------------------------------------------------------------------------------------|
| Due programmi fianco a fianco    | ogni scheda ha ancora un solo riquadro cinque minuti dopo l'apertura della finestra |
| Organizza i riquadri             | dividi un riquadro per la prima volta                                               |
| Ogni comando è un blocco         | un comando dura più di `notifications.command_threshold`                            |
| Vai direttamente a una scheda    | apri una terza scheda                                                               |
| Cerca invece di scorrere         | scorri verso l'alto per più di tre pagine di fila                                   |
| Tutte le azioni in un solo posto | usi dieci scorciatoie senza aprire la tavolozza dei comandi                         |
| Modalità etichette               | entri nella [modalità etichette](hints.md) per la prima volta                       |

Un suggerimento attende finché la tavolozza dei comandi, una finestra di dialogo, la
finestra dei primi passi o la pagina di benvenuto è aperta,
e appare quando viene chiusa. Disattiva i suggerimenti con `help.tips = false` (vedi
[Configurazione](configuration.md#help)), che nasconde anche le
[spiegazioni dei comandi falliti](command-blocks.md#comandi-falliti).

## Opzioni della riga di comando

| Comando                            | Cosa fa                                                              |
|------------------------------------|----------------------------------------------------------------------|
| `graphene`                         | Apre una finestra con la tua shell                                   |
| `graphene -e <programma> [args...]` | Apre una finestra il cui primo riquadro esegue `<programma>` invece della shell |
| `graphene -E <programma> [args...]` | Come `-e`, ma la finestra resta aperta quando `<programma>` termina, finché non si preme un tasto |
| `graphene --columns <n> --lines <n>` | Apre la finestra delle dimensioni giuste per mostrare una griglia di `<n>` colonne e `<n>` righe |
| `graphene --layout <nome>`         | Apre una finestra con il layout `<nome>` (vedi [Apertura all'avvio](profiles-and-layouts.md#apertura-allavvio)) |
| `graphene --import-theme <file> [--name <nome>] [--replace]` | Salva i colori di un file di tema di un altro terminale come un tema proprio, senza aprire finestre (vedi [Importare un tema](themes.md#importare-un-tema)) |
| `graphene --no-restore`            | Apre una nuova finestra senza ripristinare la sessione salvata, e la tiene fuori dalla sessione (vedi `window.startup` in [Configurazione](configuration.md#window)) |
| `graphene --restore-session <file>` | Apre la finestra salvata in `<file>`. Graphene la usa da solo per riaprire ogni finestra di una sessione ripristinata, o per riavviarsi dopo un aggiornamento; non serve usarla a mano |
| `graphene --quick-toggle`          | Mostra o nasconde il quick terminal, avviandolo se serve (vedi [Quick terminal](quick-terminal.md#mostrarlo-e-nasconderlo)) |
| `graphene --quick-quit`            | Chiude il quick terminal se è in esecuzione (vedi [Quick terminal](quick-terminal.md#uscire-dal-quick-terminal)) |
| `graphene --quick [--hidden]`      | Esegue il quick terminal, nascosto all'avvio con `--hidden` (vedi [Quick terminal](quick-terminal.md#avviare-con-la-sessione)) |
| `graphene --restart`               | Riavvia Graphene senza fermare i tuoi programmi: il processo in background passa all'eseguibile corrente e le finestre collegate si riaprono. Non accetta altre opzioni (vedi [Riavvio dopo un aggiornamento](configuration.md#riavvio-dopo-un-aggiornamento)) |
| `graphene --version`               | Stampa la versione ed esce                                           |
| `graphene --help`                  | Stampa le opzioni della riga di comando ed esce                      |
| `graphene --prune-config [--yes]`  | Rimuove dal file di configurazione le impostazioni che questa versione non conosce (vedi [Configurazione](configuration.md#rimuovere-le-impostazioni-sconosciute)) |

Un argomento prima di `-e` o `-E` che non sia una di queste opzioni è un errore: Graphene stampa un messaggio ed esce con il codice 2 invece di aprire una finestra.

### Eseguire un programma con `-e`

`-e` prende tutto ciò che segue come programma e suoi argomenti:

```bash
graphene -e htop
graphene -e ssh my-server
graphene -e vim --clean notes.txt
```

- Il programma viene eseguito direttamente, senza shell, quindi non ha blocchi di
  comando.
- Quando termina, il suo riquadro si chiude; se era l'ultimo riquadro, Graphene esce.
- I riquadri e le schede aperti in seguito avviano la tua shell come al solito.
- Le opzioni dopo `-e` appartengono al programma: `graphene -e less --version` esegue
  `less --version`. `graphene -e` senza nulla dopo è un errore.

### Tenere aperta la finestra con `-E`

`-E` funziona come `-e`, tranne che la finestra non si chiude quando il programma
termina, così il suo output resta leggibile:

```bash
graphene -E ls -la
```

- Quando il programma termina, il riquadro mostra `Programma terminato (codice 0).
  Premi un tasto per chiudere.` sotto il suo output, con il codice di uscita (o il
  segnale che lo ha terminato).
- Qualsiasi tasto chiude il riquadro, scorciatoie comprese; un modificatore da solo
  (`Shift`, `Ctrl`, `Alt`, `Super`) no. Lo scorrimento e la selezione con il mouse
  continuano a funzionare.
- Usa `-e` per i programmi interattivi e per gli strumenti che si aspettano che la
  finestra si chiuda (lanciatori di applicazioni, `$TERMINAL -e`); usa `-E` per leggere
  ciò che un comando ha stampato.
- Come `-e`, `-E` va per ultimo. Se sono dati entrambi, vince il primo e l'altro viene
  passato al programma.

### Dimensione della finestra in celle

`--columns` e `--lines` dimensionano la prima finestra perché contenga quella griglia,
qualunque siano il carattere e le impostazioni di `window`:
`graphene --columns 120 --lines 40 -e htop`.

- Se ne può dare uno solo; l'altra dimensione mantiene la misura configurata.
- La finestra si apre non massimizzata, e la sua dimensione non viene ricordata per
  l'avvio successivo (`window.startup_mode = "remember"`).
- Il gestore delle finestre può comunque rifiutare la dimensione, uno a tasselli per
  esempio.

## Come i programmi riconoscono Graphene

Alcuni programmi si adattano al terminale in cui vengono eseguiti. Graphene imposta
queste variabili nell’ambiente dei programmi di ogni riquadro:

| Variabile              | Valore                                           |
|------------------------|--------------------------------------------------|
| `TERM_PROGRAM`         | `graphene`                                       |
| `TERM_PROGRAM_VERSION` | La versione, come la mostra `graphene --version` |
| `TERM`                 | `xterm-256color`                                 |
| `COLORTERM`            | `truecolor`                                      |

Un programma che non riceve queste variabili, ad esempio su una macchina remota
raggiunta tramite SSH, può interrogare il terminale stesso con la richiesta XTVERSION
(`CSI > q`). Graphene risponde con il proprio nome e la propria versione,
`graphene(<version>)`. In un riquadro tmux risponde tmux.

## Prossimi passi

- [Scorciatoie da tastiera](keybindings.md): l'elenco completo, e come cambiarle.
- [Configurazione](configuration.md): ogni impostazione.
- [Selezione e appunti](selection-and-clipboard.md) e
  [Immagini e link](images-and-links.md).
