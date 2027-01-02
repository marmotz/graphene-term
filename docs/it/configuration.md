[English](../en/configuration.md) · [Français](../fr/configuration.md) · [Español](../es/configuration.md) · [Deutsch](../de/configuration.md)

# Configurazione

Graphene funziona senza alcuna configurazione. Per cambiarla, usa la
[finestra delle impostazioni](#finestra-delle-impostazioni) (`Ctrl+,`) o modifica a mano il
file di configurazione: entrambi scrivono lo stesso file, e ogni modifica si applica
subito alla finestra aperta.

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

- [Posizione dei file](#posizione-dei-file)
- [Il file di configurazione](#il-file-di-configurazione)
- [Ricaricamento dal vivo ed errori](#ricaricamento-dal-vivo-ed-errori)
- [Finestra delle impostazioni](#finestra-delle-impostazioni)
- [Rimuovere le impostazioni sconosciute](#rimuovere-le-impostazioni-sconosciute)
- [Riferimento delle impostazioni](#riferimento-delle-impostazioni)
- [Controllo degli aggiornamenti](#controllo-degli-aggiornamenti)
- [Riavvio dopo un aggiornamento](#riavvio-dopo-un-aggiornamento)
- [Stato salvato](#stato-salvato)
- [Log](#log)

## Posizione dei file

| Sistema | File di configurazione                                     | File delle scorciatoie da tastiera                            |
|---------|------------------------------------------------------------|---------------------------------------------------------------|
| Linux   | `~/.config/graphene/config.toml`                           | `~/.config/graphene/keybindings.toml`                         |
| macOS   | `~/Library/Application Support/graphene/config.toml`       | `~/Library/Application Support/graphene/keybindings.toml`     |

Quando `XDG_CONFIG_HOME` è impostata, vengono usati invece
`$XDG_CONFIG_HOME/graphene/config.toml` e `$XDG_CONFIG_HOME/graphene/keybindings.toml`,
su entrambi i sistemi. I tuoi [temi](themes.md#temi-personalizzati) vanno in una
cartella `themes` accanto a `config.toml`.

`triggers.toml`, nella stessa cartella, contiene i tuoi [trigger](triggers.md); Graphene non lo
crea.

## Il file di configurazione

Il file usa il formato [TOML](https://toml.io). Graphene lo crea al primo avvio, con
tutte le impostazioni commentate e al loro valore predefinito, ciascuna con una breve
spiegazione (in inglese):

```toml
# [font]
## Size in points, from 6 to 72.
# size = 14.0
```

Per cambiare un'impostazione, togli il `#` davanti a essa e alla sua intestazione di
sezione, poi cambia il valore:

```toml
[font]
size = 12.0
```

Quando una nuova versione di Graphene aggiunge impostazioni, le aggiunge, commentate, al
tuo file esistente all'avvio. I tuoi valori, i tuoi commenti e le impostazioni che non
conosce restano invariati.

## Ricaricamento dal vivo ed errori

Le modifiche salvate a `config.toml`, `keybindings.toml`, `triggers.toml` e ai tuoi file di tema si
applicano alle finestre aperte senza riavvio, con alcune eccezioni:

- un riquadro il cui carattere è stato ingrandito con `Ctrl+=` / `Ctrl+-` mantiene la
  sua differenza rispetto al nuovo `font.size`;
- `window.width`, `window.height` e `window.startup_mode` riguardano solo le finestre
  aperte in seguito.

Questi file possono essere collegamenti simbolici, per esempio a un repository di
dotfiles: Graphene scrive nella destinazione del collegamento, che resta un collegamento,
e ricarica il file quando la destinazione cambia. Lo stesso vale per i file di tema,
shader, profilo, layout e snippet.

Un errore nel file non ferma Graphene. Un avviso in cima alla finestra descrive ogni
problema (fai clic su di esso per nasconderlo; vedi sotto quando gli unici problemi sono
impostazioni sconosciute):

- un'impostazione con un valore non valido mantiene il suo valore predefinito, o il suo
  valore precedente quando il file viene ricaricato;
- un numero fuori intervallo viene riportato nell'intervallo;
- un'impostazione sconosciuta viene ignorata;
- un errore di sintassi TOML fa ignorare tutto il file finché non viene corretto.

Quando gli unici problemi sono impostazioni sconosciute, l'avviso prende invece i colori
neutri della tavolozza dei comandi: dice che l'impostazione viene ignorata e propone
**Mostra**, che apre la [finestra delle impostazioni](#finestra-delle-impostazioni) dove puoi
[eliminarla](#rimuovere-le-impostazioni-sconosciute), e **×**, che nasconde l'avviso. Un
clic altrove sull'avviso non fa nulla. Ritorna a ogni avvio finché l'impostazione resta
nel suo file. Un'impostazione sconosciuta in un file di layout mantiene l'avviso di errore.

L'avviso e la finestra delle impostazioni scrivono questi errori nella lingua
dell'interfaccia (`language`). Il dettaglio di un errore di sintassi TOML e il testo di
un errore di sistema (un file che non si può leggere o scrivere) restano in inglese,
dopo un prefisso tradotto.

## Finestra delle impostazioni

Le impostazioni hanno una finestra propria, da mettere accanto al terminale o su un altro
schermo. Aprila con `Ctrl+,`, l'icona a cursori all'inizio della barra delle schede,
**Impostazioni** nella [tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi) o
nel menu del clic destro. Ogni modifica viene scritta subito in `config.toml`, o in
`keybindings.toml` per le scorciatoie da tastiera, conservando i commenti dei file, poi
applicata come una modifica a mano: tutte le finestre di terminale la mostrano mentre le
impostazioni restano aperte.

C'è una sola finestra delle impostazioni per tutte le finestre di terminale: riaprire le
impostazioni la porta in primo piano. Riapre con l'ultima dimensione e posizione (sotto
Wayland, solo la dimensione). Si chiude con `Escape`, con la scorciatoia che chiude una
scheda o con il suo pulsante di chiusura, e con l'ultima finestra di terminale visibile:
una finestra ridotta a icona conta, un [quick terminal](quick-terminal.md) nascosto no.
Chiudendola si dimenticano la sezione, la ricerca e ciò che era espanso: riapre sulla
sezione **Tema**.

Ciò che richiede un terminale va all'ultimo che hai usato: il layout salvato dalle
impostazioni (lì viene chiesta conferma prima di sostituirne uno), il pannello di aiuto
aperto da **Scopri di più**, l'anteprima in tempo reale di un trigger e le cartelle di
progetto degli snippet. I colori che stai scegliendo e il tema scelto compaiono in tutte
le finestre di terminale.

Le altre scorciatoie del terminale non fanno nulla in questa finestra. Finché un campo di
testo ha la tastiera, i tasti che ne scrivono o modificano il testo restano al campo,
anche se sono la scorciatoia che chiude una scheda: i tasti senza `Ctrl`, `Alt` o `Super`
tranne i tasti funzione, `Ctrl` o `Super` con `A`, `C`, `X`, `V`, `Z` o `Y`, e `Ctrl`,
`Alt` o `Super` con le frecce, `Home`, `End`, `Backspace` o `Canc`. Mentre si registra una
scorciatoia, tutti i tasti vanno alla registrazione.

La barra laterale presenta le sezioni per gruppi:

| Gruppo | Sezioni |
|---|---|
| Aspetto | **Tema**, **Carattere**, **Cursore**, **Effetti**, **Finestra**, **Schede**, **Presentazione** |
| Terminale | **Cronologia**, **Blocchi**, **Cronologia dei blocchi**, **Selezione**, **Collegamenti**, **Hints**, **Segreti**, **Notifiche** |
| Tastiera e automazione | **Tastiera**, **Snippet**, **Trigger**, **Quick terminal** |
| Sessioni | **Profili**, **Layout**, **SSH** |
| Applicazione | **Lingua**, **Aggiornamenti**, **Aiuto** |

Il campo sopra le sezioni cerca nelle impostazioni: scrivi una parte del nome di una sezione
o di un gruppo, del titolo di un riquadro, dell'etichetta o della riga breve di
un'impostazione, o della sua chiave nel file (`font.size`), senza badare a maiuscole e
accenti. La barra laterale mostra allora solo le sezioni che la contengono, e si apre la
prima se la sezione mostrata non è tra queste. Ciò che viene trovato è evidenziato nella
pagina, che scorre fino alla prima corrispondenza; l'etichetta è evidenziata per intero
quando solo la chiave dell'impostazione contiene il testo. Le altre impostazioni restano al
loro posto. Il campo ha la tastiera all'apertura della finestra, e `Ctrl+Shift+F` gliela ridà.
La croce del campo o `Escape` cancella la ricerca; quando il campo è vuoto, `Escape` chiude
la finestra.

**Solo modificate**, sotto il campo di ricerca, riduce la finestra alle impostazioni il cui
valore differisce da quello predefinito. La barra laterale elenca solo le sezioni che ne
contengono una, e una pagina mostra solo quelle impostazioni: niente elenchi, editor dei temi
né scorciatoie. Con anche una ricerca, restano solo le impostazioni modificate che trova.
Un'impostazione ripristinata mentre il filtro è attivo lascia la pagina. Quando nessuna è
modificata, la pagina lo dice.

La ricerca copre anche la sezione **Tastiera**: i nomi delle azioni, dei loro gruppi e delle
[modalità](keybindings.md#modalità), i tasti delle modalità e ciò che eseguono, ma non le
scorciatoie delle azioni. Quando trova delle azioni, l'elenco delle scorciatoie tiene solo
quelle, come se avessi scritto il testo nel suo filtro; le modalità trovate si espandono.
Cancellare la ricerca restituisce il filtro e i gruppi e le modalità espansi prima.

Trova anche i nomi dei tuoi profili, layout, snippet e trigger, ma non il loro contenuto
(comandi, modelli), e i testi dell'editor dei temi, con il nome di ogni colore, dei trigger
integrati, delle regole di apertura, dei modelli di hint, degli host SSH e delle regole di
profilo. Appena hai un profilo o un layout, sono trovate anche le etichette dei suoi campi
(**Comando**, **Variabili d’ambiente**...). Uno snippet trovato è mostrato nella sua posizione,
con le cartelle aperte; cancellare la ricerca restituisce la posizione e le cartelle chiuse
prima.

- Le impostazioni sono raccolte in riquadri. **Finestra**, **Cursore**, **Notifiche** e
  **Quick terminal** ne hanno diversi, con dei titoli, come anche **Selezione**.
- L'effetto del cursore è anche in **Cursore**, l'effetto finestra e la sua area anche in
  **Finestra**: sono le stesse impostazioni di **Effetti**.
- Sotto ogni impostazione, una riga breve dice cosa fa e ne dà il valore predefinito.
  **Scopri di più** apre il [pannello di aiuto](getting-started.md#il-pannello-di-aiuto)
  dell'ultimo terminale usato, sull'impostazione nel [riferimento](#riferimento-delle-impostazioni)
  più in basso.
- **Tastiera**: le impostazioni della tastiera, poi, sotto **Scorciatoie da tastiera**,
  tutte le azioni con le loro scorciatoie. Fai clic
  su **+** dopo le scorciatoie di un'azione e premi la nuova per aggiungerla (`Escape`
  annulla), o rimuovine una.
- **Profili**: il profilo predefinito, l'elenco dei profili con i loro campi e le regole
  che li cambiano. Vedi [Modifica nelle impostazioni](profiles-and-layouts.md#modifica-nelle-impostazioni).
- **Layout**: il layout predefinito, l'elenco dei layout e un'anteprima dove modificarne
  schede e riquadri. Vedi [Modificare i layout nelle impostazioni](profiles-and-layouts.md#modificare-i-layout-nelle-impostazioni).
- **Trigger**: i [trigger](triggers.md#nelle-impostazioni) inclusi da attivare, e i tuoi, da
  aggiungere, modificare con un'anteprima in tempo reale,
  attivare, disattivare o eliminare.
- **Snippet**: l'interruttore delle cartelle di progetto, le cartelle che aggiungi e un
  editor dei file degli snippet. Vedi [Modificare gli snippet](snippets.md#modificare-gli-snippet).
- Un'impostazione il cui valore differisce da quello predefinito ha un punto davanti alla
  sua etichetta e, dopo il suo controllo, un pulsante **Ripristina il valore predefinito**,
  il cui suggerimento indica quel valore. Il pulsante toglie la chiave dal file,
  conservando i commenti attorno, così che l'impostazione segua i valori predefiniti delle
  versioni successive. Una chiave scritta con il valore predefinito non è contrassegnata.
  **Segui l'aspetto del sistema** toglie sia il tema chiaro sia quello scuro.
  Un'impostazione disattivata perché non si applica può essere ripristinata solo quando si
  applica. Gli elenchi (regole di apertura, motivi degli hint, trigger, host SSH) non hanno
  contrassegni, e le scorciatoie da tastiera mantengono il proprio pulsante **Ripristina**.
- Quando una sezione contiene impostazioni modificate, un pulsante **Ripristina la
  sezione…**, a destra del suo titolo, le ripristina tutte, dopo una conferma che le
  elenca. Vengono ripristinate anche le impostazioni nascoste in quel momento, e
  **Effetti** comprende anche gli effetti mostrati in **Cursore** e **Finestra**. Gli
  elenchi, i file dei tuoi temi e le scorciatoie da tastiera restano invariati.
- I numeri sono mostrati nel formato della lingua dell'interfaccia (`1,280` in inglese,
  `1 280` in francese). Digitali con il suo separatore decimale o con un punto; i
  separatori delle migliaia vengono ignorati, e il file mantiene sempre il punto.
- Gli elenchi mostrano i loro valori per nome nella lingua dell'interfaccia (**Barra**
  per `beam`, **Ogni 2 giorni** per `2d`); il file mantiene il valore. Le lingue sono
  nominate nella propria lingua (**Français (Canada)**), qualunque sia la lingua
  dell'interfaccia.
- I problemi del file sono mostrati sotto l'impostazione interessata; le impostazioni
  sconosciute sono elencate in alto, ognuna con il suo file, la sua riga e un pulsante
  **Elimina** (vedi [Rimuovere le impostazioni sconosciute](#rimuovere-le-impostazioni-sconosciute)).
- Finché un file ha un errore di sintassi, la finestra lo mostra e blocca ciò che dipende
  da quel file (l'elenco delle scorciatoie da tastiera per `keybindings.toml`, le altre
  impostazioni, comprese quelle della sezione **Tastiera**, per `config.toml`) finché non correggi il file a mano.

## Rimuovere le impostazioni sconosciute

Le impostazioni che Graphene non conosce (un errore di battitura, o un'impostazione di
una versione precedente) vengono ignorate e conservate nel file finché non le rimuovi.

La [finestra delle impostazioni](#finestra-delle-impostazioni) elenca quelle di
`config.toml`, `keybindings.toml`, `triggers.toml`, del tema in uso e dei tuoi profili.
**Elimina** ne toglie una dal suo file subito, conservando i commenti e la formattazione
del resto.

La riga di comando le rimuove tutte in una volta da `config.toml` e `keybindings.toml`:

```bash
graphene --prune-config
```

Elenca le impostazioni sconosciute di entrambi i file e chiede conferma. Fuori da un
terminale interattivo non cambia nulla a meno che tu non aggiunga `--yes`:

```bash
graphene --prune-config --yes
```

Le impostazioni conosciute vengono sempre conservate, anche con un valore non valido, e
un file con un errore di sintassi TOML non viene mai modificato. Un `keybindings.toml`
mancante viene creato dal suo modello.

## Riferimento delle impostazioni

Questo è l'elenco completo. I valori mostrati sono quelli predefiniti.

### Generale

| Impostazione | Predefinito | Valori                                                              |
|--------------|-------------|---------------------------------------------------------------------|
| `language` | `"auto"` | `"auto"`, `"en-US"`, `"en-GB"`, `"fr"`, `"fr-CA"`, `"es"`, `"de"`, `"it"`: lingua dell'interfaccia (menu, tavolozza, impostazioni, avvisi). `"en"` è ancora accettato per `"en-US"`, e maiuscole e minuscole sono ignorate. `"auto"` segue la lingua e la regione del sistema: `fr_CA` dà francese (Canada), `fr_BE` francese, `en_GB` inglese (Regno Unito), `es_*`, `de_*` e `it_*` spagnolo, tedesco e italiano qualunque sia la regione (`es_MX` dà spagnolo), qualsiasi altra lingua inglese (Stati Uniti). Per correggere una traduzione, vedi [Tradurre Graphene](../../i18n/CONTRIBUTING.md) (in inglese). Una variante regionale mostra il testo della sua lingua di base dove non ne ha uno proprio. Anche i numeri e le durate seguono la lingua (`1,280` in inglese, `1 280` in francese), così come gli errori di configurazione. |

`language` è in cima al file, prima di qualsiasi sezione.

### `[font]`

| Impostazione | Predefinito | Valori                                                                              |
|--------------|-------------|-------------------------------------------------------------------------------------|
| `family` | `""`    | Nome della famiglia di caratteri. Vuoto usa il carattere a spaziatura fissa del sistema. Su Linux, `fc-list : family` elenca i caratteri installati. |
| `size`   | `14.0`  | Dimensione in punti, da 6 a 72.                                                         |
| `line_height` | `1.3` | Altezza di una riga, come multiplo della dimensione, da 1,0 a 2,0. |
| `letter_spacing` | `0.0` | Pixel logici aggiunti tra i caratteri, da -2 a 10; un valore negativo li avvicina. |
| `bold_family` | `""` | Famiglia del carattere del testo in grassetto. Vuoto: `family`. |
| `bold_style` | `""` | Stile del testo in grassetto: uno spessore (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), seguito o no da `Italic` o `Oblique`. Vuoto: `Bold`. |
| `italic_family` | `""` | Famiglia del carattere del testo in corsivo. Vuoto: `family`. |
| `italic_style` | `""` | Stile del testo in corsivo: uno spessore (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), seguito o no da `Italic` o `Oblique`. Vuoto: `Italic`. |
| `bold_italic_family` | `""` | Famiglia del carattere del testo in grassetto corsivo. Vuoto: `family`. |
| `bold_italic_style` | `""` | Stile del testo in grassetto corsivo: uno spessore (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), seguito o no da `Italic` o `Oblique`. Vuoto: `Bold Italic`. |
| `fallback` | `[]` | Famiglie provate, in quest'ordine, per i caratteri che mancano a `family`, per esempio `["Symbols Nerd Font", "Noto Color Emoji"]`. Un carattere che nessuna di esse ha passa ai caratteri del sistema, come senza elenco. Una famiglia non installata viene saltata. Questi caratteri non entrano nelle legature. |
| `ligatures` | `true` | Mostra le legature dei caratteri che ne hanno (Fira Code, JetBrains Mono...): `->`, `===` e simili sono disegnati come un unico simbolo. |
| `features` | `""`   | Funzionalità OpenType del testo del terminale, separate da spazi o virgole: `"ss01"` o `"+ss01"` attiva una funzionalità, `"-calt"` la disattiva, `"cv05=2"` imposta un valore. Un tag ha 4 caratteri; quando un tag è ripetuto, vince l'ultimo. Esempio: `"zero ss01"`. |

I caratteri per riquadri e gli elementi a blocco (da U+2500 a U+259F) e i separatori
Powerline (da U+E0B0 a U+E0B3) non provengono dal font: Graphene li disegna alla
dimensione della cella, così cornici e separatori del prompt restano uniti con qualsiasi
dimensione, interlinea e spaziatura tra i caratteri. Grassetto, corsivo e le impostazioni
del font qui sopra non ne cambiano la forma. Il braille, i sestanti e gli altri mosaici
provengono ancora dal font.

### `[window]`

| Impostazione         | Predefinito | Valori                                                                              |
|----------------------|-------------|-------------------------------------------------------------------------------------|
| `startup_mode`       | `"default"` | `"default"`: aprire a `width` × `height`. `"maximized"`: aprire massimizzata. `"remember"`: aprire con la dimensione e lo stato di massimizzazione dell'ultima finestra chiusa. |
| `width`              | `960`       | Larghezza di una nuova finestra, in pixel logici (maggiore di zero).                    |
| `height`             | `600`       | Altezza di una nuova finestra, in pixel logici (maggiore di zero).                      |
| `padding`            | `8`         | Spazio minimo intorno al testo, in pixel logici (zero o più).                           |
| `background_opacity` | `1.0`       | Da `0.0` (trasparente) a `1.0` (opaco). Vedi [Temi](themes.md#sfondo-traslucido).       |
| `progress`           | `true`      | Mostra l'avanzamento comunicato dai programmi (OSC 9;4) nelle schede, nelle barre dei riquadri, nei blocchi e nella barra delle applicazioni. `false` lo nasconde ovunque. |
| `startup`            | `"fresh"`   | `"fresh"`: una finestra con un solo riquadro. `"session"`: l'ultima sessione (di seguito). `"layout"`: il layout `layouts.default`. `"picker"`: un elenco chiede cosa aprire. Vedi [Apertura all'avvio](profiles-and-layouts.md#apertura-allavvio). Tutti i valori salvano le finestre, così passando a `"session"` si ritrova l'ultima. Con `"session"`, Graphene salva la finestra aperta mentre è in esecuzione (le sue schede, i loro nomi, la disposizione dei riquadri, la directory di ogni shell e la dimensione del carattere di ogni riquadro) e la riapre all'avvio successivo, con la sua dimensione e, sullo stesso schermo, la sua posizione. Le finestre chiuse insieme, nei 15 secondi precedenti l'ultima (disconnessione, spegnimento, crash), tornano tutte, ciascuna nella propria finestra; una finestra chiusa molto prima delle altre no. Un avvio mentre è aperta un'altra finestra apre una nuova finestra. Ogni riquadro avvia una nuova shell, nella sua directory salvata o, se non esiste più, nella directory superiore più vicina ancora presente. Letta solo all'avvio. Le finestre avviate con `-e`, `--columns`, `--lines` o `--no-restore` sono escluse. Il [quick terminal](quick-terminal.md#ripristino-della-sessione) è ripristinato a parte. Le finestre i cui programmi sono sopravvissuti a un crash o sono stati conservati in background tornano invece, con quei programmi (vedi [Chiusura](tabs-and-panes.md#chiusura-e-conferma)). |
| `on_close`           | `"ask"`     | Cosa fa la chiusura di una finestra ai programmi ancora in esecuzione in essa: `"ask"` mostra una finestra di dialogo, `"keep"` li conserva in background perché l'avvio successivo li riprenda, `"stop"` li ferma. Spuntare **Non chiedere più** nella finestra di dialogo scrive qui la risposta. Quando sono in esecuzione solo shell, la finestra si chiude e si fermano, qualunque sia il valore. Una finestra che esegue da sola i suoi programmi (vedi l'avviso in [Chiusura](tabs-and-panes.md#chiusura-e-conferma)) e il quick terminal non possono conservarli: `"keep"` lì chiede. |
| `remote_control`     | `true`      | Se `graphene ctl` può elencare finestre, schede e riquadri dalla riga di comando o da uno script (vedi [Controllo remoto](remote-control.md)). `false` lo rifiuta, dal comando successivo. |

### `[scrollback]`

| Impostazione | Predefinito | Valori                                          |
|--------------|-------------|-------------------------------------------------|
| `lines` | `10000` | Numero di righe di cronologia da conservare, fino a 100000. I blocchi contrassegnati hanno un secondo limite della stessa dimensione (vedere [Segnalibri](command-blocks.md#segnalibri)). |
| `standard_marks` | `true` | `true` o `false`. Divide i [blocchi di comandi](command-blocks.md#shell-senza-lintegrazione) ai marcatori OSC 133 di una shell senza l'integrazione, come nushell o una shell raggiunta con `kubectl`. Legge anche la [directory corrente](command-blocks.md#directory-corrente) che inviano con OSC 7. |
| `subshell_integration` | `true` | `true` o `false`. Anche un `bash`, `zsh` o `fish` [digitato in una shell integrata](command-blocks.md#shell-digitate-in-una-shell-integrata), o una shell aperta con [`sudo`](command-blocks.md#shell-aperte-con-sudo), [`su`](command-blocks.md#shell-aperte-con-su) o [`docker` e `podman`](command-blocks.md#shell-aperte-in-un-container), è integrato, con blocchi di comandi completi. |

### `[blocks]`

| Impostazione     | Predefinito | Valori                                                      |
|------------------|-------------|-------------------------------------------------------------|
| `show_duration`  | `true`      | `true` o `false`. Mostra da quanto è in esecuzione o quanto è durato un comando, da 1 s, nella [riga di intestazione](command-blocks.md#riga-di-intestazione) del suo blocco. |
| `show_exit_code` | `true`      | `true` o `false`. Vi mostra il codice di uscita di un comando fallito. |
| `show_start_time` | `true`      | `true` o `false`. Vi mostra quando è stato avviato un comando, con la data se non è oggi. |
| `rerun_button` | `true` | `true` o `false`. Mostra nella riga di intestazione del blocco sotto il puntatore un pulsante che [riesegue il comando](command-blocks.md#rieseguire-un-comando). |
| `copy_command_button` | `true` | `true` o `false`. Mostra nella riga di intestazione del blocco sotto il puntatore un pulsante che copia il comando. |
| `copy_output_button` | `true` | `true` o `false`. Vi mostra un pulsante che copia l'output; assente mentre il comando è in esecuzione. |
| `menu_button` | `true` | `true` o `false`. Vi mostra un pulsante che apre il menu del blocco. Con tutti e sette disattivati, i blocchi non hanno riga di intestazione. |
| `failure_dashes` | `true` | `true` o `false`. Tratteggia la barra di stato di un [comando fallito](command-blocks.md#blocchi). |

### `[history]`

La [cronologia dei blocchi terminati](command-blocks.md#cronologia-dei-blocchi), disattivata per impostazione predefinita.

| Chiave | Predefinito | Significato |
| --- | --- | --- |
| `enabled` | `false` | Registra i comandi terminati e il loro output in un database cifrato, con la chiave nel portachiavi del sistema. |
| `max_size_mb` | `500` | Dimensione in MiB oltre la quale vengono rimossi i blocchi più vecchi, almeno 1. |
| `max_age_days` | `90` | Età in giorni oltre la quale un blocco viene rimosso, almeno 1. |
| `hosts` | `[]` | Host remoti di cui si registrano anche i blocchi, ciascuno come `user@host`. |
| `exclude_commands` | `[]` | Righe di comando non registrate, dove `*` sta per qualsiasi testo. |
| `exclude_directories` | `[]` | Cartelle i cui comandi, sottocartelle comprese, non vengono registrati: percorsi completi, o che iniziano con `~`. |

### `[cursor]`

| Impostazione | Predefinito | Valori                                                                            |
|--------------|-------------|-----------------------------------------------------------------------------------|
| `shape`    | `"block"` | `"block"`, `"beam"` o `"underline"`.                                                  |
| `blinking` | `false`   | `true` o `false`. I programmi possono comunque cambiare da soli la forma e il lampeggio del cursore. |

### `[effects]`

| Impostazione     | Predefinito  | Valori |
|------------------|--------------|--------|
| `cursor`         | `"off"`      | `"off"`, `"glide"`, `"fade"` o il percorso di uno shader `.wgsl`: effetto del cursore. |
| `window`         | `"off"`      | `"off"`, `"crt"` o il percorso di uno shader `.wgsl`: effetto della finestra. |
| `window_scope`   | `"terminal"` | `"terminal"` (il testo del terminale), `"interface"` (anche i pannelli e le barre, non le finestre di dialogo) o `"window"` (tutto): zona dell'effetto finestra. |
| `animated`       | `false`      | `true` o `false`. Ridisegna di continuo per i propri shader. Gli effetti integrati lo ignorano. |
| `reduced_motion` | `false`      | `true` o `false`. Disattiva tutte le animazioni. |

Il percorso di uno shader è relativo alla cartella di configurazione, e `~` indica la propria
cartella personale. Un nome che non è un valore elencato né un percorso che termina in `.wgsl`
viene segnalato: l'effetto mantiene il valore precedente.

Vedere [Effetti visivi](effects.md).

### `[keyboard]`

| Impostazione | Predefinito | Valori                                                                                                     |
|--------------|-------------|------------------------------------------------------------------------------------------------------------|
| `ime`   | `true`  | `true` o `false`. Digita il testo attraverso il metodo di input del sistema (IME) nella finestra del terminale: testo CJK, emoji, caratteri composti. |
| `sequence_timeout_ms` | `5000` | Da `0` a `60000`. Tempo per digitare il tasto successivo di una sequenza di scorciatoie, in millisecondi; `0` attende senza limite. |
| `key_hints_delay_ms` | `500` | Da `0` a `10000`. Attesa prima di elencare i tasti successivi di una sequenza o di una modalità, in millisecondi; `0` li mostra subito. |

Su macOS, `ime = false` impedisce anche ai tasti morti di combinarsi (`^` poi `e` non
dà più `ê`).

### `[selection]`

| Impostazione      | Predefinito  | Valori                                            |
|-------------------|--------------|---------------------------------------------------|
| `word_separators` | (vedi sotto) | Caratteri che terminano una parola con il doppio clic. |

Il valore predefinito è:

```toml
word_separators = ",│`|\"' ()[]{}<>\t"
```

`:` non è nell'elenco, quindi un URL o un `host:port` viene selezionato per intero con
un doppio clic.

### `[clipboard]`

| Impostazione | Predefinito | Valori |
|---|---|---|
| `program_write` | `"allow"` | `"allow"`, `"ask"` o `"deny"`: consentire, chiedere o rifiutare che un programma copi del testo. Vedi [Programmi che copiano del testo](selection-and-clipboard.md#programmi-che-copiano-del-testo). |
| `confirm_paste` | `true` | `true` o `false`: chiedere prima di incollare più righe in un programma che le eseguirebbe una per una. Vedi [Incollare più righe](selection-and-clipboard.md#incollare-più-righe). |

### `[tabs]`

| Impostazione | Predefinito | Valori                                                                |
|--------------|-------------|-----------------------------------------------------------------------|
| `position` | `"top"` | Bordo della barra delle schede: `"top"`, `"bottom"`, `"left"` o `"right"`. Vedi [Schede e riquadri](tabs-and-panes.md#schede). |
| `icons`    | `true`  | Mostra su ogni scheda l'icona del programma del riquadro attivo. Vedi [Icone delle schede](tabs-and-panes.md#icone-delle-schede). |

### `[presentation]`

| Impostazione         | Predefinito | Valori                                                                                                                                                            |
|----------------------|-------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `text_size`          | `150`       | Percentuale da 100 a 300: dimensione del testo dei riquadri in [modalità presentazione](tabs-and-panes.md#modalità-presentazione). `100` mantiene la dimensione.  |
| `show_keys`          | `true`      | `true` o `false`. Mostra le scorciatoie e i tasti speciali premuti, mai il testo digitato, in [modalità presentazione](tabs-and-panes.md#modalità-presentazione). |
| `mute_notifications` | `true`      | `true` o `false`. Nessuna notifica desktop né badge in [modalità presentazione](tabs-and-panes.md#modalità-presentazione).                                        |
| `mask_secrets`       | `true`      | `true` o `false`. Disegna come pallini i segreti riconosciuti in [modalità presentazione](tabs-and-panes.md#modalità-presentazione); il rilevamento non li trova tutti. |

### `[theme]`

| Impostazione | Predefinito        | Valori                                                                  |
|--------------|--------------------|-------------------------------------------------------------------------|
| `name`  | `"graphene-night"` | Nome del tema: un tema integrato o uno dei tuoi file di tema.                  |
| `light` | non impostato      | Tema usato quando il sistema è in modalità chiara. Richiede anche `dark`.      |
| `dark`  | non impostato      | Tema usato quando il sistema è in modalità scura. Richiede anche `light`.      |
| `minimum_contrast` | `"off"` | Contrasto a cui viene corretto a schermo un testo poco leggibile: `"off"`, `"readable"` (4,5:1) o `"strong"` (7:1). Vedi [Temi](themes.md#contrasto-minimo). |

Con `light` e `dark` impostati entrambi, Graphene segue l'aspetto del sistema e `name`
non viene usato. Quando il sistema richiede più contrasto, li sostituiscono i temi ad
alto contrasto integrati. Vedi [Temi](themes.md#seguire-la-modalità-chiarascura-del-sistema).

### `[layouts]`

| Impostazione | Predefinito | Valori |
|---|---|---|
| `default` | non impostato | Layout aperto quando `window.startup` è `"layout"`: il nome di un file della cartella `layouts` senza `.toml`. Vedi [Apertura all'avvio](profiles-and-layouts.md#apertura-allavvio). |

### `[profiles]`

| Impostazione | Predefinito | Valori |
|---|---|---|
| `default` | non impostato | Profilo dei riquadri aperti senza profilo: il nome di un file della cartella `profiles` senza `.toml`. Vedi [Profili e layout](profiles-and-layouts.md#profilo-predefinito). |
| `rules` | nessuna | Tabelle `[[profiles.rules]]` che cambiano l'aspetto di un riquadro in base a ciò che vi è in esecuzione. Vedi [Cambio automatico](profiles-and-layouts.md#cambio-automatico). |

### Scorciatoie da tastiera

Le scorciatoie non si impostano in `config.toml`: hanno un file proprio,
`keybindings.toml` (una sezione `[keybindings]`, stesso formato). Vedi la pagina
[Scorciatoie da tastiera](keybindings.md#cambiare-le-scorciatoie) per la sintassi, i
nomi delle azioni e le scorciatoie predefinite. Una sezione `[keybindings]` trovata in
`config.toml` viene spostata in `keybindings.toml` all'avvio.

### `[updates]`

| Impostazione | Predefinito | Valori                                                                                     |
|--------------|-------------|--------------------------------------------------------------------------------------------|
| `check`    | `true`   | `true` o `false`. Controllare su GitHub se esiste una versione più recente; `false` non fa alcuna chiamata di rete. |
| `interval` | `"auto"` | `"auto"`, `"6h"`, `"12h"`, `"24h"`, `"2d"`, `"3d"` o `"1w"`. `"auto"` è 24 ore per una versione pubblicata, 6 ore per una build di sviluppo. |
| `whats_new` | `true`   | `true` o `false`. Aprire il [registro delle versioni](getting-started.md#il-registro-delle-versioni) con le modifiche al primo avvio di una versione più recente. Non fa alcuna chiamata di rete, quindi funziona anche con `check = false`. |

Il pulsante **Registro delle versioni** sotto queste impostazioni apre il registro delle versioni, tutta la cronologia.

### `[notifications]`

| Impostazione        | Predefinito | Valori                                                                              |
|---------------------|-------------|-------------------------------------------------------------------------------------|
| `program`           | `true`  | `true` o `false`. Mostrare le notifiche richieste dai programmi (OSC 9, OSC 777).           |
| `command_finished`  | `true`  | `true` o `false`. Notificare quando termina un comando durato almeno `command_threshold` secondi. |
| `command_threshold` | `10`    | Numero intero di secondi, almeno 1. Un valore sotto 1 viene rifiutato e si conserva il precedente. |
| `bell`              | `false` | `true` o `false`. Trasformare il campanello del terminale in una notifica.                  |

Una modifica si applica alla notifica successiva.

Le notifiche dei [trigger](triggers.md#notifiche) si richiedono in `triggers.toml`:
queste impostazioni non le disattivano.

#### `[notifications.rate_limit]`

Impedisce a un programma in loop di inondare il desktop: alcune notifiche di fila
vengono tutte mostrate, poi vengono distanziate.

| Impostazione  | Predefinito | Valori                                                                              |
|---------------|-------------|-------------------------------------------------------------------------------------|
| `burst_count` | `5`     | Numero intero, almeno 1. Notifiche che un riquadro può inviare in una volta prima di essere limitato. |
| `per_second`  | `1.0`   | Numero, zero o maggiore. Notifiche al secondo una volta esaurita la raffica: `0.2` è una ogni 5 secondi. `0` disattiva il limite. |

Entrambe sono anche nella sezione **Notifiche** della
[finestra delle impostazioni](#finestra-delle-impostazioni). Un valore non valido viene
rifiutato e si conserva il precedente. Per esempio, per consentire 3 notifiche di fila,
poi una ogni 5 secondi:

```toml
[notifications.rate_limit]
burst_count = 3
per_second = 0.2
```

- Ogni riquadro ha il proprio limite, condiviso dai suoi programmi, dai suoi comandi e
  dal suo campanello.
- Oltre il limite, viene conservata solo l'ultima notifica del riquadro. Viene mostrata
  appena il limite lo consente, a meno che tu non guardi il riquadro o lo chiuda prima.
- I contatori sulle schede e sulle barre dei riquadri contano ogni notifica subito,
  mostrata o no.
- Il conteggio delle non viste sull'icona della finestra e le richieste di attenzione
  della finestra (il campanello) seguono le stesse impostazioni, ciascuno per conto
  proprio. Il conteggio raggiunge il totale esatto, e scende subito; le richieste in
  eccesso vengono ignorate.

#### Supporto del desktop

Su Linux, le notifiche vanno al server di notifica del desktop tramite D-Bus: ogni
riquadro ne mostra al massimo una, farci clic riporta al riquadro, e il conteggio delle
non viste della finestra è mostrato sull'icona della barra delle applicazioni dai dock
che lo supportano (KDE Plasma, il dock di Ubuntu, Dash to Dock). Senza server di
notifica, vengono mostrati solo i contatori sulle schede e sulle barre dei riquadri. Su
Wayland, se un clic su una notifica porti in primo piano la finestra dipende dal
compositor.

Su macOS, le notifiche vanno al Centro notifiche, che chiede il permesso alla prima:
ogni riquadro ne mostra al massimo una, farci clic riporta al riquadro, e il conteggio
delle non viste della finestra è mostrato sull'icona del Dock. Le notifiche richiedono
che Graphene sia eseguito da `Graphene.app`; eseguito in altro modo, vengono mostrati
solo il badge del Dock e i contatori sulle schede e sulle barre dei riquadri.

### `[quick_terminal]`

Un terminale che scorre da un bordo dello schermo e resta residente tra un uso e
l'altro. Disponibile su macOS e su Linux, con X11 e, tramite XWayland, con Wayland;
senza XWayland non si avvia e la sua sezione di impostazioni è disattivata. Vedi [Quick terminal](quick-terminal.md) per il
comando che lo mostra.

| Impostazione         | Predefinito | Valori                                                                              |
|----------------------|-------------|-------------------------------------------------------------------------------------|
| `enabled`            | `false`    | `true` o `false`. Consentire a Graphene di avviare il quick terminal. Finché è `false`, non viene mai avviato e `graphene --quick-toggle` fallisce. Si applica al prossimo avvio di Graphene. |
| `hotkey`             | `""`       | Scorciatoia globale nativa che mostra o nasconde il quick terminal, scritta come una [scorciatoia da tastiera](#scorciatoie-da-tastiera) (`"Ctrl+F12"`). Vuoto: nessuna. Su Wayland, il desktop chiede di confermarla e può usare un altro tasto: vedi [Scorciatoia globale](quick-terminal.md#scorciatoia-globale). |
| `edge`               | `"top"`    | Bordo dello schermo da cui scorre: `"top"`, `"bottom"`, `"left"` o `"right"`.           |
| `size`               | `40`       | Percentuale dello schermo, da 10 a 100: l'altezza per `top` e `bottom`, la larghezza per `left` e `right`. L'altra dimensione occupa tutto lo schermo. |
| `screen`             | `"active"` | `"active"` (lo schermo sotto il cursore del mouse), `"primary"`, o il nome di uno schermo. Un nome che non corrisponde ad alcuno schermo ripiega su `"active"`. |
| `animation_ms`       | `150`      | Durata dello scorrimento in millisecondi, `0` per nessuno, al massimo 1000.             |
| `hide_on_focus_loss` | `true`     | `true` o `false`. Nascondere il quick terminal quando perde il focus.                   |
| `autostart`          | `false`    | `true` o `false`. Avviare il quick terminal nascosto all'accesso. Vedi [Avviare con la sessione](quick-terminal.md#avviare-con-la-sessione). |

`edge`, `size`, `screen` e `animation_ms` si applicano alla volta successiva in cui il
quick terminal viene mostrato.

### `[help]`

| Impostazione | Predefinito | Valori                                                                               |
|--------------|-------------|--------------------------------------------------------------------------------------|
| `tips`       | `true`      | `true` o `false`. Mostrare ogni [suggerimento](getting-started.md#suggerimenti) una volta, quando la sua funzione diventa utile, e le [spiegazioni dei comandi falliti](command-blocks.md#comandi-falliti). `false` disattiva entrambi. La [finestra dei primi passi](getting-started.md#la-finestra-dei-primi-passi) si apre una volta in ogni caso. |

### `[snippets]`

| Impostazione | Predefinito | Valori |
|--------------|-------------|--------|
| `project`    | `true`      | `true` o `false`. Caricare la cartella `.graphene/snippets/` della directory corrente e di ciascuna delle sue cartelle superiori. |
| `folders`    | `[]`        | Elenco di percorsi. Cartelle di snippet aggiuntive, o di progetti, i cui snippet sono disponibili quando la directory corrente è al loro interno. `~` indica la cartella home. Scritto dalle impostazioni. |

Gli snippet globali sono i file `*.toml` della cartella `snippets` della directory di configurazione.

### `[ssh]`

| Impostazione  | Predefinito | Valori |
|---------------|-------------|--------|
| `integration` | `"cache"` | `"cache"`, `"ephemeral"`, `"ask"` o `"off"`: integrazione shell degli host raggiunti con `ssh`. `"cache"` copia gli script una volta sull'host, `"ephemeral"` li invia a ogni connessione senza lasciare file, `"ask"` chiede alla prima connessione, `"off"` è un `ssh` semplice. |

`[ssh.hosts]` contiene le eccezioni: una chiave `"utente@host"` o `"host"` per host, con uno di questi stessi valori. Si cerca prima `utente@host`, poi `host`, infine `integration`. Un valore sconosciuto viene segnalato: `integration` mantiene allora il valore precedente, una voce di host è ignorata. Vedi [Sessioni SSH](command-blocks.md#sessioni-ssh).

```toml
[ssh]
integration = "cache"

[ssh.hosts]
"deploy@prod.example.com" = "ephemeral"
"backup.example.com" = "off" # tutti gli utenti di questo host
```

### `[links]`

| Impostazione | Predefinito | Valori |
|--------------|-------------|--------|
| `file_paths` | `true`      | `true` o `false`: i [percorsi di file](images-and-links.md#percorsi-di-file) mostrati nell'output sono cliccabili. I link `file:` non sono interessati. |
| `open`       | `[]`        | Regole che scelgono come si aprono i file in base all'estensione. Vale la prima che corrisponde. |

Una regola ha `extensions` (un elenco, senza il punto, maiuscole ignorate), `command` e un
`mode` facoltativo: `"auto"` (predefinito: un riquadro per gli editor di terminale,
altrimenti a parte), `"pane"` o `"external"`. In `command`, `{file}`, `{line}` e `{column}`
vengono sostituiti (riga e colonna valgono 1 se sconosciute). Il comando non è eseguito da
una shell. Senza `{file}`, il file è aggiunto in fondo, con la riga per gli editor che
Graphene conosce. Una regola non valida viene segnalata e ignorata.

Le due chiavi si modificano anche nella sezione **Collegamenti** delle impostazioni: l'interruttore, poi una tabella con una riga per regola. Una riga viene salvata appena ha un'estensione e un comando. Modificare la tabella riscrive l'elenco: i commenti al suo interno e le regole ignorate perché non valide vengono rimossi.

```toml
[links]
open = [
  { extensions = ["png", "jpg"], command = "gimp {file}", mode = "external" },
  { extensions = ["md"], command = "nvim +{line} {file}" },
]
```

### `[hints]`

| Impostazione | Predefinito | Valori |
|--------------|-------------|--------|
| `patterns`   | `[]` | I tuoi obiettivi, come tabelle con un `name` e una `regex`. |

`regex` usa la sintassi della ricerca con espressioni regolari. Un modello con nome vuoto, espressione non valida o che accetta un testo vuoto viene segnalato e ignorato; gli altri restano. Le modifiche valgono dalla successiva visualizzazione delle etichette.

```toml
[hints]
patterns = [
  { name = "ticket", regex = "[A-Z]+-[0-9]+" },
]
```

I modelli si possono modificare anche nella sezione **Hints** delle impostazioni, in una tabella con una riga per modello. Una riga viene scritta appena ha un nome e un’espressione valida. Modificare la tabella riscrive l’elenco: i commenti al suo interno e i modelli ignorati perché non validi vengono rimossi.

### `[secrets]`

`rules` modifica e completa le regole che riconoscono i segreti, usate dalla [finestra di esportazione](command-blocks.md#nascondere-i-segreti), dalla [cronologia dei blocchi](command-blocks.md#cronologia-dei-blocchi) e dall'[assistente](assistant.md#cosa-viene-inviato). Le regole integrate sono distribuite con Graphene, quindi un aggiornamento porta quelle nuove: il tuo file contiene solo le tue modifiche.

| Chiave | Valori |
|---|---|
| `name` | Obbligatoria. Il nome di una regola integrata la modifica; un altro nome aggiunge una regola. |
| `regex` | L'espressione, obbligatoria per le tue regole. Il segreto è il gruppo chiamato `v`, `d`, `s`, `od` o `os`, altrimenti l'intera corrispondenza. |
| `ignore` | Un'espressione: un segreto che trova resta visibile. `""` non ne ignora nessuno. Le regole integrate ignorano i riferimenti e i segnaposto come `$NAME`, `<name>` o `***`. |
| `enabled` | `false` disattiva la regola. |

```toml
[secrets]
rules = [
  { name = "jwt", enabled = false },
  { name = "my-token", regex = "MYT-[0-9a-f]{32}" },
]
```

Le regole integrate sono `private-key`, `github-token`, `github-fine-grained-token`, `gitlab-token`, `aws-access-key`, `slack-token`, `stripe-key`, `openai-anthropic-key`, `google-api-key`, `npm-token`, `hugging-face-token`, `jwt`, `authorization-header`, `url-password`, `assignment`, `pass-assignment`, `secret-option` e `curl-user`. La sezione **Segreti** delle impostazioni le elenca tutte, a sinistra, ciascuna con una casella per disattivarla; la regola scelta compare a destra, con l'espressione intera, i valori che ignora, e un pulsante per ripristinarla se è modificata. **Aggiungi regola** aggiunge le tue. Una regola non valida viene segnalata e ignorata.

### `[ai]`

| Impostazione | Predefinito | Valori |
|---|---|---|
| `enabled` | `false` | `true` o `false`: l'assistente IA. |
| `provider` | `""` | Provider predefinito: il nome di una tabella `[ai.providers.<nome>]`. Vuoto per il primo in ordine alfabetico. `"@last-used"` per quello dell’ultima richiesta inviata. Con `"@last-used"` viene ricordato anche il modello scelto. |

Ogni tabella `[ai.providers.<nome>]` descrive un provider. Il suo nome contiene solo lettere senza accenti, cifre, `-` e `_`.

| Chiave | Tipi | Valori |
|---|---|---|
| `type` | tutti | `"claude-code"` o `"codex"` per il comando con quel nome e il suo account, `"openai"` o `"anthropic"` per un'API in quel formato. Obbligatorio. |
| `model` | tutti | Nome del modello. Obbligatorio per un'API; un comando ha il proprio predefinito. |
| `models` | tutti | Modelli proposti nel pannello oltre a `model`: una tabella `[[ai.providers.<nome>.models]]` ciascuno, con `name` e `images` (`true` quando il modello legge le immagini, `false` per impostazione predefinita). Nessun nome ripetuto. |
| `base_url` | API | Indirizzo dell'API, in `https`. `http` è accettato solo verso questo computer (`localhost`, `127.0.0.0/8`, `::1`). Senza, l'API pubblica di OpenAI o di Anthropic. |
| `api_key_env` | API | Nome della variabile d'ambiente che contiene la chiave API. Senza, la chiave viene dal portachiavi del sistema. |
| `auth` | API | Intestazione che porta la chiave: `"bearer"` (`Authorization: Bearer`) o `"x-api-key"`. Senza, `bearer` per `openai` e `x-api-key` per `anthropic`. |
| `headers` | API | Tabella di intestazioni HTTP aggiuntive, inviate in chiaro con ogni richiesta. Una con lo stesso nome di un’intestazione di Graphene la sostituisce. `{session_id}` in un valore è sostituito da un identificativo della conversazione. `content-type`, `content-length`, `host`, `connection` e `transfer-encoding` sono rifiutate, così come `authorization`, `x-api-key`, `api-key` e `cookie`, il cui valore è segreto e va in `secret_headers`. |
| `secret_headers` | API | Nomi delle intestazioni HTTP il cui valore è segreto, come `["authorization"]`. I valori sono nel portachiavi di sistema, inseriti nelle impostazioni, mai in questo file. Una richiesta si ferma se ne manca uno. Con `authorization`, `x-api-key` o `api-key`, la chiave API è facoltativa. |
| `command` | comando | Percorso del comando, quando non è nel `PATH` di Graphene. |
| `preview` | tutti | `"auto"` (predefinito) mostra il contenuto prima dell'invio a un provider remoto, `"always"` anche a uno locale. |

Una chiave API non va mai scritta in questo file: una chiave `api_key` viene segnalata e ignorata. Un provider con un valore non valido o senza una chiave obbligatoria viene ignorato per intero, o resta com'era quando il file viene ricaricato.

Queste chiavi hanno anche i loro controlli nella sezione **Assistente IA** delle impostazioni, che salva una chiave API nel portachiavi di sistema e prova un fornitore.

Per un’API, le impostazioni possono anche caricare l’elenco dei modelli del server (`GET <base_url>/models`, o `<base_url>/v1/models` per `anthropic`), con la chiave e le intestazioni di una richiesta.

```toml
[ai]
enabled = true
provider = "claude"

[ai.providers.claude]
type = "claude-code"

[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "<model>"

[ai.providers.work]
type = "anthropic"
model = "<model>"
api_key_env = "ANTHROPIC_API_KEY"

[[ai.providers.work.models]]
name = "<model>"
images = true

[ai.providers.work.headers]
x-session = "{session_id}"
```

## Controllo degli aggiornamenti

Finché `updates.check` è `true`, Graphene chiede a GitHub in background se esiste una
versione più recente, al massimo una volta per `updates.interval`. È l'unica richiesta
di rete che Graphene fa. Quando esiste una versione più recente, un avviso in cima alla
finestra offre:

- **Vedi la versione**: apre la pagina della versione nel browser;
- **Ignora questa versione**: nasconde l'avviso per sempre, fino a una versione ancora
  più recente;
- **×**: lo nasconde fino all'avvio successivo.

Un ultimo controllo datato nel futuro, lasciatosi dietro da un orologio di sistema
sbagliato, non rimanda più il successivo: Graphene lo tratta come se non fosse mai avvenuto
e ricontrolla al prossimo avvio.

## Riavvio dopo un aggiornamento

Quando viene installata una versione più recente di Graphene mentre è in esecuzione una
finestra o il [quick terminal](quick-terminal.md), un avviso in alto lo indica entro un
minuto, o appena ci torni: *Graphene 0.6.0 è installato*. Offre:

- **Riavvia**: riapre questa finestra con la nuova versione, con la sua dimensione, le
  sue schede e i suoi riquadri; le altre finestre e il quick terminal seguono;
- **×**: nasconde l'avviso finché non viene installata una versione ancora più recente.

Più avvisi possono comparire insieme, impilati dalla parte alta della finestra: gli errori di configurazione, poi i programmi che si fermano con la finestra, poi questo, poi il controllo degli aggiornamenti qui sopra, che omette una versione già installata. Chiuderne uno lascia gli altri.

I programmi continuano a funzionare durante il riavvio, perché sono eseguiti nel
[processo in background](tabs-and-panes.md#chiusura-e-conferma). In una finestra che
indica *I programmi di questa finestra si fermeranno alla sua chiusura* (l'avviso
compare una volta chiuso quello), si fermano invece, e la finestra si riavvia solo dal suo avviso: viene chiesta una conferma quando uno è ancora in esecuzione, come quando si
chiude la finestra ([`window.on_close`](#window) impostato a `"stop"` la salta), poi le
schede si riaprono con nuove shell nelle loro directory, qualunque
cosa dica `window.startup`.

Puoi anche riavviare a richiesta, senza aspettare una versione più recente: esegui `graphene --restart` da un terminale qualsiasi, oppure l'azione **Riavvia Graphene** della palette dei comandi (nessuna scorciatoia predefinita; assegnane una all'azione `restart` nelle scorciatoie). Il processo in background passa all'eseguibile corrente, e ogni finestra collegata si riapre con le sue schede, i suoi riquadri e i suoi programmi ancora in esecuzione; le finestre tenute in background restano come sono. `graphene --restart` non apre alcuna finestra e non accetta altre opzioni, tranne `--help`: con un'altra stampa un errore ed esce con il codice 2. Senza processo in background apre una finestra, come `graphene` da solo; se il passaggio fallisce, stampa il motivo ed esce con il codice 1. Dalla palette, una finestra il cui passaggio fallisce si riapre da sola sul processo esistente e le altre restano aperte. Una finestra i cui programmi girano nel suo processo si riavvia da sola, con la conferma descritta sopra, e `graphene --restart` non la tocca.

Questo non fa alcuna richiesta di rete e non dipende da `updates.check`. Graphene guarda
l'eseguibile da cui è stato avviato: un'AppImage scaricata con un altro nome non viene
notata, né una versione più vecchia rimessa al suo posto.

## Stato salvato

Graphene conserva alcuni file tra un avvio e l'altro: l'ultima dimensione della
finestra (per `startup_mode = "remember"`), il risultato dell'ultimo controllo degli
aggiornamenti, le azioni eseguite di recente dalla tavolozza dei comandi, la larghezza
del [pannello di aiuto](getting-started.md#il-pannello-di-aiuto) e se la finestra dei primi
passi è già stata mostrata. La
sottocartella `sessions/` contiene un file per
finestra aperta, riscritto mentre è in esecuzione e conservato dopo la chiusura per
l'avvio successivo.

| Sistema | Cartella di stato                           |
|---------|---------------------------------------------|
| Linux   | `~/.local/state/graphene/`                  |
| macOS   | `~/Library/Application Support/graphene/`   |

Quando `XDG_STATE_HOME` è impostata, viene usata invece `$XDG_STATE_HOME/graphene/`.
Eliminare la cartella non ha conseguenze.

## Log

Graphene scrive gli avvisi e gli errori nel suo standard error. La variabile d'ambiente
`RUST_LOG` imposta il livello (predefinito `warn`), per esempio:

```bash
RUST_LOG=info graphene
```

Avvia Graphene da un altro terminale per vederli.
