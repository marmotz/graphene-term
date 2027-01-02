# Italian. Same identifiers as en-US.ftl, which documents each message.

## Terminal actions

copy = Copia
paste = Incolla
scroll-page-up = Scorri su di una pagina
scroll-page-down = Scorri giù di una pagina
scroll-line-up = Scorri su di una riga
scroll-line-down = Scorri giù di una riga
move-tab-left = Sposta la scheda a sinistra
move-tab-right = Sposta la scheda a destra
move-tab-to-new-window = Sposta la scheda in una nuova finestra
move-tab-to-window = Sposta la scheda in una finestra…
move-tab = Sposta nella finestra
add-to-tab-group = Aggiungi a un gruppo
move-to-tab-group = Sposta nel gruppo
move-to-new-window = Nuova finestra
move-to-other-window = { $title } ({ $tabs ->
    [one] 1 scheda
   *[other] { $tabs } schede
})
move-tab-placeholder = Scegli una finestra
untitled-window = Finestra senza titolo
scroll-to-top = Vai all'inizio
scroll-to-bottom = Vai alla fine
font-size-increase = Ingrandisci il carattere
font-size-decrease = Riduci il carattere
font-size-reset = Ripristina la dimensione del carattere
font-size-reset-all = Ripristina la dimensione del carattere in tutti i riquadri

## Command blocks actions

previous-block = Blocco di comando precedente
next-block = Blocco di comando successivo
select-all-blocks = Seleziona tutti i blocchi
clear-block-selection = Deseleziona tutto
select-block = Seleziona il blocco
deselect-block = Deseleziona il blocco
select-up-to-here = Seleziona fino a qui
copy-command = Copia il comando del blocco
copy-output = Copia l'output del blocco
copy-block = Copia il blocco
toggle-fold = Comprimi / espandi il blocco
toggle-fold-all = Comprimi / espandi tutti i blocchi
fold-block = Comprimi il blocco
unfold-block = Espandi il blocco
rerun-block = Riesegui il blocco
ssh-reconnect = Riconnetti SSH
watch-block = Riesegui il blocco a ogni modifica
stop-watch = Interrompi il monitoraggio
block-submenu = Blocco
data-submenu = Dati
toggle-bookmark = Aggiungi / rimuovi segnalibro
toggle-structured-view = Vista strutturata / testo
show-as-format = Mostra come { $format }
show-as-text = Mostra il testo
toggle-filter = Filtra l'output / testo
filter-output = Filtra l'output
copy-result = Copia il risultato
copy-as-command = Copia come comando
copy-value = Copia valore
copy-row = Copia riga
copy-subtree = Copia sottoalbero
copy-path = Copia percorso
copy-all = Copia tutto
copy-all-shown = Copia tutto: come visualizzato
copy-all-data = Copia tutto: completo
export-data = Esporta dati
export-data-shown = Esporta: come visualizzato
export-data-all = Esporta: completo
structured-text = Testo
structured-table = Tabella
structured-filter = Filtro:
structured-slow = Output grande: la vista strutturata può essere lenta
filter-label = Filtra
filter-keep = tieni
filter-exclude = escludi
filter-before = prima
filter-after = dopo
filter-add-text = + testo
filter-waiting = in attesa della fine del JSON
filter-not-json = l'input non è JSON
filter-truncated = output troncato: troppo grande
filter-lines = { $shown ->
    [one] { $shown } riga
   *[other] { $shown } righe
}
# $shown: the lines the filter leaves; $total: the lines of the output.
filter-count = { $total ->
    [one] { $shown } / { $total } riga
   *[other] { $shown } / { $total } righe
}
block-menu = Menu del blocco
rerun-no-command = Questo blocco non ha un comando da rieseguire.
rerun-other-host = Il prompt non è sull'host su cui è stato eseguito questo comando.
reconnect-no-connection = Non c'è nessuna connessione interrotta da ristabilire.
rerun-no-directory-change = Questa shell non può passare alla directory del blocco.
rerun-directory-title = Eseguire nella directory del blocco?
rerun-directory-message = Il prompt non è più nella directory in cui questo comando è stato eseguito.
rerun-directory-unavailable = Questa shell non può tornarci per un solo comando. Aprine una nuova.
rerun-directory-original = Blocco: { $path }
rerun-directory-current = Prompt: { $path }
rerun-here = Esegui qui
rerun-original = Directory originale
rerun-directory-failed = Comando non eseguito: impossibile entrare in { $path }
watch-remote = I file di un host remoto non possono essere monitorati.
watch-no-thread = I file non possono essere monitorati.
watch-indicator = Monitorato
watch-stop-tooltip = Interrompi il monitoraggio di { $path }
watch-box-title = Riesegui a ogni modifica dei file
watch-box-directory = Directory monitorata
watch-box-patterns = Ignora anche
watch-box-patterns-hint = Modelli come in .gitignore, uno per riga. I file esclusi da .gitignore sono già ignorati.
watch-box-keys = { $modifier }+Invio: avvia   Tab: campo successivo   Esc: annulla
watch-no-directory = Questa directory non esiste.
watch-invalid-pattern = Modello non valido: { $pattern }
watch-directory-gone = Monitoraggio interrotto: la directory è stata rimossa.
watch-limit = Monitoraggio interrotto: è stato raggiunto il limite di sistema dei file monitorati. Ignora più file o monitora una directory più piccola.
watch-failed = Monitoraggio interrotto: { $error }
watch-stopped-cleared = Monitoraggio interrotto: lo schermo è stato cancellato.
watch-stopped-host = Monitoraggio interrotto: la shell ha cambiato host.
blocks-selected = { $count ->
    [one] 1 blocco selezionato
   *[other] { $count } blocchi selezionati
}
selection-export = Esporta
block-status-bar = Clic: seleziona il blocco · Shift+clic: intervallo · { $modifier }+clic: aggiungi o togli
name-bookmark = Dai un nome al segnalibro
previous-bookmark = Segnalibro precedente
next-bookmark = Segnalibro successivo
list-bookmarks = Elenco dei segnalibri
create-trigger = Crea un trigger
bookmark-block = Aggiungi segnalibro al blocco
remove-bookmark = Rimuovi segnalibro
lines-hidden = { $rows ->
    [one] { $rows } riga nascosta
   *[other] { $rows } righe nascoste
}
# Spiegazioni sotto l'ultimo comando fallito e il pulsante che inserisce nel prompt il
# comando suggerito.
failure-command-not-found = Il comando «{ $name }» non è stato trovato. Forse non è installato o il nome è scritto male.
failure-command-unknown = Un comando non è stato trovato. Forse non è installato o il nome è scritto male.
failure-not-executable = «{ $path }» non ha il permesso di esecuzione. Assegnalo, poi eseguilo di nuovo.
failure-permission = Non hai il permesso di accedere a «{ $path }». Controlla il proprietario e i permessi.
failure-permission-unknown = Non hai il permesso di farlo. Controlla i permessi dei file interessati.
failure-no-such-file = «{ $path }» non esiste. Controlla il nome e la cartella in cui ti trovi.
failure-no-such-file-unknown = Un file o una cartella non esiste. Controlla i nomi e la cartella in cui ti trovi.
failure-port-in-use = La porta { $port } è già usata da un altro programma. Fermalo o scegli un'altra porta.
failure-port-in-use-unknown = La porta di rete è già usata da un altro programma. Fermalo o scegli un'altra porta.
failure-disk-full = Il disco è pieno. Libera spazio, poi esegui di nuovo il comando.
failure-insert = Inserisci
failure-run = Esegui

## Search bar

open-search = Cerca nella cronologia del riquadro
open-history = Cerca nella cronologia dei blocchi
hints = Etichetta gli elementi a schermo
copy-mode = Modalità copia
copy-left = Cursore a sinistra
copy-right = Cursore a destra
copy-up = Cursore in alto
copy-down = Cursore in basso
copy-word-next = Parola successiva
copy-word-previous = Parola precedente
copy-word-end = Fine della parola
copy-line-start = Inizio della riga
copy-line-end = Fine della riga
copy-first-non-blank = Primo carattere della riga
copy-page-up = Cursore di una pagina in su
copy-page-down = Cursore di una pagina in giù
copy-block-start = Inizio del blocco
copy-block-end = Fine del blocco
copy-select = Seleziona caratteri
copy-select-lines = Seleziona righe
copy-select-block = Seleziona un rettangolo
copy-extend-left = Estendi la selezione a sinistra
copy-extend-right = Estendi la selezione a destra
copy-extend-up = Estendi la selezione in alto
copy-extend-down = Estendi la selezione in basso
hint-open = Apri
hint-insert = Inserisci
# Name of the global shortcut, shown by the desktop under Wayland.
global-shortcut-description = Mostra o nasconde il terminale rapido
hint-help = Modalità etichette · Digita un'etichetta, poi c copia · o apri · i inserisci · Spazio seleziona più voci · Esc esci
hint-check = Seleziona / deseleziona
hint-checked = Modalità etichette · { $count } selezionate · Digita un'altra etichetta e Spazio, o Invio per agire · Esc esci
search-placeholder = Cerca
invalid-regex = Espressione regolare non valida
search-zone-both = Tutto
search-zone-command = Comandi
search-zone-output = Output
search-status-all = Tutti
search-status-success = Riusciti
search-status-failure = Falliti

## Tabs and panes actions

