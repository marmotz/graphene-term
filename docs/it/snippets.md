[English](../en/snippets.md) · [Français](../fr/snippets.md) · [Español](../es/snippets.md) · [Deutsch](../de/snippets.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Snippet

Uno snippet è un comando che si salva una volta e si inserisce al prompt ogni volta che
serve, dalla [tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi). Gli snippet
sono semplici file TOML, globali o conservati insieme a un progetto.

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

- [Inserire uno snippet](#inserire-uno-snippet)
- [Compilare i parametri](#compilare-i-parametri)
- [Dove si trovano gli snippet](#dove-si-trovano-gli-snippet)
- [File degli snippet](#file-degli-snippet)
- [Modificare gli snippet](#modificare-gli-snippet)

## Inserire uno snippet

`Ctrl+Shift+S` apre la tavolozza dei comandi solo con gli snippet. Compaiono anche nella
tavolozza completa (`Ctrl+Shift+P`), nel loro gruppo **Snippet**.

- Digita per filtrare. La ricerca guarda il nome, la descrizione e i tag di uno snippet;
  solo il nome viene evidenziato.
- Il bordo destro di una riga indica da dove viene lo snippet: `global`, oppure la cartella
  del suo progetto, con la tua cartella personale scritta `~`. Lo snippet selezionato
  mostra la sua descrizione sotto il nome.
- `Invio` inserisce lo snippet nel cursore del prompt, come un incolla: nulla viene
  eseguito finché non premi di nuovo `Invio`, e un comando di più righe viene inserito
  così com'è scritto. Con un [broadcast](tabs-and-panes.md#broadcast) attivo, va in ogni
  pannello che riceve ciò che digiti.
- Uno snippet con parametri apre prima un [popup](#compilare-i-parametri).
- Uno snippet con [caratteri nascosti](#caratteri-nascosti) non viene inserito.
- Gli snippet non vengono aggiunti alle azioni recenti della tavolozza.

Gli snippet proposti sono quelli della cartella corrente del pannello attivo. Vengono
riletti a ogni apertura della tavolozza.

La palette e le impostazioni elencano gli snippet per nome, senza distinguere maiuscole e
minuscole; i numeri contano come numeri, quindi `2` viene prima di `10`. Inizia un nome con
un numero per scegliere l'ordine.

### Caratteri nascosti

Un comando con controlli bidirezionali, che riordinano il testo mostrato, o caratteri
invisibili può non essere quello che leggete. Uno snippet così non viene inserito in nessun
pannello, che i caratteri vengano dal suo comando o dai valori dei suoi parametri, predefiniti
compresi. Una nota nell'angolo dei riquadri lo segnala
e mostra la parte interessata, con ognuno di questi caratteri scritto come `<U+202E>`; un clic
la chiude, come pure il successivo snippet o hint inserito. Sono
accettate le emoji e le scritture che legano o variano i loro caratteri. Sono rifiutate le
bandiere di suddivisioni, come quella della Scozia, e un legante a fine parola.

## Compilare i parametri

Scegliere uno snippet il cui comando contiene parametri `{{nome}}` apre un popup sopra la
finestra oscurata invece di inserirlo. Nel terminale non viene scritto nulla finché non confermi.

- Il popup mostra il comando stesso, compilato sul posto, con il carattere e i colori del
  terminale: i valori sono colorati e si distinguono dal resto del comando, e quello in
  modifica è incorniciato. Un comando lungo va a capo e scorre per mantenere visibile il
  valore attivo. Prima vengono il nome dello snippet e la sua descrizione.
- Sotto il comando ci sono il nome del parametro attivo, la sua posizione (`2/3`) e il suo
  aiuto; un promemoria dei tasti chiude il popup.
- Il primo valore è attivo, con il predefinito selezionato: digitare lo sostituisce,
  oppure `Sinistra` / `Destra` portano il cursore all'inizio o alla fine per completarlo.
  Un nome usato più volte nel comando si digita una volta sola.
- Un valore si modifica come gli altri [campi di testo](keybindings.md#campi-di-testo):
  spostarsi per carattere o per parola, selezionare una parte con `Shift`, copiare,
  tagliare e incollare.
- Un parametro senza valore predefinito è obbligatorio: il suo nome appare in grigio, viene
  sostituito appena digiti e non resta mai nel comando.
- `Tab` passa al valore successivo, `Maiusc+Tab` a quello precedente, senza tornare
  all'inizio; un clic su un valore lo rende attivo e vi posiziona il cursore.
- `Invio` inserisce il comando compilato, come uno snippet senza parametri (vedi
  [sopra](#inserire-uno-snippet)). Finché un valore obbligatorio è vuoto, `Invio` va al
  primo di essi. `Esc`, o un clic fuori dal popup, lo chiude senza inserire nulla.
- Un metodo di input (cinese, giapponese, coreano...) scrive nel valore attivo, con la sua
  composizione mostrata al cursore.

## Dove si trovano gli snippet

Per la cartella corrente del pannello, Graphene cerca gli snippet in queste cartelle, dalla
più profonda alla meno profonda:

| Cartella                                            | Snippet di                                             |
|-----------------------------------------------------|--------------------------------------------------------|
| `.graphene/snippets/` nella cartella e in ciascuna delle sue cartelle superiori | Il progetto (si disattiva con `snippets.project`) |
| Ogni cartella di `snippets.folders` che contiene la cartella | Una cartella di snippet condivisa, aggiunta nelle impostazioni |
| `snippets/` nella [cartella di configurazione](configuration.md#posizione-dei-file) | Snippet globali, ovunque |

Quando due snippet hanno lo stesso nome, vince la cartella più profonda, poi quella
globale. In una cartella viene letto ogni file `*.toml`, sottocartelle comprese, nell'ordine
dei loro percorsi. Un file illeggibile viene saltato e il motivo è scritto nel
[log](configuration.md#log). Vedi [`[snippets]`](configuration.md#snippets) per le due
impostazioni.

## File degli snippet

Un file contiene uno snippet, con le sue chiavi alla radice. Il suo nome è quello del file,
senza `.toml`, salvo che sia indicato `name`.

```toml
# snippets/docker/exec.toml
description = "Shell in a running container"
tags = ["docker"]
command = "docker exec -it {{container}} {{shell}}"
author = "Jane"            # optional
url = "https://example.com" # optional
mail = "jane@example.com"  # optional

[params.shell]
default = "sh"
description = "Shell to start"
```

Un file può contenere più snippet come tabelle `[[snippets]]`, ciascuna con un `name`:

```toml
[[snippets]]
name = "rebase-last"
command = "git rebase -i HEAD~{{n}}"

[snippets.params.n]
default = "3"
```

- `command` è obbligatorio. Una stringa TOML su più righe (`"""..."""`) dà uno snippet su
  più righe.
- `{{name}}` indica un parametro, con spazi ammessi attorno al nome (`{{ n }}`); il nome usa
  lettere, cifre, `_` e `-`, e non inizia con una cifra. Ogni altro `{{` resta testo.
  `[params.name]` dà al parametro un valore predefinito e un testo di aiuto.
- Un file non può mescolare un `command` alla radice con `[[snippets]]`. In un file
  `[[snippets]]`, uno snippet senza `name` viene ignorato.

## Modificare gli snippet

La sezione **Snippets** della [finestra delle impostazioni](configuration.md#finestra-delle-impostazioni)
(`Ctrl+,`) crea e modifica i file degli snippet, senza scrivere TOML a mano. La pagina
[editor degli snippet](snippet-editor.md) descrive l'albero, il modulo, i parametri e gli
avvisi.
