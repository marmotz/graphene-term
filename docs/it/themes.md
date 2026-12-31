[English](../en/themes.md) · [Français](../fr/themes.md) · [Español](../es/themes.md) · [Deutsch](../de/themes.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Temi

Un tema fissa i colori del terminale (testo, sfondo, cursore, selezione, i 16 colori
ANSI) e dell'interfaccia di Graphene (barra delle schede, bordi dei riquadri, tavolozza
dei comandi, avvisi).

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

- [Scegliere un tema](#scegliere-un-tema)
- [Temi integrati](#temi-integrati)
- [Seguire la modalità chiara/scura del sistema](#seguire-la-modalità-chiarascura-del-sistema)
- [Contrasto minimo](#contrasto-minimo)
- [Temi personalizzati](#temi-personalizzati)
- [Importare un tema](#importare-un-tema)
- [Editor dei temi](#editor-dei-temi)
- [Formato dei file di tema](#formato-dei-file-di-tema)
- [Sfondo traslucido](#sfondo-traslucido)

## Scegliere un tema

Ognuno di questi cambia subito il tema:

- clic destro nella finestra, poi **Temi**: puntare un tema (o raggiungerlo con i tasti
  freccia) lo mostra in anteprima nel terminale, e chiudere il menu senza sceglierne uno
  ripristina i colori. Quando i temi non entrano tutti nell'altezza della finestra,
  l'ultima riga, **Altro...**, apre i successivi;
- la sezione **Tema** della finestra delle impostazioni (`Ctrl+,`);
- `name` nella sezione `[theme]` del [file di configurazione](configuration.md):

  ```toml
  [theme]
  name = "gruvbox-dark"
  ```

Il menu e la finestra delle impostazioni scrivono la stessa impostazione nel file di
configurazione.

Un [profilo](profiles-and-layouts.md#colori-di-un-riquadro) può dare ad alcuni
riquadri un tema proprio.

## Temi integrati

| Nome                      | Tipo                   |
|---------------------------|------------------------|
| `graphene-night`          | scuro (predefinito)    |
| `graphene-day`            | chiaro                 |
| `graphene-contrast-dark`  | scuro, alto contrasto  |
| `graphene-contrast-light` | chiaro, alto contrasto |
| `solarized-dark`          | scuro                  |
| `solarized-light`         | chiaro                 |
| `gruvbox-dark`            | scuro                  |
| `gruvbox-light`           | chiaro                 |
| `catppuccin-mocha`        | scuro                  |
| `catppuccin-latte`        | chiaro                 |
| `dracula`                 | scuro                  |
| `nord`                    | scuro                  |
| `tokyo-night`             | scuro                  |
| `one-dark`                | scuro                  |
| `rose-pine`               | scuro                  |
| `rose-pine-dawn`          | chiaro                 |
| `everforest-dark`         | scuro                  |
| `kanagawa`                | scuro                  |
| `ayu-dark`                | scuro                  |
| `nightfox`                | scuro                  |

Nei due temi ad alto contrasto, il testo e i colori ANSI raggiungono almeno 7:1 sullo
sfondo, tranne il nero in quello scuro e il bianco in quello chiaro, che i programmi
disegnano per lo più come sfondi.

I loro file sono nella cartella [themes/](../../themes/) del repository, un buon punto
di partenza per i tuoi.

## Seguire la modalità chiara/scura del sistema

Imposta sia `light` sia `dark` nella sezione `[theme]`:

```toml
[theme]
light = "graphene-day"
dark = "graphene-night"
```

Graphene usa allora il tema `light` mentre il sistema è in modalità chiara e il tema
`dark` altrimenti, e cambia appena cambia la modalità del sistema. `name` non viene
usato finché sono impostati entrambi; con uno solo dei due impostato, viene usato
`name`.

Graphene legge la modalità del sistema dal portale delle impostazioni del desktop
(`xdg-desktop-portal`), fornito dalla maggior parte dei desktop Linux. Dove non è
disponibile, viene usato il tema `dark`.

Quando il sistema richiede anche più contrasto, Graphene usa `graphene-contrast-light` o
`graphene-contrast-dark` al posto dei due temi scelti, e torna a questi appena il sistema
non lo richiede più. Un tema scelto nel menu **Temi** o nella finestra delle impostazioni per
la modalità corrente prevale sul tema ad alto contrasto fino al successivo cambiamento
dell'aspetto del sistema (chiaro o scuro, o contrasto). Questa scelta non viene salvata:
dopo un riavvio torna il tema ad alto contrasto.

## Contrasto minimo

Un programma può scrivere testo in colori difficili da leggere sullo sfondo del tuo tema.
`minimum_contrast` nella sezione `[theme]`, o **Contrasto minimo** nella sezione **Tema**
della finestra delle impostazioni, corregge quel testo a schermo:

```toml
[theme]
minimum_contrast = "readable"
```

| Valore       | Contrasto minimo                                              |
|--------------|---------------------------------------------------------------|
| `"off"`      | nessuno (predefinito): i colori sono mostrati così come sono  |
| `"readable"` | 4,5:1                                                         |
| `"strong"`   | 7:1                                                           |

Il colore del testo viene spostato verso il bianco su uno sfondo scuro, o verso il nero su
uno chiaro, fino a raggiungere il rapporto; lo sfondo non cambia mai. Quando nessun colore
lo raggiunge, si usa il bianco o il nero. Un testo già abbastanza contrastato mantiene il
suo colore.

Alcuni colori non vengono toccati: un testo scritto nel colore del suo sfondo (nascosto dal
programma), i caratteri di riquadro, di blocco e i separatori Powerline, e le immagini. I
riquadri inattivi restano attenuati. L'interfaccia (schede, tavolozza dei comandi,
impostazioni) e le [esportazioni](command-blocks.md#esportare-blocchi) mantengono i colori
del tema. Su uno [sfondo traslucido](#sfondo-traslucido), il rapporto è misurato rispetto
al colore di sfondo del tema.

## Temi personalizzati

Un tema è un file `.toml` nella cartella `themes` accanto al tuo file di
configurazione:

| Sistema | Cartella dei temi                                    |
|---------|------------------------------------------------------|
| Linux   | `~/.config/graphene/themes/`                         |
| macOS   | `~/Library/Application Support/graphene/themes/`     |

Il nome del file, senza `.toml`, è il nome del tema: `themes/my-theme.toml` si usa con
`name = "my-theme"`, e compare nel menu dei temi e nella finestra delle impostazioni.

- Un file di tema con il nome di un tema integrato lo sostituisce.
- Un file di tema contiene solo i colori che cambia: ogni colore mancante viene da
  `graphene-night`.
- Salvare il file del tema in uso lo applica subito.
- Un colore non valido o una chiave sconosciuta vengono segnalati nell'avviso e
  ignorati; un nome che non corrisponde ad alcun tema ripiega su
  `graphene-night`.

Per creare o cambiare un tema senza modificarne il file a mano, usa
l'[editor dei temi](#editor-dei-temi).

## Importare un tema

Graphene legge i file di tema di iTerm2, Kitty, Alacritty e Ghostty, e ne salva i colori
come [un tema proprio](#temi-personalizzati), dall'[editor dei temi](#editor-dei-temi) o
dalla riga di comando.

Nella sezione **Importazione di temi**, sopra l'editor, **Importa un tema…** apre una finestra di scelta del file. Il tema
importato compare nell'editor e i terminali ne prendono i colori, ma non viene ancora
scritto nulla:

- Modifica i colori che vuoi e il **Nome del tema** (all'inizio quello del file).
- **Salva** scrive il tema e lo aggiunge all'elenco, senza selezionarlo: i terminali
  tornano al tema in uso. **Annulla**, o la chiusura della finestra delle impostazioni, lo
  scarta.
- Quando un tuo tema ha quel nome, **Sostituisci** lo sovrascrive, oppure digita un altro
  nome. Il nome di un tema integrato non si può usare.
- Ciò che l'importazione ha tralasciato è elencato sotto il nome.

Dalla riga di comando:

```sh
graphene --import-theme ~/Downloads/Dracula.itermcolors
graphene --import-theme colors.toml --name my-theme
```

- Un file `.itermcolors` viene letto come tema iTerm2, un file `.toml` come tema
  Alacritty, ogni altro file come tema Kitty o Ghostty, in base alle sue righe.
- Il tema prende il nome del file, senza estensione né punti iniziali; `--name` gli dà un
  altro nome dalla riga di comando.
- Non viene selezionato: [sceglilo](#scegliere-un-tema) come qualsiasi altro tema.
- Vengono letti solo i colori, non i caratteri né le scorciatoie. I colori che mancano nel
  file, e quelli dell'interfaccia di Graphene, sono ricavati dagli altri; modificali
  nell'[editor dei temi](#editor-dei-temi).
- Vengono letti solo i colori esadecimali. Gli altri (nomi di colori, OKLCH) vengono
  segnalati e sostituiti da colori ricavati, e i file inclusi (`include` di Kitty,
  `import` di Alacritty) non vengono letti.
- Dalla riga di comando, un tuo tema con lo stesso nome viene sovrascritto solo con
  `--replace`. Il nome di un tema integrato viene rifiutato: usa `--name`.
- Il file deve definire un colore di sfondo o del testo, e non superare 1 MiB.

Il comando mostra il file scritto. Quando non viene importato nulla, ne mostra il motivo e
termina con il codice 1.

## Editor dei temi

L'**Editor dei temi** si trova in fondo alla sezione **Tema** della finestra delle
impostazioni (`Ctrl+,`). **Tema da modificare** sceglie il tema da cambiare; si apre sul
tema in uso, ma qualsiasi tema può essere modificato senza passare a esso.

- **I colori** sono raggruppati in **Colori del terminale**, **Colori ANSI normali**,
  **Colori ANSI brillanti** e **Colori dell'interfaccia**. Fai clic su un campione per
  aprire un selettore di colore; il colore viene scritto nel file del tema quando il
  selettore si chiude. Mentre scegli un colore del tema in uso, il terminale lo mostra
  subito; per un altro tema, cambia solo il campione.
- Accanto a ogni campione, il suo **codice `#rrggbb`** si può selezionare, copiare, o
  sostituire digitando o incollando un codice (il `#` è facoltativo). Il colore viene
  scritto quando il campo perde il focus (`Enter` o un clic altrove); `Escape` scarta il
  codice digitato.
- **Testo selezionato** ha una casella **Mantieni il colore del testo**: se spuntata, il
  testo selezionato mantiene il proprio colore (`selection_foreground = ""`).
- **I temi integrati non sono modificabili**: i loro campioni, **Rinomina** ed
  **Elimina** sono disattivati. Usa prima **Duplica**; la copia diventa il tema in uso e
  il tema modificato.
- **Duplica** e **Rinomina** chiedono un **Nuovo nome** (**Conferma** o `Enter`,
  **Annulla** o `Escape`). Rinominare aggiorna `name`, `light` e `dark` nella sezione
  `[theme]` dove nominavano il vecchio tema.
- **Elimina** chiede conferma, poi rimuove il file del tema; `name`, `light` e `dark`
  che lo nominavano tornano a `graphene-night`.
- Un nome non deve essere vuoto, contenere `/` o `\`, iniziare con un punto, né essere
  il nome di un tema esistente (integrato o tuo).
- **Importa un tema…** legge un tema di un altro terminale: vedi
  [importare un tema](#importare-un-tema).
- **Apri la cartella dei temi** apre la cartella `themes/` della tua configurazione nel
  gestore di file, creandola se manca.

L'editor cambia solo le chiavi che tocchi: i commenti e il resto di un file di tema
scritto a mano vengono conservati.

## Formato dei file di tema

I colori si scrivono `"#rrggbb"`. Un tema completo ha queste chiavi:

```toml
[colors]
foreground = "#d7dae0"
background = "#14161b"
cursor = "#82aaff"
cursor_text = "#14161b"          # text under a block cursor
selection_background = "#33508a"
selection_foreground = ""        # empty: selected text keeps its own color

[colors.normal]                  # ANSI colors 0 to 7
black = "#1c1f26"
red = "#f0717b"
green = "#9ed072"
yellow = "#e7c664"
blue = "#6cb6ff"
magenta = "#c792ea"
cyan = "#5fd7d7"
white = "#c8ccd4"

[colors.bright]                  # ANSI colors 8 to 15
black = "#5c6370"
red = "#ff8b92"
green = "#b5e890"
yellow = "#ffd982"
blue = "#8ecaff"
magenta = "#dcb0ff"
cyan = "#82eaea"
white = "#f2f4f8"

[ui]
tab_bar_background = "#0f1115"
tab_active_background = "#2a2e38"
tab_active_text = "#d7dae0"
tab_inactive_text = "#7f8590"
pane_border = "#2a2e37"
pane_broadcast = "#5fd7d7"       # title bars of the broadcast panes
palette_background = "#1c1f26"
palette_text = "#d7dae0"
palette_match = "#82aaff"        # matched letters in the command palette
palette_selection_background = "#2e3440"
banner_background = "#5c2a30"
banner_text = "#f2f4f8"
search_match_background = "#4a3f1c"    # search matches: scrollback, settings
search_current_background = "#7a5400"  # current scrollback search match
hint_label_foreground = "#101010"      # hint labels, then their targets
hint_label_background = "#ffc82e"
hint_target_background = "#3e361e"
hint_checked_background = "#33508a"    # checked hint targets
```

Questi sono i valori di `graphene-night`. Le due chiavi `search_*` colorano lo sfondo
delle corrispondenze della [ricerca nella cronologia](command-blocks.md#cercare-nella-cronologia)
e della corrispondenza corrente; il testo mantiene il proprio colore.

Le quattro chiavi `hint_*` colorano le etichette della modalità suggerimenti, i loro
bersagli e quelli selezionati. Un tema che le omette ha etichette scure su ambra,
bersagli tinti di quell'ambra sul suo `background`, e bersagli selezionati nella sua
`selection_background`.

Un tema che
cambia solo lo sfondo:

```toml
[colors]
background = "#000000"
```

## Sfondo traslucido

`background_opacity` nella sezione `[window]` rende lo sfondo trasparente, da `0.0`
(trasparente) a `1.0` (opaco, il valore predefinito):

```toml
[window]
background_opacity = 0.9
```

Solo lo sfondo predefinito diventa traslucido: gli sfondi colorati disegnati dai
programmi, la selezione e il cursore restano opachi; le card dei blocchi sono tinte in
modo traslucido, così il desktop si vede attraverso di esse. Su Linux, richiede un
compositor (integrato nella maggior parte dei desktop).
