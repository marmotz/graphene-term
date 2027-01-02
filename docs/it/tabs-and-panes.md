[English](../en/tabs-and-panes.md) · [Français](../fr/tabs-and-panes.md) · [Español](../es/tabs-and-panes.md) · [Deutsch](../de/tabs-and-panes.md)

# Schede e riquadri

Una finestra contiene schede, e ogni scheda può essere divisa in riquadri, ciascuno con
la propria shell.

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

- [Schede](#schede)
- [Finestre](#finestre)
- [Riquadri](#riquadri)
- [Barra del titolo del riquadro](#barra-del-titolo-del-riquadro)
- [Spostare i riquadri con il mouse](#spostare-i-riquadri-con-il-mouse)
- [Zoom](#zoom)
- [Tavolozza dei comandi](#tavolozza-dei-comandi)
- [Chiusura e conferma](#chiusura-e-conferma)
- [Riaprire schede e riquadri chiusi](#riaprire-schede-e-riquadri-chiusi)

Tutte le scorciatoie qui sotto sono quelle predefinite; vedi
[Scorciatoie da tastiera](keybindings.md) per cambiarle.

## Schede

| Per fare questo                        | Con                                              |
|----------------------------------------|--------------------------------------------------|
| Aprire una scheda                      | `Ctrl+Shift+T`, o clic su `+` nella barra delle schede |
| Aprire una scheda di un profilo, o un layout | Clic sulla freccia accanto al `+` ([profili e layout](profiles-and-layouts.md#scorciatoie-tavolozza-e-menu)) |
| Chiudere la scheda                     | `Ctrl+Alt+W`, clic centrale sulla scheda, o la sua `×` |
| Scheda successiva / precedente         | `Ctrl+PageDown` / `Ctrl+PageUp` |
| Andare alla scheda da 1 a 9            | `Alt+1` ... `Alt+9`                              |
| Mostrare una scheda                    | Farci clic                                       |
| Riordinare le schede                   | Trascinare una scheda lungo la barra             |
| Staccare la scheda in una nuova finestra | Trascinare la scheda fuori dalla finestra        |
| Rinominare la scheda                   | Doppio clic sulla scheda, **Rinomina la scheda** nel suo menu o nella tavolozza dei comandi |
| Spostare la scheda in un'altra finestra | **Sposta nella finestra** nel suo menu, o la tavolozza dei comandi ([finestre](#finestre)) |
| Menu della scheda (nuova scheda, chiudi, sposta, gruppo, rinomina, colore, icona, impostazioni, temi, esci) | Clic destro su una scheda |

La barra delle schede è sempre visibile. Il suo primo posto, un'icona a cursori, non è una scheda: apre la
[finestra delle impostazioni](configuration.md#finestra-delle-impostazioni).
Il bordo della barra delle schede è fissato da `position` nella sezione
`[tabs]` della [configurazione](configuration.md#tabs): `"top"` (predefinito),
`"bottom"`, `"left"` o `"right"`. A sinistra o a destra, le schede sono impilate.

Le [schede di confronto](command-blocks.md#confrontare-i-blocchi) vengono dopo le altre
schede. Si cliccano, si chiudono e si raggiungono con le scorciatoie delle schede come le
altre, ma non si possono spostare, rinominare o raggruppare e non hanno un menu della scheda.
Finché ne è mostrata una, i riquadri sono nascosti e le scorciatoie che agiscono su di essi
non fanno nulla.

Una scheda mostra il titolo del suo riquadro con il focus. Rinominarla apre una casella
con quel titolo, tutto selezionato: digita il nuovo e premi `Enter`, o `Escape` per
lasciarlo invariato. Il nome resta con la scheda quando viene spostata, e il titolo
della finestra lo segue. Un nome vuoto torna al titolo automatico. Le barre del titolo
dei riquadri mantengono i propri titoli, e un riquadro spostato in una nuova scheda
parte con il titolo automatico. La casella si modifica con i
[tasti di un campo di testo](keybindings.md#campi-di-testo).

### Colori delle schede

Dai un colore a una scheda per ritrovarla tra le altre: clic destro sulla scheda, poi
**Colore**.

- **Rosso**, **Verde**, **Giallo**, **Blu**, **Magenta** e **Ciano** sono quelli del
  [tema](themes.md): la scheda segue un cambio di tema.
- **Altro...** chiede un colore libero, scritto `#rrggbb`. Un campo vuoto toglie il colore.
- **Predefinito** toglie il colore che hai dato: la scheda prende quello del
  [profilo del suo riquadro attivo](profiles-and-layouts.md#colore-della-scheda-di-un-profilo),
  se ne ha uno.

Il colore tinge lo sfondo della scheda, con più forza nella scheda mostrata, e lascia il
titolo com'è: la tinta si attenua quando il titolo diventerebbe difficile da leggere. Il
colore resta con la sua scheda quando viene spostata, anche in un'altra finestra, e viene
ripristinato con la sessione. Anche i [layout](profiles-and-layouts.md#file-dei-layout) lo conservano.

La [tavolozza dei comandi](#tavolozza-dei-comandi) colora la scheda attiva, e a ognuna di
queste azioni si può dare una [scorciatoia](keybindings.md): nessuna ne ha una predefinita.

### Icone delle schede

Ogni scheda mostra, prima del titolo, un'icona del programma in esecuzione nel riquadro
attivo: una shell al suo prompt, un editor, `ssh`, i container (`docker`, `podman`),
Kubernetes, `git`, Python, Rust, JavaScript, Java, i database, gli strumenti di
compilazione, i gestori di pacchetti e di file, i paginatori, i monitor di sistema, gli
strumenti di rete, gli assistenti IA, o un ingranaggio per qualsiasi altro programma.
L'icona segue il focus da un riquadro all'altro. Una sessione `ssh` al suo prompt mostra
l'icona `ssh` quando il riquadro ha i [blocchi dei comandi](command-blocks.md) sull'host.

Per dare a una scheda un'icona propria, fai clic destro su di essa, poi **Icona**. Resta
qualunque programma sia in esecuzione, segue la scheda in un'altra finestra ed è
ripristinata con la sessione. Anche i [layout](profiles-and-layouts.md#file-dei-layout) la conservano.
**Automatica** torna all'icona del programma. La
[tavolozza dei comandi](#tavolozza-dei-comandi) fa lo stesso sulla scheda attiva, e a
ognuna di queste azioni si può assegnare una [scorciatoia](keybindings.md): nessuna ne ha
una predefinita.

`icons = false` nella sezione `[tabs]` della
[configurazione](configuration.md#tabs), o **Icone dei programmi** nella finestra delle
impostazioni, disattiva le icone automatiche: restano solo quelle che hai scelto.

Fuori da Linux, un riquadro in esecuzione senza il
[processo in background](#chiusura-e-conferma) non conosce il programma che esegue: la sua
scheda mantiene l'icona della shell. Una scheda [tmux](tmux.md) mantiene il proprio
contrassegno e mostra una seconda icona solo se ne hai scelta una.

### Gruppi di schede

Riunite in un gruppo le schede che vanno insieme, con un nome e un colore: clic destro su una
scheda, poi **Aggiungi a un gruppo**, **Nuovo gruppo di schede**, e scrivete il nome. Lo stesso
sottomenu aggiunge la scheda a un gruppo esistente. Su una scheda di un gruppo, **Sposta nel
gruppo** la passa a un altro, nuovo o no, e **Rimuovi dal gruppo** la toglie.

Le schede di un gruppo seguono la sua etichetta e ne portano il colore sul bordo inferiore in
una barra in alto o in basso nella finestra, sul bordo esterno in una barra laterale. Ogni scheda
mantiene il proprio colore e la propria icona.

| Per                            | Fate così                                             |
|--------------------------------|-------------------------------------------------------|
| Comprimere o espandere il gruppo | Clic sulla sua etichetta                            |
| Spostare l'intero gruppo       | Trascinate la sua etichetta lungo la barra            |
| Aggiungere una scheda al gruppo | Trascinatela tra due sue schede, o sulla sua etichetta |
| Togliere una scheda dal gruppo | Trascinatela lontano dalle altre schede del gruppo    |
| Rinominare il gruppo           | Doppio clic sulla sua etichetta                       |
| Menu del gruppo (rinomina, colore, comprimi, sciogli) | Clic destro sulla sua etichetta |

Un gruppo compresso mostra solo la sua etichetta, con il numero delle sue schede, le
[notifiche](configuration.md#notifications) che non vi avete visto e la barra di un
[avanzamento](#avanzamento) in errore. Andare a una delle sue schede, dalla tavolozza dei
comandi o con `Alt+1` ... `Alt+9`, espande il gruppo: le schede nascoste mantengono il loro
numero. Comprimere il gruppo della scheda mostrata passa alla scheda rimasta più vicina;
l'ultimo gruppo con tutte le schede non si può comprimere.

**Sciogli il gruppo** rimuove il gruppo e lascia le sue schede dove sono. Un gruppo scompare
con la sua ultima scheda. I gruppi vengono ripristinati con la sessione, e una scheda spostata
in un'altra finestra porta con sé il suo gruppo. Anche i [layout](profiles-and-layouts.md#file-dei-layout) li conservano; la
sessione non lo fa per le schede [tmux](tmux.md).

La [tavolozza dei comandi](#tavolozza-dei-comandi) agisce sul gruppo della scheda attiva: nuovo
gruppo, rinomina, colore, comprimi, sciogli e togli la scheda. A ciascuna di queste azioni si può
assegnare una [scorciatoia](keybindings.md): nessuna ne ha una predefinita.

## Finestre

`Ctrl+Shift+N`, o **Nuova finestra** nella [tavolozza dei comandi](#tavolozza-dei-comandi),
apre un'altra finestra la cui shell parte nella cartella del riquadro attivo. Dal
[quick terminal](quick-terminal.md), apre una finestra normale.

La nuova finestra ha un solo riquadro: [`window.startup`](configuration.md#window) non
viene applicato, le finestre tenute in background restano lì e nessuna sessione salvata
viene riaperta. Viene salvata nella sessione come ogni altra finestra.

`F11`, o **Attiva o disattiva lo schermo intero** nella tavolozza dei comandi, fa occupare alla
finestra tutto il suo schermo, senza bordi, e la seconda volta le restituisce le dimensioni.
Lo schermo intero non viene ricordato: all'avvio successivo la finestra si apre come prima.
Su macOS la scorciatoia è `Ctrl+Cmd+F`.

Una scheda può passare in un'altra finestra mentre i suoi programmi continuano a girare. Fai
clic destro sulla scheda, apri **Sposta nella finestra** e scegli **Nuova finestra** oppure una delle
altre finestre, indicate con il nome della loro scheda attiva e il numero di schede. Nella
tavolozza dei comandi, **Sposta la scheda in una nuova finestra** e **Sposta la scheda in una
finestra…**, che elenca le finestre, agiscono sulla scheda attiva. Nessuna delle due ha una
scorciatoia predefinita.

Puoi anche trascinare una scheda fuori dalla finestra. Su X11 diventa una finestra appena esce: il
desktop la sposta con il puntatore e la posiziona dove la rilasci, aggancio ai bordi dello schermo
compreso, e trascinare l'unica scheda di una finestra sposta la finestra. Rilasciala sulla barra delle
schede di una finestra di Graphene per spostare lì la scheda, tra le schede nel punto di rilascio: quella che ha lasciato per annullare, o
un'altra. Sopra una barra così la finestra trascinata diventa traslucida. Un segno sulla barra mostra dove andrà. Su Wayland e macOS la scheda
ottiene una finestra tutta sua quando la rilasci fuori dalla finestra (la barra del titolo conta come
esterno), e non può essere rilasciata su un'altra: usa **Sposta nella finestra**.

La scheda conserva le sue divisioni, la cronologia, i blocchi di comandi, le parti ripiegate e
i segnalibri, e la finestra che la riceve la mostra e passa in primo piano, dove il sistema lo
consente. Spostare l'unica scheda di una finestra in un'altra chiude la finestra lasciata, senza
chiedere conferma. La conversazione con l'[assistente](assistant.md), il broadcast, le notifiche
non viste e l'attesa di un tasto di `-E` non la seguono.

Alcune schede non possono essere spostate, e allora non viene proposto nulla: le schede tmux e
la scheda che controlla una sessione tmux, quelle del [quick terminal](quick-terminal.md) e
quelle di una finestra i cui programmi non girano in background. **Nuova finestra** è omessa per
una scheda sola nella sua finestra. Una finestra di una versione precedente di Graphene non
compare nell'elenco. Se una scheda non può raggiungere la destinazione dopo essere partita, è
conservata in una [finestra in background](#chiusura-e-conferma).
Rilasciare una di queste schede fuori dalla sua finestra non sposta nulla.

## Modalità presentazione

**Attiva o disattiva la modalità presentazione**, nella
[tavolozza dei comandi](#tavolozza-dei-comandi) o nel menu del clic destro di un riquadro o di
una scheda, rende la finestra più facile da seguire in un video o in una condivisione dello
schermo; la stessa voce la riporta com'era. Non ha una scorciatoia predefinita: puoi
assegnarne [una tua](keybindings.md) a `toggle_presentation_mode`.

Finché è attiva, il testo dei riquadri è disegnato al 150 % della sua dimensione, fino a 72
punti. Imposta la percentuale con
[`presentation.text_size`](configuration.md#presentation), da 100, che mantiene la
dimensione, a 300. Lo zoom di un riquadro e i caratteri dei
[profili](profiles-and-layouts.md) restano proporzionali, mentre la barra delle schede, i
pannelli e i menu mantengono la loro dimensione. Come con lo zoom, i programmi hanno meno
colonne e righe.

Le scorciatoie e i tasti speciali che premi compaiono in una scheda in basso al centro dei
riquadri, sopra a tutto il resto della finestra: le combinazioni con `Ctrl`, `Alt` (non su
macOS) e `Super` (`Cmd`), tasti come `Invio`, `Esc`, `Tab`, `Backspace`, le frecce o `F1`, e
i tasti presi da una scorciatoia, una sequenza o una
[modalità](keybindings.md#modalità). La scheda conserva gli ultimi quattro, disegna ciascuno come un tasto della tastiera, con il
simbolo al posto del nome quando le tastiere ne riportano uno (frecce, `Invio`, `Tab`,
`Pag su`, i modificatori di macOS), conta un tasto
ripetuto (`×3`) e toglie ciascuno due secondi dopo l'ultima pressione. **Il testo che
digiti non viene mai mostrato**, quindi una password non può comparire: né lettere, cifre,
punteggiatura o `Spazio`, né i caratteri composti con `AltGr`, `Ctrl+Alt`, `Option` su macOS
o un tasto morto. Imposta
[`presentation.show_keys`](configuration.md#presentation) su `false` per non mostrare
alcun tasto.

La finestra inoltre non invia
[notifiche desktop](configuration.md#notifications), e il badge della sua icona non aumenta.
Le schede e i riquadri contano comunque ciò che non hai visto, le notifiche trattenute dal
[limite di frequenza](configuration.md#notificationsrate_limit) vengono scartate all'avvio
della modalità e nessuna viene inviata in seguito: uscire dalla modalità aggiorna solo il
badge. Le altre finestre continuano a notificare. Imposta
[`presentation.mute_notifications`](configuration.md#presentation) su `false` per mantenere
le notifiche.

I segreti che Graphene riconosce, come chiavi, token e password, sono disegnati come
pallini (`•`) della stessa larghezza: nei riquadri (cronologia, output in corso e la riga
che digiti), nei titoli delle schede, dei riquadri e della finestra, nella tavolozza dei
comandi, nei menu, nei suggerimenti dei link, nei messaggi e nei confronti. Un valore
riconosciuto una volta resta nascosto ovunque ricompaia nella finestra finché non esci
dalla modalità. Le [regole](configuration.md#secrets) sono le stesse che altrove, comprese
le tue. Cambia solo ciò che è mostrato: **copiando un passaggio nascosto si ottiene il
testo reale**. Imposta
[`presentation.mask_secrets`](configuration.md#presentation) su `false` per non nascondere
nulla.

**Il rilevamento non trova tutti i segreti.** In particolare:

- Un segreto è nascosto solo una volta riconosciuto: i primi caratteri di un token come
  `ghp_…` si vedono mentre lo digiti. Da sei caratteri in poi, un tale inizio viene
  ricordato e resta nascosto ovunque finché non esci dalla modalità.
- Vengono letti solo ciò che è sullo schermo e le 100 righe sopra (fino ad altre 100 per
  completare una riga andata a capo): ciò che inizia più in alto, o si trova in un output
  ripiegato o nascosto, no.
- Un token tagliato da una colonna di una vista strutturata può non essere riconosciuto, e
  la spiegazione di un comando fallito è letta riga per riga.
- Non vengono nascosti: le immagini, il tuo nome utente, il nome della macchina e la tua
  cartella personale, le finestre di dialogo (come l'anteprima di un incollaggio o di una
  copia chiesta da un programma) e i campi di testo (ricerca, richiesta della tavolozza,
  rinomina), l'[assistente](assistant.md) e la finestra di esportazione, che hanno un
  proprio mascheramento.

La modalità riguarda solo la finestra in cui la attivi, e un breve avviso la segnala,
ricordando i limiti del rilevamento quando i segreti sono nascosti. Non cambia alcuna
impostazione né alcuno zoom: uscendo si ripristina tutto, e non viene ricordata al
prossimo avvio.

## Riquadri

| Per fare questo                        | Con                                              |
|----------------------------------------|--------------------------------------------------|
| Dividere, nuovo riquadro a destra      | `Ctrl+Shift+E`                                   |
| Dividere, nuovo riquadro sotto         | `Ctrl+Shift+O`                                   |
| Chiudere il riquadro                   | `Ctrl+Shift+W`, o `×` sulla sua barra del titolo |
| Dare il focus a un riquadro            | Clic al suo interno, o `Ctrl+Shift+Freccia`      |
| Riquadro successivo / precedente       | `Ctrl+Tab` / `Ctrl+Shift+Tab`                  |
| Ridimensionare il riquadro             | Trascinare il divisore tra due riquadri, o `Ctrl+Shift+Alt+Freccia` |
| Dare a tutti i riquadri la stessa dimensione | **Uniforma i riquadri** nella tavolozza dei comandi |
| Spostare il riquadro in una nuova scheda | **Sposta il riquadro in una nuova scheda** nella tavolozza dei comandi, o trascinarlo (vedi sotto) |

- Un nuovo riquadro parte nella directory corrente del riquadro con il focus.
- Un riquadro richiede almeno 10 colonne e 3 righe: una divisione che lo renderebbe più
  piccolo non fa nulla.
- I riquadri che non hanno il focus sono leggermente oscurati.
- Al prompt della shell, `Ctrl+Shift+Left` / `Right` selezionano parole nella riga di
  comando (vedi [Editor di input](input-editor.md)); con più riquadri nella scheda,
  spostano invece il focus.

Per spostarti, dividere o ridimensionare più volte di seguito, o gestire le schede, assegna una scorciatoia alla [modalità](keybindings.md#modalità) `panes`, `resize` o `tabs`.

Anche le finestre di una sessione tmux possono essere schede: vedi [Sessioni tmux](tmux.md).

## Barra del titolo del riquadro

Ogni riquadro ha in alto una barra del titolo che mostra il suo titolo (impostato dalla
shell o dal programma in esecuzione, altrimenti la directory corrente) e un pulsante
`×`. La barra è sottile, un po' più
chiara del terminale (più scura con un tema chiaro). Con più riquadri, quello con il focus ha una cornice
nel colore di accento e un titolo con più contrasto degli altri; un riquadro da solo non
ha bisogno di alcun segno. In una [finestra tmux](tmux.md) non c'è cornice: il titolo e
l'attenuazione degli altri riquadri indicano quello con il focus. I clic sulla barra sono
gestiti da Graphene e non raggiungono mai il programma nel riquadro.
In una [sessione SSH](command-blocks.md#sessioni-ssh), la cartella mostrata è quella
dell'host, come `utente@host:cartella`.

| Sulla barra del titolo | Fa                                    |
|------------------------|---------------------------------------|
| Clic                   | Dare il focus al riquadro             |
| Doppio clic            | Ingrandire il riquadro, o tornare indietro |
| `×`                    | Chiudere il riquadro                  |
| Clic destro            | Menu del riquadro                     |
| Trascinare             | Spostare il riquadro (vedi sotto)     |

Il menu del riquadro, aperto anche da un clic destro dentro il riquadro, offre copia e
incolla, poi dividi, zoom e chiudi, poi impostazioni, temi ed esci (e, nel [quick
terminal](quick-terminal.md#uscire-dal-quick-terminal), l'uscita da esso). Nuova scheda e
chiudi la scheda sono nel menu della scheda. Finché un comando viene [rieseguito a ogni
modifica](command-blocks.md#rieseguire-a-ogni-modifica), **Interrompi il monitoraggio**
compare per primo. Con il clic destro su un [blocco di comando](command-blocks.md)
terminato, il menu offre anche di copiarne il comando o l'output, e raccoglie le altre
azioni del blocco nei sottomenu **Blocco**, **Dati** e **Assistente**; agiscono su tutta
la selezione di blocchi quando il blocco cliccato ne fa parte. Fuori da un blocco, una
selezione offre ancora **Assistente**, e i blocchi selezionati **Deseleziona tutto**. Dove
un programma usa il mouse (vedi [Selezione e
appunti](selection-and-clipboard.md#quando-un-programma-usa-il-mouse)), tieni premuto
`Shift` facendo clic destro dentro il riquadro.

Un lucchetto su una barra del titolo segnala un [riquadro privato](command-blocks.md#riquadri-e-schede-privati), i cui
comandi non vengono registrati nella cronologia dei blocchi.

## Spostare i riquadri con il mouse

Trascina un riquadro dalla sua barra del titolo e rilascialo:

- vicino a un bordo di un altro riquadro: viene posto su quel lato;
- al centro di un altro riquadro: i due riquadri si scambiano di posto;
- su una scheda: si sposta in quella scheda (tienilo un secondo sopra una scheda per
  mostrarla e rilasciarlo con precisione);
- su `+` o sulla parte vuota della barra delle schede: si sposta in una nuova scheda.

Un'evidenziazione traslucida mostra dove finirà il riquadro. `Escape` annulla il
trascinamento.

## Zoom

`Ctrl+Shift+X`, o un doppio clic sulla barra del titolo, fa riempire al riquadro tutta
la scheda; la stessa azione ripristina la disposizione. Gli altri riquadri continuano a
funzionare nel frattempo.

## Broadcast

`Ctrl+Shift+B` invia ciò che digiti e incolli a tutti i riquadri della scheda insieme;
la stessa scorciatoia lo interrompe. Ogni riquadro gestisce i tasti nel proprio stato
(prompt, programma in esecuzione). Le scorciatoie di Graphene non vengono mai
trasmesse: agiscono solo sul riquadro attivo. Il broadcast continua mentre un riquadro
è ingrandito.

`Ctrl`+clic (`Cmd` su macOS) su un riquadro (o sulla sua barra del titolo) lo aggiunge al gruppo di
broadcast o lo rimuove, senza dargli il focus. Il primo `Ctrl`+clic aggiunge anche il
riquadro attivo, così il broadcast inizia tra i due riquadri; su un link, `Ctrl`+clic
apre comunque il link. `Ctrl`+trascinamento (`Option` su macOS) fa comunque una selezione rettangolare,
tranne dove l'applicazione cattura il mouse.
In una scheda con un solo riquadro non c'è a chi trasmettere: `Ctrl`+clic agisce come altrove.

La barra del titolo di un riquadro del gruppo è disegnata nel colore del tema
`ui.pane_broadcast` e inizia con `»` e il numero di riquadri del gruppo.

## Avanzamento

I programmi che comunicano il loro avanzamento con la sequenza `OSC 9;4` (come fanno
`winget`, `systemd`, alcuni strumenti di compilazione e gestori di pacchetti, o
qualsiasi script che stampi `\e]9;4;1;50\a`) ottengono una sottile barra di
avanzamento sul bordo inferiore della barra del titolo del riquadro e della loro scheda
(la scheda segue il suo riquadro attivo). La barra è disegnata nel colore di accento,
rossa dopo un errore, gialla in pausa; un avanzamento sconosciuto mostra un segmento
che scorre lungo la barra. Scompare quando il programma la cancella, quando il comando
termina, o dopo 15 secondi senza novità. `[window] progress = false` (vedi
[Configurazione](configuration.md)) nasconde tutte le barre di avanzamento.

Un errore e una pausa si distinguono anche senza i colori: dopo un errore la parte
riempita è tratteggiata, e in pausa due tacche la interrompono vicino alla fine (una
parte molto corta resta piena).

Su Linux, l'avanzamento della scheda attiva compare anche sull'icona di Graphene nella
barra delle applicazioni o nel dock, dove il desktop lo supporta (KDE Plasma, Ubuntu
Dock, Dash to Dock, Plank, e Cinnamon su X11). Un errore o una pausa vi mostrano il loro
valore; un avanzamento sconosciuto non mostra alcuna barra.

Su macOS, appare come una barra sopra l'icona di Graphene nel Dock, con gli stessi
colori della finestra; un avanzamento sconosciuto riempie tutta la barra, attenuata. Il
contatore delle notifiche non viste resta visibile sopra di essa.

## Tavolozza dei comandi

`Ctrl+Shift+P` apre la tavolozza dei comandi: tutte le azioni con la loro scorciatoia,
«Inserisci uno snippet», i tuoi [snippet](snippets.md), le schede e i riquadri aperti, per saltare a uno
di essi, e gli [host SSH](command-blocks.md#host-nella-tavolozza-dei-comandi), per connettersi a uno. Offre anche «Entra nella modalità …» per ogni
[modalità](keybindings.md#modalità), con la prima scorciatoia che la attiva.

- Digita per filtrare. La ricerca è approssimativa (`dvd` trova «Dividi a destra») e
  ignora maiuscole e minuscole, a meno che tu non digiti una lettera maiuscola.
- `Up` / `Down` per scegliere, `Enter` per eseguire, `Escape` per chiudere.
- La finestra dietro la tavolozza, pannello di aiuto compreso, è oscurata; un clic lì la
  chiude.
- Il testo digitato si corregge dove c'è l'errore: sposta il cursore, seleziona, copia e
  incolla con i [tasti di un campo di testo](keybindings.md#campi-di-testo).
- L'azione selezionata mostra cosa fa sotto il suo nome. `F1`, o un clic su `F1` in
  fondo alla tavolozza, apre la sua sezione di questa guida nel
  [pannello di aiuto](getting-started.md#il-pannello-di-aiuto); su una scheda o un
  riquadro, questa sezione.
- Nella tavolozza completa, finché il campo è vuoto, le voci sono raccolte in gruppi con un titolo: **Recenti**, al
  massimo le ultime cinque azioni eseguite, poi **Schede** (con le schede e i riquadri
  aperti), **Riquadri**, **Appunti**, **Blocchi**, **Scorrimento e ricerca**,
  **Carattere**, **Applicazione**, **Snippet**, **Profili e layout**, **Host SSH** e **Modalità**.
  Un'azione recente resta anche nel suo gruppo, e un gruppo vuoto non è mostrato.
- Mentre digiti, l'elenco è piatto, con la corrispondenza migliore per prima, e le azioni
  recenti decidono i pari merito. Sono ricordate tra un avvio e l'altro.
- L'icona a sinistra di ogni voce indica il suo gruppo.
- `Ctrl+Shift+S` apre la tavolozza solo con gli [snippet](snippets.md), come la voce
  «Inserisci uno snippet».

Le azioni senza scorciatoia predefinita, come **Uniforma i riquadri** e
**Sposta il riquadro in una nuova scheda**, si eseguono da qui (o si assegna loro una
scorciatoia, vedi [Scorciatoie da tastiera](keybindings.md#cambiare-le-scorciatoie)).

## Chiusura e conferma

Chiudere un riquadro, una scheda o la finestra mentre vi è in esecuzione un programma
diverso dalla shell (un editor, compreso quello [aperto da un percorso](images-and-links.md#percorsi-di-file), `ssh`, una compilazione...) chiede conferma e nomina il
programma. Quando è in esecuzione solo la shell, si chiude subito. Su macOS, la
chiusura chiede solo in una finestra senza l'avviso descritto sotto; in una finestra con
esso, la chiusura non chiede mai.

Su macOS, la voce **Quit** del menu dell'applicazione fa la stessa cosa della chiusura
della finestra. Uscire dal Dock, o al termine della sessione, non chiede nulla.

Quando la shell di un riquadro termina (`exit`, `Ctrl+D`), il riquadro si chiude; quando
si chiude l'ultimo riquadro della finestra, Graphene esce.

I programmi dei riquadri vengono eseguiti in un processo di Graphene in background,
avviato con la prima finestra, invece che nella finestra stessa. Chiudere la finestra
mentre uno di essi è in esecuzione chiede cosa farne:

- **Mantieni in background** (predefinito, `Enter`): la finestra si chiude, i suoi
  programmi continuano.
- **Arresta tutto**: la finestra si chiude e i suoi programmi si fermano.
- **Annulla** (`Escape`): la finestra resta aperta.

Spunta **Non chiedere più** (o premi `Space`) per rendere la risposta l'impostazione
[`window.on_close`](configuration.md#window): le finestre successive lo faranno allora
senza chiedere. Riportala a `"ask"` nella finestra delle impostazioni per riavere la
finestra di dialogo. Quando sono in esecuzione solo shell, la finestra si chiude e si
fermano, qualunque sia l'impostazione. Chiudere un riquadro o una scheda ferma sempre i
suoi programmi. Anche il quick terminal li ferma sempre, perché ricomincia da capo o
esce.

Se la finestra va in crash, o è stata chiusa conservando i suoi programmi, questi
continuano a funzionare. L'avvio successivo di Graphene la riapre com'era: dimensione, schede, riquadri, nomi delle schede, blocchi compressi e segnalibri con i loro nomi, e in ogni
riquadro il suo schermo, la cronologia e i blocchi di comando, con il suo programma
ancora in esecuzione. I programmi a schermo intero (un editor, `htop`) ridisegnano il
loro schermo. Tornano anche le immagini, comprese quelle mostrate da un file temporaneo
o dalla memoria condivisa (`icat`); una stampata mentre nessuna finestra era aperta
torna solo se il suo file è ancora lì. Ogni finestra andata in crash si apre in una
finestra propria, e un riquadro il cui programma è terminato nel frattempo viene
escluso. I programmi conservati vivono quanto la tua sessione desktop. La sessione
salvata (`window.startup = "session"`) non viene allora ripristinata. Un avvio con `-e`
apre sempre una nuova finestra.

Anche l'aggiornamento di Graphene li conserva: la prima finestra della nuova versione
passa il processo in background alla nuova versione senza fermarne i programmi, e
riprende le finestre conservate in background. Le finestre della versione precedente
ancora aperte in quel momento si chiudono e si riaprono con la nuova versione, con i
loro riquadri e i loro programmi ancora in esecuzione; la finestra appena avviata può
essere una di esse. Per spostarle senza avviare un'altra finestra, fai clic su
**Riavvia** nell'[avviso](configuration.md#riavvio-dopo-un-aggiornamento) che ciascuna
mostra una volta installata la nuova versione: le altre seguono. Una finestra avviata da
un file diverso da quello aggiornato (un'AppImage scaricata con un altro nome) si chiude
invece, e torna all'avvio successivo. Mentre il [quick terminal](quick-terminal.md) è in esecuzione, le finestre normali gli lasciano
le sue schede; se è andato in crash, la finestra successiva le riprende.

Per riavviare Graphene a richiesta tenendo i tuoi programmi, esegui `graphene --restart` o **Riavvia Graphene** nella palette dei comandi: ogni finestra collegata al processo in background si riapre con i suoi riquadri e i suoi programmi ancora in esecuzione, e le finestre tenute in background restano come sono (vedi [Riavvio dopo un aggiornamento](configuration.md#riavvio-dopo-un-aggiornamento)).

Mentre una finestra è conservata in background, un'icona nell'area di notifica (la
barra dei menu su macOS) lo indica.
Fai clic su di essa, o scegli **Riapri** nel suo menu, per aprire Graphene, che riprende
quelle finestre; **Arresta tutto** ferma i loro programmi. L'icona scompare con l'ultima
di esse. Su macOS, fai clic su di essa per aprirne il menu. Su Linux serve un pannello
che mostri le icone di stato (KDE, Cinnamon, Xfce, o GNOME con l'estensione
AppIndicator); senza, ogni finestra conservata in background mostra invece una notifica
con un pulsante **Riapri**.

Quando
quel processo non può essere avviato, la finestra esegue da sola i suoi programmi e un
avviso in alto lo dice: *I programmi di questa finestra si fermeranno alla sua
chiusura*. Fai clic su **×** per nasconderlo.

Quando la causa è la cartella che Graphene condivide con quel processo, l'avviso la
nomina e dice perché è rifiutata: *I programmi si fermeranno con questa finestra,
collegamento simbolico rifiutato: /run/user/1000/graphene*. Questa cartella deve essere
una vera cartella che ti appartiene:

- **collegamento simbolico rifiutato** o **non è una cartella**: elimina il collegamento
  o il file in quel percorso;
- **cartella di un altro utente rifiutata**: chiedi a quell'utente o a un
  amministratore di eliminarla, o avvia Graphene con `TMPDIR` impostato su una tua
  cartella quando il percorso è nella cartella temporanea.

Poi chiudi tutte le finestre di Graphene e riaprilo: crea la cartella da solo.

## Riaprire schede e riquadri chiusi

`Ctrl+Alt+U`, o **Riapri la scheda o il riquadro chiuso** nella
[tavolozza dei comandi](#tavolozza-dei-comandi), fa tornare ciò che è stato chiuso per ultimo. Su
macOS la scorciatoia è `Cmd+Shift+T`. Funziona in qualunque modo la scheda o il riquadro sia
sparito: un pulsante o una scorciatoia di chiusura, `exit`, `Ctrl+D` o `graphene ctl close`.

Torna con la sua disposizione, le cartelle, i profili, le dimensioni del carattere e il nome, con
nuove shell: la chiusura ha fermato i suoi programmi.

Con la [cronologia dei blocchi](command-blocks.md#cronologia-dei-blocchi) attiva, ciò che ogni
riquadro mostrava torna sopra la sua nuova shell, come veri blocchi che si possono copiare,
comprimere ed esportare: i comandi terminati, poi quello in esecuzione alla chiusura, seguiti
da una riga di separazione. È ciò che contiene la cronologia: i comandi di un riquadro privato,
quelli esclusi e quelli di un host SSH non elencato non tornano, i segreti restano nascosti e
vengono mostrati i blocchi più recenti entro il limite dello
[scrollback](configuration.md#scrollback). Blocchi compressi e segnalibri non vengono
ripristinati. Finché il portachiavi è bloccato non viene mostrato né chiesto nulla.

L'output ripristinato resta in un riquadro il cui programma continua a girare: dopo che la sua
finestra è stata [staccata](#chiusura-e-conferma) e ripresa, la sua scheda spostata in un'altra finestra o Graphene
[riavviato](configuration.md#riavvio-dopo-un-aggiornamento). Viene allora riletto dalla cronologia, alle stesse condizioni: ciò che nel frattempo
è stato cancellato o eliminato non torna.

Con la cronologia disattivata, come per impostazione predefinita, il riquadro parte vuoto, con
una riga che dice che attivarla conserverebbe l'output.

- Una scheda riprende il suo posto nella barra delle schede.
- Un riquadro riprende il suo posto nella sua scheda. Si apre in una nuova scheda quando quella
  scheda o tutti i suoi vicini sono spariti, o quando la finestra è ormai troppo piccola.
- Una shell che era terminata riparte nell'ultima cartella in cui Graphene l'ha vista.

Di ogni finestra si conservano le ultime 10 chiusure, dimenticate alla chiusura della finestra:
chiudere l'ultima scheda le fa quindi perdere. Le schede e i riquadri delle
[sessioni tmux](tmux.md) non sono conservati.
