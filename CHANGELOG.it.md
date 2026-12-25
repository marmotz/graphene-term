# Changelog

_Questo file è generato da `changelog.toml`: non modificarlo a mano._

## 0.9.0 - 2026-12-25

### Novità

- Fai clic su un percorso di file nell'output, come `src/main.rs:12:5`, per aprirlo alla sua riga nel tuo editor, in un riquadro diviso per un editor di terminale. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Le impostazioni hanno una nuova sezione **Collegamenti**: attiva o disattiva i percorsi di file cliccabili e modifica le regole che scelgono come si aprono i file in base all’estensione. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Etichetta URL, identificatori, numeri e i tuoi modelli a schermo con Ctrl+Shift+Space, poi copiane, aprine o inseriscine uno o più dalla tastiera. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- La modalità etichette contrassegna anche i percorsi di file esistenti a schermo, per copiarli, inserirli o aprirli alla loro riga. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- I tuoi modelli di hint si modificano nella nuova sezione Hints delle impostazioni. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- Segnalibri sui blocchi di comando: aggiungeteli con la loro icona o Ctrl+Shift+M, passate da uno all'altro con Ctrl+Alt+PageUp/PageDown e conservateli quando la cronologia è piena. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- I segnalibri, i loro nomi e i loro blocchi tornano quando una finestra viene ripresa dopo un crash, una chiusura che conserva i programmi o un aggiornamento. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Elenca i blocchi contrassegnati di un riquadro con Ctrl+Alt+B o la tavolozza dei comandi, filtrali e salta a uno. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Dai un nome a un segnalibro: dal menu del clic destro o dalla tavolozza dei comandi, o con un doppio clic sul nome, mostrato in alto a destra del blocco. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Nella vista strutturata comprimi i nodi di un albero, ordina una tabella con un clic sull'intestazione di una colonna e filtra righe o nodi dalla riga in cima alla vista. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Con un clic destro nella vista strutturata copia un valore, una riga, un sottoalbero, un percorso jq o tutto l'output, oppure esportalo come JSON, YAML, TOML, CSV o Markdown, come visualizzato o completo. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Mostra un output JSON, YAML, TOML, CSV o allineato in colonne come albero o tabella nel suo blocco, con l'etichetta della riga di comando, il menu contestuale o Ctrl+Shift+J. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Mostra la vista strutturata di un comando in esecuzione per CSV, TSV, JSON Lines e tabelle allineate; segue l'output man mano che arriva. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Crea un trigger dal testo selezionato, dal menu del clic destro o dalla tavolozza dei comandi. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Ricevete una notifica quando l'output di un comando in esecuzione corrisponde a un trigger, per esempio una richiesta di password o la fine di una compilazione. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Evidenziate le corrispondenze dei vostri modelli, o la loro riga intera, nell'output dei comandi. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- I trigger possono mettere un segnalibro, con il loro nome, sul blocco del comando il cui output corrisponde. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Attiva o disattiva i trigger inclusi, e disattiva o elimina i tuoi, nella sezione Trigger delle impostazioni. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Scrivi i tuoi trigger nelle impostazioni, con un'anteprima in tempo reale delle righe corrispondenti del riquadro attivo, o personalizzane uno incluso. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Assegna azioni a sequenze di tasti come Ctrl+A V ed entra in modalità in cui singoli tasti ridimensionano i riquadri, si spostano tra di essi, gestiscono le schede o scorrono (keybindings.toml). ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Acquisisci sequenze di tasti nelle impostazioni: fai clic su +, digita i tasti e poi Invio. Una scorciatoia che inizierebbe anche una sequenza viene rifiutata. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Gestisci le modalità nella sezione Tastiera delle impostazioni: modifica i loro tasti, scegli quali escono dalla modalità, crea, rinomina ed elimina le tue modalità e ripristina quelle integrate. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Nuove azioni da assegnare a un tasto: scorrere di una riga su o giù e spostare la scheda a sinistra o a destra. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- La tavolozza dei comandi permette di entrare in ogni modalità, con la scorciatoia che la attiva. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Durante una sequenza di tasti o in una modalità, un indicatore mostra dove ci si trova e dopo una breve attesa compare l'elenco dei tasti successivi. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Trova un'azione o una modalità dalla ricerca delle impostazioni: l'elenco delle scorciatoie tiene solo le azioni trovate, e le modalità trovate si espandono con i loro tasti. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Trova i tuoi profili, layout, snippet e trigger per nome dalla ricerca delle impostazioni, oltre ai colori dell'editor dei temi, ai trigger integrati, ai campi di un profilo o di un layout e ai testi degli altri elenchi. Uno snippet trovato è mostrato nella sua posizione, con le cartelle aperte. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Cerca nelle impostazioni: il campo sopra la barra laterale tiene le sezioni che contengono un nome, un'impostazione o una chiave del file di configurazione. Ha la tastiera all'apertura delle impostazioni, e `Ctrl+Shift+F` ci torna. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Vedi ciò che una ricerca trova nelle impostazioni: il testo è evidenziato nella pagina, che scorre fino alla prima corrispondenza. Si cercano anche i titoli dei riquadri. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- La barra laterale delle impostazioni ordina le sue sezioni in gruppi con titolo: Aspetto, Terminale, Tastiera e automazione, Sessioni e Applicazione. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Controlla Graphene dalla riga di comando: `graphene ctl list` elenca finestre, schede e riquadri con i loro identificatori, directory e comandi in esecuzione, ad albero o in JSON per i tuoi script, e restringe l'elenco con `--match`. La nuova impostazione **Consenti il controllo remoto** lo disattiva. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Controlla una finestra chiusa i cui programmi continuano in background: `graphene ctl` legge i suoi riquadri (`get-text`), vi scrive (`send-text`, `send-key`) e li chiude (`close`) senza aprirla, e `graphene ctl show` la riapre. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Controlla le tue finestre da uno script: `graphene ctl` apre schede (`new-tab`), divide, chiude e dà il focus ai riquadri (`split`, `close`, `focus`), e vi digita testo o tasti (`send-text`, `send-key`). Scegli la destinazione per identificatore o con `--match`; i nuovi identificatori vengono mostrati, in JSON con `--json`. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Segui ciò che accade nelle tue finestre da uno script: `graphene ctl watch` mostra una riga, o un oggetto JSON con `--json`, quando termina un comando, quando si apre o si chiude una finestra, una scheda o un riquadro, e quando cambia il focus. `--event` conserva solo i tipi che vuoi. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Apri una finestra da uno script: `graphene ctl new-window` avvia Graphene se necessario, esegue il tuo programma nella cartella scelta e mostra gli identificatori della finestra, della scheda e del riquadro. `graphene ctl new-tab` apre anche una finestra quando nessuna è aperta. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Apri i tuoi profili e layout da uno script: `graphene ctl new-window`, `new-tab` e `split` accettano `--profile <nome>`, `new-window --layout <nome>` apre una finestra su un layout, e `open-layout <nome>` aggiunge le sue schede a una finestra aperta. Vengono mostrati gli identificatori di tutte le schede e i riquadri aperti. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Leggi un riquadro da uno script: `graphene ctl get-text` mostra il suo schermo, tutta la sua cronologia (`--history`) o un blocco di comando con il suo output e il codice di uscita (`--block 1` per l'ultimo), con i colori aggiungendo `--ansi`, o in JSON con `--json`. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Mostra o nascondi il quick terminal da uno script: `graphene ctl show --match kind:quick` lo fa apparire, avviandolo se serve, e `graphene ctl hide --match kind:quick` lo nasconde, qualunque sia il suo stato. ([#526](https://github.com/marmotz/graphene-term/pull/526))

### Modifiche

- I link `file:` a un file si aprono ora come i percorsi di file: nel tuo editor per un file di testo, o secondo la tua regola per l'estensione. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Il campo del motivo nell'editor dei trigger occupa tutta la larghezza e va a capo su più righe. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- La barra laterale della scheda delle impostazioni è più larga. ([#518](https://github.com/marmotz/graphene-term/pull/518))

### Correzioni

- Fai clic nel campo della palette dei comandi, della finestra del nome, della barra di ricerca o in un valore di uno snippet per posizionarvi il cursore. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- Nella tavolozza dei comandi e nella casella che dà un nome a una scheda, a un segnalibro o a una disposizione, sposta il cursore, seleziona, copia, taglia e incolla per correggere il testo digitato. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- Nella barra di ricerca, seleziona parte del testo, spostati per parole, copia e taglia per correggere la ricerca digitata. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- Nei valori di uno snippet, seleziona parte del testo, spostati per parole, copia, taglia e incolla. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- All'inizio di un lungo output, lo scorrimento continua verso i comandi precedenti. ([#517](https://github.com/marmotz/graphene-term/pull/517))
- La ricerca nella cronologia di un'espressione regolare che inizia con ^ ora trova tutte le righe, non solo le prime. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- La notifica di un trigger non viene più sostituita da quella del comando terminato. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- L'esportazione dei blocchi di comando come testo ANSI mantiene le sottolineature doppie, ondulate, punteggiate e tratteggiate invece di renderle semplici. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Uscire dal quick terminal mentre è visibile non lo fa più scorrere di nuovo sullo schermo prima di chiedere la conferma. ([#526](https://github.com/marmotz/graphene-term/pull/526))

## 0.8.0 - 2026-12-14

### Novità

- I blocchi di comando e l'editor di input ora funzionano nelle sessioni SSH, senza installare nulla sull'host remoto. La modalità e le eccezioni per host si impostano nella sezione SSH delle impostazioni. ([#501](https://github.com/marmotz/graphene-term/pull/501))
- Una sezione Layout nelle impostazioni crea, rinomina e modifica i layout su un'anteprima in scala, o salva la finestra aperta come layout. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Modifica i profili e le loro regole di cambio automatico nelle impostazioni: crea, duplica, rinomina ed elimina profili, imposta comando, cartella, variabili, tema, carattere e colori, e ordina le regole. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Layout: descrivi schede, divisioni e ciò che avvia ogni riquadro in un file della cartella `layouts`, da aprire in nuove schede o da catturare dalla finestra. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Apri un layout all'avvio con `graphene --layout <nome>`, o scegli cosa apre un avvio: un layout predefinito, un elenco che chiede, l'ultima sessione o una finestra vuota. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Apri un layout o un riquadro di un profilo dal menu accanto al + della barra delle schede, dalla tavolozza dei comandi o con una tua scorciatoia. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- I profili possono definire un tema e colori propri: i loro riquadri li adottano, per esempio uno sfondo rosso per la produzione. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Profili: definisci un comando, una cartella e variabili d'ambiente in un file della cartella `profiles`, e scegli nelle impostazioni quello dei nuovi riquadri. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- I profili possono definire un carattere e una dimensione propri: i loro riquadri li usano, e lo zoom di un riquadro si applica sopra. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Le regole possono cambiare da sole i colori e il carattere di un riquadro secondo l'utente, l'host ssh, la cartella o il comando in esecuzione: per esempio uno sfondo rosso finché si è root. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Esporta i blocchi di comando selezionati, o l'ultimo, come Markdown, HTML a colori, testo ANSI o immagine PNG, da una finestra con anteprima (Ctrl+Shift+Alt+S o il menu del clic destro). ([#504](https://github.com/marmotz/graphene-term/pull/504))
- Salva in un file i blocchi di comando esportati dalla finestra di esportazione. ([#504](https://github.com/marmotz/graphene-term/pull/504))
- Seleziona più blocchi di comando con Shift o Ctrl + clic sulle barre di stato, poi copiali o comprimili insieme. ([#504](https://github.com/marmotz/graphene-term/pull/504))

### Modifiche

- Più avvisi possono comparire insieme, impilati in cima alla finestra: un errore di configurazione non nasconde più l'avviso di riavvio o di aggiornamento. ([#499](https://github.com/marmotz/graphene-term/pull/499))
- L'impostazione `window.startup` sostituisce `window.restore_session`; una configurazione esistente viene aggiornata all'avvio. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- La palette dei comandi e il popup degli snippet hanno margini più ampi, e gli effetti visivi non deformano più il popup degli snippet. ([#504](https://github.com/marmotz/graphene-term/pull/504))

### Correzioni

- Corregge alcune etichette dei gruppi delle impostazioni in inglese britannico. ([#503](https://github.com/marmotz/graphene-term/pull/503))
- I file di configurazione che sono collegamenti simbolici, per esempio a un repository di dotfiles, restano collegamenti quando Graphene li salva, e vengono ricaricati quando cambia la loro destinazione. ([#505](https://github.com/marmotz/graphene-term/pull/505))

## 0.7.0 - 2026-12-11

### Novità

- Dopo un aggiornamento, il pannello di aiuto si apre sul **Registro delle versioni**, che elenca cosa è cambiato dall'ultima versione avviata: prima le novità, le modifiche incompatibili su un banner evidenziato, ogni gruppo con la propria icona, e un link a tutta la cronologia. La pagina è anche nel menu delle pagine del pannello di aiuto. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Nuova impostazione **Mostra le novità dopo un aggiornamento** (`updates.whats_new`, attiva per impostazione predefinita): disattivatela perché Graphene non apra più l'elenco delle modifiche al primo avvio di una versione più recente. Non usa la rete, anche con il controllo degli aggiornamenti disattivato. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Riapri in qualsiasi momento il registro delle versioni completo: l'azione **Registro delle versioni** della tavolozza dei comandi (senza scorciatoia predefinita), il menu delle pagine del pannello di aiuto o un pulsante sotto le impostazioni **Aggiornamenti**. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Riavvia Graphene su richiesta senza fermare i tuoi programmi: esegui `graphene --restart` da qualsiasi terminale, oppure la nuova azione «Restart Graphene» della palette dei comandi. Le finestre collegate si riaprono con le loro schede, i loro pannelli e i programmi in esecuzione. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Crea e modifica i tuoi snippet nella nuova sezione Snippet della scheda delle impostazioni: aggiungi cartelle di snippet, crea cartelle, file e snippet, e compila un modulo con il comando, i suoi parametri e i suoi dettagli. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Inserisci comandi salvati, gli snippet, dalla tavolozza dei comandi: Ctrl+Shift+S elenca gli snippet della cartella corrente e Invio ne mette uno al prompt. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Gli snippet con parametri {{nome}} aprono un popup prima di essere inseriti: compila ogni valore (che parte dal valore predefinito) nel comando stesso e premi Invio. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Scegli gli effetti del cursore e della finestra nelle impostazioni, nella nuova sezione Effetti ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Date alla finestra l'aspetto di un vecchio schermo CRT, o applicatele il vostro shader WGSL: impostate window nella sezione [effects]. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Due effetti del cursore, disattivati per impostazione predefinita (cursor nella sezione [effects]): glide lo fa scivolare al nuovo posto, fade ne addolcisce il lampeggio. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Scrivi il tuo effetto del cursore come shader WGSL: indica il percorso nella sezione [effects] e viene ricaricato quando lo salvi. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- La tavolozza dei comandi ha una voce «Inserisci uno snippet» che apre l'elenco dei tuoi snippet. ([#498](https://github.com/marmotz/graphene-term/pull/498))

### Modifiche

- Nelle impostazioni, ogni sezione dell'elenco ha un'icona e l'elenco risalta su uno sfondo proprio. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- L'effetto del cursore si sceglie anche nella sezione Cursore delle impostazioni, l'effetto finestra e la sua area nella sezione Finestra. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- Le scorciatoie da tastiera ora fanno parte della sezione **Tastiera** delle impostazioni, sotto le impostazioni della tastiera. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- Le impostazioni di ogni sezione sono raccolte in riquadri, con titolo in Finestra, Notifiche e Quick terminal, e spiegazioni più brevi. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- La sezione Snippets della scheda delle impostazioni mostra categorie invece dei file: scegli una posizione, cerca, organizza gli snippet in categorie e sottocategorie, spostali e chiudi i campi facoltativi nelle Opzioni avanzate. ([#496](https://github.com/marmotz/graphene-term/pull/496))
- I parametri di uno snippet si compilano ora nel comando stesso, in un unico popup che mostra i valori a colori, il parametro attivo e il suo aiuto. ([#498](https://github.com/marmotz/graphene-term/pull/498))
- Il popup degli snippet riceve gli effetti visivi del terminale: l'effetto finestra lo copre e l'effetto cursore segue il suo cursore di testo. ([#498](https://github.com/marmotz/graphene-term/pull/498))

### Correzioni

- Dopo un riavvio (aggiornamento, arresto anomalo) o il recupero di una finestra scollegata, il contenuto del terminale torna com'era, compreso ciò che i programmi ridisegnano sul posto (barre di avanzamento, riquadri di download). ([#477](https://github.com/marmotz/graphene-term/pull/477))
- La scheda delle impostazioni conserva la posizione: tornandoci ritrovi la stessa sezione, lo scorrimento, il filtro delle scorciatoie, i gruppi espansi e le cartelle di snippet chiuse. ([#493](https://github.com/marmotz/graphene-term/pull/493))
- Ctrl+A al prompt ora seleziona solo il comando digitato, senza il testo del prompt davanti. ([#495](https://github.com/marmotz/graphene-term/pull/495))
- In fish, copiare un comando su più righe non include più gli spazi che fish disegna davanti alle righe successive. ([#495](https://github.com/marmotz/graphene-term/pull/495))

## 0.6.1 - 2026-12-07

### Correzioni

- Dopo un orologio di sistema errato, Graphene controlla di nuovo gli aggiornamenti al prossimo avvio, invece di restare muto finché la data registrata non è passata. ([#456](https://github.com/marmotz/graphene-term/pull/456))
- Sicurezza: un programma che condivide l'account utente non può più far andare in crash Graphene con un messaggio JSON costruito ad arte sul socket di multiplexing, che aggirava il limite di annidamento del parser fino a far traboccare lo stack. Il parser JSON passa a serde_json 1.0.157, chiudendo gli avvisi RUSTSEC-2026-0649 e RUSTSEC-2026-0650. ([#458](https://github.com/marmotz/graphene-term/pull/458))

## 0.6.0 - 2026-12-06

### Novità

- Chiudete il terminale rapido con `graphene --quick-quit`, oppure con **Quit the quick terminal** nella sua palette dei comandi e nel suo menu contestuale. Chiede una conferma quando un programma è ancora in esecuzione. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Riavviate Graphene dalla finestra quando è installata una versione più recente: un banner lo propone in ogni finestra e nel terminale rapido, e le schede tornano nella nuova versione con i loro programmi ancora in esecuzione. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Gli utenti di Arch Linux possono installare Graphene dall'AUR con `paru -S graphene-term-bin` (o `yay`) e ricevere le nuove versioni con gli aggiornamenti di sistema. ([#450](https://github.com/marmotz/graphene-term/pull/450))
- L'elenco delle scorciatoie delle impostazioni è raggruppato per categoria (schede, pannelli, appunti, blocchi, scorrimento e ricerca, carattere, applicazione): ogni gruppo si comprime o si espande dalla sua intestazione, che mostra il numero di azioni, "Espandi tutto" e "Comprimi tutto" sono accanto al filtro, e un filtro espande i gruppi in cui trova azioni. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- Al primo avvio, il pannello della guida si apre su una breve pagina di benvenuto con le funzioni principali e le relative scorciatoie. Riapritela con Pagina di benvenuto nella palette dei comandi, oppure disattivatela con la nuova sezione Guida delle impostazioni (help.tips). ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Ogni impostazione della scheda delle impostazioni ora dice cosa fa e indica il suo valore predefinito, con un link Scopri di più che apre il pannello della guida su quell'impostazione. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Ogni tanto, un breve suggerimento compare in basso a destra nella finestra quando una funzione diventa utile, ad esempio dopo la prima divisione, un comando lungo o un lungo scorrimento verso l'alto: cosa fa, le sue scorciatoie e un link alla sua guida. Ogni suggerimento compare una sola volta; disattivateli con help.tips = false. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Premete Ctrl+Maiusc+? per aprire nel pannello della guida un promemoria di tutte le scorciatoie da tastiera, con le vostre modifiche, raggruppate e filtrabili, e un pulsante Modifica che apre le impostazioni delle scorciatoie. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Leggete la guida dell'utente senza lasciare Graphene: Ctrl+Maiusc+F1, o Guida nella palette dei comandi, la apre in un pannello ridimensionabile a destra della finestra, sull'ultima pagina letta. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Cercate nel pannello della guida: il campo sotto i suoi pulsanti trova un testo in tutte le pagine della guida, senza distinguere maiuscole e accenti, e apre la sezione scelta con le corrispondenze evidenziate. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- La palette dei comandi ora indica cosa fa l'azione selezionata sotto il suo nome, e F1 apre la sua sezione della guida dell'utente nel pannello della guida. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Il pannello della guida è più facile da leggere, con titoli, codice, tabelle e link più chiari, e un pulsante nella sua intestazione lo alterna tra un tema chiaro e uno scuro. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- La guida dell'utente è ora disponibile in spagnolo, tedesco e italiano, nel pannello della guida e online, tradotta da un'IA e non ancora rivista. ([#454](https://github.com/marmotz/graphene-term/pull/454))

### Modifiche

- Dopo un aggiornamento, ogni finestra aperta e il terminale rapido tornano nella nuova versione con le loro schede e i programmi in esecuzione, non appena uno di essi si riavvia o si apre una finestra della nuova versione. Non perdono più i loro pannelli. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- L'archivio Linux di una versione ora si chiama `graphene-v<version>-x86_64-linux-gnu.tar.gz`, senza `unknown`. ([#453](https://github.com/marmotz/graphene-term/pull/453))

### Correzioni

- Su Linux, un Graphene che era in esecuzione quando un aggiornamento ha sostituito il suo eseguibile può di nuovo aprire nuove finestre e avviare il terminale rapido. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- L'apertura di una finestra non prende più le schede di un terminale rapido in esecuzione, e una finestra tenuta in background che era già stata ripresa non apre più una finestra vuota al suo posto. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Sopra la scheda delle impostazioni, il puntatore assume subito la forma di ciò che si trova sotto (freccia, mano, cursore di testo in un campo), invece di tenere nascosto dietro il cursore di testo del terminale finché la finestra non perde il focus. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- La scheda delle impostazioni mostra il puntatore a freccia sui suoi titoli e sulle sue etichette, invece del cursore di testo; il loro testo può comunque essere selezionato. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- Ctrl+Maiusc+Q (Esci) ora funziona mentre è mostrata la scheda delle impostazioni. ([#451](https://github.com/marmotz/graphene-term/pull/451))
- I testi dell'interfaccia non perdono più le lettere unite dal carattere, come la i di "fi" nel titolo di una scheda o in un menu. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- I pulsanti del banner funzionano mentre è mostrata la scheda delle impostazioni. ([#454](https://github.com/marmotz/graphene-term/pull/454))

## 0.5.1 - 2026-12-04

### Modifiche

- Quando Graphene rifiuta la sua cartella di esecuzione (un collegamento simbolico, un elemento che non è una cartella o una cartella di un altro utente), il banner delle finestre che eseguono da sole i loro programmi indica la cartella e il motivo. Un banner troppo lungo per la finestra viene ora tagliato con i puntini di sospensione, così i suoi pulsanti restano raggiungibili. ([#323](https://github.com/marmotz/graphene-term/pull/323))

### Correzioni

- Immagini Kitty: quando il file o la memoria condivisa di un'immagine non può essere usato, i programmi ricevono sempre lo stesso errore, come richiede il protocollo, quindi non descrive più i file locali. Un percorso sostituito da un collegamento simbolico durante il caricamento dell'immagine viene rifiutato. ([#319](https://github.com/marmotz/graphene-term/pull/319))
- La cartella dei socket e degli script di integrazione della shell viene ora rifiutata quando è un collegamento simbolico o appartiene a un altro utente, e una cartella vostra troppo aperta viene chiusa agli altri utenti invece di disattivare l'integrazione della shell. ([#323](https://github.com/marmotz/graphene-term/pull/323))
- Una finestra che invia molto tutto insieme, come un grande incolla, non trattiene più le altre finestre e i loro programmi. ([#324](https://github.com/marmotz/graphene-term/pull/324))
- Riprendere una finestra staccata con un lungo output non lascia più Graphene a trattenere la memoria usata per trasferirlo. ([#324](https://github.com/marmotz/graphene-term/pull/324))
- Limite alle notifiche inviate al desktop: un programma che entra in un ciclo di notifiche o di campanello non lo inonda più. Ogni pannello può inviare 5 notifiche di fila, poi una al secondo, e l'ultima non va mai persa finché il pannello resta aperto e non visto. Il contatore sull'icona della finestra e le richieste di attenzione seguono lo stesso limite. Modificatelo nella sezione Notifiche della scheda delle impostazioni, o con `burst_count` e `per_second` in `[notifications.rate_limit]`; `per_second = 0` lo disattiva. ([#325](https://github.com/marmotz/graphene-term/pull/325))
- I guasti che non lasciavano traccia sono ora scritti nel registro: un cambio di tema rifiutato o un terminale che non può essere risvegliato come avvisi, e quelli secondari (una cartella dei temi illeggibile, un file temporaneo che non può essere rimosso, il server in background che non risponde) al livello debug. ([#329](https://github.com/marmotz/graphene-term/pull/329))
- Quando un programma non può scrivere negli appunti (OSC 52), o quando gli appunti non possono essere letti per un incolla, Graphene ora scrive un avviso nel suo registro invece di fallire in silenzio. ([#329](https://github.com/marmotz/graphene-term/pull/329))
- Una versione compilata dai sorgenti non condivide più il suo processo in background con una versione installata: i suoi programmi continuano a funzionare quando la sua finestra si chiude, invece che il banner dica che si fermeranno. ([#330](https://github.com/marmotz/graphene-term/pull/330))

## 0.5.0 - 2026-11-28

### Novità

- **mux:** server di multiplexing, finestre staccate e riattacco ([#286](https://github.com/marmotz/graphene-term/pull/286))
- **keyboard:** protocollo tastiera kitty e modifyOtherKeys ([#285](https://github.com/marmotz/graphene-term/pull/285))
- **input:** supporto dei metodi di input (IME) ([#284](https://github.com/marmotz/graphene-term/pull/284))
- **i18n:** file Fluent, varianti regionali e formati, spagnolo, tedesco e italiano ([#283](https://github.com/marmotz/graphene-term/pull/283))
- **quick-terminal:** aggiunto un interruttore per abilitare il terminale rapido ([#282](https://github.com/marmotz/graphene-term/pull/282))
- **search:** ricerca nella cronologia del pannello ([#278](https://github.com/marmotz/graphene-term/pull/278))
- **settings:** pulsante "+" in linea per aggiungere una scorciatoia ([#274](https://github.com/marmotz/graphene-term/pull/274))
- **cli:** mantiene aperta la finestra dopo il programma con -E ([#272](https://github.com/marmotz/graphene-term/pull/272))
- **pane-font-size:** dimensione del carattere per pannello ([#271](https://github.com/marmotz/graphene-term/pull/271))
- **quick-terminal:** ripristina il terminale rapido con la sessione ([#270](https://github.com/marmotz/graphene-term/pull/270))

### Modifiche

- **input:** collega la ricerca nella cronologia dalla sezione dei metodi di input ([#287](https://github.com/marmotz/graphene-term/pull/287))
- **agents:** richiede di aggiornare la documentazione e i README a ogni modifica ([3246bcd](https://github.com/marmotz/graphene-term/commit/3246bcdad6d477e96fcfdfb16980de2c7a68abdc))

### Correzioni

- **blocks:** la navigazione tra i blocchi seleziona il blocco corrente ([#281](https://github.com/marmotz/graphene-term/pull/281))
- **quick-terminal:** non va più in crash dopo un cambio di dimensione nelle impostazioni ([#269](https://github.com/marmotz/graphene-term/pull/269))

## 0.4.0 - 2026-11-26

### Novità

- **blocks:** schede dei blocchi traslucide ([#253](https://github.com/marmotz/graphene-term/pull/253))
- **quick-terminal-autostart:** avvia il terminale rapido con la sessione ([#254](https://github.com/marmotz/graphene-term/pull/254))
- **session-restore:** ripristina la sessione all'avvio ([#241](https://github.com/marmotz/graphene-term/pull/241))
- **settings:** mostra le impostazioni in una scheda della finestra ([#264](https://github.com/marmotz/graphene-term/pull/264))

### Correzioni

- **cli:** mostra la guida con --help e rifiuta gli argomenti sconosciuti ([#265](https://github.com/marmotz/graphene-term/pull/265))
- **quick-terminal:** mantiene il terminale rapido a tutta altezza accanto ai pannelli del desktop ([#262](https://github.com/marmotz/graphene-term/pull/262))
- **settings:** sceglie lo schermo del terminale rapido da un elenco ([#242](https://github.com/marmotz/graphene-term/pull/242))

## 0.3.0 - 2026-11-22

### Novità

- **quick-terminal:** terminale rapido a discesa ([#240](https://github.com/marmotz/graphene-term/pull/240))
- **progress:** indicatore di avanzamento OSC 9;4 ([#239](https://github.com/marmotz/graphene-term/pull/239))
- **font:** legature e funzioni OpenType ([#238](https://github.com/marmotz/graphene-term/pull/238))
- **notifications:** notifiche del desktop e contatori dei non visti ([#237](https://github.com/marmotz/graphene-term/pull/237))
- **settings:** ricerca nell'elenco delle scorciatoie per nome o per scorciatoia ([#235](https://github.com/marmotz/graphene-term/pull/235))

## 0.2.1 - 2026-11-21

### Modifiche

- rendering e avvio più veloci, suddivisione dei moduli grandi ([#168](https://github.com/marmotz/graphene-term/pull/168))

## 0.2.0 - 2026-11-20

### Novità

- editor di temi personalizzati ([#167](https://github.com/marmotz/graphene-term/pull/167))
- trasmissione ai pannelli (Ctrl+Maiusc+B) ([#158](https://github.com/marmotz/graphene-term/pull/158))
- file keybindings.toml dedicato ([#157](https://github.com/marmotz/graphene-term/pull/157))

### Modifiche

- documentazione pubblica e confronto dei terminali ([#151](https://github.com/marmotz/graphene-term/pull/151))

### Correzioni

- **update:** smette di notificare alle build di sviluppo la loro stessa versione pubblicata ([bb8bdaa](https://github.com/marmotz/graphene-term/commit/bb8bdaa7fb61ebc45f67923af69358876255a211))

## 0.1.3 - 2026-11-18

### Novità

- riorganizzare i pannelli con il mouse ([#138](https://github.com/marmotz/graphene-term/pull/138))

## 0.1.2 - 2026-11-18

### Novità

- chevron di compressione animato dentro la scheda ([#131](https://github.com/marmotz/graphene-term/pull/131))

### Modifiche

- test di iniezione nella shell indipendenti dalla piattaforma ([#123](https://github.com/marmotz/graphene-term/pull/123))

### Correzioni

- le righe di comando abbandonate e vuote hanno un proprio blocco ([#132](https://github.com/marmotz/graphene-term/pull/132))
- ridimensiona i pannelli di bordo dal divisore opposto ([#122](https://github.com/marmotz/graphene-term/pull/122))
- **macos:** migliora il pacchetto dell'applicazione e l'avvio della shell ([706d569](https://github.com/marmotz/graphene-term/commit/706d569da57474b3c09c9ffcd303d39c450c6a1e))

## 0.1.1 - 2026-11-16

### Correzioni

- **release:** compila i pacchetti Linux su ubuntu-24.04 ([#121](https://github.com/marmotz/graphene-term/pull/121))
- **arch:** accetta i checksum delle release con percorsi ([#120](https://github.com/marmotz/graphene-term/pull/120))

## 0.1.0 - 2026-11-15

### Novità

- **release:** aggiunge le build macOS e le note di rilascio per categoria ([1eadb44](https://github.com/marmotz/graphene-term/commit/1eadb44782498233919d775dac61af8d2f1966e9))
- aggiunge menu contestuali per pannelli e schede ([#111](https://github.com/marmotz/graphene-term/pull/111))
- **settings:** chiude la finestra delle impostazioni con Esc ([#110](https://github.com/marmotz/graphene-term/pull/110))
- **palette:** elenca solo i comandi consentiti dal contesto corrente ([#108](https://github.com/marmotz/graphene-term/pull/108))
- **settings:** aggiunge una finestra di impostazioni modificabile ([#106](https://github.com/marmotz/graphene-term/pull/106))
- impostazioni di configurazione, ricaricamento a caldo e aspetto del sistema ([#91](https://github.com/marmotz/graphene-term/pull/91))
- immagini in linea e link cliccabili ([#84](https://github.com/marmotz/graphene-term/pull/84))
- schede, pannelli divisi e palette dei comandi ([#83](https://github.com/marmotz/graphene-term/pull/83))
- editor di input ricco al prompt ([#82](https://github.com/marmotz/graphene-term/pull/82))
- **blocks:** blocchi di comando, un terminale per blocco ([#81](https://github.com/marmotz/graphene-term/pull/81))
- segnalazione degli eventi del mouse ([#61](https://github.com/marmotz/graphene-term/pull/61))
- banner di notifica degli aggiornamenti ([#60](https://github.com/marmotz/graphene-term/pull/60))
- **selection:** cancella la selezione solo quando il suo testo cambia davvero ([4f78a86](https://github.com/marmotz/graphene-term/commit/4f78a8638043f0c839bd13cac6559a01733e46b9))
- **selection:** scorrimento automatico durante il trascinamento oltre i bordi della griglia ([2797e76](https://github.com/marmotz/graphene-term/commit/2797e76c84b9121f81f99909db54f62f75cc3b67))
- **selection:** aggiunge la selezione con il mouse, la copia e l'incolla della selezione primaria ([c8b4b83](https://github.com/marmotz/graphene-term/commit/c8b4b8397b0a2bd7d3275bdf37e1c0b76a9cdee2))
- **selection:** evidenzia le celle selezionate nel frame ([56bed15](https://github.com/marmotz/graphene-term/commit/56bed1553f8df1037ae2a52c12825575af56dc5c))
- **selection:** aggiunge gli aiuti di selezione e la geometria da pixel a cella ([99296e1](https://github.com/marmotz/graphene-term/commit/99296e10106250b6ac5143e2d115c018b2aeae1a))
- emulatore di terminale GPU iniziale ([20b0585](https://github.com/marmotz/graphene-term/commit/20b0585f3ad1c4b6ca0bd9ab25827d9654a43d94))
