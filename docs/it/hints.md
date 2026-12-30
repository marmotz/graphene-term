[English](../en/hints.md) · [Français](../fr/hints.md) · [Español](../es/hints.md) · [Deutsch](../de/hints.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Hints

La modalità etichette contrassegna le URL, i percorsi di file, gli identificatori e i numeri a schermo, per
copiarne, aprirne o inserirne uno senza il mouse.

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

## Entrare nella modalità

Premi `Ctrl+Shift+Space`, oppure scegli **Etichetta gli elementi a schermo** nella
[tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi). Lo schermo del riquadro
attivo resta congelato: i programmi continuano e il loro output appare all'uscita. Nel
frattempo nessun tasto raggiunge il programma né attiva una scorciatoia.

`Escape` esce dalla modalità. Anche un clic, un cambio di riquadro o di scheda, un
ridimensionamento o la perdita del focus della finestra. Non succede nulla se non c'è
niente da etichettare, né nella finestra delle impostazioni.

## Scegliere un elemento

Le etichette sono piccoli contrassegni sopra lo schermo, che non si muove: ciascuna sta nello
spazio libero prima del suo elemento, o nel margine, e copre i primi caratteri solo se c'è
testo attaccato. Il resto dello schermo è attenuato. La prima volta, un suggerimento spiega
la modalità.

Digita le lettere di un'etichetta. Le etichette che non corrispondono più scompaiono e
`Backspace` cancella una lettera. Completata l'etichetta, il menu delle azioni si apre sotto il suo elemento.

Le etichette seguono l'alfabeto dall'alto in basso (`a`, `b`, `c`...), con due lettere per le
ultime oltre i 26 elementi. Una riga sulla barra delle schede ricorda i tasti.

I colori della modalità si impostano con il
[tema](themes.md).

## Il menu delle azioni

| Tasto    | Voce      | Cosa fa                                                                   |
|----------|-----------|---------------------------------------------------------------------------|
| `c`      | Copia     | Copia il testo negli appunti e nella selezione primaria                   |
| `o`      | Apri      | Apre link, URL e file; visibile solo se tutto si può aprire               |
| `i`      | Inserisci | Incolla il testo solo nel riquadro attivo, anche con l'input trasmesso    |

`Enter` copia. Le frecce scorrono il menu ed `Escape` torna alle etichette.

**Inserisci** non incolla nulla quando il testo contiene [caratteri nascosti](snippets.md#caratteri-nascosti),
che un programma può aver stampato perché si legga diversamente: una nota nell'angolo dei riquadri lo
segnala e mostra la parte interessata, e un clic la chiude. **Copia** non è interessato.
Un testo di più righe può essere [prima confermato](selection-and-clipboard.md#incollare-più-righe).

## Selezionare più elementi

Un elemento digitato diventa subito verde e il suo menu si apre sotto. Digita un'etichetta, poi `Spazio` nel menu (o la voce **Seleziona**): il menu si chiude,
l'elemento e la sua etichetta ricevono un ✓ e la riga sulla barra delle schede conta quelli
spuntati. Digita l'etichetta successiva e di nuovo `Spazio`. `Spazio` dopo un'etichetta
spuntata toglie la spunta. `Enter` apre il menu per tutti gli elementi spuntati; un'etichetta
digitata per intero aggiunge anche il suo. I testi vengono copiati o inseriti separati da uno
spazio. Con un elemento già spuntato, i successivi ricevono il ✓ appena digitati.

## Cosa viene rilevato

Su un prompt non si etichetta nulla: di un comando già eseguito, solo ciò che hai digitato; del
prompt in corso, niente. Serve l'[integrazione shell](command-blocks.md).

| Elemento  | Esempi                                                              |
|-----------|---------------------------------------------------------------------|
| Link      | Collegamenti impostati da un programma (OSC 8) e URL nel testo      |
| Percorsi  | File esistenti, con o senza `:riga:colonna`                         |
| UUID      | `123e4567-e89b-12d3-a456-426614174000`                              |
| Indirizzi | IPv4, con o senza porta, e IPv6                                     |
| Hash git  | Da 7 a 40 cifre esadecimali con almeno una lettera                  |
| Numeri    | 4 cifre o più                                                       |
| I tuoi    | I `patterns` di [`[hints]`](configuration.md#hints)                 |

Vengono esaminate solo le righe a schermo, senza gli output compressi.

I percorsi vengono rilevati come i
[percorsi cliccabili](images-and-links.md#percorsi-di-file): si etichettano solo i file
esistenti, nessuno in una sessione remota né nel comando che si sta digitando, e **Apri**
li apre come un clic, alla loro riga. I link che
[chiedono prima di aprirsi](images-and-links.md#link-cliccabili) sono riuniti in un unico riquadro. Le etichette aspettano il disco al massimo 150 ms:
oltre, compaiono senza i percorsi non ancora verificati.
