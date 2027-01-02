[English](../en/profiles-and-layouts.md) · [Français](../fr/profiles-and-layouts.md) · [Español](../es/profiles-and-layouts.md) · [Deutsch](../de/profiles-and-layouts.md)

# Profili e layout

Un **profilo** è un insieme di impostazioni con un nome per un riquadro: il programma
che avvia, la sua cartella, il suo ambiente e i suoi colori.

Un **layout** è una disposizione con un nome di schede e divisioni, con ciò che avvia ognuno dei suoi riquadri.

- [File dei profili](#file-dei-profili)
- [Chiavi di un profilo](#chiavi-di-un-profilo)
- [Colori di un riquadro](#colori-di-un-riquadro)
- [Carattere di un riquadro](#carattere-di-un-riquadro)
- [Colore della scheda di un profilo](#colore-della-scheda-di-un-profilo)
- [Profilo predefinito](#profilo-predefinito)
- [Cambio automatico](#cambio-automatico)
- [Modifica nelle impostazioni](#modifica-nelle-impostazioni)
- [Sessioni salvate](#sessioni-salvate)
- [File dei layout](#file-dei-layout)
- [Aprire un layout](#aprire-un-layout)
- [Apertura all'avvio](#apertura-allavvio)
- [Scorciatoie, tavolozza e menu](#scorciatoie-tavolozza-e-menu)
- [Salvare la finestra come layout](#salvare-la-finestra-come-layout)
- [Modificare i layout nelle impostazioni](#modificare-i-layout-nelle-impostazioni)

## File dei profili

Ogni profilo è un file della cartella `profiles`, accanto a `config.toml`
(`~/.config/graphene/profiles/` su Linux). Il suo nome è quello del file senza
`.toml`. Tutte le chiavi sono facoltative:

```toml
# profiles/prod.toml
command = ["ssh", "prod"]
cwd = "~/work/api"
theme = "gruvbox-dark"

[env]
AWS_PROFILE = "prod"

[font]
family = "JetBrains Mono"
size = 14

[colors]
background = "#3b0000"
```

## Chiavi di un profilo

| Chiave | Effetto |
|--------|---------|
| `command` | Programma eseguito al posto della shell, seguito dai suoi argomenti. Senza, la shell si avvia con la sua integrazione. |
| `cwd` | Cartella di partenza, `~` per la cartella personale. Senza, la cartella del riquadro attivo. Una cartella che non esiste più dà la superiore più vicina. |
| `[env]` | Variabili aggiunte all'ambiente del programma. |
| `theme` | Tema del riquadro, per nome: vedi [colori di un riquadro](#colori-di-un-riquadro). |
| `tab_color` | Colore delle schede il cui riquadro attivo ha questo profilo: `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` o `#rrggbb`. Vedi [colore della scheda di un profilo](#colore-della-scheda-di-un-profilo). |
| `[font]` | `family`, `size` (punti da 6 a 72, oppure `"+2"` / `"-1"` rispetto a `font.size`), `line_height`, `letter_spacing`, `fallback`, e famiglia e stile `bold_*`, `italic_*` e `bold_italic_*`. Vedi [carattere di un riquadro](#carattere-di-un-riquadro). |
| `[colors]`, `[ui]` | Colori che sostituiscono quelli del tema, con le chiavi di un [file di tema](themes.md). |

Un file viene letto chiave per chiave: un errore è descritto nel banner in cima alla
finestra, con file, riga e chiave, e il resto del profilo si applica. Salvando un
profilo lo si rilegge: i colori valgono subito per i riquadri aperti, comando, cartella e
variabili per quelli aperti in seguito.

## Colori di un riquadro

`theme` e `[colors]` / `[ui]` cambiano la griglia e la barra del titolo dei riquadri del
profilo: per esempio uno sfondo rosso per la produzione. La barra delle schede, l'avviso,
i menu, le finestre di dialogo e le impostazioni mantengono il tema della finestra.

- `theme` indica un tema incluso o [un tema tuo](themes.md). Senza, il profilo parte dal
  tema della finestra.
- `[colors]` e `[ui]` sostituiscono alcuni colori di quel tema, gli altri restano.
- Un tema inesistente viene segnalato nell'avviso, e il riquadro mantiene il tema della
  finestra.

Salvare il profilo, il suo file di tema o la configurazione ricolora subito i riquadri
aperti.

## Carattere di un riquadro

`[font]` cambia il carattere della griglia dei riquadri del profilo. Le barre del titolo
e il resto dell'interfaccia mantengono il proprio.

- `family` indica il carattere della griglia. Senza, il riquadro usa `font.family`.
- `size` è un numero di punti, da 6 a 72, oppure una stringa con segno come `"+2"` o
  `"-1"` sommata a `font.size`. Senza, il riquadro usa `font.size`.
- `line_height` (da 1,0 a 2,0) e `letter_spacing` (da -2 a 10 pixel logici) regolano lo spazio tra
  le righe e tra i caratteri. Senza, il riquadro usa quelli di
  [`[font]`](configuration.md#font).
- `fallback` elenca le famiglie provate per i caratteri che mancano al carattere.
  Sostituisce `font.fallback`, non vi si aggiunge; `[]` toglie l'elenco per il riquadro.
- `bold_family`, `bold_style`, `italic_family`, `italic_style`, `bold_italic_family` e
  `bold_italic_style` scelgono i caratteri del grassetto e del corsivo. Ogni chiave
  sostituisce da sola quella di [`[font]`](configuration.md#font); una chiave assente o
  vuota la mantiene.
- Lo [zoom del riquadro](keybindings.md#scorrimento-e-dimensione-del-carattere) si applica
  sopra, e azzerarlo riporta alla dimensione del profilo.
- Legature e `font.features` sono quelli di `config.toml` per tutti i riquadri.

Salvare il profilo o la configurazione cambia subito il carattere dei riquadri aperti.

## Colore della scheda di un profilo

`tab_color` colora la scheda finché un riquadro del profilo è il suo riquadro attivo: la
scheda della tua shell di produzione diventa rossa e torna al suo aspetto normale quando
passi a un altro riquadro.

- I colori con nome sono quelli del tema della finestra, non quelli del profilo.
- Un [colore dato alla scheda](tabs-and-panes.md#colori-delle-schede) prevale su quello del
  profilo.
- Le regole del [cambio automatico](#cambio-automatico) lo cambiano come il resto
  dell'aspetto.

## Profilo predefinito

`profiles.default` indica il profilo dei riquadri aperti senza profilo: il primo
riquadro, le nuove schede e le divisioni. Sceglilo nella sezione **Profili** della
[finestra delle impostazioni](configuration.md#finestra-delle-impostazioni), o in
`config.toml`:

```toml
[profiles]
default = "work"
```

Con `graphene -e <programma>`, il programma viene eseguito nel primo riquadro al posto
del comando del profilo, nella cartella da cui l'hai avviato; le variabili del profilo
si applicano comunque.

## Cambio automatico

Le regole cambiano l'aspetto di un riquadro in base a ciò che vi è in esecuzione: uno
sfondo rosso finché si è `root` o su un host di produzione, un carattere più grande nella
cartella delle presentazioni. Si scrivono in `config.toml`, ciascuna con un `profile` e
una condizione `when`:

```toml
# config.toml
[[profiles.rules]]
profile = "danger"
when = 'user == "root" || host ~ "prod*"'

[[profiles.rules]]
profile = "big"
when = 'dir ~ "~/slides/**" && !(command == "vim")'
```

| Campo | Cosa contiene |
|-------|---------------|
| `user` | L'utente del programma in primo piano, `root` con `sudo`. In una sessione ssh, quello con cui ci si è connessi. |
| `host` | L'host di una [sessione ssh](command-blocks.md), senza l'utente: sia il suo `HostName` sia il nome digitato per raggiungerlo, come un alias di `~/.ssh/config`. Valorizzato solo lì. |
| `dir` | La cartella corrente, quella sull'host in una sessione ssh. `~` all'inizio indica la cartella home di quel luogo. |
| `command` | Il programma in primo piano, la shell quando attende un comando. In una sessione ssh, solo mentre un comando è in esecuzione. |

- `==` e `!=` confrontano l'intero valore. `~` e `!~` lo confrontano con un modello: `*`
  è un testo qualsiasi, `?` un carattere. In `dir`, `*` e `?` restano in una cartella e
  `**` le attraversa: `~/slides/**` è quella cartella con tutto ciò che contiene.
- `&&`, `||`, `!` e le parentesi combinano i test; `&&` ha la precedenza su `||`. Le
  stringhe stanno tra virgolette doppie, `\"` e `\\` indicano una virgoletta e una barra
  rovesciata.
- Un test su un valore che il riquadro non ha è falso, `!=` e `!~` compresi:
  `host != "prod"` è falso sul proprio computer, `!(host == "prod")` è vero.
- Un test `host` con `==` o `~` è vero quando corrisponde uno dei due nomi: dopo
  `ssh prod`, con `HostName 10.0.0.1`, valgono sia `host ~ "prod*"` sia `host ~ "10.*"`.
  `!=` e `!~` sono l'opposto, veri quando nessuno dei due corrisponde. I nomi sono noti solo
  con l'[integrazione con la shell](command-blocks.md#sessioni-ssh) attiva sull'host, quindi
  non in modalità `off`.
- Si applica solo l'aspetto del profilo: tema, colori, carattere e colore della scheda. Un programma già avviato
  mantiene comando, cartella e variabili.
- Quando più regole corrispondono, si sommano nell'ordine del file: la prima che imposta un
  valore lo mantiene, le successive impostano il resto, e il profilo del riquadro viene per
  ultimo.
- Quando nessuna regola corrisponde più, il riquadro riprende il suo aspetto.

Una condizione scritta male è segnalata nel banner con la sua colonna, e la regola è
ignorata. I riquadri sono esaminati poco dopo un output, al massimo una volta al secondo.
Su macOS, un riquadro che non passa dal server in background indica la shell come
`command`.

## Modifica nelle impostazioni

La sezione **Profili** della [finestra delle impostazioni](configuration.md#finestra-delle-impostazioni) modifica tutto
quanto sopra senza aprire alcun file:

- **Profilo predefinito**, in alto.
- **Profili**: l'elenco a sinistra, con **Nuovo profilo**, **Duplica**, **Rinomina** ed
  **Elimina**; a destra i campi del profilo selezionato. Un comando si scrive su una riga,
  con le virgolette attorno a una parola che contiene spazi; un campo vuoto rimuove la sua
  chiave. Rinominare un profilo aggiorna il profilo predefinito, le regole, i layout e
  le scorciatoie che lo nominano.
- **Regole**: una riga ciascuna, con profilo e condizione, controllata mentre si scrive. Le
  frecce ne cambiano la priorità. Una nuova regola si aggiunge quando la condizione è
  valida.

Le modifiche vengono scritte subito nei file, conservando i commenti.

## Sessioni salvate

Un riquadro ricorda il suo profilo: il
[ripristino della sessione](configuration.md#window) riavvia il suo comando e le sue
variabili, nella cartella in cui si trovava il riquadro. Una finestra ripresa con i
suoi programmi li conserva così come sono.

## File dei layout

Ogni layout è un file della cartella `layouts`, accanto a `config.toml`
(`~/.config/graphene/layouts/` su Linux). Il suo nome è quello del file senza
`.toml`. Elenca le schede in tabelle `[[tab]]`:

```toml
# layouts/dev.toml
[[tab]]
title = "api"
active = true

[tab.split]
direction = "right"
ratio = 0.6

[tab.split.first]
profile = "server"

[tab.split.second.split]
direction = "down"

[tab.split.second.split.first]
command = ["npm", "run", "dev"]
cwd = "~/work/api/front"

[tab.split.second.split.second]
profile = "prod"
focus = true

[[tab]]
title = "notes"
[tab.pane]
cwd = "~/notes"
```

Una scheda contiene un riquadro, `[tab.pane]`, o una divisione, `[tab.split]`. Una
divisione ha un lato `first` e un lato `second`, ciascuno un riquadro o a sua volta
una `split`.

| Chiave | Effetto |
|-----|--------------|
| `title` | Titolo della scheda. Senza, il titolo automatico. |
| `active` | La scheda mostrata all'apertura del layout, altrimenti la prima. |
| `direction` | `"right"` mette `first` a sinistra, `"down"` lo mette in alto. |
| `ratio` | Quota di `first`, tra 0 e 1, 0.5 per impostazione predefinita. Un riquadro non è mai più piccolo di 10 colonne per 3 righe. |
| `profile` | [Profilo](#file-dei-profili) del riquadro, altrimenti quello predefinito. |
| `command`, `cwd`, `[env]` | Ciò che il riquadro avvia, al posto di quanto dice il suo profilo. `command` viene digitato nella shell, che resta aperta quando termina. Senza `cwd` né qui né nel profilo, la cartella del riquadro attivo; una cartella che non esiste più dà la più vicina cartella superiore. |
| `focus` | Il riquadro con la tastiera nella sua scheda, altrimenti il primo. |
| `color` | [Colore](tabs-and-panes.md#colori-delle-schede) della scheda: `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` o `#rrggbb`. Senza, quello del profilo. |
| `icon` | [Icona](tabs-and-panes.md#icone-delle-schede) della scheda: `shell`, `editor`, `ssh`, `docker`, `kubernetes`, `git`, `python`, `rust`, `javascript`, `java`, `database`, `build`, `packages`, `files`, `pager`, `monitor`, `network`, `assistant` o `program`. Senza, l'icona automatica. |
| `group` | `name` del `[[group]]` della scheda. Le schede di un gruppo vengono accostate. |
| `name`, `color`, `collapsed` | Di un `[[group]]`: il nome del [gruppo](tabs-and-panes.md#gruppi-di-schede), unico nel file, il suo colore (scritto come per una scheda; senza, ne viene scelto uno) e se si apre compresso. Il gruppo della scheda mostrata si apre espanso. |

Le schede possono avere anche un colore, un'icona e un gruppo. Un gruppo è una tabella
`[[group]]`, che le sue schede nominano:

```toml
[[group]]
name = "api"
color = "green"
collapsed = false

[[tab]]
group = "api"
color = "#aa3355"
icon = "docker"
[tab.pane]
```

Un errore è descritto nel banner all'apertura del layout, e il resto del file si
applica.

## Aprire un layout

Le sue schede sono aggiunte dopo l'ultima della finestra, che mostra quella attiva.
Nulla viene chiuso e nessun programma si ferma. Un riquadro che non può avviarsi è
tralasciato.

## Apertura all'avvio

`window.startup` indica cosa apre un avvio. Sceglilo nella sezione **Finestra** della
[finestra delle impostazioni](configuration.md#finestra-delle-impostazioni) (il layout
predefinito nella sua sezione **Layout**), o in `config.toml`:

```toml
[window]
startup = "layout"

[layouts]
default = "dev"
```

- `"fresh"` (predefinito): una finestra con un solo riquadro.
- `"session"`: le finestre dell'ultima sessione, vedi il
  [ripristino della sessione](configuration.md#window).
- `"layout"`: il layout indicato da `layouts.default`. Se non è impostato o non si può
  leggere, la finestra si apre con un solo riquadro e l'avviso spiega perché.
- `"picker"`: un elenco chiede cosa aprire: l'ultima sessione se c'è, un layout o una
  finestra vuota. Si cerca come nella tavolozza dei comandi; `Esc` mantiene la finestra
  vuota. Senza sessione né layout, non viene chiesto nulla.

`graphene --layout <nome>` apre il layout `<nome>`, qualunque cosa dica `window.startup`.
Non si può combinare con `-e`, `-E`, `--quick` o `--restore-session`.

Un layout aperto all'avvio prende il posto del riquadro vuoto della finestra. Il
[quick terminal](quick-terminal.md), `-e`, `-E` e `--no-restore` non aprono alcun layout
e non chiedono nulla.

## Scorciatoie, tavolozza e menu

Una volta creati profili e layout, avviali da:

- la freccia accanto al `+` della barra delle schede (sotto quando la barra è di lato):
  una nuova scheda di ogni profilo, quello predefinito per primo e segnalato, ogni layout
  e **Salva come layout**;
- la [tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi): **Apri il layout**,
  **Nuova scheda**, **Dividi a destra** e **Dividi in basso** per ogni profilo, e
  **Salva come layout**;
- uno script, con [`graphene ctl`](remote-control.md#aprire-finestre-schede-e-riquadri):
  `new-tab --profile prod` o `open-layout dev`;
- una tua scorciatoia, impostata nel gruppo **Layout e profili** della sezione
  **Tastiera** della [finestra delle impostazioni](configuration.md#finestra-delle-impostazioni),
  o in [`keybindings.toml`](keybindings.md#nomi-delle-azioni):

```toml
[keybindings]
"Ctrl+Alt+P" = "new_tab_profile:prod"
"Ctrl+Alt+D" = "open_layout:dev"
```

Una scorciatoia che nomina un profilo o un layout senza file viene mantenuta: premerla lo
segnala nel banner.

## Salvare la finestra come layout

La finestra è salvata così com'è: schede, divisioni e loro dimensioni, titoli, colori
e icone che hai scelto, gruppi, scheda e riquadri attivi, cartella e profilo di ogni riquadro. I programmi in esecuzione non
sono salvati: un riquadro riavvia la sua shell, o il comando del suo profilo. Un nome
già usato chiede conferma prima di sostituire il file.

## Modificare i layout nelle impostazioni

La sezione **Layout** della [finestra delle impostazioni](configuration.md#finestra-delle-impostazioni)
modifica i layout senza aprire un file:

- **Layout predefinito**, in alto: quello aperto all'avvio con `window.startup = "layout"`.
- L'elenco a sinistra, con **Nuovo layout**, **Salva la finestra…**, **Rinomina** ed
  **Elimina**. Rinominare un layout aggiorna il layout predefinito e le scorciatoie che lo
  aprono.
- A destra, le schede del layout: aggiungile, rinominale, spostale, rimuovile e scegli
  quella mostrata all'apertura.
- Sopra l'anteprima, il colore, l'icona e il gruppo della scheda. Digita un nome per creare
  un gruppo, poi rinominalo, coloralo, fallo aprire compresso o scioglilo.
- Sotto, un'anteprima in scala della scheda. Fai clic su un riquadro per modificarne il
  profilo, il comando, la cartella, le variabili e se è quello attivo; dividilo a destra o
  in basso, o rimuovilo; trascina un bordo per ridimensionarlo.

Le modifiche vengono scritte subito nel file, mantenendo i tuoi commenti. Un file con un
errore è mostrato con i suoi errori e non viene toccato finché non lo correggi a mano.