new-window = Nuova finestra
toggle-fullscreen = Attiva o disattiva lo schermo intero
toggle-presentation-mode = Attiva o disattiva la modalità presentazione
reopen-closed = Riapri la scheda o il riquadro chiuso
new-tab = Nuova scheda
close-tab = Chiudi la scheda
close-pane = Chiudi il riquadro
next-tab = Scheda successiva
previous-tab = Scheda precedente
go-to-tab = Vai alla scheda { $tab }
split-right = Dividi a destra
split-down = Dividi in basso
focus-pane = { $direction ->
    [left] Vai al riquadro a sinistra
    [right] Vai al riquadro a destra
    [up] Vai al riquadro in alto
   *[down] Vai al riquadro in basso
}
resize-pane = { $direction ->
    [left] Ridimensiona il riquadro verso sinistra
    [right] Ridimensiona il riquadro verso destra
    [up] Ridimensiona il riquadro verso l'alto
   *[down] Ridimensiona il riquadro verso il basso
}
next-pane = Riquadro successivo
previous-pane = Riquadro precedente
toggle-zoom = Ingrandisci / riduci il riquadro
toggle-broadcast-all = Trasmetti l'input a tutti i riquadri / interrompi
toggle-pane-private = Riquadro privato: non registrare nulla / interrompi
toggle-tab-private = Scheda privata: non registrare nulla / interrompi
zoom-pane = Ingrandisci il riquadro
unzoom-pane = Riduci il riquadro
split-vertical = Dividi verticalmente
split-horizontal = Dividi orizzontalmente
equalise-panes = Uniforma i riquadri
detach-pane = Sposta il riquadro in una nuova scheda
rename-tab = Rinomina la scheda
tab-color = { $color ->
    [red] Colora la scheda di rosso
    [green] Colora la scheda di verde
    [yellow] Colora la scheda di giallo
    [blue] Colora la scheda di blu
    [magenta] Colora la scheda di magenta
    [cyan] Colora la scheda di ciano
    [custom] Colora la scheda con un colore libero...
   *[default] Togli il colore della scheda
}
tab-color-menu = Colore
tab-color-name = { $color ->
    [red] Rosso
    [green] Verde
    [yellow] Giallo
    [blue] Blu
    [magenta] Magenta
    [cyan] Ciano
    [custom] Altro...
   *[default] Predefinito
}
tab-color-heading = Colore della scheda
tab-color-hint = Scrivi un colore #rrggbb, o lascia vuoto per quello predefinito.
tab-color-invalid = Questo non è un colore: scrivi # e sei cifre esadecimali.
# Voci del menu della scheda, del menu dell'etichetta di un gruppo e della tavolozza.
new-tab-group = Nuovo gruppo di schede
remove-tab-from-group = Rimuovi dal gruppo
rename-tab-group = Rinomina il gruppo
collapse-tab-group = Comprimi il gruppo
expand-tab-group = Espandi il gruppo
ungroup-tabs = Sciogli il gruppo
tab-group-menu = Gruppo
tab-group-color = { $color ->
    [red] Colora il gruppo di schede di rosso
    [green] Colora il gruppo di schede di verde
    [yellow] Colora il gruppo di schede di giallo
    [blue] Colora il gruppo di schede di blu
    [magenta] Colora il gruppo di schede di magenta
    [cyan] Colora il gruppo di schede di ciano
   *[custom] Colora il gruppo di schede con un colore personalizzato...
}
tab-group-color-heading = Colore del gruppo
tab-group-color-hint = Scrivi un colore #rrggbb.
tab-icon = { $icon ->
    [shell] Icona della scheda: Shell
    [editor] Icona della scheda: Editor
    [ssh] Icona della scheda: SSH
    [docker] Icona della scheda: Container
    [kubernetes] Icona della scheda: Kubernetes
    [git] Icona della scheda: Git
    [python] Icona della scheda: Python
    [rust] Icona della scheda: Rust
    [javascript] Icona della scheda: JavaScript
    [java] Icona della scheda: Java
    [database] Icona della scheda: Database
    [build] Icona della scheda: Compilazione
    [packages] Icona della scheda: Pacchetti
    [files] Icona della scheda: Gestore di file
    [pager] Icona della scheda: Paginatore
    [monitor] Icona della scheda: Monitor di sistema
    [network] Icona della scheda: Rete
    [assistant] Icona della scheda: Assistente
    [program] Icona della scheda: Altro programma
   *[automatic] Icona della scheda automatica
}
tab-icon-menu = Icona
tab-icon-name = { $icon ->
    [shell] Shell
    [editor] Editor
    [ssh] SSH
    [docker] Container
    [kubernetes] Kubernetes
    [git] Git
    [python] Python
    [rust] Rust
    [javascript] JavaScript
    [java] Java
    [database] Database
    [build] Compilazione
    [packages] Pacchetti
    [files] Gestore di file
    [pager] Paginatore
    [monitor] Monitor di sistema
    [network] Rete
    [assistant] Assistente
    [program] Altro programma
   *[automatic] Automatica
}
themes = Temi
more-themes = Altro...
command-palette = Tavolozza dei comandi
insert-snippet = Inserisci uno snippet
snippets-placeholder = Digita uno snippet
bookmarks-placeholder = Digita un segnalibro o un comando
startup-placeholder = Scegli cosa aprire
restore-last-session = Ripristina l'ultima sessione
empty-window = Finestra vuota
layout-tag = Layout
snippet-popup-keys = Tab: valore successivo · Maiusc+Tab: precedente · Invio: inserisci · Esc: annulla
snippet-global = globale
add = Aggiungi
remove = Rimuovi
snippets-global-root = Snippet globali
snippets-project-root = Progetto { $name }
# $path: the current folder of the active pane.
snippets-current-root = Cartella corrente: { $path }
snippets-current-pending = .graphene/snippets viene creata con il primo snippet
snippets-add-folder = Aggiungi una posizione
snippets-add-folder-hint = Una cartella di snippet, o un progetto con una cartella .graphene/snippets. ~ indica la cartella personale.
snippets-folder-missing = Questa cartella non esiste
snippets-new-category = Nuova categoria
snippets-subcategory = Sottocategoria
snippets-no-category = Senza categoria
snippets-search = Cerca uno snippet
snippets-move = Sposta
snippets-warnings = Avvisi
snippets-advanced = Opzioni avanzate
snippets-new-snippet = Nuovo snippet
snippets-name-invalid = Inserisci un nome senza barra
snippets-name-taken = Questo nome è già in uso
snippets-confirm-delete = Eliminare { $name }? L'azione non è reversibile.
snippets-empty = Ancora niente
snippet-save = Salva
edit = Modifica
# Short help under a field of the snippet form.
snippet-hint = { $hint ->
    [name] Mostrato nella palette dei comandi. Univoco nella sua posizione.
    [command] Invio va a capo. Scrivi {"{{"}nome{"}}"} dove va chiesto un valore.
    [description] Mostrata accanto al nome e cercata insieme ad esso.
    [tags] Parole per trovare lo snippet per argomento.
    [credits] Autore, URL ed e-mail sono facoltativi: indicano l'origine di uno snippet condiviso.
   *[params] Trovati nel comando. Il valore predefinito è preselezionato quando il valore viene chiesto, e l'aiuto compare sotto il campo.
}
snippet-params-hint = I parametri sono i nomi tra doppie parentesi graffe nel comando.
snippet-notice-duplicate = { $name } è già definito da un file precedente: questo viene ignorato.
snippet-notice-unused = Il parametro { $param } di { $snippet } non è usato nel comando.
snippet-label = { $label ->
    [name] Nome
    [category] Categoria
    [command] Comando
    [description] Descrizione
    [tags] Tag (separati da virgole)
    [author] Autore
    [url] URL
    [mail] E-mail
    [params] Parametri
    [param-default] Valore predefinito
   *[param-help] Aiuto
}
open-settings = Impostazioni
quit = Esci da Graphene
quit-quick-terminal = Esci dal quick terminal
restart-graphene = Riavvia Graphene
toggle-help = Aiuto
show-shortcuts = Scorciatoie da tastiera
show-welcome = Pagina di benvenuto
show-onboarding = Primi passi

## Settings window

settings-section = { $section ->
    [language] Lingua
    [font] Carattere
    [window] Finestra
    [scrollback] Cronologia
    [blocks] Blocchi
    [history] Cronologia dei blocchi
    [cursor] Cursore
    [effects] Effetti
    [selection] Selezione
    [tabs] Schede
    [presentation] Presentazione
    [theme] Tema
    [keyboard] Tastiera
    [triggers] Trigger
    [notifications] Notifiche
    [quick-terminal] Quick terminal
    [help] Aiuto
    [snippets] Snippet
    [ssh] SSH
    [profiles] Profili
    [layouts] Layout
    [links] Collegamenti
    [hints] Hints
    [secrets] Segreti
   *[updates] Aggiornamenti
    [assistant] Assistente IA
}
settings-sidebar-group = { $group ->
    [appearance] Aspetto
    [terminal] Terminale
    [automation] Tastiera e automazione
    [sessions] Sessioni
   *[application] Applicazione
}
settings-field = { $field ->
    [language] Lingua
    [font-family] Famiglia
    [font-size] Dimensione
    [font-line-height] Interlinea
    [font-letter-spacing] Spaziatura dei caratteri
    [font-ligatures] Legature
    [font-features] Funzionalità OpenType
    [font-bold-family] Carattere del grassetto
    [font-bold-style] Stile del grassetto
    [font-italic-family] Carattere del corsivo
    [font-italic-style] Stile del corsivo
    [font-bold-italic-family] Carattere del grassetto corsivo
    [font-bold-italic-style] Stile del grassetto corsivo
    [startup-mode] Dimensione della finestra
    [window-startup] All'avvio
    [default-layout] Layout predefinito
    [window-width] Larghezza
    [window-height] Altezza
    [padding] Margine interno
    [background-opacity] Opacità dello sfondo
    [window-progress] Mostra l'avanzamento dei programmi
    [on-close] Alla chiusura di una finestra
    [remote-control] Consenti il controllo remoto
    [scrollback-lines] Righe conservate
    [standard-marks] Blocchi dai marcatori standard
    [subshell-integration] Integra le sotto-shell
    [history-enabled] Registra la cronologia
    [history-max-size-mb] Dimensione massima (MiB)
    [history-max-age-days] Età massima (giorni)
    [blocks-show-duration] Durata
    [blocks-show-exit-code] Codice di uscita
    [blocks-show-start-time] Ora di avvio
    [blocks-rerun-button] Pulsante riesegui
    [blocks-copy-command-button] Pulsante copia comando
    [blocks-copy-output-button] Pulsante copia output
    [blocks-menu-button] Pulsante del menu
    [blocks-failure-dashes] Barra tratteggiata
    [cursor-shape] Forma
    [cursor-blinking] Lampeggio
    [effects-cursor] Effetto del cursore
    [effects-window] Effetto finestra
    [effects-window-scope] Area dell'effetto finestra
    [effects-animated] Anima i tuoi shader
    [effects-reduced-motion] Riduci il movimento
    [keyboard-ime] Metodo di input (IME)
    [keyboard-sequence-timeout] Tempo tra i tasti di una sequenza (ms)
    [keyboard-key-hints-delay] Ritardo dell'aiuto tasti (ms)
    [word-separators] Separatori di parole
    [program-write] Scrittura degli appunti da parte dei programmi
    [confirm-paste] Conferma l'incollaggio di più righe
    [tab-position] Posizione
    [tab-icons] Icone dei programmi
    [theme-follow] Segui l'aspetto del sistema
    [theme-name] Tema
    [theme-light] Tema chiaro
    [theme-dark] Tema scuro
    [theme-minimum-contrast] Contrasto minimo
    [updates-check] Cerca aggiornamenti
    [updates-interval] Intervallo di ricerca
    [updates-whats-new] Mostra le novità dopo un aggiornamento
    [notifications-program] Notifiche dei programmi
    [notifications-command-finished] Avvisa quando termina un comando lungo
    [notifications-command-threshold] Soglia di un comando lungo (secondi)
    [notifications-bell] Avvisa al campanello del terminale
    [notifications-burst-count] Notifiche di fila prima del limite
    [notifications-per-second] Notifiche al secondo in seguito (0: nessun limite)
    [quick-terminal-enabled] Attiva il quick terminal
    [quick-terminal-hotkey] Scorciatoia globale
    [quick-terminal-edge] Bordo dello schermo
    [quick-terminal-size] Dimensione (% dello schermo)
    [quick-terminal-screen] Schermo
    [quick-terminal-animation] Durata dello scorrimento (ms)
    [quick-terminal-hide-on-focus-loss] Nascondi alla perdita del focus
    [help-tips] Suggerimenti e spiegazioni
    [presentation-text-size] Dimensione del testo (%)
    [presentation-show-keys] Mostra i tasti premuti
    [presentation-mute-notifications] Silenzia le notifiche
    [presentation-mask-secrets] Nascondi i segreti
    [snippets-project] Carica gli snippet dei progetti
    [ssh-integration] Integrazione
    [default-profile] Profilo predefinito
    [file-paths] Percorsi di file cliccabili
   *[quick-terminal-autostart] Avvia con la sessione
    [ai-enabled] Attiva l'assistente
    [ai-provider] Fornitore predefinito
}
# Title of a group of fields in a section of the settings window.
settings-group = { $group ->
    [layout-list] Layout
    [profile-list] Profili
    [rules] Regole
    [built-in-triggers] Trigger inclusi
    [own-triggers] I tuoi trigger
    [startup] Avvio
    [appearance] Aspetto
    [effects] Effetti
    [closing] Chiusura
    [remote-control] Controllo remoto
    [clipboard] Appunti
    [triggers] Attivazione
    [limits] Limiti
    [display] Visualizzazione
    [hosts] Host
    [history-state] Stato
    [font-faces] Grassetto e corsivo
    [font-fallback] Caratteri di riserva
    [history-hosts] Host SSH registrati
    [history-commands] Comandi esclusi
    [history-directories] Cartelle escluse
    [open-rules] Regole di apertura
    [hint-patterns] Modelli personalizzati
    [secret-rules] Regole di rilevamento
   *[behavior] Comportamento
    [providers] Fornitori
    [failed-blocks] Blocchi falliti
}
# Riga sotto ogni campo della finestra delle impostazioni: il suo effetto e il suo valore predefinito.
# $default: valore predefinito di un campo numerico, nel formato della lingua.
settings-field-hint = { $field ->
    [language] Lingua dei menu, della palette e delle impostazioni. Predefinito: quella del sistema.
    [font-family] Carattere del testo del terminale. Predefinito: il carattere a spaziatura fissa del sistema.
    [font-size] Dimensione del testo del terminale, in punti. Predefinito: { $default }.
    [font-line-height] Altezza di una riga, come multiplo della dimensione del carattere, da 1 a 2. Predefinito: { $default }.
    [font-letter-spacing] Pixel aggiunti tra i caratteri, o tolti se negativo, da -2 a 10. Predefinito: { $default }.
    [font-ligatures] -> o === come un solo simbolo, se il carattere lo permette. Predefinito: attivo.
    [font-features] Funzionalità OpenType del carattere, come zero o ss01. Predefinito: nessuna.
    [font-bold-family] Carattere del testo in grassetto. Predefinito: il carattere del terminale.
    [font-bold-style] Spessore e inclinazione del testo in grassetto. Predefinito: Bold.
    [font-italic-family] Carattere del testo in corsivo. Predefinito: il carattere del terminale.
    [font-italic-style] Spessore e inclinazione del testo in corsivo. Predefinito: Italic.
    [font-bold-italic-family] Carattere del testo in grassetto corsivo. Predefinito: il carattere del terminale.
    [font-bold-italic-style] Spessore e inclinazione del testo in grassetto corsivo. Predefinito: Bold Italic.
    [startup-mode] Dimensione di una nuova finestra. Predefinito: dimensione configurata.
    [window-startup] Cosa apre Graphene all’avvio. Predefinito: finestra vuota.
    [default-layout] Layout aperto all’avvio se Finestra › All’avvio richiede un layout. Predefinito: nessuno.
    [window-width] Larghezza di una nuova finestra, in pixel. Predefinito: { $default }.
    [window-height] Altezza di una nuova finestra, in pixel. Predefinito: { $default }.
    [padding] Spazio intorno al testo, in pixel. Predefinito: { $default }.
    [background-opacity] Da 0 (trasparente) a 1 (opaco). Predefinito: { $default }.
    [window-progress] Avanzamento nelle schede e nella barra. Predefinito: attivo.
    [on-close] Cosa fa la chiusura di una finestra ai programmi ancora in esecuzione. Predefinito: chiedi.
    [remote-control] Il comando graphene ctl può elencare finestre, schede e riquadri. Predefinito: attivo.
    [scrollback-lines] Righe di cronologia tenute da ogni riquadro. Predefinito: { $default }.
    [standard-marks] Le shell senza l'integrazione, anche dentro una integrata (kubectl exec), dividono i blocchi con i loro marcatori OSC 133 e comunicano la loro directory con OSC 7. Predefinito: attivo.
    [subshell-integration] Un bash, zsh o fish digitato in una shell di Graphene, o aperto con sudo, su, docker o podman, mantiene blocchi di comandi completi, cronologia e directory. Predefinito: attivo.
    [history-enabled] Comandi e output, cifrati su questo computer, segreti riconosciuti nascosti. Predefinito: no.
    [history-max-size-mb] Oltre questa vengono rimossi i blocchi più vecchi. Predefinito: { $default }.
    [history-max-age-days] I blocchi più vecchi vengono rimossi. Predefinito: { $default }.
    [blocks-show-duration] Durata del comando nell'intestazione del blocco, da 1 s. Predefinito: sì.
    [blocks-show-exit-code] Codice di uscita di un comando fallito nell'intestazione. Predefinito: sì.
    [blocks-show-start-time] Avvio del comando, con la data se non è oggi. Predefinito: sì.
    [blocks-rerun-button] Riesegue il comando del blocco sotto il puntatore. Predefinito: sì.
    [blocks-copy-command-button] Copia il comando del blocco sotto il puntatore. Predefinito: sì.
    [blocks-copy-output-button] Copia l'output del blocco sotto il puntatore. Predefinito: sì.
    [blocks-menu-button] Apre il menu del blocco sotto il puntatore. Predefinito: sì.
    [blocks-failure-dashes] Tratteggia la barra di stato di un comando fallito. Predefinito: sì.
    [cursor-shape] Forma del cursore; i programmi possono cambiarla. Predefinito: blocco.
    [cursor-blinking] Fa lampeggiare il cursore; i programmi possono cambiarlo. Predefinito: disattivo.
    [effects-cursor] Anima il cursore del testo. Predefinito: disattivato.
    [effects-window] Cambia l'aspetto della finestra. Predefinito: disattivato.
    [effects-window-scope] Parte della finestra coperta dall'effetto. Predefinito: testo del terminale.
    [effects-animated] Ridisegna di continuo i tuoi shader. Predefinito: disattivato.
    [effects-reduced-motion] Disattiva tutte le animazioni. Predefinito: disattivato.
    [keyboard-ime] Scrive tramite il metodo di input del sistema: testo CJK, emoji. Predefinito: attivo.
    [keyboard-sequence-timeout] Tempo per digitare il tasto successivo di una sequenza; 0 attende senza limite. Predefinito: { $default }.
    [keyboard-key-hints-delay] Attesa prima di elencare i tasti successivi di una sequenza o di una modalità. Predefinito: { $default }.
    [word-separators] Caratteri che terminano una parola con un doppio clic.
    [program-write] Cosa può fare un programma che copia del testo, dal riquadro attivo della finestra con il focus. Predefinito: consenti.
    [confirm-paste] Chiede prima di incollare più righe in un programma che le eseguirebbe una per una. Predefinito: attivo.
    [tab-position] Bordo della finestra dove si trova la barra delle schede. Predefinito: in alto.
    [tab-icons] Mostra su ogni scheda un'icona del programma del riquadro attivo. Un'icona scelta per una scheda è sempre mostrata. Predefinito: attivo.
    [theme-follow] Passa da un tema chiaro a uno scuro insieme al sistema. Predefinito: disattivo.
    [theme-name] Tema del terminale e dell'interfaccia. Predefinito: Graphene Night.
    [theme-light] Tema usato quando il sistema è in modalità chiara.
    [theme-dark] Tema usato quando il sistema è in modalità scura.
    [theme-minimum-contrast] Corregge il testo del terminale poco leggibile sul suo sfondo. Predefinito: disattivato.
    [updates-check] Chiede a GitHub se c'è una nuova versione. Predefinito: attivo.
    [updates-interval] Tempo tra due controlli. Predefinito: automatico, ogni 24 ore.
    [updates-whats-new] Elenca le modifiche dopo un aggiornamento, senza rete. Predefinito: attivo.
    [notifications-program] Mostra le notifiche inviate dai programmi. Predefinito: attivo.
    [notifications-command-finished] Avvisa quando termina un comando lungo. Predefinito: attivo.
    [notifications-command-threshold] I comandi più brevi non avvisano. Predefinito: { $default }.
    [notifications-bell] Trasforma il campanello del terminale in una notifica. Predefinito: disattivo.
    [notifications-burst-count] Notifiche che un riquadro può inviare in una volta. Predefinito: { $default }.
    [notifications-per-second] Ritmo delle notifiche oltre quel numero. Predefinito: { $default }.
    [quick-terminal-enabled] Permette a Graphene di avviare il quick terminal. Predefinito: disattivo.
    [quick-terminal-hotkey] Lo mostra o nasconde da qualsiasi applicazione. Su Wayland, il desktop chiede di confermarla e può usare un altro tasto. Predefinito: nessuna.
    [quick-terminal-edge] Bordo dello schermo da cui scorre. Predefinito: in alto.
    [quick-terminal-size] La sua altezza, o la sua larghezza da un bordo laterale. Predefinito: { $default }.
    [quick-terminal-screen] Schermo su cui appare. Predefinito: lo schermo sotto il puntatore del mouse.
    [quick-terminal-animation] Durata dello scorrimento; 0 per nessuno. Predefinito: { $default }.
    [quick-terminal-hide-on-focus-loss] Lo nasconde quando un'altra finestra prende il focus. Predefinito: attivo.
    [help-tips] Qualche suggerimento e la spiegazione dei comandi non riusciti. Predefinito: attivo.
    [presentation-text-size] Testo dei riquadri in modalità presentazione; 100 ne mantiene la dimensione. Predefinito: { $default }.
    [presentation-show-keys] Scorciatoie e tasti speciali in modalità presentazione, mai il testo digitato. Predefinito: attivato.
    [presentation-mute-notifications] Nessuna notifica desktop né badge in modalità presentazione. Predefinito: attivo.
    [presentation-mask-secrets] I segreti riconosciuti sono disegnati come pallini in modalità presentazione. Il rilevamento non trova tutti i segreti. Predefinito: attivo.
    [snippets-project] Legge .graphene/snippets qui e più in alto. Predefinito: attivo.
    [ssh-integration] Blocchi dei comandi sugli host raggiunti con ssh. Predefinito: in cache.
    [default-profile] Profilo dei riquadri aperti senza profilo, preso dalla cartella profiles. Predefinito: nessuno.
    [file-paths] I percorsi di file esistenti nell’output si aprono nel suo editor, alla riga indicata. Attivo per impostazione predefinita.
   *[quick-terminal-autostart] Lo avvia nascosto all'accesso. Predefinito: disattivo.
    [ai-enabled] Chiedere a un modello di spiegare, correggere o proporre un comando. Predefinito: disattivato.
    [ai-provider] Fornitore con cui inizia una conversazione. Predefinito: il primo.
}
choice-effect = { $effect ->
   *[off] Nessuno
    [glide] Scivolamento
    [fade] Dissolvenza
    [crt] Schermo CRT
}
choice-window-scope = { $scope ->
   *[terminal] Testo del terminale
    [interface] Anche pannelli e barre
    [window] Intera finestra
}
effect-file = File…
not-a-shader-file = Inserisci il percorso di un file .wgsl
effects-guide = Effetti e shader personali nella guida
system-monospace = Monospazio di sistema
no-profile = Nessuno
no-layout = Nessuno
active-screen = Schermo sotto il puntatore del mouse
primary-screen = Schermo principale
unknown-keys = Chiavi sconosciute
key-at-line = { $key } (riga { $line })
fix-file-by-hand = Il file non è leggibile: correggilo a mano. Fino ad allora le impostazioni restano disattivate.
quick-terminal-unavailable-on-wayland = Il quick terminal richiede XWayland su Wayland, e non ce n'è nessuno disponibile
quick-terminal-disabled = Attivalo per modificare le impostazioni qui sotto. Ha effetto al prossimo avvio di Graphene.
cannot-save = Impossibile salvare la modifica: { $error }
not-a-number = Inserisci un numero
not-a-whole-number = Inserisci un numero intero
at-least = Deve valere almeno { $min }
at-most = Deve valere al massimo { $max }

