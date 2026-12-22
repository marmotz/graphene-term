[English](../en/hints.md) · [Français](../fr/hints.md) · [Español](../es/hints.md) · [Deutsch](../de/hints.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Hints

La modalità etichette contrassegna le URL, i percorsi di file, gli identificatori e i numeri a schermo, per
copiarne, aprirne o inserirne uno senza il mouse.

## Entrare nella modalità

Premi `Ctrl+Shift+Space`, oppure scegli **Etichetta gli elementi a schermo** nella
[tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi). Lo schermo del riquadro
attivo resta congelato: i programmi continuano e il loro output appare all'uscita. Nel
frattempo nessun tasto raggiunge il programma né attiva una scorciatoia.

`Escape` esce dalla modalità. Anche un clic, un cambio di riquadro o di scheda, un
ridimensionamento o la perdita del focus della finestra. Non succede nulla se non c'è
niente da etichettare, né nella scheda delle impostazioni.

## Scegliere un elemento

Ogni etichetta è scritta davanti al suo elemento, mai sopra: la fine della riga si
sposta a destra durante la modalità. Il resto dello schermo è attenuato, e una riga in
fondo al riquadro (in alto quando ci sono elementi in basso) ricorda i tasti.

Digita le lettere di un'etichetta. Le etichette che non corrispondono più scompaiono e
`Backspace` cancella una lettera. Gli elementi più in basso ricevono le etichette più
corte. Completata l'etichetta, il menu delle azioni si apre sotto il suo elemento.

Le lettere delle etichette si impostano con `alphabet` nella
[sezione `[hints]`](configuration.md#hints), i colori con il [tema](themes.md).

## Il menu delle azioni

| Tasto    | Voce      | Cosa fa                                                                   |
|----------|-----------|---------------------------------------------------------------------------|
| `c`      | Copia     | Copia il testo negli appunti e nella selezione primaria                   |
| `o`      | Apri      | Apre link, URL e file; visibile solo se tutto si può aprire               |
| `i`      | Inserisci | Incolla il testo solo nel riquadro attivo, anche con l'input trasmesso    |

`Enter` copia. Le frecce scorrono il menu ed `Escape` torna alle etichette.

## Selezionare più elementi

Digita un'etichetta, poi `Spazio` nel menu: il menu si chiude e l'elemento resta
spuntato. `Spazio` dopo la stessa etichetta toglie la spunta. `Enter` apre il menu per
tutti gli elementi spuntati; un'etichetta digitata per intero aggiunge anche il suo. I
testi vengono copiati o inseriti separati da uno spazio.

## Cosa viene rilevato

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
li apre come un clic, alla loro riga. Le etichette aspettano il disco al massimo 150 ms:
oltre, compaiono senza i percorsi non ancora verificati.
