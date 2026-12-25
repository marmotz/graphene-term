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

Serve tmux 3.2 o successivo, sulla macchina su cui gira: la tua, o un host raggiunto con `ssh`.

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
- tmux decide i riquadri e le loro dimensioni: ciò che viene diviso, chiuso, rinominato o ingrandito
  in tmux si vede subito in Graphene. tmux adatta le sue finestre a quella di Graphene.
- La barra del titolo di un riquadro di tmux è alta una riga.

## Lasciare la sessione

- **Scollega**, nel riquadro di controllo, chiude le schede della sessione. tmux conserva la
  sessione e i suoi programmi.
- Chiudere il riquadro di controllo fa lo stesso.
- **Forza l’uscita** serve quando tmux non risponde più.

`tmux -CC attach-session` riporta le schede, con la loro cronologia.

## Limiti

- Dividi, chiudi, rinomina, sposta, ridimensiona e ingrandisci un riquadro o una scheda di tmux da
  tmux: per ora Graphene ignora queste azioni su di essi. Una nuova scheda si apre fuori da tmux.
- La dimensione del carattere di un riquadro di tmux è quella della finestra.
- I [blocchi di comandi](command-blocks.md) e l'[editor di input](input-editor.md) non funzionano
  nei riquadri di tmux.
- `tmux -CC` avviato in un riquadro di tmux viene lasciato subito: lì usa `tmux` senza `-CC`.
- Le schede di tmux non fanno parte della sessione ripristinata: ricollegati.
- Con tmux 3.6 o precedente, un programma che attende già un testo incollato quando ti colleghi lo
  riceve come se fosse digitato, finché non ridisegna il suo prompt.