## Keyboard shortcuts

add-shortcut = Aggiungi
add-shortcut-hint = Aggiungi una scorciatoia
change-shortcut = Modifica
remove-shortcut = Rimuovi questa scorciatoia
no-shortcut = Nessuna scorciatoia
# $value: the default value of the setting, as its control shows it.
reset-to-default = Ripristina il valore predefinito ({ $value })
modified-only = Solo modificate
no-modified-settings = Nessuna impostazione differisce dal valore predefinito.
no-modified-shown = Nessuna impostazione modificata da mostrare in questa sezione.
reset-section = Ripristina la sezione…
# $names: the names of the modified settings of the section, separated by commas.
confirm-reset-section = Ripristinare il valore predefinito di queste impostazioni: { $names }?
reset-section-confirm = Ripristina
default-on = attivo
default-off = disattivo
default-empty = vuoto
press-shortcut = Premi una scorciatoia · Esc per annullare
press-keys = Premi i tasti · Invio per confermare · Esc per annullare
already-used-by = { $shortcut }: già usata da { $action }
# $shortcut: the captured keys, $other: the sequence they overlap with.
sequence-conflict = { $shortcut } è in conflitto con { $other }: una scorciatoia non può anche iniziare una sequenza
replace = Sostituisci
filter-actions = Filtra le azioni
no-action-matches = Nessuna azione corrisponde
search-shortcut = Cerca una scorciatoia
no-action-for-shortcut = Nessuna azione usa questa scorciatoia
action-group = { $group ->
    [tabs] Schede
    [panes] Riquadri
    [clipboard] Appunti
    [blocks] Blocchi
    [scroll] Scorrimento e ricerca
    [font] Carattere
   *[application] Applicazione
}
action-group-count = { action-group } ({ $count })
settings-shortcuts-title = Scorciatoie da tastiera
unfold-all = Espandi tutto
fold-all = Comprimi tutto

## Theme editor

theme-editor = Editor dei temi
theme-editor-intro = Modifica i colori dei tuoi temi. I temi integrati non sono modificabili: duplicane uno per ottenere una copia modificabile.
theme-colors-hint = Fai clic su un campione per scegliere un colore, oppure digita o incolla il suo codice #rrggbb. Ogni modifica viene salvata subito nel file del tema.
invalid-hex-color = Inserisci un colore nel formato #rrggbb
open-themes-folder = Apri la cartella dei temi
import-theme = Importa un tema…
theme-import = Importazione di temi
theme-import-intro = Usa un file di tema di iTerm2, Kitty, Alacritty o Ghostty. I suoi colori compaiono nell'editor dei temi qui sotto e non viene scritto nulla finché non salvi.
theme-import-preview = Non ancora salvato: il terminale mostra i colori di questo tema importato finché non salvi o annulli.
theme-import-name = Nome del tema
theme-import-save = Salva
theme-import-colors-hint = Fai clic su un campione per scegliere un colore, oppure digita o incolla il suo codice #rrggbb. Non viene scritto nulla finché non salvi.
theme-import-taken = Hai già un tema chiamato { $name }. Sostituiscilo o digita un altro nome.
theme-import-built-in = { $name } è un tema integrato: digita un altro nome.
theme-import-replace = Sostituisci
theme-import-read-error = Impossibile leggere il file: { $error }
theme-import-too-large = Questo file supera 1 MiB: non è un tema.
theme-import-syntax-error = Questo file non è un tema valido: { $error }
theme-import-no-colors = Questo file non ha un colore di sfondo né di testo: Graphene non può importarlo come tema.
theme-import-unsupported-color = { $key }: il colore { $value } non è supportato ed è stato tralasciato.
theme-import-include = Il file incluso { $file } non viene letto.
theme-import-more-warnings = { $count ->
    [one] È stato tralasciato { $count } altro elemento.
   *[other] Sono stati tralasciati { $count } altri elementi.
}
edited-theme = Tema da modificare
duplicate = Duplica
rename = Rinomina
delete = Elimina
new-theme-name = Nuovo nome
confirm = Conferma
confirm-delete-theme = Eliminare il tema { $name }? Il suo file viene cancellato.
built-in-theme = Questo tema integrato non è modificabile. Fai clic su Duplica per crearne una copia modificabile.
keep-text-color = Mantieni il colore del testo
theme-color-group = { $group ->
    [terminal] Colori del terminale
    [normal] Colori ANSI normali
    [bright] Colori ANSI brillanti
   *[interface] Colori dell'interfaccia
}
theme-color = { $key ->
    [foreground] Testo
    [background] Sfondo
    [cursor] Cursore
    [cursor-text] Testo sotto il cursore
    [selection-background] Sfondo della selezione
    [selection-foreground] Testo selezionato
    [normal-black] Nero normale
    [normal-red] Rosso normale
    [normal-green] Verde normale
    [normal-yellow] Giallo normale
    [normal-blue] Blu normale
    [normal-magenta] Magenta normale
    [normal-cyan] Ciano normale
    [normal-white] Bianco normale
    [bright-black] Nero brillante
    [bright-red] Rosso brillante
    [bright-green] Verde brillante
    [bright-yellow] Giallo brillante
    [bright-blue] Blu brillante
    [bright-magenta] Magenta brillante
    [bright-cyan] Ciano brillante
    [bright-white] Bianco brillante
    [tab-bar-background] Sfondo della barra delle schede
    [tab-active-background] Sfondo della scheda attiva
    [tab-active-text] Testo della scheda attiva
    [tab-inactive-text] Testo delle schede inattive
    [pane-border] Bordo dei riquadri
    [pane-broadcast] Barra del titolo dei riquadri in trasmissione
    [palette-background] Sfondo della tavolozza dei comandi
    [palette-text] Testo della tavolozza dei comandi
    [palette-match] Corrispondenze nella tavolozza dei comandi
    [palette-selection-background] Selezione nella tavolozza dei comandi
    [banner-background] Sfondo del banner
    [banner-text] Testo del banner
    [search-match-background] Corrispondenze della ricerca
    [hint-label-foreground] Testo delle etichette di suggerimento
    [hint-label-background] Sfondo delle etichette di suggerimento
    [hint-target-background] Sfondo dei bersagli
    [hint-checked-background] Sfondo dei bersagli selezionati
   *[search-current-background] Corrispondenza corrente della ricerca
}
theme-name-error = { $error ->
    [empty] Inserisci un nome
    [invalid] Un nome non può contenere / o \ né iniziare con un punto
   *[taken] Esiste già un tema con questo nome
}

