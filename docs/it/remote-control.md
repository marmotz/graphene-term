[English](../en/remote-control.md) · [Français](../fr/remote-control.md) · [Español](../es/remote-control.md) · [Deutsch](../de/remote-control.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Controllo remoto

Il comando `graphene ctl` parla con il Graphene in esecuzione da una shell o da uno script.
Elenca le finestre, le schede e i riquadri, con le loro directory e i comandi in esecuzione.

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
| `detached`                | La finestra è chiusa, i suoi programmi conservati in background      |
| `not responding`          | La finestra non ha risposto entro 2 secondi: le sue schede non sono elencate |
| `too old to be controlled` | La finestra ha una versione senza controllo remoto: le sue schede non sono elencate |

Un identificatore resta lo stesso finché esiste la sua finestra, scheda o riquadro, anche
quando la finestra viene chiusa conservando i suoi programmi e poi ripresa. I programmi di un
riquadro trovano il suo identificatore nella variabile `GRAPHENE_PANE_ID`.

## Scegliere cosa elencare

| Opzione           | Conserva                                                                |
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

## Usarlo in uno script

`--json` mostra un oggetto JSON: `windows`, ognuna con le sue `tabs`, ognuna con i suoi
`panes`.

```bash
graphene ctl list --json
```

| Oggetto  | Campi                                                                            |
|----------|----------------------------------------------------------------------------------|
| Finestra | `id`, `kind` (`normal` o `quick`), `title`, `attached` (`false` quando è staccata), `focused`, `focused_at_ms` (ultimo focus, in millisecondi dal 1970, o `null`), `controllable`, `responding`, `tabs` |
| Scheda   | `id`, `title`, `active`, `panes`                                                 |
| Riquadro | `id`, `title`, `cwd` e `command` (`null` quando sono sconosciuti), `active`      |

Gli errori vanno sullo standard error, e il codice di uscita li distingue:

| Codice | Significato                                                                        |
|--------|------------------------------------------------------------------------------------|
| 0      | Fatto                                                                              |
| 1      | Rifiutato: nulla corrisponde, o il Graphene in esecuzione non può rispondere       |
| 2      | Argomenti errati                                                                   |
| 3      | Graphene non è in esecuzione: `graphene ctl list` non lo avvia mai                 |
| 4      | Il controllo remoto è disattivato                                                  |

## Disattivarlo

Solo il tuo utente può usare `graphene ctl` sulle tue finestre. Per negarlo anche ai tuoi
programmi, disattiva **Consenti il controllo remoto** nella sezione **Finestra** della
[scheda delle impostazioni](configuration.md#scheda-delle-impostazioni), oppure scrivi in
`config.toml`:

```toml
[window]
remote_control = false
```

La modifica vale dal comando successivo, senza riavviare Graphene.

## Limiti

- Una finestra che esegue da sola i suoi programmi, come dice l'avviso in alto (vedi
  [Chiusura](tabs-and-panes.md#chiusura-e-conferma)), non è elencata.
- Dopo un aggiornamento di Graphene, il primo `graphene ctl` porta il processo in background
  alla nuova versione, come fa l'apertura di una finestra: le finestre della versione
  precedente si chiudono e si riaprono, con i loro programmi ancora in esecuzione.
