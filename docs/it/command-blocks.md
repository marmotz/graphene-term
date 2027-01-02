[English](../en/command-blocks.md) · [Français](../fr/command-blocks.md) · [Español](../es/command-blocks.md) · [Deutsch](../de/command-blocks.md)

# Blocchi di comando

Con zsh, bash o fish, Graphene raggruppa ogni comando e il suo output in un **blocco**:
una card con una barra colorata che mostra se il comando è riuscito, e che puoi
selezionare, copiare e comprimere.

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

- [Integrazione con la shell](#integrazione-con-la-shell)
- [Shell digitate in una shell integrata](#shell-digitate-in-una-shell-integrata)
- [Shell senza l'integrazione](#shell-senza-lintegrazione)
- [Sessioni SSH](#sessioni-ssh)
- [Blocchi](#blocchi)
- [Riga di intestazione](#riga-di-intestazione)
- [Selezionare un blocco](#selezionare-un-blocco)
- [Copiare un comando o il suo output](#copiare-un-comando-o-il-suo-output)
- [Compressione](#compressione)
- [Segnalibri](#segnalibri)
- [Scorrimento](#scorrimento)
- [Cercare nella cronologia](#cercare-nella-cronologia)

## Integrazione con la shell

I blocchi devono sapere dove inizia e finisce ogni comando. Graphene lo ricava da un
piccolo script di integrazione che carica nella tua shell quando la avvia.

- **Shell supportate**: zsh, bash e fish, lette dalla variabile d'ambiente `SHELL`.
- **Niente da installare**: i tuoi dotfile (`.zshrc`, `.bashrc`, `config.fish`...) non
  vengono modificati, e vengono caricati come al solito. I temi del prompt come
  powerlevel10k continuano a funzionare.
- **La shell avviata da Graphene** è integrata, e lo sono anche gli host che raggiungi
  con `ssh` da lì (vedi [Sessioni SSH](#sessioni-ssh)), le
  [shell che digiti lì](#shell-digitate-in-una-shell-integrata) e quelle che
  [apri con `sudo`](#shell-aperte-con-sudo),
  [`su`](#shell-aperte-con-su) o [in un container](#shell-aperte-in-un-container).
  Un'altra shell avviata al suo interno (come `kubectl exec`) ha i blocchi quando invia i
  marcatori standard (vedi
  [Shell in una shell integrata](#shell-in-una-shell-integrata)).
- **macOS**: la shell parte come shell di login, come in Terminal.app. La Bash di
  sistema (3.2) ha i blocchi ma non l'[editor di input](input-editor.md); zsh, la shell
  predefinita di macOS, è pienamente supportata.
- Le altre shell (nushell, xonsh...) funzionano normalmente. Hanno i blocchi quando
  inviano i marcatori standard (vedi [Shell senza l'integrazione](#shell-senza-lintegrazione)).

Per avviare la shell senza l'integrazione, imposta `GRAPHENE_SHELL_INTEGRATION=0`
nell'ambiente di Graphene:

```bash
GRAPHENE_SHELL_INTEGRATION=0 graphene
```

## Shell digitate in una shell integrata

Digita `bash`, `zsh` o `fish` in una shell integrata: anche la nuova shell è integrata,
senza niente da configurare. I suoi comandi formano blocchi completi, con riga di comando,
stato, directory, copia, riesecuzione, ricerca nella cronologia e
[editor di input](input-editor.md). Lo stesso vale nelle shell che avvii da lì e su un host
raggiunto con `ssh`.

- **Cosa viene integrato**: una shell che usi tu, da sola o con `-i`, `-l` o `--login`
  (per fish anche `-P` e `--private`). Con qualsiasi altra cosa (uno script, `-c`,
  un'altra opzione), in una pipe o in uno script, il comando viene eseguito come l'hai
  digitato.
- **Il primo blocco** è quello del comando che hai digitato (`bash`): termina quando parte
  la nuova shell. I blocchi successivi sono quelli di quella shell, finché non esce.
- **La tua configurazione ha la precedenza**: una tua funzione chiamata `bash`, `zsh` o
  `fish` non viene toccata, e `command bash` avvia una shell normale. Una shell avviata in
  altro modo (con il suo percorso, come `/bin/bash`, o con `exec`) è normale.
- **Notifica**: nessuna segnala la fine della shell che hai digitato.
- **Per disattivarla**: togli la spunta a **Integra le sotto-shell** nella sezione
  **Cronologia** della [finestra delle impostazioni](configuration.md#finestra-delle-impostazioni),
  o imposta [`scrollback.subshell_integration`](configuration.md#scrollback) su `false`.
  Vale dal comando successivo, anche nelle shell già aperte.

Un file di avvio della nuova shell che la sostituisce (`exec fish` alla fine di
`~/.bashrc`) la lascia senza blocchi: digita lì `command bash`, o disattiva l'impostazione.

### Shell aperte con sudo

Anche una shell aperta con `sudo` in una shell integrata è integrata, senza niente da
configurare: `sudo -i`, poi ogni comando che digiti forma un blocco completo, come pure un
`bash` digitato lì.

- **Cosa viene integrato**: `sudo -i`, `sudo -s`, `sudo bash` (o `zsh`, `fish`), `sudo su`
  e `sudo su -`, anche per un altro utente (`sudo -u utente -i`, `sudo su - utente`),
  quando la shell da aprire è bash, zsh o fish. Ogni altro uso di `sudo` (un comando,
  `-l`, `-v`, `-k`, `-e`, `-b`, un'altra opzione, una pipe, uno script) viene eseguito
  come l'hai digitato. `sudo su` richiede il `su` di
  util-linux, come `su` più sotto, e `sudo -u utente su` non è integrato.
- **Password**: `sudo` la chiede come sempre, una volta sola.
- **Valgono le tue regole di sudoers**: a `sudo` viene chiesto di eseguire la stessa shell
  o lo stesso `su` che hai digitato, con argomenti che avviano l'integrazione. Una regola
  che fissa anche quegli argomenti (come `/bin/bash ""`) li rifiuta: digita lì
  `command sudo`. I log di `sudo` mostrano quella riga di comando più lunga.
- **Non resta niente**: gli script sono copiati in cartelle di `/tmp`, rimosse quando la
  shell termina. Non viene scritto niente nella tua cartella personale né in quella
  dell'altro utente.
- **Come shell di login**: `sudo -i` parte nella cartella personale dell'utente e legge i
  suoi file di login. In bash, esci con `exit` o `Ctrl+D`: lì `logout` e `~/.bash_logout`
  non funzionano, e si applica il servizio PAM di `sudo` invece di `sudo-i`.
- **La tua configurazione ha la precedenza**: una tua funzione o un tuo alias chiamato
  `sudo` è usato come l'hai scritto (`alias sudo='sudo '` mantiene l'integrazione), e
  `command sudo` apre una shell normale. La stessa impostazione lo disattiva.

### Shell aperte con su

Anche una shell aperta con `su` in una shell integrata è integrata, senza niente da
configurare: `su -`, poi ogni comando che digiti forma un blocco completo.

- **Cosa viene integrato**: `su`, `su -` (o `su -l`, `su --login`), `su utente` e
  `su - utente`, quando la shell di quell'utente è bash, zsh o fish. Tutto il resto
  (`-c`, `-s`, `-p`, un'altra opzione, una pipe, uno script) viene eseguito come l'hai
  digitato.
- **Solo Linux**: il `su` di util-linux, presente nella maggior parte delle distribuzioni.
  Con un altro (macOS, BSD, BusyBox, shadow), `su` viene eseguito come l'hai digitato;
  vedi [shell in una shell integrata](#shell-in-una-shell-integrata).
- **Password**: `su` la chiede come sempre, una volta sola.
- **Non resta niente**: come con `sudo`, gli script sono copiati in cartelle di `/tmp`,
  rimosse quando la shell termina.
- **File di login**: con `su -`, i file di login dell'utente (come `/etc/profile` o
  `~/.bash_profile`) possono essere letti due volte.
- **La tua configurazione ha la precedenza**: una tua funzione o un tuo alias chiamato
  `su` è usato come l'hai scritto, e `command su` apre una shell normale. La stessa
  impostazione lo disattiva.

### Shell aperte in un container

Anche una shell aperta in un container con `docker` o `podman` da una shell integrata è
integrata, senza niente da configurare: `docker exec -it mio-container bash`, e ogni
comando digitato forma un blocco completo.

- **Cosa viene integrato**: `exec -it`, `run -it` e `compose exec` (scritti anche
  `container exec` e `container run`), con `docker` o `podman`, quando nomini `bash`, `zsh`
  o `fish`, da solo o con il percorso, al massimo con `-i`, `-l` o `--login`. Le opzioni
  consuete (`-u`, `-w`, `-e`, `--name`, `-v`, `--rm`, `--context`, `-f`...) vengono
  mantenute.
- **Cosa viene eseguito come l'hai digitato**: un altro comando o un'altra shell (`sh`),
  uno script o `-c`, senza terminale (manca `-t`, `compose exec -T`), un container
  staccato (`-d`), una pipe, uno script, un'opzione che Graphene non conosce e
  `compose run`.
- **Immagini con un entrypoint**: `run` è integrato solo per un'immagine già presente sul
  tuo computer e senza `ENTRYPOINT`, e senza `--entrypoint` né `--pull=always`: un
  entrypoint riceverebbe gli argomenti aggiunti per l'integrazione. `exec` sul container
  avviato è integrato.
- **Nel container**: i suoi blocchi sono quelli di un altro computer: mostrano il nome del
  container o del servizio, e i loro percorsi non sono cliccabili.
- **Cosa serve al container**: `sh`, `base64` e un `/tmp` scrivibile, dove gli script
  restano finché la shell è in esecuzione. Altrimenti ottieni la shell semplice.
- **Riga di comando del container**: il motore esegue la shell che hai nominato, con
  argomenti che avviano l'integrazione. `docker ps` e `docker inspect` li mostrano per un
  container di `run`.
- **La tua configurazione ha la precedenza**: una funzione o un alias tuo chiamato `docker`
  o `podman` viene usato come l'hai scritto, così come `sudo docker`. `command docker` apre
  una shell semplice. La stessa impostazione disattiva l'integrazione.

## Shell senza l'integrazione

Molte shell sanno indicare dove inizia e finisce un comando con le sequenze standard
OSC 133. In una shell che Graphene avvia senza la sua integrazione, Graphene divide i
blocchi in corrispondenza di questi marcatori.

- **nushell**: niente da configurare, invia i marcatori per impostazione predefinita.
- **bash o zsh senza l'integrazione**: invia tu i marcatori, come qui sotto.
- **Cosa ha un blocco così**: la divisione tra i comandi, lo stato e la durata,
  compressione, copia, [segnalibri](#segnalibri), esportazione,
  [vista strutturata](#vista-strutturata), [filtro](#filtrare-un-output) e trigger.
- **Cosa non ha**: l'[editor di input](input-editor.md), la
  [cronologia dei blocchi](#cronologia-dei-blocchi) e la
  [riesecuzione](#rieseguire-un-comando). Copiare il comando prende l'ultima riga
  dell'intestazione del blocco.
- Vengono letti solo l'inizio (`133;C`) e la fine (`133;D`) di un comando, mai i marcatori
  del prompt, che i temi del prompt riscrivono.
- In una shell con l'integrazione, che divide da sé i propri blocchi, i marcatori che
  invia sono ignorati. Vengono letti nelle
  [shell avviate al suo interno](#shell-in-una-shell-integrata).
- I marcatori non sono autenticati: anche un file che li contiene, mostrato a schermo,
  divide i blocchi.

Per bash 4.4 o successivo, in `~/.bashrc`:

```bash
PS0='\e]133;C\a'
PROMPT_COMMAND='printf "\033]133;D;%s\007" "$?"'
```

Per zsh, in `~/.zshrc`:

```zsh
preexec() { print -n '\e]133;C\a' }
precmd() { print -n "\e]133;D;$?\a" }
```

Per disattivarlo, deseleziona **Blocchi dai marcatori standard** nella sezione **Cronologia** della
[finestra delle impostazioni](configuration.md#finestra-delle-impostazioni), oppure imposta
[`scrollback.standard_marks`](configuration.md#scrollback) su `false`. Un blocco già aperto
termina comunque al suo marcatore.

### Shell in una shell integrata

Anche una shell avviata da un comando di una shell integrata, come
`kubectl exec`, è divisa in blocchi quando invia i marcatori. Funziona anche in una
[sessione SSH](#sessioni-ssh). Le
[shell che digiti tu](#shell-digitate-in-una-shell-integrata) e quelle
aperte con [`sudo`](#shell-aperte-con-sudo),
[`su`](#shell-aperte-con-su) o [in un container](#shell-aperte-in-un-container)
non hanno bisogno di niente di tutto questo.

- **Dal suo primo comando**: il blocco del comando esterno (`su`) termina lì, e i
  blocchi successivi sono quelli della shell interna, fino alla fine del comando esterno.
- **Cosa hanno i blocchi interni**: lo stesso di una
  [shell senza l'integrazione](#shell-senza-lintegrazione).
- **Notifica**: quella del comando esterno ne annuncia la fine, con lo stato e la durata
  totale.
- **Prima della prima divisione**: con un prompt su più righe, le righe superiori restano
  alla fine del blocco del comando esterno, solo per il primo comando interno.
- Un comando che non ha mostrato nulla prima del primo marcatore non viene diviso.

nushell e fish 4 inviano i marcatori per impostazione predefinita. Un bash o uno zsh lì ha
bisogno delle righe indicate sopra nel proprio file di avvio, perché Graphene non lo
modifica:

- dopo `su`, nel `~/.bashrc` o nel `~/.zshrc` dell'utente a cui passi;
- in un container raggiunto in altro modo, nel `~/.bashrc` dell'utente dell'immagine, aggiunte nel suo `Dockerfile`
  o digitate al prompt per una sola sessione:

  ```bash
  kubectl exec -it my-pod -- bash
  PS0='\e]133;C\a'
  PROMPT_COMMAND='printf "\033]133;D;%s\007" "$?"'
  ```


### Directory corrente

Graphene legge la directory corrente dalla shell che ha avviato. Una shell eseguita al suo
interno può trovarsi altrove: comunica la sua directory con la sequenza standard OSC 7,
`file://host/percorso`, che nushell invia per impostazione predefinita (tranne su
Windows). Quella directory serve allora ai titoli dei pannelli e delle schede, alle nuove
schede e ai nuovi pannelli e ai percorsi dei blocchi.

- **Dove viene letta**: in una shell senza l'integrazione, e in una
  [shell in una shell integrata](#shell-in-una-shell-integrata), dal suo primo taglio fino
  al suo termine.
- **Solo questa macchina**: l'host deve essere vuoto, `localhost` o il nome di questa
  macchina, quindi la directory di un container o di un host remoto viene ignorata.
- **Directory in cui non si può entrare** (`/root` dopo `sudo -i`): non serve ai titoli né
  alle nuove schede, che mantengono la directory della shell avviata da Graphene.
- Si disattiva insieme ai blocchi dai marcatori standard.

Perché una bash o una zsh comunichi la sua directory, sostituite la riga che invia il
marcatore di fine:

```bash
PROMPT_COMMAND='printf "\033]133;D;%s\007\033]7;file://%s%s\007" "$?" "$HOSTNAME" "$PWD"'
```

```zsh
precmd() { print -n "\e]133;D;$?\a\e]7;file://$HOST$PWD\a" }
```

## Sessioni SSH

Digita `ssh host` come al solito in una shell integrata: i comandi eseguiti sull'host
formano blocchi, con stato, compressione, copia e ricerca nella cronologia, e
l'[editor di input](input-editor.md) funziona anche lì. Non c'è niente da installare
sull'host. Anche un `ssh` avviato dall'host mantiene l'integrazione.

- **Sull'host**: la shell di login deve essere zsh, bash o fish, e `base64` deve essere
  disponibile. La shell parte come shell di login.
- **Etichetta dell'host**: un blocco eseguito su un host mostra `utente@host` a destra
  della sua [riga di intestazione](#riga-di-intestazione), o della sua prima riga senza
  di essa, a meno che il comando arrivi fin lì. I titoli del riquadro e
  della scheda diventano `utente@host:cartella`, a meno che un programma imposti il
  proprio titolo.
- **Senza blocchi**: con un'altra shell (sh, ash, nushell...), senza `base64`, o quando
  non è possibile scrivere gli script, una nota nell'angolo dei riquadri indica **Blocchi
  non disponibili su utente@host** con il motivo, e la sessione continua normalmente. Un
  clic chiude la nota.
- **Connessione interrotta**: quando la connessione si perde al prompt dell'host (`ssh`
  termina con il codice 255), il blocco di quel prompt è segnato come fallito e conserva
  il messaggio di `ssh`. Da lì puoi [riconnetterti](#riconnessione).
- **`ssh` semplice**: `command ssh host` salta l'integrazione per una connessione. Una
  tua funzione `ssh` ha la precedenza su quella di Graphene. Una connessione con un
  comando remoto, senza terminale (`-T`, `-N`, `-W`, `-f`...), o impostata così in
  `~/.ssh/config` (`RemoteCommand`, `RequestTTY no`), non viene toccata, come
  `graphene -e ssh host`.

Ciò che viene inviato all'host dipende dalla modalità, impostata per tutti gli host o
host per host nella [sezione `[ssh]`](configuration.md#ssh) della configurazione:

| Modalità | Valore | Effetto |
|---|---|---|
| In cache (predefinita) | `"cache"` | Gli script sono copiati una volta in `~/.cache/graphene/shell-integration` sull'host e riutilizzati. Le versioni inutilizzate da 30 giorni vengono rimosse. |
| Senza tracce | `"ephemeral"` | Gli script sono inviati a ogni connessione in una cartella temporanea, rimossa all'uscita dalla shell. |
| Chiedi | `"ask"` | Si apre una finestra di dialogo alla prima connessione a un `utente@host`. |
| Disattivata | `"off"` | Nessuna integrazione: un `ssh` semplice. |

La modalità e le eccezioni per host si impostano anche nella sezione **SSH** della [finestra delle impostazioni](configuration.md#finestra-delle-impostazioni).

La finestra di dialogo offre **Conserva in cache** (`Enter`), **Senza tracce** e
**Disattiva**, e ricorda la scelta nella configurazione. `Escape` connette senza
integrazione e non ricorda nulla.

Quando `ssh` è stato avviato da un host, una riga sotto il titolo lo indica: **Richiesto
da user@host**.

### Host nella tavolozza dei comandi

La [tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi) elenca gli host di
`~/.ssh/config` come voci **Connetti a**, nel gruppo **Host SSH**; digita `ssh` per
vedere solo quelli.

- I nomi sono quelli delle righe `Host`, compresi quelli dei file inclusi (`Include`). I
  modelli (`*`, `?`, `!`) non sono elencati. Il file è letto a ogni apertura della
  tavolozza e non viene mai scritto.
- Una destinazione assente dall'elenco si può digitare dopo `ssh `, per esempio
  `ssh user@server` o `ssh ssh://user@server:2222`: la sua voce compare per prima. È una
  sola parola, quindi le opzioni non sono accettate.
- `Enter` o un clic apre l'host in una nuova scheda, con `Shift` in un riquadro a destra,
  con `Alt` (`Option` su macOS) in un riquadro sotto. Il piè della tavolozza ricorda
  questi tasti. In una scheda tmux, o quando il riquadro è troppo piccolo per essere
  diviso, si apre invece una nuova scheda.
- Il riquadro avvia la shell del profilo predefinito, senza il comando di quel profilo, e
  vi digita `ssh host`: si applica l'integrazione descritta sopra, la riga resta nella
  cronologia della shell e il riquadro rimane aperto dopo la disconnessione.
- Le regole del [cambio automatico](profiles-and-layouts.md#cambio-automatico) si applicano
  come per un `ssh` digitato: `host` corrisponde al nome elencato come al suo `HostName`,
  così `host ~ "prod*"` può dare agli host di produzione un aspetto proprio.

### Riconnessione

Quando `ssh` fallisce o la connessione si interrompe (codice di uscita 255), il blocco riceve un
pulsante **Riconnetti SSH** sotto la sua freccia di compressione. Esegue di nuovo la stessa riga di
comando `ssh`, sia che tu l'abbia digitata sia che tu abbia aperto l'host dalla tavolozza dei
comandi. Nulla viene ritentato da solo.

- Il pulsante si trova solo sull'ultimo blocco di questo tipo, e scompare appena avvii un'altra
  connessione SSH.
- La stessa azione è nella tavolozza dei comandi, e puoi assegnarle una scorciatoia con
  `ssh_reconnect` (vedi [Scorciatoie](keybindings.md)).
- Il comando viene eseguito solo a un prompt della shell in cui l'hai digitato: quella locale, o
  l'host da cui hai avviato un altro `ssh`. Come per
  [rieseguire un comando](#rieseguire-un-comando), ciò che hai digitato viene messo da parte, e un messaggio
  dice il motivo quando non si può eseguire nulla.
- Un blocco troppo basso per il pulsante non lo ha: usa la tavolozza dei comandi o la tua
  scorciatoia.
- Un comando remoto che esce esso stesso con il codice 255, seguito dall'uscita dall'host, viene
  preso per una connessione interrotta.
- Una connessione che avviene senza l'integrazione a causa delle sue opzioni (un comando remoto,
  `-N`, `-T`...) non viene proposta.

## Blocchi

Ogni blocco è una card che contiene il prompt e il comando digitato, poi il suo
output. La barra nel suo margine sinistro ne mostra lo stato:

| Colore della barra | Significato                          |
|--------------------|--------------------------------------|
| Giallo             | Il comando è in esecuzione           |
| Verde              | È terminato con successo (codice di uscita 0) |
| Rosso              | È fallito (qualsiasi altro codice di uscita) |

Finché il puntatore è nel margine sinistro di un blocco, la sua barra si allarga, anche su un
blocco senza colore di stato, il puntatore diventa una mano e un suggerimento dice che cosa
fa un clic in quel punto (vedi [Selezionare un blocco](#selezionare-un-blocco)).

Un comando fallito si riconosce anche senza i colori: la sua barra è tratteggiata. Un
interruttore sotto **Blocchi falliti**, nella sezione **Blocchi** della
[finestra delle impostazioni](configuration.md#finestra-delle-impostazioni), disattiva il
tratteggio, così come la [sezione `[blocks]`](configuration.md#blocks) della configurazione.

Mentre il comando è in esecuzione, l'avanzamento che comunica (vedi
[Schede e riquadri](tabs-and-panes.md#avanzamento)) viene disegnato anche sul bordo
inferiore della sua card.

I programmi a schermo intero (`vim`, `htop`, `less`...) funzionano come al solito; il
loro schermo non è diviso in blocchi.

## Riga di intestazione

Sopra il comando, ogni blocco che ne esegue o ne ha eseguito uno ha una riga di
intestazione. Un prompt vuoto e una riga abbandonata con `Ctrl+C` non ce l'hanno.

| Elemento         | Mostrato                                                         |
|------------------|------------------------------------------------------------------|
| Codice di uscita | Quando il comando è fallito, come `✗ 1`, a sinistra              |
| Durata           | Quando è durato 1 s o più, come `42 s` o `2 min 13 s`; avanza mentre il comando è in esecuzione |
| Ora di avvio     | Quando è stato avviato il comando, dopo la durata, come `14:32`, con la data se non è oggi |

La freccia di compressione, l'icona e il nome del [segnalibro](#segnalibri) e
l'[host](#sessioni-ssh) di un blocco remoto sono a destra di questa riga. Quando la
finestra è troppo stretta, viene omessa prima l'ora di avvio, poi la durata, e il codice
di uscita resta. Un blocco più alto della finestra tiene in vista la riga di intestazione
e il comando mentre il suo output scorre.

Quando il puntatore è sopra un blocco, a destra di questa riga compaiono anche dei
pulsanti, ciascuno con il suo suggerimento:

| Pulsante                          | Cosa fa                                              |
|-----------------------------------|------------------------------------------------------|
| **Riesegui il blocco**            | [Riesegue il comando](#rieseguire-un-comando) di questo blocco; sbiadito quando non è possibile, con il motivo nel suggerimento, e assente mentre il comando è in esecuzione |
| **Copia il comando del blocco**   | Copia il comando di questo blocco                    |
| **Copia l'output del blocco**     | Copia l'output di questo blocco; assente mentre il comando è in esecuzione, e per un comando senza output |
| **Menu del blocco** (`⋯`)         | Apre sotto il pulsante solo le azioni di questo blocco; il clic destro propone anche quelle del pannello |

Alla loro destra, una casella [seleziona il blocco](#selezionare-un-blocco).

Finché un blocco è [monitorato](#rieseguire-a-ogni-modifica), la sua riga di intestazione riporta
**Monitorato**, con a destra un pulsante quadrato che interrompe il monitoraggio, visibile con o
senza il puntatore. La riga c'è per questo blocco anche con tutti i suoi elementi disattivati.

I pulsanti di copia prendono solo questo blocco, qualunque sia la selezione.

L'ora di avvio è fornita dalla shell, quindi resta quando si riprende una finestra; su un
host remoto segue l'orologio di quell'host. Senza di essa (Bash precedente alla 4.2),
Graphene usa il proprio orologio, e un comando ancora in esecuzione in una finestra ripresa non mostra la durata.

Ogni elemento ha un interruttore nella sezione **Blocchi** della
[finestra delle impostazioni](configuration.md#finestra-delle-impostazioni), e nella
[sezione `[blocks]`](configuration.md#blocks) della configurazione. Con tutti
disattivati, la riga di intestazione scompare, e la freccia, il segnalibro e l'host sono
sulla prima riga del comando.

## Comandi falliti

Quando uno degli errori più comuni interrompe un comando, una o due frasi sotto il suo
blocco dicono che cosa è successo, senza l'assistente e senza inviare nulla da nessuna
parte. Quando un comando aiuta a capire, è scritto sotto con due pulsanti:
**Inserisci** lo mette nel prompt, dove nulla viene eseguito finché non premi `Invio`, e
**Esegui** lo avvia subito; ciò che avevi digitato viene messo da parte e torna al prompt
successivo. **Esegui** manca quando il comando non sta nel riquadro o contiene caratteri
nascosti, e quando la shell non può mettere da parte la riga digitata.

| Errore                         | Comando suggerito                                            |
|--------------------------------|--------------------------------------------------------------|
| Comando non trovato            | Una ricerca di pacchetto, con `apt`, `dnf`, `pacman`, `zypper` o `brew`, quello che hai |
| Permesso negato                | `chmod +x` per uno script avviato con il suo percorso, altrimenti `ls -l` |
| File o cartella mancante       | `ls -la` della cartella che dovrebbe contenerlo              |
| Porta già in uso               | `ss` su Linux, `lsof` su macOS, per trovare il programma che la usa |
| Disco pieno                    | `df -h`                                                      |

La spiegazione compare solo sotto l'ultimo comando fallito e scompare quando ne è stato
eseguito un altro (una riga vuota o `Ctrl+C` la lasciano). È nascosta finché il suo blocco
è [compresso](#compressione) e sotto i programmi a schermo intero. Il suo testo non fa
parte dell'output: non si può selezionare, e copie, esportazioni e `graphene ctl` lo
escludono. I pulsanti si possono premere solo nel prompt.

- Gli errori sono riconosciuti dal codice di uscita e dai messaggi della shell e del
  sistema in inglese, francese, spagnolo, tedesco e italiano. Senza certezza, non viene
  mostrato nulla.
- Dopo un comando eseguito su un [host remoto](#sessioni-ssh), non vengono proposti né la
  ricerca di pacchetti né il comando per le porte, perché quel sistema è sconosciuto.
- Serve l'[integrazione con la shell](#integrazione-con-la-shell), come per i blocchi stessi.
- `help.tips = false`, o **Suggerimenti e spiegazioni** nelle impostazioni, le
  disattiva (vedi [Configurazione](configuration.md#help)).

## Selezionare un blocco

| Per fare questo                               | Con                                                                |
|-----------------------------------------------|--------------------------------------------------------------------|
| Selezionare un blocco                         | Clic sulla sua intestazione o barra di stato                       |
| Selezionare un intervallo di blocchi          | `Shift` + clic su un’intestazione o barra di stato                 |
| Aggiungere o togliere un blocco               | `Ctrl` + clic (`Cmd` su macOS) su un’intestazione o barra di stato |
| Aggiungere o togliere un blocco               | Clic sulla sua casella; `Shift` + clic seleziona un intervallo     |
| Selezionare il blocco precedente / successivo | `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown`                        |
| Aggiungere o togliere un blocco | **Seleziona il blocco** / **Deseleziona il blocco** nel sottomenu **Blocco** del menu del clic destro |
| Selezionare un intervallo di blocchi | **Seleziona fino a qui** nel sottomenu **Blocco** |
| Selezionare tutti i blocchi | **Seleziona tutti i blocchi** nella tavolozza dei comandi |
| Deselezionare tutto | **Deseleziona tutto** nel sottomenu **Blocco**, nel menu del clic destro fuori da un blocco o nella tavolozza dei comandi |

La riga di intestazione è cliccabile fuori dalla sua casella, dai pulsanti e dalle icone. Trascinando da essa
se ne seleziona il testo, anche con `Shift`, che estende la selezione del testo.

Sulla riga di intestazione del blocco sotto il puntatore compare una casella, alla sua
estremità destra, subito prima della freccia di piegatura. Appena un blocco è selezionato, tutti i blocchi mostrano la loro casella,
spuntata su quelli selezionati. Un clic aggiunge il blocco alla selezione o lo toglie, e
`Shift` + clic seleziona tutti i blocchi dall'ultimo cliccato fino a questo. Senza riga di
intestazione, le caselle compaiono solo mentre dei blocchi sono selezionati, alla fine
della prima riga di ogni blocco, sopra le sue ultime tre colonne. Il prompt e i programmi a
schermo intero non ne hanno, e una finestra troppo stretta per la casella accanto al codice
di uscita la omette.

Finché ci sono blocchi selezionati, una barra in fondo al riquadro ne mostra il numero,
con tre pulsanti. **Copia** copia il testo dei blocchi selezionati, **Esporta** apre la
[finestra di esportazione](#esportare-blocchi) su di essi, ed è disattivato finché nessuno ha un
comando terminato, e **Annulla** deseleziona tutto. La barra galleggia sulle ultime righe
senza spostarle, e un programma che usa il mouse non riceve nessuno dei suoi clic.

Anche il blocco corrente, l'ultimo del riquadro (il comando in esecuzione o il prompt
in attesa di input), può essere selezionato: `Ctrl+Shift+PageDown` ci arriva
dall'ultimo blocco terminato, e lo seleziona direttamente quando nessun blocco è
selezionato. Sul blocco corrente, `Ctrl+Shift+PageDown` non fa altro. Mentre il suo
comando è in esecuzione, il comando può essere copiato, ma il suo output solo quando il
comando è terminato. Al prompt, non c'è nulla da copiare.

`Shift` + clic seleziona tutti i blocchi dall'ultimo cliccato (senza `Shift`) fino a
questo. `Ctrl` + clic (`Cmd` su macOS) aggiunge un blocco alla selezione, o lo toglie. Un clic semplice
torna a un solo blocco, come una scorciatoia di navigazione, che parte dall'ultimo
blocco cliccato.

Il menu del clic destro di un blocco, e il menu del pulsante della sua riga di
intestazione, offrono le stesse cose senza la tastiera. Entrambi iniziano con **Copia il
comando del blocco**, **Copia l'output del blocco** e **Copia il blocco** (il comando, poi il suo output), per un blocco terminato, e
raggruppano il resto in sottomenu: **Blocco** (rieseguire, copiare, esportare, comprimere,
vista strutturata, filtro, segnalibro e selezione), **Dati** (le copie di una [vista
strutturata](#vista-strutturata)) e **Assistente**. **Seleziona il blocco** lo aggiunge
alla selezione. **Seleziona fino a qui** seleziona dall'ultimo blocco cliccato o
selezionato dal menu, ed è disattivato finché non ce n'è uno. **Seleziona tutti i
blocchi** prende i blocchi terminati e il comando in esecuzione. Queste due azioni non
hanno scorciatoie: si può assegnarne una con `select_all_blocks` e `clear_block_selection`
(vedere [Scorciatoie da tastiera](keybindings.md)).

Le scorciatoie di copia e compressione agiscono sui blocchi selezionati. Senza un blocco
selezionato, agiscono sull'ultimo blocco terminato. Con più blocchi, i testi copiati
vengono messi uno dopo l'altro, dal più vecchio al più recente, e la compressione li
comprime tutti, o li espande tutti quando non ne resta nessuno da comprimere. Un clic
destro su un blocco selezionato applica il menu a tutta la selezione; su un altro
blocco, solo a quello.

## Copiare un comando o il suo output

| Copiare                                | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| Il comando del blocco                  | `Ctrl+Shift+Alt+C`, o **Copia il comando del blocco** nel menu del clic destro |
| L'output del blocco                    | `Ctrl+Shift+Alt+O`, o **Copia l'output del blocco** nel menu del clic destro |
| Il comando e il suo output             | **Copia il blocco** nel menu del clic destro                                 |

Anche i [pulsanti della riga di intestazione](#riga-di-intestazione) li copiano, con il mouse.

Il testo va negli appunti, ripulito come qualsiasi copia (vedi
[Selezione e appunti](selection-and-clipboard.md#cosa-viene-copiato)).

L'assistente può essere interrogato su un blocco: vedi [Da un blocco](assistant.md#da-un-blocco).

## Rieseguire un comando

**Riesegui il blocco**, nel sottomenu **Blocco** del menu del clic destro, nella palette dei comandi o tra i
[pulsanti della riga di intestazione](#riga-di-intestazione), riesegue al prompt il comando di un
blocco. Non ha una scorciatoia: puoi assegnarne una a `rerun_block` (vedi
[Scorciatoie](keybindings.md)). Agisce su un solo blocco: se ne sono selezionati diversi, il più
recente; senza selezione, l'ultimo blocco terminato.

Ciò che hai scritto al prompt viene messo da parte e torna al successivo, e il comando entra nella
cronologia della shell come se lo avessi scritto.

Non è disponibile, e il menu e il pulsante dicono perché, quando:

- la shell non è in attesa al prompt, o non ha un'integrazione in grado di mettere da parte ciò che è
  stato scritto;
- il blocco non ha un comando: un prompt vuoto o una riga abbandonata con `Ctrl+C`;
- il prompt è su un [host](#sessioni-ssh) diverso da quello su cui è stato eseguito il comando;
- il comando contiene caratteri nascosti o di controllo, o più righe che la shell eseguirebbe una per
  una.

La palette dei comandi lo elenca solo quando può essere eseguito.

### Nella directory del blocco

Quando il prompt non è più nella directory in cui il comando è stato eseguito, una finestra di dialogo
chiede dove eseguirlo:

- **Directory originale** (`Invio`) lo esegue lì. Nessun `cd` compare, né nel terminale né nella
  cronologia della shell, e al prompt successivo la shell è di nuovo nella directory corrente, con la
  sua directory precedente (`cd -`) e il codice di uscita del comando. Un `cd` fatto dal comando
  stesso viene quindi annullato.
- **Esegui qui** lo esegue nella directory corrente.
- **Annulla** (`Esc`) non esegue nulla.

Se non si può entrare nella directory, per esempio perché è stata eliminata, non viene eseguito nulla
e un messaggio lo segnala.

Una shell avviata prima di questa versione di Graphene, o con l'incollaggio tra parentesi disattivato,
non può passare a un'altra directory per un solo comando: la finestra propone allora solo **Esegui
qui**. Con bash il prompt non viene ridisegnato dopo il cambio di directory, quindi davanti al comando
mostra ancora la directory corrente; il blocco registra quella giusta. zsh non esegue i tuoi hook di
cambio directory (`chpwd`, e `direnv` con essi) per questo cambio.

## Rieseguire a ogni modifica

**Riesegui il blocco a ogni modifica**, nel sottomenu **Blocco** del menu del clic destro o nella palette dei comandi,
riesegue il comando di un blocco ogni volta che un file cambia, per tenere aggiornato il risultato di
test o di una compilazione. Non ha una scorciatoia: puoi assegnarne una a `watch_block`, e a
`stop_watch` per interrompere.

Una finestra chiede:

- la **directory monitorata**, quella in cui il comando è stato eseguito se non ne scrivi un'altra.
  Un percorso relativo parte da lì, e `~` è la tua cartella personale;
- che cosa **ignorare anche**: modelli scritti come in un `.gitignore`, uno per riga, per esempio
  `*.md` e poi `dist/`.

`Tab` passa da un campo all'altro ed `Esc` annulla. `Invio` avvia dal campo della directory; nei
modelli aggiunge una riga, e `Ctrl+Invio` (`Cmd+Invio` su macOS) avvia. Il comando viene eseguito subito,
poi dopo ogni modifica, quando i file sono fermi da un quinto di secondo. Le modifiche fatte mentre è
in esecuzione danno una sola esecuzione in più dopo. Ogni esecuzione avviene nella directory del
blocco, come con [**Directory originale**](#nella-directory-del-blocco), ed è un comando come gli
altri: entra nella cronologia della shell.

Sotto il blocco di partenza, che resta, le esecuzioni hanno un solo blocco: ognuna sostituisce il
blocco della precedente appena parte, e resta compressa se quello lo era. Un'esecuzione con un
[segnalibro](#segnalibri) viene conservata. Le esecuzioni sostituite non tornano quando la finestra
viene staccata e poi ripristinata, ma la [cronologia dei blocchi](#cronologia-dei-blocchi) registra
ognuna di esse quando è attiva.

I file esclusi dai `.gitignore` sono ignorati, come tutto il contenuto di `.git`.

Un comando che scrive in un file monitorato, come un formattatore o una compilazione il cui risultato
non è ignorato, viene rieseguito di continuo. Interrompi il monitoraggio, poi riavvialo con questo
file in **Ignora anche**.

La dicitura **Monitorato** è sul blocco dell'ultima esecuzione. Il monitoraggio si interrompe:

- con il suo pulsante, **Interrompi il monitoraggio** in cima al menu del clic destro, ovunque si clicchi nel riquadro, o nella palette;
- appena scrivi, incolli, rilasci un file o invii tasti nel pannello;
- quando lo schermo viene cancellato (`clear`, `Ctrl+L`, o un comando monitorato che lo cancella);
- quando la shell cambia host, con `ssh` o tornando indietro;
- quando il pannello viene chiuso, o la finestra staccata o ripristinata;
- quando la directory monitorata viene rimossa, o i file non possono più essere monitorati; su Linux
  un albero grande può raggiungere il limite di sistema dei file monitorati
  (`fs.inotify.max_user_watches`).

Si possono monitorare solo blocchi locali, da un prompt locale. Un'esecuzione aspetta che la shell
sia al prompt.

La notifica di un comando lungo (vedi [Notifiche](configuration.md#notifications)) per un'esecuzione monitorata
viene inviata solo quando si passa da un successo a un errore, o viceversa.

## Esportare blocchi

`Ctrl+Shift+Alt+S`, o **Esporta blocco…** nel sottomenu **Blocco** del menu del clic destro (**Esporta N blocchi…** con più blocchi selezionati), apre una finestra che
copia o salva i blocchi selezionati, o l'ultimo terminato, nell'ordine del terminale.
Ogni blocco
contiene il suo comando dopo un `$` (mai il prompt), tutto il suo output, nient'altro.
Un comando in esecuzione non si esporta. Ciò che [nasconde](#nascondere-i-segreti) non
compare.
In un'immagine, la barra di ogni blocco mantiene il colore del suo stato.

| Formato                                | Cosa va negli appunti                               |
|----------------------------------------|-----------------------------------------------------|
| **Markdown**                           | Il testo in blocchi di codice                       |
| **HTML**                               | Testo formattato con i colori del tema; un editor di testo riceve il testo semplice |
| **Testo ANSI**                         | Il testo con le sue sequenze di colore              |
| **Immagine PNG**                       | Un'immagine dei blocchi con i colori del tema       |

La finestra mostra un'anteprima del formato scelto e si apre sull'ultimo formato copiato
o salvato, Markdown la prima volta. **Copia** la chiude. **Salva…** chiede un file nella
finestra di dialogo del sistema, proposto come `graphene-export.md`, `.html`, `.ansi` o
`.png`, vi scrive il formato mostrato e chiude la finestra; un file che non si può
scrivere viene segnalato nella finestra. `Escape` o **Chiudi** lascia gli appunti e i tuoi
file com'erano. Un'immagine troppo grande per la scheda grafica non viene disegnata:
esporta meno blocchi o scegli un formato testuale.

### Nascondere i segreti

**Nascondi i segreti**, spuntata la prima volta, sostituisce i token, le chiavi e le password dei
comandi e del loro output con `[secret 1]`, `[secret 2]`…, con lo stesso numero per lo stesso
valore. Vale per l'anteprima e per tutti i formati, immagine compresa, e la finestra ricorda la
tua scelta come il formato. Il contenuto delle immagini mostrate in un output non viene nascosto. Le [regole](configuration.md#secrets) che riconoscono i segreti si possono modificare e completare.

**Nascondi la mia identità**, non spuntata la prima volta e ricordata allo stesso modo,
sostituisce il tuo nome utente con `[user]`, il nome della macchina con `[host]` e la tua
cartella personale con `~`. Per i blocchi di un host remoto sono nascosti anche il suo utente,
la sua macchina e la sua cartella personale; un blocco esportato dalla
[cronologia](#cronologia-dei-blocchi) non ha una cartella personale remota, che non viene
registrata. I nomi sono cercati come parole intere, con le stesse maiuscole; `root` e i nomi
di meno di tre caratteri restano come sono.

L'anteprima dei formati di testo sottolinea ciò che è nascosto, e puoi correggerlo:

| Per                                              | Fai così                                          |
|--------------------------------------------------|---------------------------------------------------|
| Leggere il valore originale                      | Punta una parte sottolineata                      |
| Mostrare il valore, poi sottolineato a tratti    | Cliccala                                          |
| Nasconderlo di nuovo                             | Clicca il valore sottolineato a tratti            |
| Nascondere un passaggio                          | Selezionalo, poi **Nascondi la selezione**        |

Una correzione vale per tutte le occorrenze del valore, in tutti i formati, e solo per
l'esportazione in corso: la successiva riparte dalle due caselle. L'immagine non si corregge:
fai la correzione da un formato di testo, poi scegli **Immagine PNG**.

Il rilevamento non trova tutto: controlla l'anteprima prima di condividere. Copiare un comando o
il suo output fuori da questa finestra non nasconde nulla.

## Confrontare i blocchi

Per vedere che cosa è cambiato tra due esecuzioni, per esempio due lanci di test o due piani,
seleziona i due blocchi (`Ctrl` + clic sulle loro righe di intestazione, `Cmd` su macOS), poi
scegli **Confronta gli output** nel sottomenu **Blocco** del menu del clic destro, o nella
tavolozza dei comandi. Si possono selezionare insieme solo due comandi terminati dello stesso
riquadro.

Un solo blocco terminato si confronta in altri due modi, dagli stessi punti:

- **Confronta con l'esecuzione precedente** lo confronta con l'ultima esecuzione precedente,
  nello stesso riquadro, dello stesso comando, nella stessa cartella e sullo stesso host.
  Quando il riquadro non ne ha, viene cercata nella
  [cronologia dei blocchi](#cronologia-dei-blocchi), se è attiva, e un messaggio segnala
  quando non ce n'è nemmeno lì. Senza la cronologia, la voce del menu è disattivata quando il
  riquadro non ha un'esecuzione precedente; con una scorciatoia, un messaggio lo segnala.
- **Segna per il confronto** su un blocco, poi **Confronta con il blocco segnato** su un
  altro, confronta i due, anche da un altro riquadro o da un'altra scheda della finestra. Una
  finestra conserva un solo segno: segnare un altro blocco lo sostituisce, e scompare con il
  suo blocco (riquadro chiuso, blocco uscito dalla cronologia di scorrimento o eliminato dalla finestra della cronologia).

Le esecuzioni di sessioni passate si segnano e si confrontano anche dalla
[finestra della cronologia](#finestra-della-cronologia).

Dalla tavolozza dei comandi o da una scorciatoia, queste azioni agiscono sul blocco
selezionato, altrimenti sull'ultimo terminato. Nessuna di esse ha una scorciatoia
predefinita: assegnane una a `compare_blocks`, `compare_previous`, `mark_for_compare` e
`compare_with_marked` (vedi [Scorciatoie da tastiera](keybindings.md)).

Il confronto si apre in una scheda propria, chiamata `Diff:` seguito dal comando del blocco
più recente. Il blocco più vecchio è a sinistra dell'intestazione e il più recente a destra,
ognuno con comando, cartella, host, ora di avvio, codice di uscita e durata. Sotto, una barra
mostra le righe aggiunte (`+`) e rimosse (`−`) e contiene i pulsanti, poi viene la differenza
tra i due output:

- Una riga rimossa inizia con `-`, una aggiunta con `+`; in una riga modificata i caratteri
  cambiati sono evidenziati.
- I tratti identici sono compressi, tranne tre righe attorno a ogni differenza: fai clic su
  "n righe identiche" per espanderne uno.
- Si confrontano solo gli output, senza i colori né gli spazi finali. Le righe non vanno a
  capo: scorri di lato, o usa le frecce, `PageUp`, `PageDown`, `Home` e `End`.

La barra offre anche:

| Pulsante | Cosa fa |
|-----------------------------|-----------------------------------------------------------------|
| **Precedente** / **Successiva** | Va alla differenza precedente o successiva, segnata alla sua sinistra, come `p` e `n`. Il conteggio accanto indica su quale sei |
| **Unificata** / **Affiancata** | Mette le righe rimosse sopra quelle aggiunte in una colonna, oppure l'output precedente a sinistra e il più recente a destra, che scorrono insieme di lato. La scelta viene ricordata |
| **Scambia i lati** | Mette ogni output al posto dell'altro: ciò che era aggiunto appare rimosso |
| **Ignora date, durate, identificativi** | Esclude dal confronto ciò che cambia da un'esecuzione all'altra. Disattivata all'inizio; la scelta viene ricordata |
| **Copia il diff** | Copia tutto il confronto come diff unificato, dal lato sinistro a quello destro, ciascuno indicato con il suo comando e l'ora di avvio. Non c'è nulla da copiare quando gli output sono identici |

Con **Ignora date, durate, identificativi** selezionata, le righe sono confrontate senza:

- le date (`2027-01-31`, `31/01/2027`, formato syslog `Jan  3 08:09:10`) e gli orari, con la
  frazione e il fuso orario;
- le durate, come `450ms`, `1.23s`, `2m 3s` o `4.5 seconds`;
- gli identificativi: UUID, indirizzi `0x…`, hash di almeno sette caratteri esadecimali che
  mescolano cifre e lettere, e identificativi di processo (`pid=123`, o tre o più cifre tra
  parentesi quadre, come `sshd[1234]`).

Le righe che differiscono solo per questi valori appaiono identiche (la vista unificata mostra
il testo del lato più recente), e in una riga modificata non vengono evidenziati. Il
riconoscimento è integrato: non ha impostazioni, e un valore che non riconosce resta una
differenza.

Il diff copiato contiene le righe così come sono state scritte, con tre righe identiche intorno
a ogni differenza, compresse o no sullo schermo. Con il rumore ignorato contiene solo le
differenze mostrate, quindi `patch` non può applicarlo.

La [cronologia](#cronologia-dei-blocchi) nasconde i segreti che riconosce prima di
scriverli. Quando un lato viene da essa, sono nascosti anche nell'altro, perché non contino
come differenze, e la scheda lo segnala.

Confrontare di nuovo gli stessi due blocchi mostra la loro scheda. Un confronto conserva una
copia dei due blocchi, quindi chiudere il loro riquadro non lo cambia. Chiudilo come una
scheda, con la sua `×`, un clic centrale o la scorciatoia di chiusura scheda; non viene
riaperto con la finestra.

## Compressione

Un blocco compresso nasconde il suo output dietro un'unica riga "n righe nascoste".

| Per fare questo                        | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| Comprimere / espandere un blocco       | Clic sulla freccia in alto a destra della sua card, `Ctrl+Shift+Z`, o **Comprimi il blocco** / **Espandi il blocco** nel sottomenu **Blocco** |
| Espandere un blocco compresso          | Clic sulla sua riga "n righe nascoste"              |
| Comprimere tutti i blocchi terminati, o espanderli tutti | `Ctrl+Shift+Alt+Z`                |

Un output più alto della finestra viene compresso automaticamente quando il suo comando
termina. Espandilo per leggerlo.

## Segnalibri

Aggiungete un segnalibro a un blocco per ritrovarlo in una cronologia lunga e conservarlo quando la cronologia è piena.

| Per                                    | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| Contrassegnare un blocco o rimuoverne il segnalibro | Clic sull'icona a nastro a sinistra della freccia, `Ctrl+Shift+M`, o **Aggiungi segnalibro al blocco** / **Rimuovi segnalibro** nel sottomenu **Blocco** |
| Selezionare il blocco contrassegnato precedente / successivo | `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown` |
| Elencare i blocchi con segnalibro                            | `Ctrl+Alt+B`                            |
| Dare un nome a un segnalibro | **Dai un nome al segnalibro** nel sottomenu **Blocco** o nella tavolozza dei comandi, o doppio clic sul nome |

L'elenco mostra i blocchi contrassegnati del riquadro, il più recente per primo: il
nome, o il comando, con il suo stato. Digita per filtrare per nome o comando, poi
premi `Enter` per andare al blocco.

L'icona compare sulla card sotto il puntatore e resta, piena, su un blocco contrassegnato. Senza un blocco selezionato, `Ctrl+Shift+M` agisce sull'ultimo blocco terminato. Il comando in corso si contrassegna con la sua icona o una volta selezionato; il segnalibro resta quando termina. Un prompt vuoto non ha nulla da contrassegnare.

Senza un blocco selezionato, `Ctrl+Alt+PageUp` seleziona il blocco contrassegnato più recente. All'ultimo blocco contrassegnato in una direzione, la scorciatoia non fa nulla.

I blocchi contrassegnati non contano nella cronologia: hanno un limite proprio, pari a [`scrollback.lines`](configuration.md#scrollback), così un output grande non può eliminarli. Oltre quel limite, il blocco contrassegnato più vecchio viene scartato. Rimuovere un segnalibro non scarta nulla sul momento. I segnalibri, i loro nomi e i loro blocchi tornano quando una finestra viene ripresa (vedi [Schede e riquadri](tabs-and-panes.md)) e scompaiono con il loro riquadro. Un segnalibro aggiunto meno di un secondo prima di un crash può andare perso, così come i blocchi contrassegnati più vecchi di un riquadro oltre 32 MiB di output (soprattutto immagini) e un'immagine inviata per la prima volta in un blocco eliminato.

Un segnalibro può avere un nome, facoltativo: contrassegnare non lo chiede mai. Il nome si scrive in un riquadro come quello per rinominare una scheda e compare in alto a destra della card, accanto all'icona, anche su un blocco compresso; se manca spazio viene troncato con `…`. Dare un nome a un blocco non contrassegnato lo contrassegna. Un nome vuoto lascia il segnalibro senza nome, e rimuovere il segnalibro lo cancella.

Un [trigger](triggers.md#segnalibri) può anche contrassegnare un blocco quando l'output del suo comando corrisponde a un modello.

## Vista strutturata

Quando l'output di un comando è JSON, JSON Lines, YAML, TOML, CSV, TSV o una
tabella allineata in colonne (`ps`, `docker ps`, `kubectl get`), la sua riga di comando
mostra un'etichetta con il formato. La vista sostituisce l'output nel blocco e segue i
colori del tema: un albero per i documenti, con il primo livello espanso, una tabella per
le righe. Compressione, scorrimento, selezione e ricerca funzionano come nel testo.

| Per | Con |
|---|---|
| Mostrare la vista strutturata | Fare clic sull'etichetta (`JSON`, `CSV`, `Tabella`...), `Ctrl+Shift+J` o **Mostra come JSON** nel sottomenu **Blocco** |
| Tornare al testo | Fare clic sull'etichetta **Testo**, `Ctrl+Shift+J` o **Mostra il testo** nel sottomenu **Blocco** |
| Comprimere o espandere un nodo | Clic sulla sua riga `▸` / `▾` |
| Ordinare una colonna: crescente, decrescente, nessuno | Clic sulla sua intestazione |
| Filtrare le righe o i nodi | Clic sulla riga **Filtro:** in cima alla vista, poi digitare |

Senza un blocco selezionato, `Ctrl+Shift+J` agisce sull'ultimo blocco terminato. Ogni
blocco si apre come testo. Per un output di oltre 1 MiB l'etichetta riporta `⚠`: la vista
può essere lenta.

### Mentre il comando è in esecuzione

CSV, TSV, JSON Lines e le tabelle allineate si leggono riga per riga: la loro etichetta
compare appena sono stampate due righe complete, e una vista aperta segue l'output, al
massimo quattro volte al secondo. I documenti JSON, YAML e TOML sono proposti solo al
termine del comando. La vista resta allora aperta, con le sue compressioni, l'ordinamento e
il filtro, se l'output intero ha lo stesso formato; altrimenti si chiude. Fare clic
sull'etichetta del comando in corso, o selezionarne il blocco per usare `Ctrl+Shift+J`.

I numeri si ordinano per valore, il testo senza distinguere le maiuscole, le celle vuote per
ultime. Il filtro ignora le maiuscole: una tabella conserva le righe con una cella che
contiene il testo, un albero i nodi la cui chiave o il cui valore lo contiene, sotto i
genitori espansi. Finché il filtro ha la tastiera, nulla di ciò che si digita arriva alla
shell; `Esc`, `Invio` o un clic altrove la restituiscono. Altrove nella vista, un clic
seleziona il testo come sempre. Chiudendo la vista si perdono le compressioni,
l'ordinamento e il filtro.

Un clic destro nella vista, poi **Dati**, copia ciò che sta sotto il puntatore, o tutto l'output:

| Voce | Su un albero | Su una tabella |
|---|---|---|
| Copia valore | Il valore del nodo, in JSON compatto per un oggetto o un array | La cella |
| Copia riga | - | Il record, così com'è scritto nell'output |
| Copia sottoalbero | L'oggetto o l'array, in JSON indentato | - |
| Copia percorso | Il suo percorso in sintassi `jq` (`.items[0].name`) | - |
| Copia tutto | L'output, così com'è scritto | L'output, così com'è scritto |
| Esporta dati | JSON, YAML, TOML, CSV o Markdown, negli appunti | Uguale |

Esporta dati elenca solo le conversioni possibili: TOML richiede un oggetto alla radice e
nessun `null`, CSV una tabella o un elenco di oggetti o elenchi non annidati. Con un
ordinamento o un filtro, le ultime due voci si sdoppiano: **come visualizzato** (le righe
filtrate nell'ordine scelto, o i nodi filtrati, nel formato dell'output) e **completo**
(nell'ordine dell'output). Un output di oltre 1 MiB viene convertito in background, poi
arriva negli appunti.

## Filtrare un output

Restringete l'output di un comando senza rieseguirlo con `| grep` o `| jq`: la sua riga di
comando mostra un'etichetta **Filtra** quando l'output ha almeno due righe, o è JSON. Il filtro
sostituisce l'output nel blocco, con una riga per passaggio e poi le righe che li superano
tutti, con i loro colori. L'output in sé resta com'era.

| Per | Fate così |
|---|---|
| Aprire il filtro | Cliccate sull'etichetta **Filtra**, `Ctrl+Shift+L`, o **Filtra l'output** nel sottomenu **Blocco** |
| Tornare al testo | Cliccate sull'etichetta **Testo**, `Ctrl+Shift+L`, o **Mostra il testo** nel sottomenu **Blocco** |
| Aggiungere un passaggio di testo | `Invio`, o cliccate su **+ testo** |
| Aggiungere un passaggio jq, su JSON o JSON Lines | Cliccate su **+ jq** |
| Rimuovere un passaggio | Cliccate sul suo `×` |
| Tenere o escludere le righe trovate | Cliccate su **tieni** / **escludi** |
| Leggere il modello come regex | Cliccate su `.*` |
| Distinguere maiuscole e minuscole | Cliccate su `Aa` |
| Mostrare righe intorno a ogni risultato | Cliccate su **prima** o **dopo**, poi scrivete un numero |
| Andare al campo successivo o precedente | `Tab`, `Shift+Tab` |
| Restituire la tastiera alla shell | `Esc`, o cliccate altrove |
| Copiare le righe mostrate | **Copia il risultato** nel sottomenu **Blocco** del blocco |
| Copiare il comando di shell equivalente | **Copia come comando** nel sottomenu **Blocco** del blocco |

Ogni passaggio filtra ciò che lascia il precedente, come una catena di `grep`. Un
passaggio cerca il testo così com'è, senza distinguere maiuscole e minuscole, a meno che
`.*` o `Aa` siano attivi; un interruttore attivo è evidenziato. **prima** e **dopo** sono
i `-B` e `-A` di `grep`: i gruppi di righe che non si toccano sono separati da `--`. Una
riga spezzata dal terminale conta come una sola. Un passaggio con il modello vuoto viene
ignorato, come uno con una regex non valida, con il motivo sulla sua riga. Il contatore
sotto i passaggi indica quante righe restano.

Il filtro di un comando in esecuzione (`tail -f`, una compilazione) segue il suo output: le
righe che passano compaiono man mano che vengono scritte, esclusa la riga ancora in
scrittura, e il filtro resta quando il comando termina. Un blocco alla sua fine segue le
righe nuove; scorso verso l'alto, resta dov'è. Modificare un passaggio riporta alla fine.
Non c'è filtro mentre un programma a schermo intero usa lo schermo alternativo (`vim`,
`less`), né senza l'[integrazione con la shell](#integrazione-con-la-shell), che distingue i
comandi.

Senza un blocco selezionato, `Ctrl+Shift+L` agisce sull'ultimo blocco terminato, o sul
comando in esecuzione quando non ce n'è. Finché un
campo del filtro ha la tastiera, nulla di ciò che scrivete va alla shell. La selezione e la
ricerca lavorano sulle righe mostrate; la copia dell'output del blocco, la sua
esportazione e l'assistente usano sempre l'output intero. I passaggi durano quanto il
blocco, anche a filtro chiuso, e nulla di essi viene scritto su disco. Un blocco mostra il
suo filtro o una [vista strutturata](#vista-strutturata), non entrambi.

**Copia come comando** fornisce il comando del blocco seguito da un `grep` o un `jq` per passaggio, da
rieseguire o da mettere in uno script: `make 2>&1 | grep -F -i error | grep -F -v -i warning`.
Un passaggio letterale si scrive `grep -F`, una regex `grep -E`, un passaggio jq `jq '...'`. Più comandi (`;`, `&&`,
`||`, `&`, più righe) vengono prima raggruppati, con `{ ...; }`, o `begin; ...; end` quando
la shell del pannello è fish. La voce è in grigio quando il comando non è noto. Controllate
una regex prima di fidarvi: il filtro non legge esattamente la sintassi di `grep -E` (`\d`,
per esempio, è una cifra nel filtro ma non per `grep -E`).

### I passaggi jq

Su un output riconosciuto come JSON o JSON Lines, **+ jq** aggiunge un passaggio che esegue
un programma [jq](https://jqlang.org/manual/), come
`.items[] | select(.size > 10) | .name`. Non serve avere jq installato. Il passaggio legge
ciò che lasciano i passaggi precedenti, come una sequenza di valori JSON, e scrive JSON
indentato, senza i colori dell'output; i passaggi di testo successivi filtrano quel testo.
I programmi vengono rieseguiti mentre scrivete: uno incompleto o non valido viene ignorato,
con il motivo sulla sua riga, come uno che fallisce senza scrivere nulla.

Finché il risultato è JSON, l'etichetta di formato della riga di comando (`JSON`,
`JSON lines`) lo apre nella [vista strutturata](#vista-strutturata); più valori compaiono
come un elenco. Cliccate di nuovo sull'etichetta, o premete `Ctrl+Shift+J`, per tornare al
filtro.

Su un comando in esecuzione, un passaggio jq attende finché il JSON è incompleto: mantiene
l'ultimo risultato e lo segnala sulla sua riga. **+ jq** è proposto solo quando l'output è
riconosciuto come JSON: per un unico documento JSON, al termine del comando.

I programmi sono eseguiti da [jaq](https://gedenkt.at/jaq/manual/), che differisce da jq in
alcuni punti:

- una definizione non può richiamare se stessa (`def f: ... f ...;`): le funzioni
  predefinite `recurse`, `while`, `until` e `repeat` funzionano;
- `input`, `inputs`, `import` e `include` non sono disponibili;
- alcuni filtri e messaggi di errore differiscono, vedete il manuale di jaq.

Un passaggio scrive al massimo 10 000 valori, 20 000 righe o 1 MiB, poi segnala che il suo
output è stato troncato; un input annidato su più di 256 livelli viene rifiutato. Un
programma che gira in ciclo senza scrivere nulla (`repeat(empty)`) o costruisce un valore
enorme (`[range(1e12)]`) non può essere interrotto: i passaggi jq e i comandi in
esecuzione della finestra non vengono più filtrati finché non termina, e può occupare molta
memoria. Chiudete la finestra per fermarlo.

## Scorrimento

Un blocco mostra al massimo l'altezza di una finestra; un output più lungo scorre
all'interno della sua card. All'inizio o alla fine di quell'output, lo scorrimento
continua nella cronologia.

| Per fare questo                                 | Con                                      |
|-------------------------------------------------|------------------------------------------|
| Scorrere il blocco sotto il puntatore, o la cronologia | Rotella del mouse                 |
| Scorrere il blocco selezionato, o la cronologia | `Shift+PageUp` / `Shift+PageDown`        |
| Inizio / fine della cronologia                  | `Shift+Home` / `Shift+End` (non al prompt) |

## Cercare nella cronologia

`Ctrl+Shift+F` apre una barra di ricerca in alto a destra del riquadro attivo. Cerca in
tutta la cronologia del riquadro mentre scrivi, ed evidenzia ogni corrispondenza; la
corrispondenza corrente risalta in un altro colore (due [colori del tema](themes.md),
**Corrispondenze della ricerca** e **Corrispondenza corrente della ricerca**).

I [trigger](triggers.md#evidenziazione) evidenziano sempre i vostri modelli nell'output,
senza aprire la ricerca.

| Per fare questo                        | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| Aprire la barra di ricerca, o ridarle la tastiera | `Ctrl+Shift+F`, o **Cerca nella cronologia del riquadro** nella tavolozza dei comandi |
| Andare alla corrispondenza più vecchia / più recente | `Enter` / `Shift+Enter`, o i pulsanti `↑` / `↓` |
| Chiudere la barra                      | `Escape`, o il pulsante `×`                         |
| Ridare la tastiera alla shell, barra aperta | Clic nel contenuto del riquadro                |
| Ridare la tastiera alla barra          | Clic sulla barra, o `Ctrl+Shift+F`                  |

Il campo della barra si modifica come gli altri
[campi di testo](keybindings.md#campi-di-testo): sposta il cursore, seleziona parte del
testo, copia, taglia e incolla.

**Corrispondenza.** La ricerca ignora maiuscole e minuscole per impostazione
predefinita. Tre interruttori accanto al campo lo cambiano:

| Interruttore | Quando è attivo                                           |
|--------------|-----------------------------------------------------------|
| `Aa`         | Maiuscole e minuscole sono distinte                       |
| `.*`         | Il testo è un'espressione regolare (`Espressione regolare non valida` viene mostrato finché non è valida) |
| `ab`         | Corrispondono solo parole intere                          |

Una corrispondenza può estendersi su una riga che il terminale ha mandato a capo.

**Filtri.** Due selettori tengono una parte della cronologia; fai clic su uno per
passare al suo valore successivo:

| Selettore | Valori                                                       |
|-----------|--------------------------------------------------------------|
| Zona      | **Tutto**, **Comandi** (il testo del comando, senza il prompt), **Output** |
| Stato     | **Tutti**, **Riusciti**, **Falliti** (i blocchi ancora in esecuzione sono esclusi dagli ultimi due) |

Sono in grigio senza [integrazione con la shell](#integrazione-con-la-shell): la ricerca
copre allora tutta la cronologia, che non è divisa in blocchi.

**Contatore.** La barra mostra la corrispondenza corrente e il numero di
corrispondenze, per esempio `2/7`. Le corrispondenze si contano dal basso: `1` è la più
recente. `Enter` sale, verso le corrispondenze più vecchie, e ricomincia dopo la più
vecchia. Oltre 10.000 corrispondenze il contatore mostra `10000+`.

**Andare a una corrispondenza.** Quando la barra si apre, la corrispondenza corrente è
la più recente sopra il fondo della vista. Andare a una corrispondenza fa scorrere la
cronologia, o l'output del suo blocco, per mostrarla; un blocco compresso si espande
quando una corrispondenza nel suo output diventa quella corrente. L'output aggiunto
mentre la barra è aperta si unisce alle corrispondenze senza spostare la vista.
`Escape` lascia la vista sull'ultima corrispondenza mostrata.

**Il campo.** `Left` / `Right`, `Home` / `End`, `Backspace`, `Delete` e
`Ctrl+Backspace` (cancella una parola; `Alt+Backspace` su macOS) modificano il testo; `Ctrl+Shift+V` incolla, con
gli a capo trasformati in spazi. Finché la barra ha la tastiera, nulla di ciò che
digiti va alla shell, ma le altre scorciatoie di Graphene continuano a funzionare. Un
riquadro stretto nasconde prima i selettori, poi gli interruttori.

**Non cercati:** la riga di comando che stai digitando, e lo schermo di un programma a
schermo intero (`vim`, `less`, `htop`...). Mentre è in esecuzione un tale programma,
`Ctrl+Shift+F` non fa nulla, e una barra aperta si chiude.

Le scorciatoie si possono cambiare: vedi [Scorciatoie da tastiera](keybindings.md).

## Cronologia dei blocchi

Graphene può conservare i comandi terminati e il loro output dopo la chiusura del riquadro.
La cronologia è **disattivata per impostazione predefinita**: nulla viene scritto su disco
prima che tu la attivi, con **Registra la cronologia** nella sezione
**Cronologia dei blocchi** della [finestra delle impostazioni](configuration.md#finestra-delle-impostazioni),
o con `enabled` in [`[history]`](configuration.md#history).

Di ogni comando eseguito e terminato vengono registrati: la riga di comando, il suo prompt
e tutto il suo output con i colori, il codice di uscita, l'ora di avvio, la durata e la
cartella. L'output è quello che il blocco contiene ancora alla fine del comando, al massimo
le righe dello [scrollback](configuration.md#scrollback); le immagini sono escluse.

**Un comando ancora in esecuzione alla chiusura del suo riquadro** viene registrato anch'esso,
come **interrotto**: l'output fino a quel momento, il tempo trascorso e nessun codice di uscita,
con lo stesso mascheramento e le stesse esclusioni. Riguarda le chiusure che si possono
[annullare](tabs-and-panes.md#riaprire-schede-e-riquadri-chiusi); chiudere la finestra o il suo ultimo riquadro non registra
nient'altro, e nemmeno un comando che termina la sua shell (`exit`).

**Una scheda o un riquadro riaperto** ritrova il suo output precedente dalla cronologia: vedi
[riaprire schede e riquadri chiusi](tabs-and-panes.md#riaprire-schede-e-riquadri-chiusi). Un comando ancora in
esecuzione è contrassegnato come **interrotto** nel suo blocco.

**I segreti riconosciuti vengono nascosti prima di scrivere qualsiasi cosa.** Le chiavi, i
token e le password che Graphene riconosce, nella riga di comando, nel suo prompt e
nell'output, vengono registrati come `[secret 1]`, `[secret 2]`..., con lo stesso numero
per lo stesso valore in un blocco. Sono quelli che l'[assistente nasconde](assistant.md#cosa-viene-inviato).

**Il rilevamento non è esaustivo**: un segreto scritto in un modo che Graphene non
riconosce viene registrato così com'è.

Non vengono registrati:

- le righe di comando vuote o abbandonate;
- i comandi di un host remoto, in una [sessione SSH](#sessioni-ssh), a meno che sia
  elencato (il comando `ssh` digitato sul tuo computer viene registrato);
- i comandi che escludi, vedi sotto;
- i comandi terminati mentre nessuna finestra era aperta, quando la shell non fornisce l'ora di
  avvio (Bash precedente alla 4.2);
- i comandi di un [riquadro o di una scheda privati](#riquadri-e-schede-privati);
- i comandi di una shell senza [integrazione](#integrazione-con-la-shell).

**I comandi terminati mentre nessuna finestra era aperta** (una finestra lasciata al
[server multiplexer](tabs-and-panes.md#chiusura-e-conferma)) vengono registrati quando la
finestra viene ripresa, con le stesse esclusioni, se sono stati avviati dopo l'ultima
attivazione della cronologia e dopo l'ultimo **Cancella tutto**, ed entro il limite di età.
Ogni comando viene registrato una sola volta, per quante volte si riprenda la sua finestra;
uno cancellato non ritorna, e quelli di un riquadro privato restano esclusi. Si può
registrare solo ciò che Graphene conserva ancora dell'output del riquadro, e nulla se ha
perso ciò che la finestra aveva salvato sul riquadro.

**Gli host remoti si aggiungono uno alla volta.** In **Host SSH registrati**, o in `hosts`,
scrivi ciascuno come `user@host`, esattamente come lo mostra la
[riga di intestazione](#riga-di-intestazione) dei suoi blocchi (l'utente e l'host che `ssh`
ricava dalla sua configurazione, non un alias). Hanno un host solo i blocchi eseguiti in una
[sessione SSH](#sessioni-ssh) con l'integrazione.

**Le esclusioni** tengono fuori alcuni comandi:

- **Comandi esclusi** (`exclude_commands`): modelli confrontati con l'intera riga di comando,
  dove `*` sta per qualsiasi testo. `vault *` esclude `vault kv get api` ma non
  `sudo vault status`; `*--password*` esclude ogni riga che contiene `--password`.
- **Cartelle escluse** (`exclude_directories`): i comandi eseguiti in queste cartelle o nelle
  loro sottocartelle. Scrivi un percorso completo, o che inizia con `~/`; `~` è la tua
  cartella personale su questo computer: per una cartella di un host remoto scrivi il
  percorso completo.

Senza l'integrazione (`command ssh host`, un host con un'altra shell, **Disattiva** nella
finestra di dialogo), tutto ciò che una sessione `ssh` mostra resta in un unico blocco
**locale**, quello del comando `ssh`, che viene registrato. Escludi `ssh *` per tenerlo fuori.

Esclusioni e host valgono per i comandi terminati da quel momento: ciò che è già registrato
resta.

Il database è `history/history.db` nella cartella di stato di Graphene
(`~/.local/state/graphene/`, o `$XDG_STATE_HOME/graphene/`), leggibile solo da te e cifrato.
La sua chiave è conservata nel portachiavi del sistema (GNOME Keyring, KWallet, KeePassXC,
il Portachiavi di macOS). Senza portachiavi la cronologia non si può attivare: nulla viene
mai scritto in chiaro.

La sezione **Cronologia dei blocchi** delle impostazioni mostra se sta registrando, o perché
no, e lo spazio occupato:

- **In pausa**: il portachiavi è bloccato. Gli ultimi 100 comandi attendono in memoria e
  vengono scritti quando viene sbloccato (**Sblocca**); chiudendo la finestra si perdono.
- **Non disponibile**: non c'è un portachiavi, oppure non ha più la chiave della cronologia
  registrata. **Cancella tutto** la elimina e ricomincia.

I blocchi più vecchi vengono rimossi quando hanno più di 90 giorni o la cronologia supera i
500 MiB; entrambi i limiti si possono cambiare. **Cancella tutto…** rimuove tutti i blocchi
registrati, dopo una conferma. Disattivare la cronologia interrompe la registrazione e
conserva ciò che contiene.

### Finestra della cronologia

**Cerca nella cronologia dei blocchi** (`open_history`), nella
[tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi), apre i blocchi registrati sopra la
finestra; la sua [scorciatoia](keybindings.md) è `Ctrl+Alt+F` (`Cmd+Alt+F` su macOS). L'elenco mostra prima i
blocchi più recenti, ognuno con il comando, quando e dove è stato eseguito, quanto è durato e
il codice di uscita se è fallito e **interrotto** se il suo riquadro è stato chiuso mentre era in esecuzione. L'anteprima accanto mostra il blocco selezionato: prompt,
comando e output, con i colori del tema. Una riga più lunga dell'anteprima continua sulla successiva. Trascinate l'angolo in basso a destra della finestra per ridimensionarla, il che allarga l'anteprima; un doppio clic lì ripristina la dimensione iniziale.

- La **ricerca** trova un testo nei comandi e nel loro output, senza distinguere maiuscole e
  minuscole. I segreti mascherati non si trovano: non vengono registrati.
- **Solo falliti** tiene i comandi usciti con un codice diverso da zero.
- **Solo questa cartella** tiene quelli eseguiti nella cartella del riquadro da cui è stata
  aperta la finestra.
- **Tutti gli host** permette di limitarsi ai comandi locali o a un host remoto, quando ci sono
  blocchi remoti registrati.
- **Qualsiasi data** permette di limitarsi alle ultime 24 ore o agli ultimi 7, 30 o 90 giorni.

`Su` e `Giù` spostano la selezione, `PagSu` e `PagGiù` di dieci blocchi, `Invio` reinserisce
il comando ed `Esc` chiude la finestra. I blocchi più vecchi vengono caricati quando si
raggiunge la fine dell'elenco.

I pulsanti sotto l'elenco agiscono sul blocco selezionato:

- **Reinserisci** mette il suo comando al prompt del riquadro attivo, senza eseguirlo: ciò che
  è già digitato resta. La shell deve essere in attesa al prompt, con
  l'[integrazione della shell](#integrazione-con-la-shell). Un comando su più righe richiede
  una shell con bracketed paste; senza, i ritorni a capo lo eseguirebbero, quindi viene
  rifiutato. Sono rifiutati anche i comandi con caratteri nascosti o di controllo. La finestra
  dice perché.
- **Copia** mette il comando, il suo output o entrambi negli appunti, come testo semplice.
- **Confronta** segna il blocco (**Segna per il confronto**), o lo
  [confronta](#confrontare-i-blocchi) con quello segnato, di un riquadro o della cronologia
  (**Confronta con il blocco segnato**), il che chiude la finestra. Il piè della finestra
  indica quando il blocco selezionato è quello segnato. Un comando interrotto non si può
  confrontare.
- **Esporta…** apre la [finestra di esportazione](#esportare-blocchi) sul blocco, disegnato
  con i colori del tema e alla larghezza del riquadro attivo, per copiarlo o salvarlo come
  Markdown, HTML, testo ANSI o PNG.
- **Cancella** rimuove questo blocco, i blocchi del periodo scelto nei filtri (solo quelli che
  corrispondono anche alla ricerca e agli altri filtri) o tutto. Ogni cancellazione chiede
  conferma e non si può annullare. Un blocco cancellato non torna quando la sua finestra
  viene ripresa.

**I segreti mascherati restano mascherati**: ciò che viene copiato, reinserito o esportato
contiene `[secret 1]` al loro posto, perché il valore non è mai stato registrato.
Sostituiscilo prima di eseguire il comando.

Quando non si può leggere né registrare nulla, la finestra spiega perché e offre la via
d'uscita: **Attiva** quando la cronologia è disattivata (i blocchi registrati restano
leggibili), **Sblocca** quando il portachiavi è bloccato, **Riprova** quando non è
disponibile, e **Cancella e ricomincia** quando il portachiavi non ha più la chiave della
cronologia.

### Riquadri e schede privati

Un riquadro privato non registra nulla nella cronologia. **Riquadro privato**
(`toggle_pane_private`) attiva o interrompe questa modalità per il riquadro attivo, e
**Scheda privata** (`toggle_tab_private`) per tutti i riquadri della scheda: diventano tutti
privati, o nessuno se lo erano già tutti. Entrambi sono nella
[tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi), con le [scorciatoie](keybindings.md) `Ctrl+Alt+P` per il riquadro e `Ctrl+Shift+Alt+P` per la scheda (`Cmd` al posto di `Ctrl` su macOS). Un grande lucchetto tenue compare dietro il testo di un riquadro privato, e uno piccolo sulla sua barra del titolo e sulla scheda che lo contiene.

Un comando non viene registrato se il suo riquadro è stato privato in un momento qualsiasi
della sua esecuzione, anche se la modalità è stata interrotta prima della fine. Un riquadro
ottenuto dividendone uno privato è privato anch'esso; una nuova scheda o finestra no. La
modalità viene mantenuta quando la finestra viene staccata e riaperta, quando si ripristina
l'ultima sessione e quando si riapre una scheda o un riquadro chiusi.

La modalità privata riguarda solo la cronologia dei blocchi: lo schermo, lo scorrimento, i
blocchi del riquadro e la cronologia della shell non cambiano.