## Help panel

help-back = Indietro
help-forward = Avanti
help-online = Apri questa pagina online
help-search = Cerca nella guida
help-no-results = Nessun risultato
help-learn-more = Scopri di più
help-light-theme = Passa al tema chiaro
help-dark-theme = Passa al tema scuro
help-clear-search = Cancella la ricerca
# $count: sections the search found, at least 1.
help-results = { $count ->
    [one] 1 risultato
   *[other] { $count } risultati
}
help-shortcuts-intro = Tutte le scorciatoie come sono impostate ora, modifiche comprese.
help-filter-shortcuts = Filtra per nome o tasto
help-edit-shortcuts = Modifica
help-no-shortcut = Nessuna scorciatoia
help-or = o
help-shortcuts-guide = Le scorciatoie nella guida
# $group: a group of the cheat sheet whose keys cannot be changed.
help-sheet-group = { $group ->
    [prompt] Al prompt
   *[palette] Nella tavolozza dei comandi
}
# $key: keys of the prompt or of the command palette, in the cheat sheet.
help-sheet-key = { $key ->
    [word] Inizio della parola precedente / successiva
    [delete-word] Cancellare la parola prima / dopo il cursore
    [line] Inizio / fine della riga
    [buffer] Inizio / fine di un comando su più righe
    [select-char] Estendere la selezione di un carattere
    [select-line] Estendere la selezione di una riga
    [select-to-line] Estendere la selezione fino all'inizio / alla fine della riga
    [select-word] Estendere la selezione fino all'inizio / alla fine di una parola
    [select-all] Selezionare tutta la riga di comando
    [new-line] Nuova riga, senza eseguire il comando
    [palette-choose] Scegliere una voce
    [palette-run] Eseguire la voce
    [palette-split-host] Aprire l'host SSH a destra / sotto
    [palette-help] Aprire l'aiuto della voce
   *[palette-close] Chiudere la tavolozza
}

## Command palette

