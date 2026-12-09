[English](../en/snippets.md) · [Français](../fr/snippets.md) · [Español](../es/snippets.md) · [Deutsch](../de/snippets.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Snippet

Uno snippet è un comando che si salva una volta e si inserisce al prompt ogni volta che
serve, dalla [tavolozza dei comandi](tabs-and-panes.md#tavolozza-dei-comandi). Gli snippet
sono semplici file TOML, globali o conservati insieme a un progetto.

- [Inserire uno snippet](#inserire-uno-snippet)
- [Compilare i parametri](#compilare-i-parametri)
- [Dove si trovano gli snippet](#dove-si-trovano-gli-snippet)
- [File degli snippet](#file-degli-snippet)
- [Modificare gli snippet](#modificare-gli-snippet)

## Inserire uno snippet

`Ctrl+Shift+S` apre la tavolozza dei comandi solo con gli snippet. Compaiono anche nella
tavolozza completa (`Ctrl+Shift+P`), dopo le azioni e prima delle schede.

- Digita per filtrare. La ricerca guarda il nome, la descrizione e i tag di uno snippet;
  solo il nome viene evidenziato.
- Il bordo destro di una riga indica da dove viene lo snippet: `global`, oppure la cartella
  del suo progetto, con la tua cartella personale scritta `~`. Lo snippet selezionato
  mostra la sua descrizione sotto il nome.
- `Invio` inserisce lo snippet nel cursore del prompt, come un incolla: nulla viene
  eseguito finché non premi di nuovo `Invio`, e un comando di più righe viene inserito
  così com'è scritto. Con un [broadcast](tabs-and-panes.md#broadcast) attivo, va in ogni
  pannello che riceve ciò che digiti.
- Uno snippet con parametri apre prima un [modulo](#compilare-i-parametri).
- Gli snippet non vengono aggiunti alle azioni recenti della tavolozza.

Gli snippet proposti sono quelli della cartella corrente del pannello attivo. Vengono
riletti a ogni apertura della tavolozza.

## Compilare i parametri

Scegliere uno snippet il cui comando contiene parametri `{{nome}}` apre un modulo sopra la
finestra invece di inserirlo.

- Prima vengono il nome dello snippet e la sua descrizione, poi un campo per parametro,
  ciascuno con il proprio valore predefinito, tutto selezionato: digitare lo sostituisce.
  L'aiuto di un parametro è scritto in piccolo sotto il suo campo.
- Un'anteprima in fondo mostra il comando come verrà inserito, compilato con ciò che i
  campi contengono in quel momento. Un comando lungo viene tagliato dopo quattro righe.
- `Tab` e `Giù` passano al campo successivo, `Maiusc+Tab` e `Su` a quello precedente, con
  ritorno al capo opposto; un clic su un campo lo rende attivo. Con più di sei parametri il
  modulo scorre per mantenere visibile il campo attivo.
- `Invio` inserisce il comando compilato, come uno snippet senza parametri (vedi
  [sopra](#inserire-uno-snippet)). `Esc`, o un clic fuori dal modulo, lo chiude senza
  inserire nulla.
- Un metodo di input (cinese, giapponese, coreano...) scrive nel campo attivo, con la sua
  composizione mostrata dopo il testo.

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

La sezione **Snippets** della [scheda delle impostazioni](configuration.md#scheda-delle-impostazioni)
(`Ctrl+,`) crea e modifica i file degli snippet, senza scrivere TOML a mano. La pagina
[editor degli snippet](snippet-editor.md) descrive l'albero, il modulo, i parametri e gli
avvisi.
