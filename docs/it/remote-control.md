[English](../en/remote-control.md) · [Français](../fr/remote-control.md) · [Español](../es/remote-control.md) · [Deutsch](../de/remote-control.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Controllo remoto

Il comando `graphene ctl` parla con il Graphene in esecuzione da una shell o da uno script.
Elenca le finestre, le schede e i riquadri, li apre, li chiude, dà loro il focus, vi scrive,
ne legge il testo e segnala ciò che vi accade.

`graphene ctl --help` elenca le azioni, e `graphene ctl <azione> --help` le opzioni di una
di esse.

## Elencare finestre, schede e riquadri

```bash
graphene ctl list
```

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  build  [focused]
├─ tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  build  [active]
│  ├─ pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  build  cwd:/home/ada/app  cmd:cargo build  [active]
│  └─ pane 0197a3c4-08d7-7e42-b6c1-5a4b3c2d1e0f  ~/app  cwd:/home/ada/app
└─ tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60  ~
   └─ pane 0197a3c5-91a9-7d14-8e9f-7c6b5a493827  ~  cwd:/home/ada  [active]
```

Ogni riga dà un identificatore, un titolo e, per un riquadro, la sua directory (`cwd:`) e il
comando in esecuzione al suo interno (`cmd:`). Senza
l'[integrazione con la shell](command-blocks.md#integrazione-con-la-shell), il comando è solo il nome del
programma. Le indicazioni tra parentesi quadre segnalano ciò che è particolare:

| Indicazione               | Significato                                                          |
|---------------------------|----------------------------------------------------------------------|
| `focused`                 | La finestra ha il focus della tastiera                               |
| `active`                  | La scheda mostrata dalla finestra, il riquadro con il focus nella sua scheda |
| `quick terminal`          | La finestra è il [quick terminal](quick-terminal.md)                 |
| `hidden`                  | Il quick terminal è in esecuzione, ma non è sullo schermo            |
| `detached`                | La finestra è chiusa, i suoi programmi conservati in background      |
| `not responding`          | La finestra non ha risposto entro 2 secondi: le sue schede non sono elencate |
| `too old to be controlled` | La finestra ha una versione senza controllo remoto: le sue schede non sono elencate |

Un identificatore resta lo stesso finché esiste la sua finestra, scheda o riquadro, anche
quando la finestra viene chiusa conservando i suoi programmi e poi ripresa. I programmi di un
riquadro trovano il suo identificatore nella variabile `GRAPHENE_PANE_ID`.

## Scegliere una destinazione

| Opzione           | Destinazione                                                            |
|-------------------|-------------------------------------------------------------------------|
| `--window <id>`   | La finestra con questo identificatore                                   |
| `--tab <id>`      | La scheda con questo identificatore                                     |
| `--pane <id>`     | Il riquadro con questo identificatore                                   |
| `--match <filtro>` | I riquadri che corrispondono; ripetila per aggiungere condizioni, tutte da soddisfare |

| Filtro          | Corrisponde a                                                             |
|-----------------|---------------------------------------------------------------------------|
| `title:<testo>` | Un titolo del riquadro o della sua scheda che contiene il testo           |
| `cwd:<testo>`   | Una directory che contiene il testo; una `~` iniziale è la tua cartella personale |
| `cmd:<testo>`   | Un comando in esecuzione che contiene il testo                            |
| `kind:<tipo>`   | `quick` per il quick terminal, `normal` per le altre finestre             |

```bash
graphene ctl list --match cwd:~/app
graphene ctl list --match title:build --match cmd:cargo
graphene ctl list --match kind:quick
graphene ctl list --pane "$GRAPHENE_PANE_ID"
```

Il testo è cercato così com'è, distinguendo maiuscole e minuscole. Quando nulla corrisponde,
il comando mostra un errore e termina con il codice 1.

`list` mostra tutto ciò che corrisponde, e tutto senza destinazione. Le azioni seguenti
accettano una sola destinazione, tranne `new-window` e `watch`, che non ne accettano:

- Senza destinazione, si applicano al riquadro in cui gira il comando o, fuori da Graphene,
  al riquadro attivo dell'ultima finestra che ha avuto il focus. Un
  [quick terminal](quick-terminal.md) nascosto viene dopo le finestre sullo schermo.
- Una finestra indica la sua scheda attiva, e una scheda il suo riquadro attivo.
- Quando `--match` trova più destinazioni, non viene fatto nulla: l'errore le elenca con i
  loro identificatori.

## Aprire finestre, schede e riquadri

```bash
graphene ctl new-window --cwd ~/app
graphene ctl new-tab --title logs --cwd /var/log -- tail -f syslog
graphene ctl split --direction down --ratio 0.3
graphene ctl new-tab --profile prod
graphene ctl open-layout dev
```

`new-window` apre una finestra, `new-tab` una scheda nella finestra di destinazione, e
`split` taglia in due il riquadro di destinazione. Il nuovo riquadro prende il
[profilo predefinito](profiles-and-layouts.md#profilo-predefinito), o quello di `--profile`.
Esegue il programma scritto dopo `--`, altrimenti quello del suo profilo o la tua shell, e
prende il focus. `open-layout` apre le schede di un
[layout](profiles-and-layouts.md#file-dei-layout) dopo quelle della finestra di destinazione.

`new-window` avvia Graphene quando non è in esecuzione. Anche `new-tab` e `open-layout`
senza destinazione, che aprono una finestra quando nessuna è sullo schermo, anche con un
quick terminal nascosto. La finestra si apre accanto a quelle staccate, senza riprenderle, e
resta fuori dalla [sessione salvata](configuration.md#window).

| Opzione              | Azione             | Effetto                                                                           |
|----------------------|--------------------|-----------------------------------------------------------------------------------|
| `--cwd <cartella>`   | `new-window`, `new-tab`, `split` | Parte in questa cartella, invece che in quella del profilo, altrimenti del riquadro attivo o, per `new-window`, del comando |
| `--title <testo>`    | `new-window`, `new-tab` | Dà un nome alla scheda                                                       |
| `--profile <nome>`   | `new-window`, `new-tab`, `split` | Usa questo [profilo](profiles-and-layouts.md); `--cwd` e il programma dopo `--` prevalgono sui suoi |
| `--layout <nome>`    | `new-window`       | Apre le schede di questo layout. Solo `--cwd` lo accompagna, per i riquadri a cui il layout non dà una cartella |
| `--direction <lato>` | `split`            | Mette il nuovo riquadro a destra (`right`, predefinito) o sotto (`down`)          |
| `--ratio <numero>`   | `split`            | Dà al nuovo riquadro questa parte di quello diviso, tra 0 e 1 (`0.5` predefinito) |

Mostrano gli identificatori della finestra, della scheda e del nuovo riquadro:

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04
tab 0197a3c8-22b1-7c40-a5d6-4e3f2a1b0c9d
pane 0197a3c8-22b0-7f12-91c3-8d7e6f5a4b3c
```

Un layout mostra gli identificatori di tutte le schede che ha aperto, ciascuna seguita dai
suoi riquadri.

Un profilo o un layout che non esiste, o un file di layout che non dà nulla da aprire, è un
errore: non si apre nulla. Con un errore minore nel file, il resto si apre e il banner della
finestra dice cosa non va.

## Dare il focus e chiudere

```bash
graphene ctl focus --match title:logs
graphene ctl close --tab 0197a3c8-22b1-7c40-a5d6-4e3f2a1b0c9d
```

Entrambe si applicano alla finestra di `--window` (o di `--match kind:`), alla scheda di
`--tab`, altrimenti a un riquadro.

- `focus` mostra la destinazione e porta la sua finestra in primo piano. Con Wayland, il
  desktop può lasciare la finestra dietro le altre: il comando lo dice.
- `close` non chiede mai conferma, nemmeno con un programma in esecuzione. Una finestra
  segue [`on_close`](tabs-and-panes.md#chiusura-e-conferma): i suoi programmi continuano in
  background con `keep`, e si fermano con `stop` come con `ask`.

## Scrivere in un riquadro

```bash
graphene ctl send-text --match cwd:~/app $'cargo test\n'
graphene ctl send-text --stdin --pane "$pane" < commands.txt
graphene ctl send-key --match title:build ctrl+c up enter
```

`send-text` digita il testo così com'è, o quello del suo standard input con `--stdin` (1 MiB
al massimo). Un a capo preme `Invio`: senza, la shell aspetta con il testo al suo prompt.
`send-key` preme i tasti uno dopo l'altro, scritti come nelle
[scorciatoie da tastiera](keybindings.md). Scrivi `--` prima di un testo che inizia con un
trattino.

Solo il riquadro di destinazione li riceve, anche quando l'input va a più riquadri.

## Leggere un riquadro

```bash
graphene ctl get-text --match title:build
graphene ctl get-text --pane "$pane" --history > history.txt
graphene ctl get-text --pane "$pane" --block 1 --ansi
```

`get-text` mostra il testo del riquadro di destinazione:

| Opzione            | Testo                                                                           |
|--------------------|---------------------------------------------------------------------------------|
| `--screen`         | Le ultime righe, tante quante ne ha lo schermo, dall'ultima cancellazione (predefinito) |
| `--history`        | Tutto ciò che il riquadro conserva, [blocchi compressi](command-blocks.md) inclusi |
| `--block <numero>` | Un blocco di comando terminato: `1` è l'ultimo, `2` quello prima                 |
| `--ansi`           | Conserva colori e attributi, come sequenze ANSI; si combina con le altre opzioni |

- Le righe tagliate dalla larghezza del riquadro vengono riunite, e gli spazi alla loro fine
  tolti, come quando le copi.
- Le righe non dipendono da ciò che hai fatto scorrere o compresso nella finestra. Un
  programma a schermo intero, come un editor, dà il proprio schermo.
- Un blocco è il suo comando, il suo output, poi com'è terminato. Il comando in esecuzione
  non conta: il suo output è nello schermo e nella cronologia. L'output è quello che
  copieresti, senza il rientro comune a tutte le sue righe; `--ansi` lo conserva.

```text
cargo test
error: could not compile `app`
[exit code 101]
```

I blocchi richiedono l'[integrazione con la shell](command-blocks.md#integrazione-con-la-shell).

## Agire su una finestra staccata

Anche una finestra chiusa conservando i suoi programmi in background risponde, senza aprirsi:

```bash
graphene ctl get-text --match title:build
graphene ctl show --match title:build
```

- `send-text`, `send-key` e `get-text` funzionano come in una finestra aperta.
- `close` ferma i programmi del riquadro, della scheda o della finestra, qualunque sia il
  valore di `on_close`.
- `show` riapre la finestra, con i suoi programmi ancora in esecuzione. Una finestra già
  aperta resta com'è.
- `new-tab`, `open-layout`, `split` e `focus` vengono rifiutati: riapri prima la finestra con `show`.

`get-text` e `send-key` percorrono tutto l'output conservato del riquadro: dopo un output
molto lungo, possono richiedere qualche secondo. Vengono abbandonati con un errore dopo 10
secondi.

## Mostrare e nascondere il quick terminal

```bash
graphene ctl show --match kind:quick
graphene ctl hide --match kind:quick
```

Il [quick terminal](quick-terminal.md) risponde come ogni altra finestra, con `kind:quick`
per indicarlo. Due azioni lo mostrano e lo nascondono:

- `show` lo fa scorrere sullo schermo e gli dà il focus. Quando non è in esecuzione, `show`
  lo avvia, e Graphene con lui. Deve essere
  [attivato](quick-terminal.md#attivare-il-quick-terminal).
- `hide` lo fa scorrere fuori dallo schermo; i suoi programmi continuano. L'azione fallisce
  quando il quick terminal non è in esecuzione, e su ogni altra finestra.

A differenza di `graphene --quick-toggle`, si possono ripetere: `show` non nasconde mai un
quick terminal visibile, e `hide` non lo mostra mai. Finché è nascosto, le altre azioni vi
agiscono senza mostrarlo, tranne `focus`.

## Seguire ciò che accade

```bash
graphene ctl watch
graphene ctl watch --event command-finished --event pane-exited
```

`watch` mostra una riga per ogni evento, appena arriva, finché non premi `Ctrl+C`. `--event`
conserva solo gli eventi di un tipo; ripetilo per conservarne diversi.

```text
tab-opened  window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60
command-finished  window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  [exit code 101]  4.2s  cargo test
```

| Evento                       | Quando                                                                                                                      | Campi di `--json`, oltre a `type` e `window` |
|------------------------------|-----------------------------------------------------------------------------------------------------------------------------|----------------------------------------------|
| `window-opened`              | Si è aperta una finestra, o se ne è riaperta una staccata                                                                   | Nessuno |
| `window-detached`            | Si è chiusa una finestra, con i suoi programmi conservati in background                                                     | Nessuno |
| `window-closed`              | Si è chiusa una finestra, o è terminato l'ultimo programma di una staccata                                                  | Nessuno |
| `tab-opened`, `tab-closed`   | Si è aperta o chiusa una scheda                                                                                             | `tab` |
| `pane-opened`, `pane-closed` | Si è aperto o chiuso un riquadro                                                                                            | `tab`, `pane` |
| `pane-exited`                | Il programma di un riquadro è terminato da solo                                                                             | `pane`, `exit_code` (`null` quando lo ha fermato un segnale) |
| `command-finished`           | Un comando è terminato in un riquadro (richiede l'[integrazione con la shell](command-blocks.md#integrazione-con-la-shell)) | `tab`, `pane`, `command`, `exit_code` (`null` se sconosciuto), `duration_ms` |
| `focus-changed`              | Un altro riquadro ha ricevuto il focus della tastiera                                                                       | `tab`, `pane` |

- Una finestra che si apre o si chiude con le sue schede e i suoi riquadri dà solo l'evento
  della finestra.
- `pane-exited` precede il `pane-closed` del suo riquadro, o il `window-closed` della sua
  finestra. Un riquadro che chiudi tu non dà alcun `pane-exited`.
- Mostrare il quick terminal dà `focus-changed` una volta che ha il focus; nasconderlo non dà
  alcun evento proprio.
- Un riquadro spostato in un'altra scheda non si apre né si chiude; può farlo solo la sua
  scheda.
- In una finestra staccata, i comandi non vengono seguiti: vengono segnalati solo i programmi
  che terminano e ciò che si chiude.

Con `--json`, ogni riga è un oggetto JSON:

```bash
graphene ctl watch --event command-finished --json | jq -r '"\(.exit_code) \(.command)"'
```

`watch` non avvia Graphene, e termina con il codice di uscita 3 quando Graphene si ferma o il
suo processo in background viene aggiornato o riavviato: eseguilo di nuovo per continuare. Se
ciò che legge il suo output è troppo lento, termina con un errore invece di saltare eventi.
Finché è in esecuzione, il processo in background resta attivo, anche senza alcuna finestra.

## Usarlo in uno script

`--json` mostra un oggetto JSON. Quello di `list` contiene `windows`, ognuna con le sue
`tabs`, ognuna con i suoi `panes`.

```bash
graphene ctl list --json
```

| Oggetto  | Campi                                                                            |
|----------|----------------------------------------------------------------------------------|
| Finestra | `id`, `kind` (`normal` o `quick`), `title`, `attached` (`false` quando è staccata), `hidden` (`true` per un quick terminal nascosto), `focused`, `focused_at_ms` (ultimo focus, in millisecondi dal 1970, o `null`), `controllable`, `responding`, `tabs` |
| Scheda   | `id`, `title`, `active`, `panes`                                                 |
| Riquadro | `id`, `title`, `cwd` e `command` (`null` quando sono sconosciuti), `active`      |

`new-window`, `new-tab`, `open-layout` e `split` mostrano gli identificatori `window`, `tab`
e `pane`; un layout dà quelli che mostra, e `tabs`, tutte le schede aperte, con il loro
identificatore `tab` e quelli dei loro `panes`. `focus` mostra `raised`, `false` quando la
finestra può essere rimasta dietro le altre; `get-text` mostra `text` o, per un blocco,
`command` (`null` se vuoto), `output`, `status` (`success`, `failure`, `unknown`, `cancelled`
o `empty`) e `exit_code` (`null` se sconosciuto); le altre azioni mostrano un oggetto vuoto.

```bash
pane=$(graphene ctl split --json | jq -r .pane)
graphene ctl send-text --pane "$pane" $'make\n'
graphene ctl get-text --pane "$pane" --block 1 --json | jq .exit_code
```

`send-text` non aspetta la fine del comando: fino ad allora, il blocco 1 è il precedente.

Gli errori vanno sullo standard error, e il codice di uscita li distingue:

| Codice | Significato                                                                        |
|--------|------------------------------------------------------------------------------------|
| 0      | Fatto                                                                              |
| 1      | Rifiutato: nessuna o più destinazioni corrispondono, o l'azione è impossibile      |
| 2      | Argomenti errati                                                                   |
| 3      | Graphene non è in esecuzione, e solo `new-window`, `new-tab`, `open-layout` e `show --match kind:quick` lo avviano; o si è fermato durante `watch` |
| 4      | Il controllo remoto è disattivato                                                  |

## Disattivarlo

Solo il tuo utente può usare `graphene ctl` sulle tue finestre. Per negarlo anche ai tuoi
programmi, disattiva **Consenti il controllo remoto** nella sezione **Finestra** della
[finestra delle impostazioni](configuration.md#finestra-delle-impostazioni), oppure scrivi in
`config.toml`:

```toml
[window]
remote_control = false
```

La modifica vale dal comando successivo, senza riavviare Graphene. Un `watch` in esecuzione
termina con l'evento successivo.

## Limiti

- Una cronologia di oltre 80 MB circa, colori inclusi, viene rifiutata: leggi lo schermo o
  un blocco.
- Una finestra che non risponde entro 2 secondi viene abbandonata con un errore, ma può
  ancora eseguire l'azione più tardi. L'invio del testo di un riquadro (`get-text`) ha a
  disposizione 10 secondi, come una finestra nuova, o riaperta, per aprirsi.
- Una finestra che esegue da sola i suoi programmi, come dice l'avviso in alto (vedi
  [Chiusura](tabs-and-panes.md#chiusura-e-conferma)), non è elencata.
- Dopo un aggiornamento di Graphene, il primo `graphene ctl` porta il processo in background
  alla nuova versione, come fa l'apertura di una finestra: le finestre della versione
  precedente si chiudono e si riaprono, con i loro programmi ancora in esecuzione.
- `send-text` e `send-key` vengono rifiutati nel riquadro di controllo di una
  [sessione tmux](tmux.md), che eseguirebbe ciò che è digitato come suoi comandi: usa
  `tmux send-keys`.
