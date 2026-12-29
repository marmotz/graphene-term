[English](../en/tmux.md) · [Français](../fr/tmux.md) · [Español](../es/tmux.md) · [Deutsch](../de/tmux.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Sessioni tmux

Esegui `tmux -CC` e ogni finestra della sessione tmux diventa una scheda di Graphene, ogni
riquadro di tmux un riquadro, con la sua cronologia, i suoi colori e il mouse. La sessione
continua in tmux quando la lasci.

- [Aprire una sessione](#aprire-una-sessione)
- [Schede e riquadri di tmux](#schede-e-riquadri-di-tmux)
- [Lasciare la sessione](#lasciare-la-sessione)
- [Limiti](#limiti)

## Aprire una sessione

Serve tmux 3.2 o successivo, sulla macchina su cui gira: la tua, o un host raggiunto con `ssh`. Con una versione più vecchia, Graphene lascia subito la modalità di
controllo, e una nota nell'angolo dei riquadri ne dice il motivo finché non ci fai clic.

```bash
tmux -CC new-session -s work
```

```bash
tmux -CC attach-session -t work
```

```bash
ssh -t host tmux -CC attach-session -t work
```

Il riquadro in cui digiti il comando diventa il **riquadro di controllo**: mostra una scheda
informativa con il nome della sessione, il suo host e il numero di finestre. Tienilo aperto, è il
collegamento con tmux. Le schede della sessione si aprono dopo la sua.

## Schede e riquadri di tmux

- Un'icona nella scheda distingue una scheda di tmux dalle altre. Passa il mouse sulla scheda per
  vedere la sua sessione e il suo host. Il suo titolo è il nome della finestra di tmux.
- Ogni riquadro si apre con la cronologia conservata da tmux, entro il limite della
  [cronologia](configuration.md#scrollback) di Graphene.
- Digita, incolla, seleziona, cerca e usa il [broadcast](tabs-and-panes.md#broadcast) come in ogni
  altro riquadro. Un clic su un riquadro gli dà il focus anche in tmux.
- Dividi, chiudi, sposta, ridimensiona, ingrandisci, uniforma e rinomina con le
  [scorciatoie e i gesti abituali](tabs-and-panes.md): Graphene lo chiede a tmux. Una nuova scheda
  aperta da una scheda di tmux è una nuova finestra della sessione. Anche ciò che cambia in tmux si
  vede subito in Graphene.
- Chiudere un riquadro o una scheda di tmux **termina i suoi programmi**, dopo una conferma quando
  ne è in esecuzione uno. Per lasciarli in esecuzione, [lascia la sessione](#lasciare-la-sessione).
- Trascinare un riquadro lo sposta nella sua sessione: su un altro riquadro, su un'altra scheda
  della sessione, o su `+` per dargli una finestra propria. L'ordine delle schede è solo quello di
  Graphene.
- Un nome vuoto torna a essere quello automatico di tmux.
- Cambiare la dimensione del carattere di un riquadro di tmux la cambia per tutta la sessione, e
  tmux adatta le sue finestre allo spazio disponibile.
- La barra del titolo di un riquadro di tmux è alta una riga.

## Lasciare la sessione

- **Scollega**, nel riquadro di controllo, chiude le schede della sessione. tmux conserva la
  sessione e i suoi programmi.
- Chiudere il riquadro di controllo, o la finestra con **Arresta tutto**, fa lo stesso.
- **Forza l’uscita** serve quando tmux non risponde più, per esempio dopo una connessione `ssh`
  persa.

`tmux -CC attach-session` riporta le schede, con la loro cronologia.

Non serve digitarlo quando il riquadro di controllo continua
[in background](tabs-and-panes.md#chiusura-e-conferma): dopo un crash, una finestra chiusa con
**Mantieni in background** o un aggiornamento di Graphene, le schede della sessione tornano da
sole, come tmux le ha in quel momento, con la dimensione del carattere che avevano.

## Limiti

- Un riquadro non passa da una sessione a un'altra, né tra tmux e le altre schede.
- Una nuova scheda aperta con un profilo o un layout, e i riquadri aperti con
  [`graphene ctl`](remote-control.md), sono fuori da tmux. Una scheda di tmux non si divide con un
  profilo, e `graphene ctl` non vede le schede di tmux.
- **Uniforma i riquadri** uniforma il riquadro attivo e i suoi vicini diretti, non tutta la scheda.
- I [blocchi di comandi](command-blocks.md) e l'[editor di input](input-editor.md) non funzionano
  nei riquadri di tmux.
- `tmux -CC` avviato in un riquadro di tmux viene lasciato subito: lì usa `tmux` senza `-CC`.
- Una volta fermati i programmi della finestra, una
  [sessione ripristinata](configuration.md#window) apre una shell al posto del riquadro di
  controllo: ricollegati.
- In alcune disposizioni annidate, tmux non ha un comando per spostare un dato bordo: resta
  dov'è. Sposta un altro bordo della finestra, o cambia la disposizione.
- Un riquadro che scrive più in fretta di quanto Graphene legga, con oltre 10 secondi di ritardo,
  salta a ciò che mostra ora e alla cronologia conservata da tmux.
- [`graphene ctl`](remote-control.md) non digita nulla in un riquadro di controllo: usa
  `tmux send-keys`.
- Con tmux 3.6 o precedente, un programma che attende già un testo incollato quando ti colleghi lo
  riceve come se fosse digitato, finché non ridisegna il suo prompt.
