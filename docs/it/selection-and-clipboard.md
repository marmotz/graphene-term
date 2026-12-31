[English](../en/selection-and-clipboard.md) · [Français](../fr/selection-and-clipboard.md) · [Español](../es/selection-and-clipboard.md) · [Deutsch](../de/selection-and-clipboard.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Selezione e appunti

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

- [Selezionare con il mouse](#selezionare-con-il-mouse)
- [Copiare](#copiare)
- [Cosa viene copiato](#cosa-viene-copiato)
- [Modalità copia](#modalità-copia)
- [Incollare](#incollare)
- [Rilasciare file](#rilasciare-file)
- [Quando un programma usa il mouse](#quando-un-programma-usa-il-mouse)

## Selezionare con il mouse

| Per fare questo                     | Con                                                           |
|-------------------------------------|---------------------------------------------------------------|
| Selezionare del testo               | Trascinare con il tasto sinistro                              |
| Selezionare una parola              | Doppio clic                                                   |
| Selezionare una riga intera         | Triplo clic                                                   |
| Selezionare un rettangolo (colonne) | `Ctrl` + trascinare con il tasto sinistro (`Option` su macOS) |
| Estendere la selezione              | `Shift` + clic sinistro                                       |

- Trascinare oltre il bordo superiore o inferiore di un riquadro lo fa scorrere.
- Cosa conta come parola per un doppio clic è fissato da `word_separators` nella
  [configurazione](configuration.md#selection). Per impostazione predefinita un URL o
  un `host:port` è una sola parola.
- Per selezionare un [blocco di comando](command-blocks.md#selezionare-un-blocco)
  intero, fai clic sulla sua intestazione o barra di stato; `Shift` o `Ctrl` + clic (`Cmd` su macOS) ne seleziona più di uno.
- La selezione resta mentre il programma ridisegna lo stesso testo; viene annullata
  quando digiti, quando incolli, o quando il testo selezionato cambia.

Al prompt, puoi anche selezionare la riga di comando con la tastiera: vedi
[Editor di input](input-editor.md).

## Copiare

| Copiare in                       | Come                                         |
|----------------------------------|----------------------------------------------|
| Gli appunti                      | `Ctrl+Shift+C` (o il tasto `Copy`), o **Copia** nel menu del clic destro |
| La selezione primaria (Linux)    | Automatico: rilasciare il mouse dopo una selezione la copia lì |

`Ctrl+Shift+C` non invia mai `Ctrl+C` al programma, neanche senza nulla di selezionato,
quindi non può interrompere un comando per errore.

Alcuni desktop Wayland non supportano la selezione primaria; gli appunti funzionano
comunque.

Per incollare un intero blocco di comando con i suoi colori, o come immagine, usa la
[finestra di esportazione](command-blocks.md#esportare-blocchi).

Con del testo selezionato, **Crea un trigger**, sotto **Copia** nel menu del clic destro,
crea un [trigger](triggers.md#creare-un-trigger-da-una-selezione) che cerca la sua prima
riga.

### Programmi che copiano del testo

Un programma può scrivere negli appunti (OSC 52): è così che copiano Neovim o tmux, anche
via SSH. Può farlo solo il programma del riquadro attivo di una finestra con il focus:
altrimenti non viene scritto nulla. La lettura degli appunti per questa via è sempre
rifiutata.

**Scrittura degli appunti da parte dei programmi**, nella sezione **Selezione** delle
impostazioni (`clipboard.program_write` nella
[configurazione](configuration.md#clipboard)), decide cosa succede:

| Valore                     | Effetto |
|----------------------------|---------|
| **Consenti** (predefinito) | Il testo viene copiato |
| **Chiedi**                 | Una finestra di dialogo mostra il testo e attende il tuo consenso |
| **Rifiuta**                | Non viene copiato nulla, senza alcun messaggio |

Una piccola nota in basso a destra dei riquadri segnala ogni testo copiato e ogni scrittura
rifiutata, tranne con **Rifiuta**. La finestra di dialogo si usa come quella che precede
l'[incollaggio di più righe](#incollare-più-righe): **Annulla** ha il focus all'apertura.
Mostra le prime otto righe, con i caratteri di controllo e invisibili scritti come
`<U+001B>`. Finché è aperta una finestra o un menu, una scrittura da confermare viene
rifiutata.

Queste note si impilano, tre al massimo, la più recente in basso: una quarta prende il
posto della più vecchia, e uno stesso messaggio non compare due volte. Ognuna ha l'icona
del suo livello. Un'informazione, come un testo copiato, si chiude dopo 5 secondi; un
errore, come una scrittura rifiutata, prende i colori di errore del tema e si chiude dopo 10
secondi. Una nota sotto il mouse resta, e il suo tempo riprende quando il mouse la lascia.
Un clic chiude solo quella nota.

Gli insuccessi sono segnalati dalle stesse note di errore: una copia rifiutata dal sistema,
un incollaggio o un indirizzo abbandonati perché c'è una finestra aperta sopra la finestra
principale, un indirizzo che Graphene non apre, un percorso trascinato non inserito, una
shell o un editor che non si avvia, le voci recenti della palette dei comandi non salvate e
un comando dell'[assistente](assistant.md) non inserito o non eseguito.

## Cosa viene copiato

Il testo copiato viene ripulito perché si incolli bene:

- gli spazi alla fine di ogni riga vengono rimossi;
- il rientro comune a tutte le righe viene rimosso;
- non c'è un a capo alla fine, quindi incollare un comando copiato non lo esegue mai da
  solo.

Una selezione che contiene un'immagine (vedi [Immagini e link](images-and-links.md))
mette anche l'immagine negli appunti, accanto al testo: incollare in un editor di
immagini o in una chat dà l'immagine.

## Modalità copia

Premi `Ctrl+Shift+Y` (`Cmd+Shift+Y` su macOS), o scegli **Modalità copia** nella tavolozza
dei comandi, per spostare un cursore nell'output con la tastiera. Il cursore parte
dall'ultima riga visibile, o dalla prima riga del [blocco](command-blocks.md#selezionare-un-blocco) selezionato.

| Tasti                                  | Spostare il cursore                 |
|----------------------------------------|-------------------------------------|
| Frecce, o `H` `J` `K` `L`              | Di una cella o di una riga          |
| `W` / `B` / `E`                        | Parola successiva / precedente / fine della parola |
| `0` o `Home`, `$` o `End`, `^`         | Inizio / fine della riga, primo carattere |
| `PageUp` / `PageDown`                  | Di una pagina                       |
| `G` / `Shift+G`                        | Inizio / fine del blocco            |
| `[` / `]`                              | Blocco precedente / successivo, sulla sua prima riga |
| `/` o `Ctrl+Shift+F`                   | [Cercare](command-blocks.md#cercare-nella-cronologia), per saltare a un risultato |

| Tasti                   | Selezionare e copiare                                  |
|-------------------------|--------------------------------------------------------|
| `V`                     | Selezionare caratteri dal cursore, o smettere          |
| `Shift+V`               | Selezionare righe intere                               |
| `Ctrl+V`                | Selezionare un rettangolo                              |
| `Shift` + frecce        | Selezionare spostandosi                                |
| `Y` o `Enter`           | Copiare la selezione e uscire                          |

- Una selezione va dal suo inizio al cursore, entrambi compresi, e resta nel blocco. Gli
  altri spostamenti la estendono. `Shift+V` o `Ctrl+V` cambia il tipo di una selezione già
  iniziata.
- La riga di riepilogo di un blocco compresso vale per tutto il suo output nascosto.
- Il testo copiato va negli appunti, [ripulito](#cosa-viene-copiato) come una selezione con
  il mouse, e il riquadro torna in fondo. Senza selezione, `Y` e `Enter` escono senza
  copiare nulla.

- Il cursore resta nel suo blocco: la riga del comando, poi il suo output. `[` e `]`
  saltano al blocco precedente o successivo, il che annulla la selezione.
- `Z` [comprime](command-blocks.md#compressione) o espande il blocco del cursore e conserva la
  selezione. Un blocco compresso è la riga del comando e la riga di riepilogo.
- `/`, `Ctrl+Shift+F` (`Cmd+F` su macOS) aprono la
  [barra di ricerca](command-blocks.md#cercare-nella-cronologia), che passa ad avere la tastiera.
  Cerca in ciò che contiene lo schermo congelato, e il cursore va sul risultato corrente:
  `Enter` e `Shift+Enter` lo portano da uno all'altro. Un risultato in un altro blocco
  annulla la selezione, un risultato in un output compresso si trova sulla sua riga di
  riepilogo. `Esc` chiude la barra e lascia il cursore sul risultato, sempre in modalità
  copia. Se una ricerca è già aperta quando entri nella modalità, il cursore parte dal suo
  risultato corrente. Non c'è ricerca in un programma a schermo intero.
- Lo schermo è congelato: ciò che il programma scrive nel frattempo compare quando esci.
- In un programma a schermo intero (`vim`, `less`...), il cursore percorre solo lo schermo
  visibile: non c'è alcun blocco a cui saltare o da comprimere. Non ce n'è neanche senza
  l'integrazione della shell, dove tutta la cronologia è un unico blocco.
- La rotellina scorre senza uscire; lo spostamento successivo torna al cursore.
- Per uscire: `Esc`, un clic, un altro riquadro o scheda, il ridimensionamento del
  riquadro, un menu, una finestra di dialogo o un'altra finestra. Il riquadro torna in fondo.

La selezione con il mouse viene cancellata entrando nella modalità. I tasti si cambiano,
come quelli delle altre [modalità](keybindings.md#modalità), nella modalità `copy`.

## Incollare

| Incollare                        | Con                                          |
|----------------------------------|----------------------------------------------|
| Gli appunti                      | `Ctrl+Shift+V`, `Shift+Insert` (o il tasto `Paste`), o **Incolla** nel menu del clic destro |
| La selezione primaria (Linux)    | Clic centrale                                |

Quando il programma lo richiede (la maggior parte delle shell e degli editor lo fa), il
testo incollato viene marcato come incollato ("bracketed paste"), così il programma non
esegue le righe incollate una per una.

I caratteri di controllo vengono rimossi dal testo incollato, tranne le tabulazioni e le
interruzioni di riga, così il programma non ne prende mai una parte per la pressione di
un tasto. Quando ne vengono rimossi, un
piccolo avviso in basso a destra dei riquadri lo segnala; si chiude dopo 5 secondi, o con
un clic.

### Incollare più righe

Un programma che non protegge gli incollaggi esegue ogni riga incollata appena arriva.
Quando il testo da incollare contiene un'interruzione di riga, anche una sola alla fine, e
un programma del genere lo riceverebbe, Graphene chiede prima conferma: la finestra di
dialogo mostra le prime otto righe e conta le altre. Riguarda gli appunti, la selezione
primaria e **Inserisci** degli [hints](hints.md#il-menu-delle-azioni); gli snippet e i
comandi dell'[assistente](assistant.md) non sono interessati.

| Tasto                           | Nella finestra di dialogo           |
|---------------------------------|-------------------------------------|
| `Invio`                         | Preme il pulsante evidenziato       |
| `Tab`, `Maiusc+Tab`, frecce     | Spostano l'evidenziazione           |
| `Esc`                           | Annulla                             |
| `Spazio`                        | Seleziona **Non chiedere più**      |

All'apertura è evidenziato **Annulla**, quindi `Invio` da solo non incolla nulla: fai clic
su **Incolla** o spostati prima su di esso. Con la
[broadcast](tabs-and-panes.md#broadcast), una sola finestra vale per tutti i
riquadri. **Non chiedere più** ha effetto quando incolli; **Conferma l'incollaggio di più
righe**, nella sezione **Selezione** delle impostazioni (`clipboard.confirm_paste` nella
[configurazione](configuration.md#clipboard)), ripristina la domanda.

## Rilasciare file

Rilascia un file o una cartella sulla finestra per inserirne il percorso dove stai
scrivendo. Il percorso viene incollato, protetto per la shell quando serve e seguito da
uno spazio: non viene eseguito nulla finché non premi `Enter`. Più file danno i loro
percorsi uno dopo l'altro.

- Il percorso va agli stessi riquadri di un incolla: il riquadro attivo, o tutti i
  riquadri della scheda mentre la digitazione è in [broadcast](tabs-and-panes.md#broadcast).
- In una sessione `ssh`, il percorso resta quello del tuo computer, che `scp` può usare.
- Mentre il [pannello dell'assistente](assistant.md#immagini) ha la tastiera, il file viene
  invece allegato alla domanda.
- Il rilascio è ignorato mentre una finestra di dialogo, un menu, la tavolozza dei comandi,
  le impostazioni, la finestra di esportazione, la barra di ricerca o il filtro di una
  vista ha la tastiera.
- Un file il cui nome contiene un carattere di controllo (un a capo, per esempio) o non è
  UTF-8 valido non viene inserito; gli altri sì.

## Quando un programma usa il mouse

Alcuni programmi (`vim`, `htop`, `tmux`, `mc`...) usano il mouse da soli. Nel loro
schermo, i clic, i trascinamenti e la rotella vanno al programma, non a Graphene.

- Tieni premuto `Shift` per selezionare, estendere o fare clic destro comunque come al
  solito.
- Per aprire lì un [link](images-and-links.md#link-cliccabili), fai `Ctrl` + clic (`Cmd` su macOS) su di
  esso.
- `Ctrl` + rotella (`Cmd` su macOS) cambia sempre la dimensione del carattere del riquadro, non va mai
  al programma.
- In un programma a schermo intero che non usa il mouse (`less`, `man`...), la rotella
  fa scorrere il programma inviandogli tasti freccia.
- I clic sulla barra del titolo di un riquadro, sull'intestazione, sulla barra di stato o sulla freccia di
  un blocco, e sui blocchi di comando precedenti sono sempre di Graphene.