palette-placeholder = Digita un comando, una scheda o un riquadro
# Titoli dei gruppi della tavolozza dei comandi, accanto a quelli delle azioni (action-group).
palette-recent = Recenti
palette-snippets = Snippet
palette-launch = Profili e layout
palette-modes = Modalità
palette-bookmarks = Segnalibri
palette-hosts = Host SSH
# $host: a host name of the SSH configuration, or a destination such as user@server.
connect-host = Connetti a { $host }
# Foot of the command palette, after the keys opening the selected SSH host.
palette-host-tab = Nuova scheda
palette-host-right = A destra
palette-host-down = Sotto
secret-answer = La risposta alla domanda fondamentale
secret-author = marmotz su GitHub
secret-graphene = Graphene
tab-entry = Scheda { $tab }: { $title }
pane-entry = Scheda { $tab } > riquadro { $pane }: { $title }
action-description = { $action ->
    [new-window] Apre un'altra finestra, nella cartella del riquadro attivo.
    [toggle-fullscreen] Fa occupare lo schermo alla finestra, o le restituisce le dimensioni.
    [toggle-presentation-mode] Ingrandisce il testo dei riquadri per mostrare la finestra, o lo ripristina.
    [reopen-closed] Riapre l'ultima scheda o riquadro chiuso, con nuove shell.
    [new-tab] Apre una scheda dopo l'ultima, con una nuova shell.
    [close-tab] Chiude la scheda e i suoi riquadri, chiedendo conferma se un programma è in esecuzione.
    [rename-tab] Dà alla scheda un nome tuo al posto del suo titolo.
    [tab-color-red] Tinge la scheda con il rosso del tema.
    [tab-color-green] Tinge la scheda con il verde del tema.
    [tab-color-yellow] Tinge la scheda con il giallo del tema.
    [tab-color-blue] Tinge la scheda con il blu del tema.
    [tab-color-magenta] Tinge la scheda con il magenta del tema.
    [tab-color-cyan] Tinge la scheda con il ciano del tema.
    [tab-color-custom] Tinge la scheda con un colore scritto come #rrggbb.
    [tab-color-default] Restituisce alla scheda l'aspetto predefinito.
    [tab-icon-shell] Mostra sulla scheda l'icona che raffigura un terminale, qualunque programma sia in esecuzione.
    [tab-icon-editor] Mostra sulla scheda l'icona che raffigura una matita, qualunque programma sia in esecuzione.
    [tab-icon-ssh] Mostra sulla scheda l'icona che raffigura un globo, qualunque programma sia in esecuzione.
    [tab-icon-docker] Mostra sulla scheda l'icona che raffigura un container, qualunque programma sia in esecuzione.
    [tab-icon-kubernetes] Mostra sulla scheda l'icona che raffigura un cubo, qualunque programma sia in esecuzione.
    [tab-icon-git] Mostra sulla scheda l'icona che raffigura un ramo, qualunque programma sia in esecuzione.
    [tab-icon-python] Mostra sulla scheda l'icona che raffigura Python, qualunque programma sia in esecuzione.
    [tab-icon-rust] Mostra sulla scheda l'icona che raffigura Rust, qualunque programma sia in esecuzione.
    [tab-icon-javascript] Mostra sulla scheda l'icona che raffigura JavaScript, qualunque programma sia in esecuzione.
    [tab-icon-java] Mostra sulla scheda l'icona che raffigura una tazza di caffè, qualunque programma sia in esecuzione.
    [tab-icon-database] Mostra sulla scheda l'icona che raffigura un database, qualunque programma sia in esecuzione.
    [tab-icon-build] Mostra sulla scheda l'icona che raffigura un martello, qualunque programma sia in esecuzione.
    [tab-icon-packages] Mostra sulla scheda l'icona che raffigura un pacchetto, qualunque programma sia in esecuzione.
    [tab-icon-files] Mostra sulla scheda l'icona che raffigura una cartella, qualunque programma sia in esecuzione.
    [tab-icon-pager] Mostra sulla scheda l'icona che raffigura un libro, qualunque programma sia in esecuzione.
    [tab-icon-monitor] Mostra sulla scheda l'icona che raffigura un indicatore, qualunque programma sia in esecuzione.
    [tab-icon-network] Mostra sulla scheda l'icona che raffigura un segnale, qualunque programma sia in esecuzione.
    [tab-icon-assistant] Mostra sulla scheda l'icona che raffigura un robot, qualunque programma sia in esecuzione.
    [tab-icon-program] Mostra sulla scheda l'icona che raffigura un ingranaggio, qualunque programma sia in esecuzione.
    [tab-icon-automatic] Torna a seguire il programma del riquadro attivo.
    [new-tab-group] Mette la scheda in un nuovo gruppo, con il nome che scrivi.
    [remove-tab-from-group] Toglie la scheda dal suo gruppo.
    [rename-tab-group] Rinomina il gruppo della scheda.
    [collapse-tab-group] Nasconde le schede del gruppo dietro la sua etichetta.
    [ungroup-tabs] Scioglie il gruppo; le sue schede restano.
    [tab-group-color-red] Dà al gruppo il rosso del tema.
    [tab-group-color-green] Dà al gruppo il verde del tema.
    [tab-group-color-yellow] Dà al gruppo il giallo del tema.
    [tab-group-color-blue] Dà al gruppo il blu del tema.
    [tab-group-color-magenta] Dà al gruppo il magenta del tema.
    [tab-group-color-cyan] Dà al gruppo il ciano del tema.
    [tab-group-color-custom] Dà al gruppo il valore #rrggbb che scrivi.
    [close-pane] Chiude il riquadro, chiedendo conferma se un programma è in esecuzione.
    [split-right] Divide il riquadro in due, il nuovo a destra.
    [split-down] Divide il riquadro in due, il nuovo sotto.
    [next-tab] Mostra la scheda successiva della barra delle schede.
    [previous-tab] Mostra la scheda precedente della barra delle schede.
    [next-pane] Dà la tastiera al riquadro successivo della scheda.
    [previous-pane] Dà la tastiera al riquadro precedente della scheda.
    [focus-pane-left] Dà la tastiera al riquadro a sinistra.
    [focus-pane-right] Dà la tastiera al riquadro a destra.
    [focus-pane-up] Dà la tastiera al riquadro in alto.
    [focus-pane-down] Dà la tastiera al riquadro in basso.
    [resize-pane-left] Sposta il bordo del riquadro verso sinistra.
    [resize-pane-right] Sposta il bordo del riquadro verso destra.
    [resize-pane-up] Sposta il bordo del riquadro verso l'alto.
    [resize-pane-down] Sposta il bordo del riquadro verso il basso.
    [toggle-zoom] Mostra il riquadro su tutta la scheda, o lo rimette al suo posto.
    [toggle-broadcast-all] Invia ciò che scrivi a tutti i riquadri della scheda, o smette.
    [toggle-pane-private] Tiene i comandi del riquadro fuori dalla cronologia dei blocchi, o smette.
    [toggle-tab-private] Tiene i comandi di tutti i riquadri della scheda fuori dalla cronologia dei blocchi, o smette.
    [equalise-panes] Dà la stessa dimensione a tutti i riquadri della scheda.
    [detach-pane] Sposta il riquadro in una scheda tutta sua.
    [copy] Copia la selezione, o il blocco selezionato, negli appunti.
    [paste] Incolla il testo degli appunti nel riquadro.
    [copy-command] Copia il comando del blocco selezionato, o dell'ultimo.
    [copy-output] Copia l'output del blocco selezionato, o dell'ultimo.
    [export-block] Apre una finestra per copiare i blocchi selezionati, o l’ultimo, come Markdown, HTML, testo ANSI o immagine.
    [compare-blocks] Mostra in una scheda propria le differenze tra gli output dei due blocchi selezionati.
    [compare-previous] Mostra che cosa è cambiato nel blocco selezionato (o l'ultimo) dall'esecuzione precedente dello stesso comando, presa dalla cronologia dei blocchi quando il riquadro non ne ha.
    [mark-for-compare] Segna il blocco selezionato (o l'ultimo), per confrontarne un altro con esso.
    [compare-with-marked] Mostra le differenze tra il blocco segnato e quello selezionato (o l'ultimo).
    [previous-block] Seleziona il blocco di comando sopra.
    [next-block] Seleziona il blocco di comando sotto.
    [select-all-blocks] Seleziona tutti i blocchi terminati e il comando in esecuzione.
    [clear-block-selection] Deseleziona i blocchi selezionati.
    [toggle-fold] Piega l'output del blocco selezionato (o dell'ultimo), o lo dispiega.
    [toggle-fold-all] Piega tutti i blocchi terminati, o li dispiega tutti.
    [toggle-structured-view] Mostra l'output del blocco selezionato (o dell'ultimo) come albero o tabella, o torna al testo.
    [toggle-filter] Filtra l'output del blocco selezionato (o dell'ultimo) con passaggi di testo o regex, o torna al testo.
    [watch-block] Riesegue il comando di un blocco a ogni modifica dei file.
    [stop-watch] Smette di rieseguire un blocco a ogni modifica dei file.
    [rerun-block] Riesegue il comando del blocco selezionato, o dell'ultimo.
    [ssh-reconnect] Esegue di nuovo il comando ssh dell'ultima connessione fallita o interrotta.
    [toggle-bookmark] Contrassegna il blocco selezionato (o l'ultimo) o ne rimuove il segnalibro. I blocchi contrassegnati restano quando la cronologia è piena.
    [name-bookmark] Dà un nome al segnalibro del blocco selezionato (o dell'ultimo), aggiungendolo se serve.
    [previous-bookmark] Seleziona il blocco contrassegnato sopra.
    [next-bookmark] Seleziona il blocco contrassegnato sotto.
    [list-bookmarks] Elenca i blocchi con segnalibro del pannello, per saltare a uno.
    [open-search] Cerca un testo nella cronologia del riquadro.
    [open-history] Trova i comandi passati e il loro output nella cronologia dei blocchi.
    [hints] Etichetta URL, identificatori e numeri a schermo, per copiarli, aprirli o inserirli.
    [copy-mode] Sposta un cursore nella cronologia con la tastiera.
    [copy-left] Modalità copia: sposta il cursore di un carattere a sinistra.
    [copy-right] Modalità copia: sposta il cursore di un carattere a destra.
    [copy-up] Modalità copia: sposta il cursore di una riga in alto.
    [copy-down] Modalità copia: sposta il cursore di una riga in basso.
    [copy-word-next] Modalità copia: sposta il cursore alla parola successiva.
    [copy-word-previous] Modalità copia: sposta il cursore alla parola precedente.
    [copy-word-end] Modalità copia: sposta il cursore alla fine della parola.
    [copy-line-start] Modalità copia: sposta il cursore all’inizio della riga.
    [copy-line-end] Modalità copia: sposta il cursore alla fine della riga.
    [copy-first-non-blank] Modalità copia: sposta il cursore al primo carattere della riga.
    [copy-page-up] Modalità copia: sposta il cursore di una pagina in su nel suo blocco.
    [copy-page-down] Modalità copia: sposta il cursore di una pagina in giù nel suo blocco.
    [copy-block-start] Modalità copia: sposta il cursore all’inizio del suo blocco.
    [copy-block-end] Modalità copia: sposta il cursore alla fine del suo blocco.
    [copy-select] Modalità copia: inizia o abbandona una selezione di caratteri.
    [copy-select-lines] Modalità copia: inizia o abbandona una selezione di righe intere.
    [copy-select-block] Modalità copia: inizia o abbandona una selezione a rettangolo.
    [copy-extend-left] Modalità copia: seleziona spostandosi di un carattere a sinistra.
    [copy-extend-right] Modalità copia: seleziona spostandosi di un carattere a destra.
    [copy-extend-up] Modalità copia: seleziona salendo di una riga.
    [copy-extend-down] Modalità copia: seleziona scendendo di una riga.
    [create-trigger] Crea un trigger dal testo selezionato, con la sua prima riga come modello.
    [scroll-page-up] Scorre su di una pagina, nel blocco selezionato o nella cronologia.
    [scroll-page-down] Scorre giù di una pagina, nel blocco selezionato o nella cronologia.
    [scroll-line-up] Scorre su di una riga, nel blocco selezionato o nella cronologia.
    [scroll-line-down] Scorre giù di una riga, nel blocco selezionato o nella cronologia.
    [move-tab-left] Sposta la scheda attiva di un posto a sinistra.
    [move-tab-right] Sposta la scheda attiva di un posto a destra.
    [move-tab-to-new-window] Sposta la scheda attiva in una finestra propria, con i programmi che continuano.
    [move-tab-to-window] Sposta la scheda attiva in un'altra finestra, con i programmi che continuano.
    [scroll-to-top] Va all'inizio della cronologia.
    [scroll-to-bottom] Torna alla fine della cronologia, al prompt.
    [font-size-increase] Ingrandisce il testo del riquadro.
    [font-size-decrease] Riduce il testo del riquadro.
    [font-size-reset] Riporta il riquadro alla dimensione del carattere configurata.
    [font-size-reset-all] Riporta tutti i riquadri alla dimensione del carattere configurata.
    [open-settings] Regola Graphene in una finestra a parte, senza modificare alcun file.
    [toggle-help] Apre la guida accanto al terminale, o la chiude.
    [toggle-assistant] Apre l'assistente accanto al terminale, o lo chiude.
    [assistant-explain] Chiede all’assistente di spiegare la selezione, o il comando selezionato o l’ultimo.
    [assistant-fix] Chiede all’assistente di correggere il comando fallito, quello selezionato o l’ultimo.
    [assistant-suggest] Chiede all’assistente un comando a partire dalla tua descrizione.
    [show-shortcuts] Elenca tutte le scorciatoie per gruppo, come sono impostate ora.
    [show-welcome] Apre l'aiuto sulla pagina di benvenuto: le funzioni principali a colpo d'occhio.
    [show-onboarding] Apre la finestra dei primi passi mostrata al primo avvio.
    [changelog] Apre l'aiuto sul registro delle versioni: cosa ha cambiato ogni versione, dalla più recente alla prima.
    [quit] Chiude la finestra, chiedendo conferma se un programma è in esecuzione.
    [restart] Riavvia Graphene con la versione installata, mantenendo i programmi delle finestre.
   *[quit-quick-terminal] Termina il quick terminal invece di nasconderlo.
}
palette-help = Aiuto
mode-resize = Ridimensiona
mode-panes = Riquadri
mode-tabs = Schede
mode-scroll = Scorrimento
mode-copy = Copia
switch-to-mode = Modalità: { $name }
enter-mode = Entra nella modalità { $name }
exit-mode = Esci dalla modalità
modes-title = Modalità
modes-hint = Tasti singoli che sostituiscono le scorciatoie fino a Esc.
new-mode = Nuova modalità
mode-shortcut = Scorciatoie per entrare in questa modalità
mode-name = Nome
mode-name-error = { $error ->
    [empty] Inserisci un nome
    [invalid] Solo lettere senza accenti, cifre e «_»
   *[taken] Esiste già una modalità con questo nome
}
leave-after = Esci dopo
add-mode-key = Aggiungi un tasto per…
# $name: the name of the mode.
confirm-delete-mode = Eliminare la modalità «{ $name }»? Vengono rimossi anche i tasti che la attivano.
restore = Ripristina
# Suggerimenti contestuali: l'etichetta sopra il titolo, il titolo e il testo di ogni suggerimento.
tip-badge = Suggerimento
tip-title = { $tip ->
    [create-split] Due programmi fianco a fianco
    [split] Organizza i riquadri
    [long] Ogni comando è un blocco
    [tabs] Vai direttamente a una scheda
    [search] Cerca invece di scorrere
    [hints] Modalità etichette
   *[palette] Tutte le azioni in un solo posto
}
tip-text = { $tip ->
    [create-split] Dividi il riquadro per avviare un'altra shell accanto a questa. Trascina il divisore tra i due per ripartire lo spazio.
    [split] Trascina un riquadro dalla barra del titolo per spostarlo altrove nella finestra o su una scheda. Ingrandiscine uno a tutta la scheda per un momento, o scrivi in tutti insieme.
    [long] Il suo output resta a parte: passa da un blocco all'altro, comprimi un output lungo che ingombra, o copia solo ciò che il comando ha stampato.
    [tabs] Le prime nove schede hanno ciascuna la propria scorciatoia. La tavolozza dei comandi trova anche una scheda o un riquadro dal nome.
    [search] La ricerca trova qualsiasi testo nella cronologia del riquadro, evidenzia ogni corrispondenza e ti porta dall'una all'altra.
    [hints] Ogni indirizzo, percorso, identificatore o numero a schermo ha una lettera. Digitala e scegli: c copia, o apri, i inserisci. Spazio ne seleziona più di una. Esc esce. Questo avviso compare una sola volta.
   *[palette] La tavolozza dei comandi elenca ogni azione con la sua scorciatoia: digita qualche lettera per trovarne una ed eseguirla.
}
# Prima dei tasti della tavolozza dei comandi, per un'azione senza scorciatoia propria.
tip-via-palette = Tavolozza

## Avviso in basso a destra dei riquadri
presentation-started = La modalità presentazione è attiva.
presentation-started-masked = La modalità presentazione è attiva. I segreti sono nascosti, ma il rilevamento non li trova tutti.
paste-cleaned = Dal testo incollato sono stati rimossi dei caratteri di controllo.
program-copied = Un programma ha copiato del testo negli appunti.
tab-not-moved = Impossibile spostare la scheda.
tab-left-detached = Impossibile aprire la scheda nell'altra finestra. È conservata in una finestra staccata.
program-copy-refused = A un programma non è stato permesso di scrivere negli appunti.
copied = Il testo è stato copiato negli appunti.
copy-failed = Impossibile copiare il testo: { $error }
image-not-copied = Impossibile copiare l’immagine: { $error }
paste-refused = Non incollato: c’è una finestra di dialogo aperta.
address-refused = Non aperto, { $reason ->
    [remote-file] un file su un altro computer
    [no-scheme] un indirizzo senza schema
   *[scheme] un tipo di indirizzo non supportato
}: { $address }
address-not-opened = L’indirizzo non è stato aperto: c’è una finestra di dialogo aperta.
path-refused = Non inserito, il percorso non è UTF-8 o contiene un carattere di controllo: { $name }
shell-not-started = Impossibile avviare la shell: { $error }
editor-not-started = Impossibile avviare l’editor { $name }: { $error }
file-not-written = Impossibile scrivere { $file }: { $error }
command-not-inserted = Comando non inserito. { $reason }
command-not-run = Comando non eseguito. { $reason }

## Version log page of the help panel
whats-new-title = Registro delle versioni
whats-new-since = Novità dalla versione { $version }
whats-new-all = Mostra tutta la cronologia
whats-new-all-changes = Tutte le modifiche su GitHub
change-group = { $kind ->
    [feature] Novità
    [breaking] Modifiche incompatibili
    [removed] Rimosso
    [deprecated] Deprecato
    [change] Modifiche
    [performance] Prestazioni
    [security] Sicurezza
   *[fix] Correzioni
}
fixes-count = { $count ->
    [one] 1 correzione
   *[other] { $count } correzioni
}

## Close confirmation dialog

confirm-close-title = { $target ->
    [pane] Chiudere questo riquadro?
    [tab] Chiudere questa scheda?
    [quick-terminal] Uscire dal quick terminal?
    [restart] Riavviare Graphene?
   *[window] Chiudere la finestra?
}
programs-running = { $count ->
    [one] { $programs } è ancora in esecuzione
   *[other] { $count } programmi sono ancora in esecuzione: { $programs }
}
close = Chiudi
# La finestra dei primi passi, mostrata al primo avvio.
onboarding-title = Primi passi
onboarding-theme = Tema
onboarding-theme-hint = Scegli i colori. Il terminale sullo sfondo cambia subito.
onboarding-font = Carattere
onboarding-font-hint = Il carattere del terminale e la sua dimensione.
onboarding-shortcuts = Scorciatoie principali
onboarding-shortcuts-hint = Quanto basta per orientarsi. La tavolozza dei comandi trova tutto il resto.
onboarding-help = Suggerimenti e assistente
onboarding-help-hint = Ciò che ti aiuta mentre lavori.
onboarding-assistant = Assistente (facoltativo)
onboarding-assistant-hint = Chiedi a un modello dei tuoi comandi, in un pannello accanto al terminale. Prova il tuo fornitore, poi salvalo per conservarlo.
onboarding-open-help = Apri la guida
onboarding-previous = Indietro
onboarding-next = Avanti
onboarding-finish = Fine
onboarding-skip = Salta
cancel = Annulla
keep-in-background = Mantieni in background
stop-all = Arresta tutto
dont-ask-again = Non chiedere più

## Finestra di dialogo prima di incollare più righe

# $count: le righe del testo.
paste-dialog-title = { $count ->
    [one] Incollare { $count } riga?
   *[other] Incollare { $count } righe?
}
paste-dialog-message = Il programma potrebbe eseguire ogni riga appena la riceve.
clipboard-dialog-title = Un programma vuole copiare
clipboard-dialog-message = Questo testo sostituirà il contenuto degli appunti.
open-links-dialog-title = { $count ->
    [one] Aprire questo indirizzo?
   *[other] Aprire questi { $count } indirizzi?
}
open-links-dialog-message = Lo riceverà l'applicazione impostata per questo tipo di indirizzo.
# $count: le righe che l'anteprima non mostra.
preview-more-lines = { $count ->
    [one] + { $count } riga
   *[other] + { $count } righe
}

ssh-dialog-title = Integrazione della shell su { $host }
ssh-dialog-origin = Richiesto da { $host }
ssh-dialog-message = Blocchi di comando su questo host. La scelta viene ricordata; Esc connette senza.
ssh-keep-cache = Conserva in cache
ssh-no-trace = Senza tracce
# A host reached by ssh without command blocks. $host: user@host, $detail: a shell name.
ssh-unsupported = Blocchi non disponibili su { $host }: { $reason ->
    [shell] shell { $detail } non supportata
    [base64] base64 non è presente
    [write] impossibile scrivere gli script
   *[package] script di integrazione non validi
}
ssh-disable = Disattiva

## Card of a tmux control pane, the one tmux -CC runs in

# $name: the tmux session.
tmux-session = Sessione tmux { $name }
# Title of the card until tmux answers.
tmux-connecting = Connessione a tmux…
tmux-host = Host
# Label of the number of windows of the session.
tmux-windows = Finestre
tmux-hint = Scollegandoti, la sessione e i suoi programmi restano in esecuzione in tmux. Forza l’uscita solo se tmux non risponde più.
tmux-detach = Scollega
# The button after a click, until tmux leaves.
tmux-detaching = Scollegamento…
tmux-force-exit = Forza l’uscita
# Banner. $version: the version of tmux.
tmux-too-old = tmux { $version } è troppo vecchio per tmux -CC: è richiesta la versione 3.2 o successiva
# Banner of a snippet or a hint not inserted. $text: the part of it showing its hidden characters.
hidden-characters-refused = Non inserito, caratteri nascosti: { $text }
tmux-unreadable = La versione di tmux non è leggibile: tmux -CC richiede la versione 3.2 o successiva
# Tooltip of a tmux tab. $session: the tmux session, $host: the machine it runs on.
tmux-tab = Sessione tmux { $session } su { $host }
# Written in a pane of tmux where tmux -CC is started again.
tmux-nested = tmux -CC non funziona in un riquadro di tmux: avvia tmux senza -CC

## Icona delle finestre mantenute in background

reopen = Riapri
windows-in-background = { $count ->
    [one] Una finestra mantenuta in background
   *[other] { $count } finestre mantenute in background
}

## Update banner

update-available = Graphene { $tag } è disponibile
open-release = Vedi la versione
ignore-version = Ignora questa versione

## Banner of a newer version installed while Graphene runs

version-installed = Graphene { $version } è installato
restart = Riavvia

## Banner of a window that runs its programs itself

local-programs = I programmi di questa finestra si fermeranno alla sua chiusura
local-programs-refused = I programmi si fermeranno con questa finestra, { $reason ->
    [symlink] collegamento simbolico rifiutato
    [not-a-directory] non è una cartella
   *[other-owner] cartella di un altro utente rifiutata
}: { $dir }

## Desktop notifications

command-finished = Comando terminato
command-failed = Comando non riuscito (codice { $code })
bell = Campanello
show-pane = Mostra il riquadro
duration-seconds = { $s } s
duration-minutes = { $s ->
    [0] { $min } min
   *[other] { $min } min { $s } s
}
duration-hours = { $min ->
    [0] { $h } h
   *[other] { $h } h { $min } min
}

## Comparison tab

compare-blocks = Confronta gli output
compare-previous-run = Confronta con l'esecuzione precedente
mark-for-compare = Segna per il confronto
compare-with-marked = Confronta con il blocco segnato
compare-no-previous-run = Nessuna esecuzione precedente di questo comando in questo riquadro.
compare-no-recorded-run = Nessuna esecuzione precedente di questo comando in questo riquadro né nella cronologia dei blocchi.
compare-secrets-hidden = Un lato viene dalla cronologia dei blocchi, che nasconde i segreti: sono nascosti su entrambi i lati.
compare-marked = Blocco segnato per il confronto.
compare-tab = Diff: { $command }
compare-tab-unnamed = Diff
compare-older = Precedente
compare-newer = Più recente
compare-no-command = Nessun comando
compare-succeeded = Riuscito
compare-computing = Confronto in corso…
compare-identical = I due output sono identici.
compare-identical-noise = I due output sono identici, a parte date, durate e identificativi.
compare-folded = { $count } righe identiche
compare-unified = Unificata
compare-side-by-side = Affiancata
compare-swap = Scambia i lati
compare-copy = Copia il diff
compare-ignore-noise = Ignora date, durate, identificativi
compare-previous = Precedente
compare-previous-tip = Differenza precedente (p)
compare-next = Successiva
compare-next-tip = Differenza successiva (n)

## Export window

export-block = Esporta blocco…
# $count: selected blocks exported, two or more.
export-blocks = Esporta { $count } blocchi…
# $count: blocks exported.
export-title = { $count ->
    [one] Esporta un blocco
   *[other] Esporta { $count } blocchi
}
# $format: what the blocks are exported as.
export-format = { $format ->
    [html] HTML
    [ansi] Testo ANSI
    [png] Immagine PNG
   *[markdown] Markdown
}
export-mask-secrets = Nascondi i segreti
export-mask-identity = Nascondi la mia identità
export-mask-hint = Il rilevamento non trova tutto: controlla l’anteprima prima di condividere.
export-mask-selection = Nascondi la selezione
export-mark-restore = Clicca per mostrarlo
export-mark-hide = Clicca per nasconderlo di nuovo
export-picture-corrections = Per correggere ciò che è nascosto, scegli un formato di testo: l’immagine lo segue.
# $max: longest side of a picture, in pixels.
export-too-large = L’immagine supererebbe i { $max } pixel che la scheda grafica può disegnare. Esporta meno blocchi o scegli un formato testuale.
# $error: what went wrong, from the system.
export-picture-failed = Impossibile disegnare l’immagine: { $error }
export-copy-failed = Copia non riuscita: { $error }
export-save = Salva…
export-save-failed = Impossibile salvare il file: { $error }

## History window
history-window-title = Cronologia dei blocchi
history-window-search = Cerca nei comandi e negli output
history-window-failed-only = Solo falliti
history-window-this-folder = Solo questa cartella
history-window-all-hosts = Tutti gli host
history-window-local-host = Questo computer
history-window-period = { $period ->
    [day] Ultime 24 ore
    [week] Ultimi 7 giorni
    [month] Ultimi 30 giorni
    [quarter] Ultimi 90 giorni
   *[any] Qualsiasi data
}
history-window-count = { $count ->
    [one] { $count } blocco
   *[other] { $count } blocchi
}
history-window-count-more = I { $count } blocchi più recenti
history-window-loading = Lettura della cronologia…
history-window-empty = Ancora nulla di registrato.
history-window-no-match = Nessun blocco corrisponde.
history-window-exit = codice { $code }
history-window-interrupted = interrotto
restored-output = ── Output precedente alla chiusura del riquadro ──
restored-output-hint = Attiva la cronologia dei blocchi per conservare l'output delle schede e dei riquadri riaperti.
history-window-turn-on = Attiva
history-window-locked = Il portachiavi è bloccato: la cronologia non può essere letta.
history-window-start-over = Cancella e ricomincia…
history-window-start-over-confirm = Cancella e ricomincia
history-window-reinsert = Reinserisci
history-window-reinsert-hint = Mette il comando al prompt senza eseguirlo (Invio)
history-window-copy = Copia
history-window-copy-command = Comando
history-window-copy-output = Output
history-window-copy-both = Comando e output
history-window-export = Esporta…
history-window-compare = Confronta
history-window-erase = Cancella
history-window-erase-block = Questo blocco…
history-window-erase-period = Blocchi di questo periodo…
history-window-erase-block-ask = Cancellare questo blocco? L'operazione non si può annullare.
history-window-erase-period-ask = Cancellare i blocchi di questo periodo che corrispondono alla ricerca e ai filtri? L'operazione non si può annullare.
history-window-erase-confirm = Cancella
history-window-erase-failed = Impossibile cancellare i blocchi.

## Program run by -E

program-exited = { $exit ->
    [code] Programma terminato (codice { $value }). Premi un tasto per chiudere.
    [signal] Programma terminato (segnale { $value }). Premi un tasto per chiudere.
   *[unknown] Programma terminato. Premi un tasto per chiudere.
}

## Configuration errors

config-syntax = sintassi non valida: { $detail }
config-cannot-read = impossibile leggere il file: { $detail }
config-cannot-read-theme = impossibile leggere il tema: { $detail }
config-cannot-write = impossibile scrivere il file: { $detail }
config-no-config-dir = impossibile determinare il percorso del file di configurazione
config-unknown-key = chiave sconosciuta `{ $path }`
config-must-be-table = `{ $path }` deve essere una tabella
config-must-be-table-list = `{ $path }` deve essere un elenco di tabelle: scrivi `[[{ $path }]]`
config-unknown-profile = `profiles.default`: nessun profilo chiamato «{ $name }»
config-unknown-profile-theme = nessun tema chiamato «{ $name }»: restano i colori della finestra
config-keybindings-moved = scorciatoie da tastiera spostate in { $file }
config-invalid-value = valore non valido per `{ $path }`: { $reason ->
    [not-a-number] non è un numero
    [not-negative] deve essere un numero positivo o zero
    [at-least] deve valere almeno { $min }
    [greater-than-zero] deve essere maggiore di 0
    [not-empty] non deve essere vuoto
    [not-string] deve essere una stringa
    [direction] atteso "right" o "down"
    [ratio] atteso un numero tra 0 e 1
    [tab-tables] attese tabelle [[tab]]
    [group-tables] attese tabelle [[group]]
    [duplicate-group] un altro gruppo ha già questo nome
    [unknown-group] nessun [[group]] si chiama «{ $name }»
    [invalid-feature] funzionalità non valida "{ $item }", atteso "tag", "+tag", "-tag" o "tag=N" con un tag di 4 caratteri ASCII
    [font-style] stile "{ $style }" sconosciuto, atteso uno spessore come "Regular" o "Bold", seguito o no da "Italic" o "Oblique"
    [empty-screen] non deve essere vuoto, atteso "active", "primary" o il nome di uno schermo
    [unknown-modifier] modificatore sconosciuto "{ $modifier }" in "{ $shortcut }"
    [missing-key] tasto mancante in "{ $shortcut }"
    [unknown-key-name] tasto sconosciuto "{ $key }" in "{ $shortcut }"
    [unknown-action] azione sconosciuta "{ $action }"
    [sequence-prefix] un tasto non può essere insieme una scorciatoia e l'inizio di una sequenza: "{ $shortcut }"
    [escape-reserved] "Escape" annulla sequenze e modalità e non può esservi assegnato
    [sequence-in-mode] una modalità accetta solo tasti singoli
    [unknown-mode] modalità sconosciuta "{ $mode }"
    [mode-name] il nome di una modalità contiene solo lettere senza accenti, cifre e "_"
    [color-not-string] atteso un testo "#rrggbb"
    [not-a-color] `{ $text }` non è un colore "#rrggbb"
    [not-a-tab-color] `{ $text }` non è red, green, yellow, blue, magenta, cyan né un colore "#rrggbb"
    [variable-name] non è un nome di variabile
    [header-name] non è un nome di intestazione HTTP
    [header-reserved] Graphene scrive da sé questa intestazione
    [header-secret] il suo valore è segreto e non può essere scritto in chiaro
    [header-value] solo caratteri senza accenti su una riga
    [header-twice] questa intestazione è già impostata, maiuscole o minuscole
    [model-list] un elenco di tabelle, ciascuna con un name e, se serve, images = true o false
    [model-twice] questo modello è già nell’elenco
    [header-list] è richiesto un elenco di nomi di intestazioni
    [font-size] una dimensione da { $min } a { $max }, o una stringa con segno come "+2"
    [number-range] un numero da { $min } a { $max }
    [not-one-of] valore non valido «{ $value }», valori possibili: { $expected }
    [provider-name] il nome di un provider contiene solo lettere senza accenti, cifre, «-» e «_»
    [base-url] previsto un indirizzo https:// senza nome utente, «?» né «#»
    [remote-http] http è accettato solo verso questo computer, usa https
   *[detail] { $detail }
}
config-out-of-range = `{ $path }`: { $value } è fuori dall'intervallo da { $min } a { $max }, si usa { $used }
config-above-maximum = `{ $path }`: { $value } supera il massimo, si usa { $max }
config-unknown-interval = `{ $path }`: valore non valido "{ $value }", valori possibili: { $expected }; si usa "{ $used }"
config-effect-shader = `{ $path }`: shader non valido: { $message }; non viene usato alcun effetto
config-unknown-effect = `{ $path }`: valore non valido "{ $value }", valori possibili: { $expected } o un percorso .wgsl; si usa "{ $used }"
config-unknown-ssh-mode = `{ $path }`: valore non valido "{ $value }", valori possibili: { $expected }; si usa "{ $used }"
config-unknown-ssh-host-mode = `{ $path }`: valore non valido "{ $value }", valori possibili: { $expected }; voce ignorata
config-unknown-theme = tema sconosciuto `{ $name }`, si usa `{ $fallback }`
config-theme-not-found = tema sconosciuto `{ $name }`
config-invalid-theme-name = nome di tema non valido `{ $name }`
config-theme-exists = esiste già un tema chiamato `{ $name }`
config-hotkey-no-key = la scorciatoia globale "{ $hotkey }" non ha un tasto su questo sistema
config-hotkey-taken = la scorciatoia globale "{ $hotkey }" è già usata da un'altra applicazione
config-hotkey-failed = impossibile registrare la scorciatoia globale: { $detail }
config-hotkey-no-portal = questo desktop non ha un portale per le scorciatoie globali: associa `graphene --quick-toggle` a "{ $hotkey }" nelle sue scorciatoie da tastiera
config-hotkey-refused = il desktop non ha concesso la scorciatoia globale "{ $hotkey }": associa invece `graphene --quick-toggle` nelle sue scorciatoie da tastiera
more-config-errors = { $more ->
    [one] { $first } (+{ $more } altro)
   *[other] { $first } (+{ $more } altri)
}
config-key-ignored = { $error }, ignorata
view-settings = Mostra

## Settings lists

language-auto = Lingua del sistema
choice-cursor-shape = { $shape ->
   *[block] Blocco
    [beam] Barra
    [underline] Sottolineato
}
choice-side = { $side ->
   *[top] In alto
    [bottom] In basso
    [left] A sinistra
    [right] A destra
}
choice-startup-mode = { $mode ->
   *[default] Dimensione configurata
    [maximized] Massimizzata
    [remember] Dimensione dell'ultima finestra
}
choice-window-startup = { $mode ->
    [session] Ultima sessione
    [layout] Layout predefinito
    [picker] Chiedi
   *[fresh] Finestra vuota
}
choice-on-close = { $choice ->
   *[ask] Chiedi
    [keep] Mantieni i programmi in background
    [stop] Arresta i programmi
}
choice-minimum-contrast = { $choice ->
   *[off] Disattivato
    [readable] Leggibile (4,5:1)
    [strong] Forte (7:1)
}
choice-program-write = { $choice ->
   *[allow] Consenti
    [ask] Chiedi
    [deny] Rifiuta
}
choice-update-interval = { $interval ->
   *[auto] Automatico
    [hours-6] Ogni 6 ore
    [hours-12] Ogni 12 ore
    [hours-24] Ogni 24 ore
    [days-2] Ogni 2 giorni
    [days-3] Ogni 3 giorni
    [week-1] Ogni settimana
}
choice-ssh-mode = { $mode ->
   *[cache] In cache sull'host
    [ephemeral] Senza tracce
    [ask] Chiedi per ogni nuovo host
    [off] Disattivata
}
ssh-host-placeholder = utente@host o host
ssh-host-new = Nuova eccezione
ssh-host-add = Aggiungi
ssh-host-remove = Rimuovi questa eccezione
ssh-hosts-empty = Nessuna eccezione: tutti gli host seguono la modalità qui sopra.
ssh-hosts-hint = Eccezioni alla modalità qui sopra. utente@host prevale su host.
history-state-off = Disattivata: non viene registrato nulla.
history-state-starting = Apertura della cronologia…
history-state-active = Attivo: i comandi terminati vengono registrati.
history-state-paused = In pausa: il portachiavi è bloccato. { $count ->
    [one] { $count } blocco attende
   *[other] { $count } blocchi attendono
} in memoria.
history-no-keychain = Non disponibile: nessun portachiavi di sistema (GNOME Keyring, KWallet, KeePassXC…). Senza, non viene scritto nulla.
history-locked = Non attivata: il portachiavi è rimasto bloccato.
history-key-missing = Non disponibile: il portachiavi non ha la chiave della cronologia registrata. Cancella tutto per ricominciare.
history-failed = Non disponibile: { $detail }
history-size = Spazio occupato: { $size } MiB
history-unlock = Sblocca
history-retry = Riprova
history-erase-ask = Cancella tutto…
history-erase-all = Cancella tutto
history-erase-confirm = Cancellare tutti i blocchi registrati? L'operazione non si può annullare.
history-erase-cancel = Annulla
terminal-font = Carattere del terminale
default-style = Predefinito ({ $style })
font-fallback-hint = Provati in quest'ordine per i caratteri che mancano al carattere del terminale, prima di quelli del sistema.
font-fallback-empty = Nessun carattere di riserva: il sistema ne sceglie uno per i caratteri mancanti.
font-fallback-add = Aggiungi un carattere
font-fallback-remove = Rimuovi questo carattere
history-hosts-hint = I comandi locali vengono registrati. Aggiungi un host remoto per registrare anche i suoi, scritto come lo mostrano i suoi blocchi.
history-hosts-empty = Nessun host: non viene registrato nulla di una shell remota.
history-host-add = Aggiungi un host
history-host-invalid = Non salvato: scrivilo come user@host.
history-commands-hint = Righe di comando da non registrare. * sta per qualsiasi testo.
history-commands-empty = Nessun comando escluso.
history-command-add = Aggiungi un comando
history-directories-hint = I comandi eseguiti in queste cartelle, sottocartelle comprese, non vengono registrati. ~ è la tua cartella personale.
history-directories-empty = Nessuna cartella esclusa.
history-directory-add = Aggiungi una cartella
history-directory-invalid = Non salvato: inserisci un percorso completo, o che inizia con ~/.
history-entry-remove = Rimuovi questa voce
open-rules-hint = Comando che apre un file in base all’estensione; vince la prima regola corrispondente. {"{file}"}, {"{line}"} e {"{column}"} vengono sostituiti.
open-rules-empty = Nessuna regola: Graphene sceglie l’applicazione.
open-rule-extensions = Estensioni
open-rule-command = Comando
open-rule-mode = Dove
open-rule-add = Aggiungi una regola
open-rule-remove = Rimuovi questa regola
open-rule-needs-extensions = Non salvata: indichi almeno un’estensione.
open-rule-needs-command = Non salvata: indichi un comando.
open-rule-open-quote = Non salvata: una virgoletta non è chiusa.
hint-patterns-hint = Anche il testo che corrisponde a un modello riceve un’etichetta. Stessa sintassi della ricerca con espressioni regolari.
hint-patterns-empty = Nessun modello: solo gli obiettivi integrati ricevono un’etichetta.
hint-pattern-name = Nome
hint-pattern-regex = Espressione regolare
hint-pattern-add = Aggiungi modello
hint-pattern-remove = Rimuovi modello
hint-pattern-needs-name = Dai un nome al modello.
hint-pattern-needs-regex = Dai al modello un’espressione regolare.
hint-pattern-invalid = Espressione regolare non valida.
hint-pattern-matches-empty = Questa espressione accetta un testo vuoto.
secret-rules-hint = Ciò che queste regole riconoscono viene nascosto nelle esportazioni, nella cronologia e in quello che viene inviato all'assistente. Il segreto è il gruppo chiamato v, d, s, od o os, altrimenti l'intera corrispondenza. Nessuna regola trova tutto.
secret-rules-own = Le tue regole
secret-rules-built-in = Regole integrate
secret-rule-new = Nuova regola
secret-rule-name = Nome
secret-rule-ignore = Valori da ignorare
secret-rule-ignore-hint = Un segreto trovato da questa espressione resta visibile. Vuota per non ignorarne nessuno.
secret-rule-ignore-invalid = Espressione dei valori da ignorare non valida.
secret-rule-regex = Espressione regolare
secret-rule-add = Aggiungi regola
secret-rule-remove = Rimuovi regola
secret-rule-reset = Ripristina
secret-rule-needs-name = Dai un nome alla regola.
secret-rule-name-taken = Un'altra regola ha questo nome.
secret-rule-needs-regex = Dai un'espressione regolare alla regola.
secret-rule-invalid = Espressione regolare non valida.
secret-rule-matches-empty = Questa espressione corrisponde a un testo vuoto.
choice-open-mode = { $mode ->
    [pane] In un pannello diviso
    [external] Fuori da Graphene
   *[auto] Automatico
}
save-as-layout = Salva come layout
open-layout-named = Apri il layout { $name }
new-tab-with-profile = Nuova scheda: { $name }
split-right-with-profile = Dividi a destra: { $name }
split-down-with-profile = Dividi in basso: { $name }
default-profile-entry = { $name } (predefinito)
layouts-and-profiles = Layout e profili
replace-layout-title = Sostituire il layout «{ $name }»?
replace-layout-message = Il suo file viene riscritto con le schede di questa finestra.
config-unknown-layout = nessun layout chiamato «{ $name }»
config-unknown-layout-profile = nessun profilo chiamato «{ $name }»: il riquadro si apre senza
config-layout-not-opened = il layout «{ $name }» non ha potuto aprire alcun riquadro
config-invalid-layout-name = «{ $name }» non può essere il nome di un layout: niente /, \\ né punto iniziale
config-rule-expected-condition = { $path }, colonna { $column }: manca una condizione. La regola è ignorata
config-rule-unknown-field = { $path }, colonna { $column }: campo «{ $name }» sconosciuto: user, host, dir o command. La regola è ignorata
config-rule-expected-operator = { $path }, colonna { $column }: previsto ==, !=, ~ o !~. La regola è ignorata
config-rule-expected-string = { $path }, colonna { $column }: prevista una stringa tra virgolette. La regola è ignorata
config-rule-unterminated-string = { $path }, colonna { $column }: mancano le virgolette di chiusura. La regola è ignorata
config-rule-expected-parenthesis = { $path }, colonna { $column }: prevista ). La regola è ignorata
config-rule-unexpected = { $path }, colonna { $column }: «{ $character }» inatteso. La regola è ignorata
config-rule-too-deep = { $path }, colonna { $column }: troppe parentesi annidate. La regola è ignorata
config-rule-missing-key = { $path }: la regola non ha «{ $key }» ed è ignorata
config-open-rule-extensions = `{ $path }`: è richiesto un elenco non vuoto di estensioni di file; la regola è ignorata
config-open-rule-command = `{ $path }`: è richiesto un comando; la regola è ignorata
config-open-rule-quote = `{ $path }`: una virgoletta non è chiusa; la regola è ignorata
config-open-rule-mode = `{ $path }`: valore «{ $value }» non valido, previsto { $expected }; la regola è ignorata
config-hint-pattern-missing-key = { $path }: il modello non ha «{ $key }» ed è ignorato
config-hint-pattern-name = `{ $path }`: è previsto un nome; il modello è ignorato
config-hint-pattern-regex = `{ $path }`: espressione regolare non valida; il modello è ignorato
config-hint-pattern-empty = `{ $path }`: l’espressione regolare accetta un testo vuoto; il modello è ignorato
config-secret-rule-missing-key = { $path }: la regola per i segreti non ha «{ $key }» ed è ignorata
config-secret-rule-name = `{ $path }`: è richiesto un nome; la regola per i segreti è ignorata
config-secret-rule-regex = `{ $path }`: espressione regolare non valida; la regola per i segreti è ignorata
config-secret-rule-empty = `{ $path }`: l'espressione regolare corrisponde a un testo vuoto; la regola per i segreti è ignorata
config-secret-rule-ignore = `{ $path }`: espressione non valida; la regola per i segreti è ignorata
config-secret-rule-enabled = `{ $path }`: è richiesto true o false; la regola per i segreti è ignorata
config-unknown-provider = `ai.provider`: nessun provider chiamato «{ $name }»
config-provider-missing-key = `{ $path }`: il provider non ha «{ $key }» ed è ignorato
config-provider-unused-key = `{ $path }`: un provider di tipo «{ $type }» non usa questa chiave; è ignorata
config-api-key-in-file = `{ $path }`: una chiave API non va scritta in questo file ed è ignorata; salvala nel portachiavi del sistema o indica il nome di una variabile d'ambiente in `api_key_env`
config-no-default-layout = nessun layout predefinito impostato

layout-editor = { $label ->
    [new] Nuovo layout
    [save-window] Salva la finestra…
    [no-layouts] Nessun layout. Creane uno o salva la finestra aperta.
    [broken] Questo file contiene errori: correggili a mano per modificarlo qui.
    [name-taken] Esiste già un layout con questo nome
    [add-tab] Aggiungi scheda
    [remove-tab] Rimuovi scheda
    [move-tab-left] Sposta la scheda a sinistra
    [move-tab-right] Sposta la scheda a destra
    [tab-title] Titolo della scheda
    [tab-title-example] es. api
    [tab-shown] Mostrata all’apertura del layout
    [hint] Fai clic su un riquadro per modificarlo, trascina un bordo per ridimensionarlo.
    [split-right] Dividi a destra
    [split-down] Dividi in basso
    [remove-pane] Rimuovi riquadro
    [pane-profile] Profilo
    [default-pane-profile] Profilo predefinito
    [pane-active] Riquadro attivo
    [no-group] Nessun gruppo
    [new-group-name] Nome di un nuovo gruppo
    [group-name] Nome del gruppo
    [group-color] Colore del gruppo
    [group-collapsed] Compresso all'apertura
   *[shell] Shell
}
confirm-delete-layout = Eliminare il layout «{ $name }»?

profile-editor = { $label ->
    [command] Comando
    [command-example] es. ssh prod
    [command-unterminated] Una virgoletta non è chiusa
    [directory] Cartella
    [directory-example] es. ~/work
    [environment] Variabili d’ambiente
    [variable-name] Nome
    [variable-value] Valore
    [theme] Tema
    [window-theme] Tema della finestra
    [font-family] Carattere
    [global-font] Carattere delle impostazioni
    [font-size] Dimensione del carattere
    [line-height] Interlinea
    [letter-spacing] Spaziatura dei caratteri
    [fallback-fonts] Caratteri di riserva
    [global-value] Valore delle impostazioni
    [custom-value] Personalizzato
    [line-height-invalid] Inserisci un numero da 1 a 2
    [letter-spacing-invalid] Inserisci un numero da -2 a 10
    [global-size] Dimensione delle impostazioni
    [points] Punti
    [relative] Relativa alla dimensione
    [size-invalid] Inserisci una dimensione da 6 a 72, o una variazione come +2 o -1
    [colors] Colori
    [add-color] Aggiungi un colore
    [tab-color] Colore della scheda
    [no-tab-color] Nessun colore
    [tab-color-hint] Tinge le schede il cui riquadro attivo usa questo profilo. Un colore dato alla scheda ha la precedenza.
    [remove] Rimuovi
    [add] Aggiungi
    [new] Nuovo profilo
    [new-name] Nome del profilo
    [no-profiles] Ancora nessun profilo. Creane uno per scegliere cosa avviano i suoi pannelli e che aspetto hanno.
    [rules-hint] Cambia l’aspetto di un pannello in base a ciò che vi è in esecuzione. Si applicano tutte le regole verificate; la più in alto prevale quando due impostano lo stesso valore.
    [no-rules] Nessuna regola.
    [condition-example] es. user == "root"
    [new-rule] Nuova regola
    [add-rule] Aggiungi
    [move-up] Sposta su
    [move-down] Sposta giù
   *[remove-rule] Elimina questa regola
}
confirm-delete-profile = Eliminare il profilo «{ $name }»?
profile-name-error = { $error ->
    [empty] Inserisci un nome
    [invalid] Un nome non può contenere / o \ né iniziare con un punto
   *[taken] Esiste già un profilo con questo nome
}
trigger-preset-errors = Errori
trigger-preset-warnings = Avvisi
trigger-preset-build-finished = Compilazione o test terminati
trigger-preset-password = Richiesta di password
trigger-preset-description = { $preset ->
    [errors] Evidenzia in rosso le righe di errore.
    [warnings] Evidenzia in giallo le righe di avviso.
    [build-finished] Ti avvisa quando termina una compilazione o un’esecuzione di test.
   *[password] Ti avvisa quando un comando chiede una password.
}
trigger-highlights-match = Evidenzia la corrispondenza ({ $color ->
    [red] rosso
    [yellow] giallo
    [green] verde
    [blue] blu
    [magenta] magenta
   *[cyan] ciano
})
trigger-highlights-line = Evidenzia la riga ({ $color ->
    [red] rosso
    [yellow] giallo
    [green] verde
    [blue] blu
    [magenta] magenta
   *[cyan] ciano
})
trigger-notifies = Invia una notifica
trigger-bookmarks = Aggiunge un segnalibro al blocco
trigger-does-nothing = Non fa nulla
triggers-empty = Ancora nessun trigger tuo.
triggers-guide = Come scrivere un trigger
confirm-delete-trigger = Eliminare il trigger «{ $name }»?
trigger-add = Aggiungi un trigger
trigger-edit = Modifica
trigger-customize = Personalizza
trigger-editor-new = Nuovo trigger
trigger-editor-existing = Modifica il trigger
trigger-name = Nome
trigger-pattern = Modello
trigger-regex = Regex
trigger-case-sensitive = Distingui maiuscole
trigger-invalid-regex = Espressione regolare non valida
trigger-highlight = Evidenzia
trigger-notify = Notifica
trigger-bookmark = Aggiungi un segnalibro
trigger-save = Salva
trigger-preview-title = Anteprima
trigger-preview-none = Nessun output da visualizzare in anteprima
trigger-highlight-mode = { $mode ->
    [match] Corrispondenza
   *[line] Riga
}
trigger-color = { $color ->
    [red] Rosso
    [yellow] Giallo
    [green] Verde
    [blue] Blu
    [magenta] Magenta
   *[cyan] Ciano
}
trigger-preview-count = { $count ->
    [one] { $count } corrispondenza nei blocchi recenti
   *[other] { $count } corrispondenze nei blocchi recenti
}
trigger-preview-capped = Più di { $count } corrispondenze nei blocchi recenti
config-trigger-missing-key = { $path }: il trigger non ha "{ $key }" e viene ignorato
config-trigger-text = `{ $path }`: è previsto un testo non vuoto; il trigger viene ignorato
config-trigger-boolean = `{ $path }`: è previsto true o false; il trigger viene ignorato
config-trigger-regex = `{ $path }`: espressione regolare non valida; il trigger viene ignorato
config-trigger-preset-key = `{ $path }`: un trigger integrato mantiene la propria; la chiave viene ignorata
config-trigger-unknown = `{ $path }`: valore "{ $value }" non valido, previsto uno tra { $expected }; il trigger viene ignorato

## Assistant

toggle-assistant = Assistente
assistant-explain = Spiega con l’assistente
assistant-fix = Correggi con l’assistente
assistant-suggest = Proponi un comando
assistant-ask-about = Fai una domanda all’assistente
assistant-title = Assistente
assistant-local = locale
assistant-remote = remoto
assistant-checking = verifica…
assistant-no-provider = Nessun fornitore configurato. Aggiungine uno nelle impostazioni, in Assistente IA.
assistant-you = Tu
assistant-default-model = Modello predefinito
assistant-sent = Contenuto inviato
assistant-will-send = Contenuto da inviare
assistant-history = Messaggi precedenti, inviati anche questi
assistant-send-clear = Invia [secret { $number }] in chiaro
assistant-secrets-hint = Il rilevamento non trova tutti i segreti.
assistant-also-sends = Il comando invia anche: { $list }.
assistant-addition-email = l'e-mail del tuo account
assistant-addition-directory = una cartella di lavoro
assistant-addition-system = il sistema
assistant-addition-shell = la shell
assistant-addition-model = il modello
assistant-addition-date = la data
assistant-addition-codex = le proprie istruzioni (diverse migliaia di token)
assistant-image-not-accepted = Questo modello non accetta immagini. Rimuovile o scegli un altro modello («Accetta immagini» nelle impostazioni).
assistant-image-too-many = Troppe immagini: al massimo 4 per domanda e 16 per conversazione.
assistant-image-too-large = Questa immagine è troppo grande.
assistant-image-unreadable = Impossibile leggere questo file: sono supportate solo immagini PNG.
assistant-image-hint = Incolla un’immagine per allegarla
assistant-images-not-masked = I segreti nelle immagini non vengono mascherati: controllali prima di inviare.
assistant-remove-image = Rimuovi questa immagine
assistant-remove-images = Rimuovi le immagini
assistant-placeholder = Fai una domanda
assistant-send = Invia
assistant-waiting = In attesa della risposta…
assistant-cancelled = Richiesta annullata.
assistant-error-missing-key = Nessuna chiave API: salvane una nel portachiavi di sistema o imposta api_key_env.
assistant-error-missing-variable = La variabile { $name } non è definita.
assistant-error-keychain-unavailable = Nessun portachiavi di sistema disponibile.
assistant-error-keychain-locked = Il portachiavi di sistema è bloccato.
assistant-error-keychain = Errore del portachiavi: { $detail }
assistant-error-network = Il server non ha risposto: { $detail }
assistant-error-redirected = Il server ha reindirizzato la richiesta, che non viene seguita.
assistant-error-no-model-list = Il server non ha risposto con un elenco di modelli.
assistant-error-status = Errore HTTP { $code }: { $detail }
assistant-error-server = Il server ha segnalato un errore: { $detail }
assistant-error-interrupted = La risposta è stata interrotta.
assistant-error-refused = Il modello ha rifiutato di rispondere.
assistant-error-truncated = La risposta è stata troncata alla dimensione massima.
assistant-error-not-found = Comando { $name } non trovato. Indicane il percorso con la chiave command.
assistant-error-missing-header = Il portachiavi non ha un valore per l’intestazione { $name }. Inseriscilo nelle impostazioni del fornitore.
assistant-error-old-version = La versione { $found } del comando è troppo vecchia: serve la { $needed } o una successiva.
assistant-error-unrestricted = Il comando non era limitato a rispondere ed è stato fermato.
assistant-error-unsupported = Questo comando non è supportato su questo sistema.
assistant-error-command = Il comando è fallito: { $detail }
assistant-insert = Inserisci
assistant-insert-hidden-character = Questo comando contiene caratteri nascosti, mostrati come <U+…>: si può solo copiare.
assistant-insert-not-at-prompt = La shell deve essere in attesa al prompt, con l’integrazione della shell.
assistant-insert-control-character = Questo comando contiene caratteri di controllo: copialo e controllalo.
assistant-insert-several-lines = Più righe: senza «bracketed paste» verrebbero eseguite.
assistant-execute = Esegui
assistant-execute-cannot-keep-line = Questa shell non può mettere da parte quanto digitato: apri un nuovo riquadro, con l’integrazione della shell e il bracketed paste.

## Assistant section of the settings

choice-ai-type = { $kind ->
   *[claude-code] Claude Code
    [codex] Codex
    [openai] API compatibile con OpenAI
    [anthropic] API Anthropic
}
choice-ai-auth = { $auth ->
   *[bearer] Authorization: Bearer
    [x-api-key] x-api-key
}
choice-ai-preview = { $preview ->
   *[auto] Prima dell'invio a un fornitore remoto
    [always] Prima di ogni invio
}
settings-ai-first-provider = Il primo della lista
settings-ai-last-used-provider = L’ultimo utilizzato
settings-ai-providers-hint = I modelli che l’assistente può interrogare: un comando già installato o un’API.
settings-ai-no-providers = Ancora nessun fornitore.
settings-ai-new-provider = Nuovo fornitore
settings-ai-name = Nome
settings-ai-name-hint = Lettere, cifre, - e _. Non si può cambiare in seguito.
settings-ai-name-taken = Un fornitore ha già questo nome.
settings-ai-type = Tipo
settings-ai-type-hint = Un comando usa il proprio account; un’API richiede una chiave, salvo se è locale.
settings-ai-model = Modello
settings-ai-model-hint = Obbligatorio. Digita un nome o carica l’elenco del server.
settings-ai-model-hint-claude = Vuoto per il modello predefinito del comando, un alias come sonnet o opus, o un nome completo come claude-sonnet-5-6.
settings-ai-model-hint-codex = Vuoto per il modello predefinito del comando, o il nome completo di un modello.
settings-ai-models-load = Carica i modelli
settings-ai-models-loading = Caricamento dei modelli…
settings-ai-models-filter = Filtra i modelli
settings-ai-models-empty = Il server non elenca alcun modello.
settings-ai-models-no-match = Nessun modello corrisponde.
settings-ai-address = Indirizzo
settings-ai-address-hint = Predefinito: l’indirizzo pubblico dell’API. http solo verso questo computer.
settings-ai-key-variable = Variabile della chiave
settings-ai-key-variable-hint = Variabile d’ambiente che contiene la chiave. Se indicata, il portachiavi non viene letto.
settings-ai-auth = Intestazione della chiave
settings-ai-auth-hint = Come viene inviata la chiave. Ogni formato ha la sua abituale.
settings-ai-headers = Intestazioni HTTP
settings-ai-headers-hint = Inviate con ogni richiesta. {"{session_id}"} indica un identificativo della conversazione. Il valore di un’intestazione segreta è conservato nel portachiavi di sistema, non nel file, e non viene più mostrato.
settings-ai-header-name = Nome
settings-ai-header-value = Valore
settings-ai-header-add = Aggiungi un’intestazione
settings-ai-header-remove = Rimuovi
settings-ai-header-secret = Segreta
settings-ai-header-stored = Salvato nel portachiavi
settings-ai-offered = Modelli proposti
settings-ai-offered-hint = Elencati nel pannello, con il modello predefinito. Inserisca i loro nomi, oppure carichi l’elenco del server e li spunti.
settings-ai-offered-add = Aggiungi un modello
settings-ai-offered-images = Accetta immagini
settings-ai-key = Chiave API
settings-ai-key-hint = Salvata nel portachiavi di sistema e mai più mostrata.
settings-ai-key-placeholder = Scrivi una chiave da salvare
settings-ai-key-remove = Rimuovi la chiave
settings-ai-key-stored = Salvato nel portachiavi.
settings-ai-key-removed = Rimosso dal portachiavi.
settings-ai-use-variable = Senza portachiavi, metti la chiave in una variabile d’ambiente e indicane il nome sopra.
settings-ai-command = Comando
settings-ai-command-hint = Percorso del comando. Predefinito: cercato in PATH.
settings-ai-preview = Mostra il contenuto
settings-ai-preview-hint = Un’API locale lo riceve subito, salvo con «prima di ogni invio».
settings-ai-save = Salva
settings-ai-delete = Elimina
settings-ai-delete-confirm = Eliminare questo fornitore e ciò che il portachiavi conserva per lui?
settings-ai-cancel = Annulla
settings-ai-test = Prova
settings-ai-test-hint = Invia una frase fissa, niente del tuo terminale.
settings-ai-testing = Prova in corso…
settings-ai-test-ok = Il fornitore ha risposto.
