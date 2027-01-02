[English](../en/keybindings.md) · [Français](../fr/keybindings.md) · [Español](../es/keybindings.md) · [Deutsch](../de/keybindings.md)

# Scorciatoie da tastiera

Ogni azione qui sotto ha una scorciatoia predefinita, e ogni scorciatoia si può
cambiare. La [tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi)
(`Ctrl+Shift+P`) elenca tutte le azioni con la loro scorciatoia attuale. Linux usa `Ctrl`,
macOS usa `Cmd`: vedi [Scorciatoie su macOS](#scorciatoie-su-macos).

- [Scorciatoie predefinite](#scorciatoie-predefinite)
- [Scorciatoie su macOS](#scorciatoie-su-macos)
- [Campi di testo](#campi-di-testo)
- [Promemoria](#promemoria)
- [Cambiare le scorciatoie](#cambiare-le-scorciatoie)
- [Sequenze di tasti](#sequenze-di-tasti)
- [Modalità](#modalità)
- [Aiuto sui tasti](#aiuto-sui-tasti)
- [Protocolli di tastiera](#protocolli-di-tastiera)
- [Nomi delle azioni](#nomi-delle-azioni)

Le scorciatoie che funzionano solo durante la modifica della riga di comando sono nella
pagina [Editor di input](input-editor.md); i gesti del mouse sono nelle pagine di ogni
funzione.

## Scorciatoie predefinite

Queste sono le scorciatoie di Linux; macOS ha [le sue](#scorciatoie-su-macos).

### Appunti

| Tasti                                 | Azione                                     |
|---------------------------------------|--------------------------------------------|
| `Ctrl+Shift+C`, tasto `Copy`          | Copiare la selezione negli appunti         |
| `Ctrl+Shift+V`, `Shift+Insert`, tasto `Paste` | Incollare                          |
| `Ctrl+Shift+Space`                    | Etichettare gli elementi a schermo ([hints](hints.md)) |
| `Ctrl+Shift+Y`                        | Entrare nella [modalità copia](selection-and-clipboard.md#modalità-copia) |

### Scorrimento e dimensione del carattere

| Tasti                                       | Azione                                                                      |
|---------------------------------------------|-----------------------------------------------------------------------------|
| `Shift+PageUp` / `Shift+PageDown`           | Scorrere su / giù di una pagina (l'ultimo blocco cliccato, o la cronologia) |
| `Shift+Home` / `Shift+End`                  | Inizio / fine della cronologia                                              |
| `Ctrl+=` o `Ctrl++`                         | Carattere più grande nel riquadro attivo                                    |
| `Ctrl+-` o `Ctrl+_`                         | Carattere più piccolo nel riquadro attivo                                   |
| `Ctrl+0`                                    | Il riquadro attivo torna alla dimensione del carattere configurata          |
| `Ctrl+Shift+0`                              | Tutti i riquadri tornano alla dimensione del carattere configurata          |
| `Ctrl` + rotella del mouse (`Cmd` su macOS) | Carattere più grande / più piccolo nel riquadro sotto il mouse              |

Ogni riquadro ha la propria dimensione del carattere. Una divisione parte dalla
dimensione del riquadro da cui proviene, una nuova scheda dalla dimensione configurata.

Al prompt, `Shift+Home` e `Shift+End` selezionano invece nella riga di comando (vedi
[Editor di input](input-editor.md)).

### Blocchi di comando

| Tasti                                     | Azione                                              |
|-------------------------------------------|-----------------------------------------------------|
| `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` | Selezionare il blocco di comando precedente / successivo |
| `Ctrl+Shift+Alt+C`                        | Copiare il comando dei blocchi selezionati (o dell'ultimo)|
| `Ctrl+Shift+Alt+O`                        | Copiare l'output dei blocchi selezionati (o dell'ultimo)|
| `Ctrl+Shift+Alt+S`                        | Esportare i blocchi selezionati (o l'ultimo)           |
| `Ctrl+Shift+Z`                            | Comprimere / espandere i blocchi selezionati (o l'ultimo)|
| `Ctrl+Shift+M`                            | Contrassegnare il blocco selezionato (o l'ultimo) o rimuoverne il segnalibro |
| `Ctrl+Shift+J` | Mostrare la vista strutturata del blocco selezionato (o dell'ultimo), o il suo testo |
| `Ctrl+Shift+L` | Filtrare l'output del blocco selezionato (o dell'ultimo), o mostrarne il testo |
| `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown`   | Selezionare il blocco contrassegnato precedente / successivo |
| Elencare i blocchi contrassegnati del riquadro | `Ctrl+Alt+B`                                                 |
| Cerca nella cronologia dei blocchi             | `Ctrl+Alt+F`                                                 |
| Riquadro privato, scheda privata: non registrare nulla nella cronologia dei blocchi, o riprendere| `Ctrl+Alt+P`, `Ctrl+Shift+Alt+P`                             |
| `Ctrl+Shift+Alt+Z`                        | Comprimere tutti i blocchi terminati, o espanderli tutti |

Vedi [Blocchi di comando](command-blocks.md).

### Ricerca nella cronologia

| Tasti                          | Azione                                                       |
|--------------------------------|--------------------------------------------------------------|
| `Ctrl+Shift+F`                 | Aprire la barra di ricerca del riquadro attivo, o ridarle la tastiera; nelle impostazioni, andare al campo di ricerca |
| `Enter` / `Shift+Enter`        | Nella barra: andare alla corrispondenza più vecchia / più recente |
| `Escape`                       | Nella barra: chiuderla                                       |

Vedi [Cercare nella cronologia](command-blocks.md#cercare-nella-cronologia).

### Riquadri

| Tasti                                        | Azione                                     |
|----------------------------------------------|--------------------------------------------|
| `Ctrl+Shift+E`                               | Dividere il riquadro, nuovo riquadro a destra |
| `Ctrl+Shift+O`                               | Dividere il riquadro, nuovo riquadro sotto |
| `Ctrl+Shift+W`                               | Chiudere il riquadro                       |
| `Ctrl+Shift+Left` / `Right` / `Up` / `Down`  | Dare il focus al riquadro in quella direzione |
| `Ctrl+Shift+Alt+Left` / `Right`              | Ridimensionare il riquadro verso sinistra / destra |
| `Ctrl+Shift+Alt+Up` / `Down`, o `Ctrl+Shift+Alt+PageUp` / `PageDown` | Ridimensionare il riquadro verso l'alto / il basso |
| `Ctrl+Tab` / `Ctrl+Shift+Tab`              | Riquadro successivo / precedente           |
| `Ctrl+Shift+X`                               | Ingrandire il riquadro a tutta la scheda, o tornare indietro |
| `Ctrl+Shift+B`                               | Trasmettere l'input a tutti i riquadri della scheda, o interrompere |

Alcuni desktop (Cinnamon, per esempio) usano `Ctrl+Shift+Alt+Up` / `Down` per sé: le
varianti con `PageUp` / `PageDown` fanno lo stesso.

Vedi [Schede e riquadri](tabs-and-panes.md).

### Schede

| Tasti                                   | Azione                |
|-----------------------------------------|-----------------------|
| `Ctrl+Shift+T`                          | Nuova scheda          |
| `Ctrl+Alt+W`                            | Chiudere la scheda    |
| `Ctrl+PageDown`                         | Scheda successiva     |
| `Ctrl+PageUp`                         | Scheda precedente     |
| `Alt+1` ... `Alt+9`                     | Andare alla scheda da 1 a 9 |

`Alt+1` a `Alt+9` usano la fila delle cifre della tastiera con qualsiasi layout (anche
con AZERTY, senza `Shift`). Lo stesso vale per `Ctrl+0` e `Ctrl+Shift+0`; con
`Ctrl+Shift`, le cifre del tastierino numerico sono le stesse scorciatoie della fila
delle cifre.

### Applicazione

| Tasti           | Azione                     |
|-----------------|----------------------------|
| `Ctrl+Shift+N`  | [Nuova finestra](tabs-and-panes.md#finestre) |
| `F11`           | [Schermo intero](tabs-and-panes.md#finestre), o ritorno |
| `Ctrl+Alt+U`    | [Riapri la scheda o il riquadro chiuso](tabs-and-panes.md#riaprire-schede-e-riquadri-chiusi) |
| `Ctrl+Shift+P`  | Tavolozza dei comandi      |
| `Ctrl+Shift+S`  | [Snippet](snippets.md)     |
| `Ctrl+,`        | Finestra delle impostazioni  |
| `Ctrl+Shift+F1` | [Pannello di aiuto](getting-started.md#il-pannello-di-aiuto) |
| `Ctrl+Shift+A`  | [Pannello dell'assistente](assistant.md#il-pannello), se attivo |
| `Ctrl+Shift+?`  | [Promemoria delle scorciatoie](#promemoria) |
| `Ctrl+Shift+Q`  | Uscire da Graphene         |

Nella tavolozza dei comandi, su un [host SSH](command-blocks.md#host-nella-tavolozza-dei-comandi),
`Enter` lo apre in una nuova scheda, `Shift+Enter` in un riquadro a destra e `Alt+Enter`
(`Option+Enter` su macOS) in un riquadro sotto.

## Scorciatoie su macOS

Su macOS le scorciatoie con `Cmd` sostituiscono quelle con `Ctrl`: i tasti `Ctrl` liberati vanno al programma in esecuzione nel terminale. In `keybindings.toml` si scrivono con `Cmd` (`Cmd+Shift+P`); lì puoi ripristinare le scorciatoie `Ctrl`. `Cmd` è il tasto Comando e `Alt` il tasto Opzione. Restano `Copy`, `Paste`, `Shift+Insert` e i tasti di scorrimento.

| Tasti | Azione |
|---|---|
| `Cmd+C`, `Copy` | Copiare la selezione negli appunti |
| `Cmd+V`, `Shift+Insert`, `Paste` | Incollare |
| `Cmd+Shift+Space` | Etichettare gli obiettivi sullo schermo ([hints](hints.md)) |
| `Cmd+Shift+Y` | Entrare nella [modalità copia](selection-and-clipboard.md#modalità-copia) |
| `Shift+PageUp` / `Shift+PageDown`, `Shift+Home` / `Shift+End` | Scorrere di una pagina, o andare all'inizio / alla fine della cronologia |
| `Cmd+=` / `Cmd++`, `Cmd+-` / `Cmd+_` | Carattere più grande / più piccolo nel pannello attivo |
| `Cmd+0`, `Cmd+Shift+0` | Pannello attivo / tutti i pannelli alla dimensione configurata |
| `Cmd+Shift+Up` / `Cmd+Shift+Down` | Selezionare il blocco di comando precedente / successivo |
| `Cmd+Alt+C`, `Cmd+Alt+O` | Copiare il comando / l'output dei blocchi |
| `Cmd+Alt+S` | Esportare i blocchi |
| `Cmd+Shift+Z`, `Cmd+Alt+Z` | Comprimere / espandere i blocchi, o tutti quelli conclusi |
| `Cmd+Shift+M`, `Cmd+Alt+B` | Segnare un blocco; elencare i blocchi segnati |
| `Cmd+Alt+F`, `Cmd+Alt+P`, `Cmd+Shift+Alt+P` | Cerca nella cronologia dei blocchi; riquadro privato; scheda privata |
| `Cmd+Shift+Alt+Up` / `Cmd+Shift+Alt+Down` | Selezionare il blocco segnato precedente / successivo |
| `Cmd+Shift+J` | Vista strutturata di un blocco, o il suo testo |
| `Cmd+Shift+L` | Filtrare l'output del blocco selezionato (o dell'ultimo), o mostrarne il testo |
| `Cmd+F` | Cerca nella cronologia del riquadro |
| `Cmd+D`, `Cmd+Shift+D` | Dividere il pannello, nuovo pannello a destra / sotto |
| `Cmd+W`, `Cmd+Alt+W` | Chiudere il pannello / la scheda |
| `Cmd+Alt+Left` / `Right` / `Up` / `Down` | Dare il focus al pannello in quella direzione |
| `Ctrl+Cmd+Left` / `Right` / `Up` / `Down` | Ridimensionare il pannello verso quella direzione |
| `Cmd+]` / `Cmd+[` | Pannello successivo / precedente |
| `Cmd+Shift+Enter` | Ingrandire il pannello a tutta la scheda, o tornare |
| `Cmd+Alt+I` | Inviare l'input a tutti i pannelli della scheda, o smettere |
| `Cmd+N` | Nuova finestra |
| `Ctrl+Cmd+F` | Schermo intero, o ritorno |
| `Cmd+Shift+T` | Riapri la scheda o il riquadro chiuso |
| `Cmd+T` | Nuova scheda |
| `Cmd+Shift+]` / `Cmd+Shift+[`, `Ctrl+Tab` / `Ctrl+Shift+Tab` | Scheda successiva / precedente |
| `Cmd+1` ... `Cmd+9` | Andare alla scheda da 1 a 9 |
| `Cmd+Shift+P`, `Cmd+Shift+S` | Tavolozza dei comandi; [snippet](snippets.md) |
| `Cmd+,` | Finestra delle impostazioni |
| `Cmd+Shift+F1`, `Cmd+?` | Pannello di aiuto; promemoria delle scorciatoie |
| `Cmd+Shift+A` | Pannello dell'assistente, se attivo |
| `Cmd+Q` | Uscire da Graphene |

`Cmd+H` e `Cmd+Alt+H` appartengono al menu dell'applicazione di macOS. La voce **Quit** di quel menu chiude la finestra come il suo pulsante di chiusura, con la stessa [conferma](tabs-and-panes.md#chiusura-e-conferma); non mostra scorciatoie, perché `Cmd+Q` segue le tue scorciatoie. `Cmd+1` ... `Cmd+9` e `Cmd+0` usano la fila delle cifre con qualsiasi layout. I [campi di testo](#campi-di-testo) e l'[editor di input](input-editor.md#scorciatoie-del-prompt-su-macos) usano i tasti di modifica di macOS. Con il mouse, `Cmd` sostituisce `Ctrl`: `Cmd` + clic apre un link dove un programma usa il mouse, aggiunge o toglie un blocco dalla selezione, o un riquadro dal broadcast, e `Cmd` + rotella cambia la dimensione del carattere. `Alt` (Opzione) + trascinamento seleziona un rettangolo; un `Alt` + clic senza trascinare non sposta il cursore del prompt. `Ctrl` con il mouse non è più un comando di Graphene.

A schermo (tavolozza dei comandi, menu, impostazioni, aiuto dei tasti, suggerimenti e
promemoria) Graphene mostra queste scorciatoie con i simboli stampati sulle tastiere Mac,
per Control, Opzione, Maiuscole e Comando, in quest'ordine e senza `+`, e le frecce come
segni. Il filtro del promemoria accetta entrambe le forme: i simboli o `Cmd+T`.
`keybindings.toml` si scrive sempre con i nomi (`Cmd+Shift+P`), mai con i simboli.

## Campi di testo

Il campo della [tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi), quello
della casella che rinomina una scheda, dà un nome a un segnalibro o salva una
disposizione, quello della [barra di ricerca](command-blocks.md#cercare-nella-cronologia)
e i valori di uno [snippet](snippets.md#compilare-i-parametri) si modificano come una riga di un editor. Questi tasti non si possono cambiare, tranne le
scorciatoie per copiare e incollare. Nella barra di ricerca, una scorciatoia che hai
assegnato a uno di questi tasti ha la precedenza, e la scorciatoia per copiare copia la
selezione del terminale quando nel campo non è selezionato nulla.

- Un clic posiziona il cursore; non c'è selezione con il mouse.
- `Left` / `Right` spostano il cursore, di una parola con `Ctrl`. `Home` / `End`, come
  `PageUp` / `PageDown`, vanno all'inizio e alla fine.
- `Shift` con questi tasti seleziona, e `Ctrl+A` seleziona tutto.
- `Backspace` / `Delete` cancellano la selezione o un carattere, una parola con `Ctrl`.
- `Ctrl+C`, `Ctrl+X`, `Ctrl+V` e le tue scorciatoie per copiare e incollare
  (`Ctrl+Shift+C`, `Ctrl+Shift+V`) copiano, tagliano e incollano. Senza selezione, copiare
  e tagliare lasciano gli appunti come sono.

Su macOS i tasti di modifica sono quelli del sistema, e i tasti `Ctrl` non fanno nulla di
particolare:

- `Cmd+A`, `Cmd+C`, `Cmd+X` e `Cmd+V` selezionano tutto, copiano, tagliano e incollano.
- `Alt` (Opzione) con `Left` / `Right` avanza di una parola, e con `Backspace` / `Delete`
  cancella una parola.
- `Cmd+Left` / `Cmd+Right` e `Cmd+Up` / `Cmd+Down` vanno all'inizio e alla fine.
- `Shift` con queste frecce seleziona.

## Promemoria

`Ctrl+Shift+?` apre il [pannello di aiuto](getting-started.md#il-pannello-di-aiuto) sulla
pagina **Scorciatoie da tastiera**, prima voce del suo menu, o lo chiude. La pagina
elenca ogni azione per gruppo con le sue scorciatoie come sono impostate ora, modifiche
di `keybindings.toml` comprese, poi i tasti dell'[editor di input](input-editor.md) al
prompt e quelli della tavolozza dei comandi, che non si possono cambiare. Un'azione senza
scorciatoia lo indica: avviala dalla tavolozza dei comandi.

- I gruppi sono compressi all'apertura della pagina: fai clic su un'intestazione per
  espanderlo o comprimerlo, oppure usa **Espandi tutto** e **Comprimi tutto**.
  Un'intestazione mostra quante righe contiene il suo gruppo.
- Scrivi nel campo filtro per tenere solo le righe il cui nome o una scorciatoia contiene
  il testo, senza badare a maiuscole e accenti: i gruppi con un risultato si espandono,
  gli altri restano compressi con un conteggio di 0.
- **Modifica** apre la sezione **Tastiera** della finestra delle impostazioni, per
  cambiarle.

`Ctrl+Shift+?` si scrive `Ctrl+?` in `keybindings.toml` e nella tavolozza dei comandi:
`Shift` serve a digitare `?` (`Shift+/` in QWERTY, `Shift+,` in AZERTY).

Su macOS il promemoria si apre con `Cmd+?`.

## Cambiare le scorciatoie

Usa la sezione **Tastiera** della finestra delle impostazioni (`Ctrl+,`):
fai clic su **+** dopo le scorciatoie di un'azione digita i suoi tasti e poi `Invio` per aggiungerla, o
rimuovine una: un tasto forma una scorciatoia, più tasti una
[sequenza](#sequenze-di-tasti), `Esc` annulla. Una sequenza che termina con `Invio` si può
scrivere solo nel file. Una scorciatoia già usata si può sostituire; una che eseguirebbe
un'azione e inizierebbe anche una sequenza si può solo annullare. Le azioni sono raggruppate (Schede, Riquadri, Appunti, Blocchi,
Scorrimento e ricerca, Carattere, Applicazione), ogni gruppo compresso quando si apre
la sezione: fai clic sulla sua intestazione per espanderlo o comprimerlo, o usa
**Espandi tutto** e **Comprimi tutto** a destra della barra del filtro.
Un'intestazione mostra quante azioni contiene il suo gruppo. Digita nel campo sopra
l'elenco per tenere solo le azioni il cui nome contiene il testo, o fai clic su
**Cerca una scorciatoia** e premi una scorciatoia per vedere le azioni che la usano: i
gruppi con un risultato si espandono, gli altri restano compressi con il loro conteggio
a (0), e svuotare il filtro restituisce i gruppi espansi prima. Oppure modifica
`keybindings.toml`, che si trova accanto al
[file di configurazione](configuration.md#posizione-dei-file):

```toml
[keybindings]
"Ctrl+Alt+T" = "new_tab"        # adds a shortcut; Ctrl+Shift+T still works
"Ctrl+Shift+W" = "none"         # removes a default shortcut
"F12" = "toggle_zoom"
```

- Ogni riga associa **una scorciatoia** a **un'azione**. Le tue righe si aggiungono a
  quelle predefinite: una scorciatoia predefinita resta a meno che tu non la associ a
  qualcos'altro o a `"none"`.
- `"none"` rimuove una scorciatoia: il tasto va al programma in esecuzione nel
  terminale, come se Graphene non avesse una scorciatoia per esso. Usalo per restituire
  un tasto alla tua shell o a un'applicazione.
- Un'azione può avere più scorciatoie.
- Una scorciatoia o un nome di azione non validi vengono segnalati nell'avviso degli
  errori e ignorati.
- Il file ha lo stesso formato di `config.toml`, con un'intestazione `[keybindings]`.
  Graphene lo crea al primo avvio, con i valori predefiniti documentati nei commenti.
- Le modifiche salvate si applicano alle finestre aperte senza riavvio.
- Le scorciatoie che erano nella sezione `[keybindings]` di `config.toml` vengono
  spostate automaticamente in `keybindings.toml` all'avvio. Le voci già presenti in
  `keybindings.toml` prevalgono su quelle spostate.

Anche layout e profili hanno voci nella tavolozza e scorciatoie:
vedi [Profili e layout](profiles-and-layouts.md#scorciatoie-tavolozza-e-menu).

### Scrivere una scorciatoia

Una scorciatoia è zero o più modificatori uniti da `+`, poi un tasto:

- **Modificatori**: `Ctrl`, `Shift`, `Alt`, `Super` (`Cmd` ne è un altro nome: il tasto Comando su macOS).
- **Tasto**: un carattere (`T`, `5`, `,`, `+`), o un nome di tasto:
  `Left`, `Right`, `Up`, `Down`, `PageUp`, `PageDown`, `Home`, `End`, `Insert`,
  `Delete`, `Backspace`, `Tab`, `Enter`, `Escape`, `Space`, `F1` a `F24`, `Copy`,
  `Paste`, `Cut`, `ContextMenu`, `PrintScreen`, `Pause`, `ScrollLock`.

Regole:

- I nomi non distinguono maiuscole e minuscole, e le lettere corrispondono in entrambi i
  casi: `"Ctrl+Shift+t"` è `Ctrl+Shift+T`.
- Per un carattere che non è una lettera, `Shift` viene ignorato, perché il tuo layout
  di tastiera lo usa già per digitare il carattere: scrivi `"Ctrl++"`, non
  `"Ctrl+Shift+="`.
- `Alt` o `Cmd` (`Super`) + una cifra corrisponde alla fila delle cifre con qualsiasi layout di tastiera.
- Con un layout di tastiera senza lettere latine (cirillico, greco...), una scorciatoia
  con una lettera corrisponde al tasto dove si trova quella lettera su una tastiera
  statunitense.

## Sequenze di tasti

Una scorciatoia può anche essere una **sequenza**: più scorciatoie digitate una dopo l'altra, scritte separate da uno spazio.

```toml
[keybindings]
"Ctrl+A V" = "split_right"         # Ctrl+A, poi V
"Ctrl+A R" = "switch_mode:resize"  # entra in una modalità
"Ctrl+Shift+T" = "none"            # libera il tasto per iniziare una sequenza
"Ctrl+Shift+T X" = "close_tab"
```

- Mentre si digita una sequenza, i suoi tasti non arrivano al programma. Un tasto che non
  la continua la annulla e viene scartato, come `Escape`. Un tasto modificatore da solo
  non cambia nulla.
- Una sequenza incompleta viene abbandonata dopo cinque secondi: si cambia con
  [`[keyboard] sequence_timeout_ms`](configuration.md), `0` attende per sempre.
- Una scorciatoia non può insieme eseguire un'azione e iniziare una sequenza: per fare di
  `Ctrl+Shift+T` un prefisso, assegnale prima `"none"`. Una voce in conflitto viene
  segnalata e ignorata.
- Una sequenza prevale sull'editor di input e sulla barra di ricerca. `Escape` non può
  far parte di una sequenza, e lo spazio si scrive `Space`.
- I tasti di una sequenza non vengono mai [trasmessi](tabs-and-panes.md#broadcast).

## Modalità

Una **modalità** sostituisce le scorciatoie con tasti singoli finché non ne esci, per ridimensionare o spostarti più volte senza ripetere un prefisso. Si entra con `switch_mode:<nome>`, assegnato a una scorciatoia o a una sequenza. Per impostazione predefinita è assegnata solo la modalità `copy`, a `Ctrl+Shift+Y`.

| Modalità | Tasti |
|---|---|
| `resize` | Frecce o `H` `J` `K` `L`: ridimensiona il riquadro; `=`: uguaglia; `Enter`: esci |
| `panes` | Frecce o `H` `J` `K` `L`: sposta il focus; `V` / `S`: dividi a destra / in basso; `X`: chiudi; `Z`: zoom; `Tab`: riquadro successivo; `R`: modalità ridimensionamento; `Enter`: esci |
| `tabs` | `Left` `Right` o `H` `L`: precedente / successiva; `Shift+Left` / `Shift+Right`: sposta; `T`: nuova; `W`: chiudi; `N`: rinomina ed esci; `1` a `9`: vai alla scheda ed esci; `Enter`: esci |
| `scroll` | Frecce o `K` `J`: una riga; `PageUp` `PageDown`: una pagina; `Home` `End`: inizio / fine; `[` `]`: blocco precedente / successivo; `Enter`: esci |
| `copy` | Frecce o `H` `J` `K` `L`, `W` `B` `E`, `0` `$` `^`, `Home` `End`, `PageUp` `PageDown`, `G` `Shift+G`: spostare il cursore della [modalità copia](selection-and-clipboard.md#modalità-copia); `[`, `]`: saltare al blocco precedente o successivo; `Z`: comprimerlo o espanderlo; `/`, `Ctrl+Shift+F`: cercare, per saltare a un risultato; `V`, `Shift+V`, `Ctrl+V`, `Shift` + frecce: selezionare; `Y`, `Enter`: copiare e uscire |

La sezione **Tastiera** della finestra delle impostazioni elenca le modalità sotto le
scorciatoie. Espandi una modalità per aggiungere un tasto (**+**, o **Aggiungi un tasto
per…** per ciò che non esegue ancora), rimuoverne uno (**×**) o spuntare **Esci dopo**.
**Nuova modalità** ne crea una tua, che puoi **Rinominare** (le voci `switch_mode:` la
seguono) o **Eliminare** (vengono rimossi le scorciatoie e i tasti che la attivano).
**Ripristina** restituisce i suoi tasti a una modalità integrata modificata.
Il campo in cima all’elenco **Aggiungi un tasto per…** lo filtra per nome.
La prima riga di una modalità espansa contiene le scorciatoie e le sequenze che la attivano: **+** ne aggiunge una.

Puoi anche modificarle, o dichiararne di tue, in `keybindings.toml`:

```toml
[modes.resize]
"Q" = "exit_mode"                  # aggiunge un tasto a una modalità integrata

[modes.git]                        # la tua modalità
"S" = "split_down, exit"           # esegue, poi esce dalla modalità
"R" = "switch_mode:resize"         # sostituisce la modalità attiva
```

- Il nome di una modalità usa lettere senza accenti, cifre e `_`. Una modalità accetta solo
  scorciatoie singole, mai sequenze.
- `"none"` toglie un tasto da una modalità integrata.
- `Escape` esce sempre dalla modalità. Un tasto senza assegnazione non fa nulla e non
  arriva al programma.
- La modalità resta quando cambi riquadro. Si esce quando la finestra perde la tastiera,
  si apre una finestra di dialogo, un menu o la tavolozza,
  oppure un ricaricamento la rimuove.

## Aiuto sui tasti

Mentre si digita una sequenza o è attiva una modalità, un indicatore nell'angolo in basso
a destra dei riquadri mostra i tasti digitati o il nome della modalità. Dopo mezzo
secondo, un elenco in basso mostra i tasti che possono seguire e cosa eseguono. L'attesa
si imposta con [`[keyboard] key_hints_delay_ms`](configuration.md); `0` mostra l'elenco
subito.

## Protocolli di tastiera

Alcuni programmi chiedono al terminale una codifica della tastiera più ricca, che
distingue tasti che la codifica classica confonde (`Tab` e `Ctrl+I`, `Enter` e
`Ctrl+M`, `Escape` e `Ctrl+[`, `Ctrl+Shift` + una lettera) e può segnalare il rilascio
dei tasti. Graphene supporta entrambi i protocolli in uso:

- il **kitty keyboard protocol**, con tutte le sue opzioni, richiesto da Neovim, Helix,
  Kakoune e fish 4;
- **modifyOtherKeys** di xterm, livelli 1 e 2, richiesto da Vim ed Emacs.

Non c'è nulla da impostare: un protocollo è attivo solo mentre è in esecuzione il
programma che lo ha richiesto, e gli altri programmi ricevono la codifica classica.
Quando un programma li attiva entrambi, vince il protocollo kitty. Con il
[broadcast](tabs-and-panes.md#broadcast), ogni riquadro riceve il tasto nel protocollo
richiesto dal proprio programma.

Cosa Graphene tiene per sé:

- **Le scorciatoie di Graphene** restano di Graphene, anche in un programma che ha
  attivato un protocollo. Per dare un tasto al programma, rimuovi la scorciatoia con
  `"none"` (vedi [Cambiare le scorciatoie](#cambiare-le-scorciatoie)).
- **Al prompt**, l'[editor di input](input-editor.md) mantiene i suoi tasti anche quando
  la shell (fish 4) ha attivato il protocollo kitty. Solo i tasti che passa alla shell
  sono codificati nel protocollo.
- **Il rilascio dei tasti** viene inviato solo a un programma che lo ha richiesto, e
  solo per i tasti la cui pressione è andata a quel programma, al riquadro che ha
  ricevuto la pressione. Un tasto preso da Graphene non invia alcun rilascio, né lo fa
  un tasto ancora premuto quando la finestra perde la tastiera.

Lo stato di `Caps Lock` e `Num Lock` non viene segnalato ai programmi.

## Nomi delle azioni

| Azione                                   | Cosa fa                                           |
|------------------------------------------|---------------------------------------------------|
| `copy`                                   | Copiare la selezione negli appunti                |
| `paste`                                  | Incollare dagli appunti                           |
| `hints`                                  | Etichettare gli elementi a schermo                |
| `copy_mode`                              | Entrare nella modalità copia |
| `copy_left`, `copy_right`, `copy_up`, `copy_down`, `copy_word_next`, `copy_word_previous`, `copy_word_end`, `copy_line_start`, `copy_line_end`, `copy_first_non_blank`, `copy_page_up`, `copy_page_down`, `copy_block_start`, `copy_block_end` | Spostare il cursore della modalità copia (nella modalità `copy`) |
| `copy_select`, `copy_select_lines`, `copy_select_block` | Iniziare o abbandonare una selezione di caratteri, di righe o di un rettangolo nella modalità copia |
| `copy_extend_left`, `copy_extend_right`, `copy_extend_up`, `copy_extend_down` | Spostare il cursore della modalità copia selezionando |
| `create_trigger`                         | Aprire l'editor dei trigger sul testo selezionato (nessuna scorciatoia predefinita) |
| `scroll_page_up`, `scroll_page_down`     | Scorrere di una pagina                            |
| `scroll_line_up`, `scroll_line_down`     | Scorrere di una riga |
| `scroll_to_top`, `scroll_to_bottom`      | Inizio / fine della cronologia                    |
| `font_size_increase`, `font_size_decrease`, `font_size_reset`, `font_size_reset_all` | Dimensione del carattere |
| `previous_block`, `next_block`           | Selezionare il blocco di comando precedente / successivo |
| `select_all_blocks`, `clear_block_selection` | Selezionare tutti i blocchi / deselezionarli (nessuna scorciatoia predefinita) |
| `rerun_block`                            | Rieseguire il comando di un blocco (nessuna scorciatoia predefinita) |
| `ssh_reconnect`                          | Ristabilire una connessione SSH interrotta (nessuna scorciatoia predefinita) |
| `watch_block`, `stop_watch`              | Rieseguire un blocco a ogni modifica dei file / interrompere (nessuna scorciatoia predefinita) |
| `copy_command`, `copy_output`            | Copiare il comando / l'output di un blocco        |
| `export_block`                           | Aprire la finestra di esportazione                |
| `compare_blocks`                         | Confrontare gli output dei due blocchi selezionati (nessuna scorciatoia predefinita) |
| `compare_previous`                       | Confrontare un blocco con l'esecuzione precedente del suo comando (nessuna scorciatoia predefinita) |
| `mark_for_compare`, `compare_with_marked` | Segnare un blocco / confrontarne un altro con esso (nessuna scorciatoia predefinita) |
| `toggle_fold`, `toggle_fold_all`         | Comprimere un blocco / tutti i blocchi            |
| `toggle_structured_view` | Mostrare l'output di un blocco come dati strutturati o come testo |
| `toggle_filter` | Filtrare l'output di un blocco o mostrarlo come testo |
| `toggle_bookmark`, `previous_bookmark`, `next_bookmark` | Contrassegnare un blocco / passare tra i segnalibri |
| `name_bookmark` | Dare un nome a un segnalibro (nessuna scorciatoia predefinita) |
| `open_search`                            | Aprire la barra di ricerca nella cronologia       |
| `open_history`                           | Cercare nella [cronologia dei blocchi](command-blocks.md#finestra-della-cronologia) |
| `split_right`, `split_down`              | Dividere il riquadro                              |
| `close_pane`                             | Chiudere il riquadro                              |
| `focus_pane_left`, `focus_pane_right`, `focus_pane_up`, `focus_pane_down` | Dare il focus a un riquadro vicino |
| `resize_pane_left`, `resize_pane_right`, `resize_pane_up`, `resize_pane_down` | Ridimensionare il riquadro |
| `next_pane`, `previous_pane`             | Scorrere i riquadri della scheda                  |
| `toggle_zoom`                            | Ingrandire il riquadro, o tornare indietro        |
| `toggle_broadcast_all`                   | Trasmettere l'input a tutti i riquadri della scheda, o interrompere |
| `toggle_pane_private`                    | Non registrare nulla del riquadro nella cronologia dei blocchi, o interrompere |
| `toggle_tab_private`                     | Non registrare nulla della scheda nella cronologia dei blocchi, o interrompere |
| `equalise_panes`                         | Dare a tutti i riquadri della scheda la stessa dimensione (nessuna scorciatoia predefinita) |
| `detach_pane`                            | Spostare il riquadro in una nuova scheda (nessuna scorciatoia predefinita) |
| `move_tab_to_new_window`                 | Spostare la scheda in una nuova finestra (nessuna scorciatoia predefinita) |
| `move_tab_to_window`                     | Spostare la scheda in un'altra finestra (nessuna scorciatoia predefinita) |
| `new_window`                             | Aprire un'altra finestra nella cartella del riquadro attivo |
| `toggle_fullscreen`                      | Occupare lo schermo con la finestra, o tornare    |
| `toggle_presentation_mode`               | Attivare o disattivare la [modalità presentazione](tabs-and-panes.md#modalità-presentazione) (nessuna scorciatoia predefinita) |
| `reopen_closed`                          | Riaprire l'ultima scheda o riquadro chiuso |
| `new_tab`, `close_tab`                   | Aprire / chiudere una scheda                      |
| `rename_tab`                             | Rinominare la scheda (nessuna scorciatoia predefinita) |
| `tab_color_red`, `tab_color_green`, `tab_color_yellow`, `tab_color_blue`, `tab_color_magenta`, `tab_color_cyan` | Colorare la scheda attiva (nessuna scorciatoia predefinita) |
| `tab_color_custom`                       | Chiedere un colore `#rrggbb` per la scheda attiva (nessuna scorciatoia predefinita) |
| `tab_color_default`                      | Togliere il colore della scheda attiva (nessuna scorciatoia predefinita) |
| `tab_icon_shell`, `tab_icon_editor`, `tab_icon_ssh`, `tab_icon_docker`, `tab_icon_kubernetes`, `tab_icon_git`, `tab_icon_python`, `tab_icon_rust`, `tab_icon_javascript`, `tab_icon_java`, `tab_icon_database`, `tab_icon_build`, `tab_icon_packages`, `tab_icon_files`, `tab_icon_pager`, `tab_icon_monitor`, `tab_icon_network`, `tab_icon_assistant`, `tab_icon_program` | Dare un'icona alla scheda attiva (nessuna scorciatoia predefinita) |
| `tab_icon_automatic`                     | Tornare all'icona del programma (nessuna scorciatoia predefinita) |
| `new_tab_group`                          | Mettere la scheda attiva in un nuovo gruppo (nessuna scorciatoia predefinita) |
| `remove_tab_from_group`                  | Togliere la scheda attiva dal suo gruppo (nessuna scorciatoia predefinita) |
| `rename_tab_group`                       | Rinominare il gruppo della scheda attiva (nessuna scorciatoia predefinita) |
| `collapse_tab_group`                     | Comprimere il gruppo della scheda attiva (nessuna scorciatoia predefinita) |
| `ungroup_tabs`                           | Sciogliere il gruppo della scheda attiva (nessuna scorciatoia predefinita) |
| `tab_group_color_red`, `tab_group_color_green`, `tab_group_color_yellow`, `tab_group_color_blue`, `tab_group_color_magenta`, `tab_group_color_cyan` | Colorare il gruppo della scheda attiva (nessuna scorciatoia predefinita) |
| `tab_group_color_custom`                 | Chiedere un colore `#rrggbb` del gruppo della scheda attiva (nessuna scorciatoia predefinita) |
| `next_tab`, `previous_tab`               | Scorrere le schede                                |
| `move_tab_left`, `move_tab_right`        | Spostare la scheda di un posto, o farla uscire o entrare in un gruppo; senza effetto al bordo (nessuna scorciatoia predefinita) |
| `go_to_tab_1` ... `go_to_tab_255`        | Andare a una scheda tramite il suo numero         |
| `command_palette`                        | Aprire la tavolozza dei comandi                   |
| `open_settings`                          | Aprire la finestra delle impostazioni             |
| `toggle_help`                            | Aprire o chiudere il pannello di aiuto            |
| `toggle_assistant`                       | Aprire o chiudere l'assistente, se attivo         |
| `assistant_explain`                      | Chiedere all'assistente di spiegare un blocco o la selezione |
| `assistant_fix`                          | Chiedere all'assistente di correggere un comando fallito |
| `assistant_suggest`                      | Chiedere un comando all'assistente                |
| `show_shortcuts`                         | Aprire o chiudere il promemoria delle scorciatoie |
| `show_welcome`                           | Aprire il pannello di aiuto sulla pagina di benvenuto |
| `show_onboarding`                        | Aprire la finestra dei primi passi                    |
| `changelog`                              | Aprire il pannello di aiuto sul registro delle versioni, tutta la cronologia (nessuna scorciatoia predefinita) |
| `restart`                                | Riavviare Graphene tenendo i programmi (nessuna scorciatoia predefinita) |
| `quit`                                   | Uscire da Graphene                                |
| `quit_quick_terminal`                    | Uscire dal quick terminal, solo dalla sua finestra (nessuna scorciatoia predefinita) |
| `open_layout:<name>` | Aprire il layout `<nome>` in nuove schede |
| `new_tab_profile:<name>` | Aprire una scheda con il profilo `<nome>` |
| `split_right_profile:<name>`, `split_down_profile:<name>` | Dividere il riquadro, il nuovo con il profilo `<nome>` |
| `save_layout` | Salvare la finestra come layout |
| `none`                                   | Rimuovere la scorciatoia                          |
