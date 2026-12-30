[English](../en/quick-terminal.md) · [Français](../fr/quick-terminal.md) · [Español](../es/quick-terminal.md) · [Deutsch](../de/quick-terminal.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Quick terminal

Il quick terminal è una finestra di terminale agganciata a un bordo dello schermo, che
mostri e nascondi con un solo comando. Resta residente tra un uso e l'altro: la sua
shell continua a funzionare mentre è nascosto, e torna subito, come l'avevi lasciato.

## Attivare il quick terminal

Il quick terminal è disattivato per impostazione predefinita. Attivalo con **Attiva il
quick terminal**, in cima alla sezione **Quick terminal** della
[finestra delle impostazioni](configuration.md#finestra-delle-impostazioni), o con la
chiave `enabled` della sezione [`[quick_terminal]`](configuration.md#quick_terminal):

```toml
[quick_terminal]
enabled = true
```

Finché è spento, le altre impostazioni di quella sezione sono disattivate, con una nota
che spiega perché; si possono cambiare di nuovo appena lo attivi.

Finché è disattivato, Graphene non avvia mai il quick terminal: né la prima finestra che
apri, né la scorciatoia globale, né la voce di accesso, e `graphene --quick-toggle`
fallisce con un messaggio che spiega come attivarlo. La modifica si applica al
prossimo avvio di Graphene: un quick terminal già in esecuzione resta finché non
[ne esci](#uscire-dal-quick-terminal) o fino alla fine della sessione, ma
`graphene --quick-toggle` rifiuta non appena l'impostazione è spenta.

## Mostrarlo e nasconderlo

```bash
graphene --quick-toggle
```

Il comando mostra il quick terminal quando è nascosto e lo nasconde quando è visibile.
Richiede `enabled = true` (vedi [Attivare il quick terminal](#attivare-il-quick-terminal)):
altrimenti stampa come attivarlo ed esce con il codice 1. La prima volta, avvia il processo del quick terminal, che poi resta in background
fino alla fine della sessione grafica, o finché non
[ne esci](#uscire-dal-quick-terminal). Associa il comando a un tasto nel tuo gestore di
finestre o nelle scorciatoie da tastiera del tuo sistema (per esempio `F12`).

C'è sempre un solo quick terminal per utente: eseguire il comando più volte insieme non
ne apre mai un secondo.

Per mostrarlo o nasconderlo qualunque sia il suo stato, per esempio da uno script, usa
[`graphene ctl show` e `graphene ctl hide`](remote-control.md#mostrare-e-nascondere-il-quick-terminal).

## Scorciatoia globale

Invece di associare il comando nel tuo sistema, puoi dare al quick terminal una
scorciatoia globale propria con la chiave `hotkey` della sezione
[`[quick_terminal]`](configuration.md#quick_terminal), scritta come una
[scorciatoia da tastiera](configuration.md#scorciatoie-da-tastiera):

```toml
[quick_terminal]
hotkey = "Ctrl+`"
```

La scorciatoia richiede `enabled = true` (vedi
[Attivare il quick terminal](#attivare-il-quick-terminal)). Funziona da qualsiasi
applicazione. Finché è impostata, la prima finestra di Graphene che apri avvia anche il
quick terminal in background, nascosto, così la scorciatoia funziona subito, prima di
qualsiasi `graphene --quick-toggle`. Impostare la scorciatoia in un Graphene in
esecuzione, dal file di configurazione o dalla finestra delle impostazioni, lo avvia allo
stesso modo, e così anche attivare `enabled` mentre la scorciatoia è impostata.
Cambiarla sostituisce la precedente senza riavvio.

Quando la scorciatoia non può essere registrata, perché un'altra applicazione la usa
già, perché il tasto non ha equivalente sul tuo sistema o perché il desktop non la
concede, l'errore viene registrato e
mostrato nell'avviso di configurazione la prossima volta che appare il quick terminal.
Il quick terminal continua a funzionare con `graphene --quick-toggle`.

- **Linux con X11**: il tasto è riconosciuto dal carattere che digita nel tuo layout
  (`Alt` con una cifra dal tasto fisico della fila delle cifre).
- **Linux con Wayland**: la scorciatoia passa per il desktop, con il
  [portale delle scorciatoie globali](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)
  (`xdg-desktop-portal`), così funziona anche dalle applicazioni Wayland. Il desktop può
  chiederti di confermarla, e può darle un altro tasto: `hotkey` è allora una preferenza,
  e il tasto si cambia nelle impostazioni della tastiera del desktop. Quando il desktop
  non ha questo portale (Sway, per esempio) o non concede la scorciatoia, l'avviso di
  configurazione lo dice: associa allora `graphene --quick-toggle` nelle scorciatoie da
  tastiera del tuo desktop o compositor. Il portale riconosce Graphene dalla sua voce di
  desktop (`graphene.desktop`), installata dai pacchetti: senza, come con un'AppImage non
  integrata nel desktop, il desktop può rifiutare la scorciatoia.
- **macOS**: il tasto è riconosciuto dalla sua posizione su una tastiera statunitense.
  `Super` è il tasto Comando. `F21` a `F24`, `PrintScreen`, `Pause`, `ScrollLock` e i
  tasti `Copy`, `Paste` e `Cut` non hanno equivalente.

## Avviare con la sessione

Con `autostart = true` nella sezione [`[quick_terminal]`](configuration.md#quick_terminal),
o con **Avvia con la sessione** spuntato nella finestra delle impostazioni, il quick
terminal si avvia nascosto quando accedi, senza aprire alcuna finestra di Graphene.
Graphene crea la voce subito e la rimuove quando l'impostazione viene spenta, e la
rimette a ogni avvio se è stata cancellata o se l'eseguibile di Graphene è stato
spostato. La voce esiste solo finché il quick terminal è attivato (`enabled = true`):
disattivarlo rimuove la voce, senza cambiare `autostart`.

- **Linux**, con X11 e Wayland: `graphene-quick-terminal.desktop` in `$XDG_CONFIG_HOME/autostart/`
  (`~/.config/autostart/` per impostazione predefinita). Per un'AppImage, avvia il file
  AppImage.
- **macOS**: `dev.marmotz.graphene.quick-terminal.plist` in `~/Library/LaunchAgents/`.

Il quick terminal residente si raggiunge solo con una scorciatoia: imposta una
[scorciatoia globale](#scorciatoia-globale) o associa `graphene --quick-toggle` nel tuo
sistema. Con Wayland senza XWayland, dove il quick terminal non è disponibile,
l'impostazione non fa nulla.

## Scorrimento, focus e chiusura

Il quick terminal scorre dentro dal suo bordo quando viene mostrato e scorre fuori
quando viene nascosto, in 150 ms per impostazione predefinita (`animation_ms`, `0` per
mostrarlo e nasconderlo di colpo). Alternarlo di nuovo mentre scorre lo fa tornare
indietro da dove si trova.

Quando perde il focus, a favore di un'altra applicazione, si nasconde dopo un breve
ritardo (`hide_on_focus_loss`, attivo per impostazione predefinita). Resta visibile
finché la [finestra delle impostazioni](configuration.md#finestra-delle-impostazioni)
ha il focus.

Chiuderlo, con il suo ultimo riquadro, con l'uscita della shell o con la scorciatoia
della finestra, non termina il quick terminal: si nasconde, e la volta successiva torna
con una sola nuova scheda, con la sua shell nella tua directory home. La conferma
chiesta quando un programma è ancora in esecuzione è la stessa di una finestra normale.

A [schermo intero](tabs-and-panes.md#finestre), il quick terminal lo resta quando lo nascondi
e lo mostri di nuovo, e non scorre.

## Uscire dal quick terminal

Per terminare il processo stesso del quick terminal, senza aspettare la fine della
sessione:

```bash
graphene --quick-quit
```

Puoi anche eseguire **Esci dal quick terminal** dalla tavolozza dei comandi o dal menu
del clic destro del quick terminal, o associare l'[azione](keybindings.md#nomi-delle-azioni)
`quit_quick_terminal` a una scorciatoia. **Esci da Graphene**, nello stesso menu, lo
chiude solo come descritto sopra.

I suoi programmi si fermano. Quando uno è ancora in esecuzione, il quick terminal si
mostra e chiede prima una conferma, come quando lo chiudi
([`window.on_close`](configuration.md#window) impostato a `"stop"` la salta).

Il comando non fa nulla quando non è in esecuzione alcun quick terminal, non ne avvia
mai uno, e funziona anche mentre il quick terminal è disattivato. Il quick terminal
torna con il successivo `graphene --quick-toggle`, al prossimo accesso con
`autostart`, o con la successiva finestra di Graphene finché è impostata una
scorciatoia globale. Fino ad allora, la scorciatoia globale non fa nulla.

## Riavvio dopo un aggiornamento

Il quick terminal funziona fino alla fine della sessione, quindi dopo un aggiornamento
continua a eseguire la versione precedente. Il suo
[avviso](configuration.md#riavvio-dopo-un-aggiornamento) offre allora di riavviarlo:
torna con la nuova versione con le sue schede e i loro programmi. Lo fa anche da solo,
nascosto se lo era, appena si apre una finestra della nuova versione.

## Ripristino della sessione

Con [`window.startup = "session"`](configuration.md#window), il quick terminal salva
le sue schede come una finestra normale, e le riapre al successivo avvio del suo
processo, con `graphene --quick-toggle`, la scorciatoia globale o all'accesso. Ogni
riquadro avvia una nuova shell nella sua directory salvata. La sua posizione e
dimensione vengono comunque dalla sezione
[`[quick_terminal]`](configuration.md#quick_terminal).

Il quick terminal e le finestre normali sono ripristinati separatamente: avviare il
quick terminal non riapre mai una finestra normale, e un quick terminal residente non
impedisce alle finestre normali di essere riaperte all'avvio successivo. Dopo la
chiusura, l'unica nuova scheda con cui ricomincia viene salvata subito: un riavvio non
riporta le schede chiuse.

## Dove appare

Il quick terminal copre una parte dello schermo contro uno dei suoi bordi, impostata
nella sezione [`[quick_terminal]`](configuration.md#quick_terminal) della
configurazione o nella sezione **Quick terminal** della finestra delle impostazioni:

- `edge`: il bordo a cui è agganciato, `top` per impostazione predefinita;
- `size`: la parte di schermo che copre, 40% per impostazione predefinita;
- `screen`: lo schermo su cui appare, quello sotto il cursore del mouse per
  impostazione predefinita. La finestra delle impostazioni offre lo schermo sotto il
  cursore, lo schermo principale e gli schermi collegati quando si apre.

Queste impostazioni si applicano alla volta successiva in cui viene mostrato. Non ha
barra del titolo, resta sopra le altre finestre, e appare su tutti i desktop. È fuori
dalla barra delle applicazioni su Linux, fuori dal Dock e dal selettore delle
applicazioni su macOS.

## Piattaforme

- **macOS**: il quick terminal appare nello Space corrente, sopra le applicazioni a
  schermo intero, sotto la barra dei menu.
- **Linux con X11**: il quick terminal copre tutto il bordo dello schermo, sopra i
  pannelli del desktop. È una finestra di tipo dock: il gestore delle finestre non vi
  applica alcun effetto di apertura e lo lascia scorrere da fuori dello schermo.
- **Linux con Wayland**: il quick terminal passa per XWayland, il server X della
  sessione Wayland, senza nulla da configurare. Le altre finestre di Graphene restano
  finestre Wayland native, e i programmi avviati nel quick terminal mantengono la sessione
  Wayland. La sua [scorciatoia globale](#scorciatoia-globale) passa per il
  portale del desktop. Senza XWayland (`DISPLAY` vuoto), `graphene --quick-toggle` stampa
  `the quick terminal needs XWayland under Wayland, and no X server is available (DISPLAY is empty)`
  ed esce con il codice 1.
