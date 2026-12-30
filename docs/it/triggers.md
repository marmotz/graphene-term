[English](../en/triggers.md) · [Français](../fr/triggers.md) · [Español](../es/triggers.md) · [Deutsch](../de/triggers.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Trigger

Un trigger cerca un modello nell'output dei comandi. Ognuno stabilisce cosa fa una
corrispondenza: evidenziarla, inviare una notifica o mettere un segnalibro sul blocco del
comando.

Attiva i trigger inclusi nelle impostazioni, oppure scrivi `triggers.toml`, un file a parte
accanto a [`config.toml`](configuration.md#posizione-dei-file). I tuoi trigger si creano
anche lì. Le modifiche salvate si applicano senza riavviare.

## Nelle impostazioni

La sezione **Trigger** della [finestra delle impostazioni](configuration.md#finestra-delle-impostazioni) elenca i
trigger inclusi, ognuno con il suo interruttore e ciò che cerca: attivarne uno scrive la sua
voce in `triggers.toml`; disattivarlo rimuove la voce, o la conserva con `enabled = false`
quando modifica le azioni. Sotto ci sono i tuoi trigger, nell'ordine del file, ognuno con il
suo interruttore, le sue azioni e un pulsante **Elimina**, da confermare. I commenti del
file vengono conservati. Finché il file non è un TOML valido, la sezione non si può
modificare: correggi il file a mano.

### L'editor dei trigger

**Aggiungi un trigger** apre l'editor, come **Modifica** su uno dei tuoi trigger e
**Personalizza** su uno incluso: quest'ultimo parte da una copia e, al salvataggio,
disattiva il trigger incluso. L'editor contiene il nome, il modello con gli interruttori
**Regex** e **Distingui maiuscole**, le azioni (**Evidenzia**, la corrispondenza o la riga
intera con il suo colore, **Notifica** e **Aggiungi un segnalibro**), poi **Salva** e
**Annulla** (`Escape`). Un'espressione regolare non valida viene segnalata sotto il modello
e non si può salvare.

L'anteprima, sotto, elenca le righe dell'output dei comandi del riquadro attivo che
corrispondono, la più recente per prima (al massimo 50), con il numero di corrispondenze.
Segue ogni modifica del modello.

### Creare un trigger da una selezione

Seleziona del testo in un pannello, poi **Crea un trigger** nel
[menu del clic destro](selection-and-clipboard.md#copiare), sotto **Copia**, oppure nella
[tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi). L'editor si apre su un nuovo
trigger il cui modello è la prima riga della selezione, senza spazi ai lati, con **Regex**
disattivato: il testo viene cercato così com'è. Dagli un nome, scegli cosa fa e salva.
L'azione è `create_trigger`; non ha
[nessuna scorciatoia predefinita](keybindings.md#nomi-delle-azioni). Entrambe le voci sono
proposte solo se c'è del testo selezionato.

## Il file dei trigger

```toml
# Un trigger integrato: il suo modello viene da Graphene.
[[trigger]]
preset = "errors"

[[trigger]]
name = "Distribuzione completata"
pattern = 'deployed to (\w+)'
regex = true
case_sensitive = false
highlight = "line"
color = "green"
notify = true
bookmark = false
enabled = true
```

| Chiave | Predefinito | Valori |
|---|---|---|
| `preset` | non impostato | Nome di un trigger integrato, qui sotto. |
| `name` | obbligatorio | Nome del proprio trigger. |
| `pattern` | obbligatorio | Ciò che viene cercato. |
| `regex` | `false` | `true`: il modello è un'espressione regolare, con la sintassi della [ricerca nella cronologia](command-blocks.md). `false`: viene cercato così com'è. |
| `case_sensitive` | `false` | `true`: maiuscole e minuscole sono distinte. |
| `highlight` | non impostato | `"match"` o `"line"`: cosa viene evidenziato. Non impostato: nulla. |
| `color` | `"yellow"` | `"red"`, `"yellow"`, `"green"`, `"blue"`, `"magenta"` o `"cyan"`. |
| `notify` | `false` | `true`: invia una notifica. |
| `bookmark` | `false` | `true`: mette un segnalibro sul blocco del comando. |
| `enabled` | `true` | `false`: il trigger non fa nulla. |

Una voce non valida (nome o modello mancante, espressione regolare non valida, trigger
integrato o valore sconosciuto) viene segnalata con la sua riga e ignorata; le altre restano
attive. Un file che non è TOML valido mantiene i trigger caricati in precedenza.

## Trigger integrati

Nessuno è attivo finché il file non lo nomina.

| `preset` | Cerca | Per impostazione predefinita |
|---|---|---|
| `errors` | `error:`, `error[E0308]:`, `panicked at`, i traceback di Python, le righe che iniziano con `FAIL`, gli errori di npm e make | evidenzia la riga in rosso |
| `warnings` | `warning:`, `WARN:`, gli avvisi di npm | evidenzia la riga in giallo |
| `build-finished` | la riga di riepilogo di una compilazione o di test: cargo, Jest, pytest, Node.js, Gradle e Maven | invia una notifica |
| `password` | una richiesta di password o di passphrase, come quelle di sudo e ssh | invia una notifica |

Una voce `preset` può cambiare `highlight`, `color`, `notify`, `bookmark` ed `enabled`. Le
altre chiavi vengono rifiutate: il modello resta quello di Graphene e ne segue le versioni.

## Evidenziazione

Un trigger con `highlight` colora lo sfondo di ciò che trova con il suo colore del
[tema](themes.md): solo la corrispondenza (`"match"`) o la riga intera, comprese le righe
mandate a capo (`"line"`). Il testo mantiene i suoi colori. Quando due trigger coprono lo
stesso testo, vince l'ultimo del file, e le corrispondenze della ricerca nella cronologia
compaiono sopra.

Viene evidenziato solo l'output dei comandi, mai il prompt né il comando digitato, e
nulla mentre è mostrato un programma a schermo intero. Si applica a tutta la cronologia
appena il file viene salvato. Richiede l'integrazione con la shell: un pannello senza di
essa non ha output di comandi da esaminare.

## Notifiche

Un trigger con `notify` invia una notifica quando l'output di un comando gli corrisponde:
il titolo è il nome del trigger, il corpo la riga, troncata a 200 caratteri. Notifica una
volta per comando, alla prima corrispondenza, appena la riga compare, compresa una
richiesta senza a capo come `Password:`.

Come le altre notifiche, non viene mostrata per il pannello che state guardando, viene
contata sulla sua scheda e rispetta il
[limite di frequenza](configuration.md#notificationsrate_limit). Non viene inviato nulla
per il testo del prompt, per un programma a schermo intero né senza l'integrazione con la
shell.

Se un comando termina e non avete ancora guardato la notifica del suo trigger, quella di
[comando terminato](configuration.md#notifications) non viene inviata: sostituirebbe
quella del trigger.

## Segnalibri

Un trigger con `bookmark` mette un [segnalibro](command-blocks.md#segnalibri) sul blocco del
comando appena l'output corrisponde, con il nome del trigger. Un segnalibro senza nome
riceve quel nome; uno che hai nominato resta com'è. Agisce una volta per comando: un
segnalibro che rimuovi mentre il comando è in esecuzione non torna.

## Limiti

Una corrispondenza resta entro una riga, comprese le parti mandate a capo.
