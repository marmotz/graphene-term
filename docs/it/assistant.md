[English](../en/assistant.md) · [Français](../fr/assistant.md) · [Español](../es/assistant.md) · [Deutsch](../de/assistant.md)

# Assistente

L'assistente risponde alle domande accanto al terminale, con il modello che si sceglie. È
facoltativo e disattivato per impostazione predefinita: finché lo è, fuori dalle
impostazioni non compare nulla di esso e non viene mai inviato nulla.

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

- [Attivarlo](#attivarlo)
- [Il pannello](#il-pannello)
- [Da un blocco](#da-un-blocco)
- [Cosa viene inviato](#cosa-viene-inviato)
- [Risposte e comandi](#risposte-e-comandi)
- [Con il pannello di aiuto](#con-il-pannello-di-aiuto)

## Attivarlo

Il terzo passo della [finestra dei primi passi](getting-started.md#la-finestra-dei-primi-passi)
offre lo stesso modulo, e salvarvi un fornitore attiva l'assistente. Altrimenti aprire le impostazioni, sezione
**Assistente IA** (in *Automazione*), poi:

1. Attivare **Attiva l'assistente**.
2. Premere **Nuovo fornitore** e compilare il modulo: un comando già in uso (Claude Code,
   Codex), un'API locale come Ollama, o un'API remota con la propria chiave.
3. Premere **Prova**, poi **Salva**. La prova invia una frase fissa, niente del terminale.

Una chiave API viene salvata nel portachiavi di sistema e non viene più mostrata. Senza
portachiavi, metterla in una variabile d'ambiente e indicarne il nome in **Variabile della
chiave**. Con più fornitori, **Fornitore predefinito** sceglie quello con cui inizia una
conversazione. **Elimina** rimuove un fornitore e ciò che il portachiavi conserva per lui, dopo
una conferma.

Un'API la riceve nell'intestazione abituale del suo formato; **Intestazione della chiave** sceglie
l'altra, per un servizio che la richiede.

Per un’API, **Carica i modelli** accanto a **Modello** chiede al server i suoi modelli, con la
chiave e le intestazioni digitate: scegline uno nell’elenco, che un filtro restringe, o continua
a scrivere il nome. Nulla viene richiesto finché non premi il pulsante.

Un comando non ha un elenco simile: lascia **Modello** vuoto per il suo predefinito. Claude Code
accetta anche un alias come `sonnet` o `opus`, o un nome completo come `claude-sonnet-5-6`.

Il **Modello** di un fornitore è quello richiesto per impostazione predefinita. **Modelli
proposti** ne aggiunge altri da scegliere nel pannello, senza configurare di nuovo il fornitore:
clicca **Carica i modelli** su quella riga e spuntali, oppure scrivi i loro nomi con **Aggiungi un modello** (l’unico modo
per un comando). Spunta **Accetta immagini** per un modello che le sa leggere.

**Intestazioni HTTP** aggiunge intestazioni a ogni richiesta, per un servizio che le richiede. I
loro valori sono scritti in chiaro nel file di configurazione.
`{session_id}` in un valore indica un identificativo che resta lo stesso per una conversazione e
cambia a ogni nuova.

Spuntare **Segreta** per un’intestazione il cui valore non deve essere letto, come un token:
il valore è conservato nel portachiavi di sistema e non nel file, e non viene più mostrato.
Un’intestazione che autentica da sola (`authorization`, `x-api-key` o `api-key`) rende
facoltativa la chiave API.

Lo stesso si può scrivere nel file di configurazione:

```toml
[ai]
enabled = true

[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "<model>"
```

Ogni chiave è descritta in [Configurazione](configuration.md). Codex non è disponibile su
macOS.

## Il pannello

`Ctrl+Shift+A` apre il pannello a destra della finestra, o lo chiude; anche la tavolozza dei
comandi elenca **Assistente**. I riquadri si restringono per lasciargli spazio. Trascinare il
bordo sinistro per cambiarne la larghezza.

- Ogni riquadro ha la sua conversazione: il pannello mostra quella del riquadro attivo, e
  chiudendo il riquadro si perde.
- L'elenco in alto sceglie il fornitore, indicato come **locale** o **remoto**.
- Quando il fornitore ha modelli proposti, un secondo elenco sceglie il modello. La scelta
  appartiene alla conversazione; dopo un cambio, l’anteprima ritorna, con la cronologia, prima
  di un invio a un modello remoto.
- Scrivere una domanda e premere `Enter` per inviarla; `Shift+Enter` aggiunge una riga.
- **Annulla** ferma la risposta in arrivo.
- `Escape`, o un clic in un riquadro, restituisce la tastiera al terminale.

## Da un blocco

Con l'assistente attivo, puoi interrogarlo su ciò che mostra il terminale:

- Il menu contestuale di un blocco o di una selezione ha un sottomenu **Assistente** con **Spiega con
  l’assistente**, **Fai una domanda all’assistente** e, su un comando fallito, **Correggi
  con l’assistente**.
- Un comando fallito ha un pulsante `?` a destra della sua scheda, sotto la freccia di
  compressione: chiede una correzione.
- La tavolozza dei comandi elenca **Spiega con l’assistente**, **Correggi con
  l’assistente** e **Proponi un comando**. Non hanno una scorciatoia predefinita: vedi
  [Scorciatoie da tastiera](keybindings.md).

Senza selezione, la tavolozza e le scorciatoie prendono l'ultimo comando. Una richiesta
invia un blocco o una selezione, mai gli altri blocchi. **Proponi un comando** invia solo
la tua descrizione, la directory, la shell e il sistema.

## Cosa viene inviato

La bozza sotto la conversazione è l'anteprima: mostra esattamente ciò che parte, e nulla
parte verso un fornitore remoto prima di **Invia**. Un fornitore è locale quando il suo
indirizzo è questo computer, tranne per i modelli remoti serviti da un Ollama locale. Un
comando conta sempre come remoto, e il pannello elenca ciò che aggiunge da sé, come l'e-mail
dell'account e la data.

I segreti riconosciuti (chiavi, token, password) sono sostituiti da `[secret N]`. Graphene
cerca le chiavi private, i token di GitHub, GitLab, AWS, Slack, Stripe, OpenAI, Anthropic,
Google, npm e Hugging Face, i JWT, le intestazioni `Authorization`, le password di un URL o
passate a `curl -u`, i valori assegnati a un nome come `API_KEY` o `DB_PASS`, e il valore che
segue un'opzione come `--password` o `--token`.
Sono le regole integrate: puoi modificarle e aggiungere le tue in [`[secrets]`](configuration.md#secrets).

Se uno è stato riconosciuto per errore, si può inviarlo in chiaro, solo per quella
richiesta. Il rilevamento non trova tutti i segreti: leggere l'anteprima.

Dopo un cambio di fornitore, l'anteprima mostra anche i messaggi precedenti, che il nuovo non
ha mai ricevuto.

## Immagini

Puoi allegare schermate o altre immagini a una domanda:

- Copia l'immagine e incollala con `Ctrl+V` (o la tua scorciatoia per incollare) quando il
  pannello ha la tastiera.
- Oppure rilascia un file PNG sulla finestra mentre il pannello ha la tastiera. Se ce l'ha
  il terminale, vi viene invece inserito il
  [percorso del file](selection-and-clipboard.md#rilasciare-file).

Ogni immagine appare come miniatura sopra la domanda; `×` la rimuove. Una domanda accetta al
massimo 4 immagini e una conversazione 16. Le immagini oltre 2576 pixel vengono ridotte.

Un modello riceve immagini solo se **Accetta immagini** è selezionata per esso nelle
impostazioni. Con un altro modello non si allega nulla, e una conversazione che contiene
immagini non può essergli inviata finché non scegli **Rimuovi le immagini** o torni al
precedente.

**I segreti nelle immagini non vengono mascherati**: guardale prima di inviare. Una domanda
con immagini non parte mai da sola, e l'anteprima le mostra. Vengono inviate di nuovo con
ogni domanda successiva della conversazione.

Graphene tiene le immagini solo in memoria e le perde con il riquadro. Codex legge immagini
solo da file: vengono scritte nella directory privata e vuota della richiesta, leggibili solo
da te, e rimosse alla fine.

## Risposte e comandi

Le risposte sono mostrate formattate: testo, elenchi e codice. Le immagini e l'HTML restano
testo e nulla viene scaricato. L'indirizzo di un link è mostrato sotto il suo paragrafo e si
apre solo con un clic.

Ogni comando proposto ha tre pulsanti. Sono azioni vostre: l'assistente non esegue
nulla.

- **Esegui** lo inserisce al prompt del riquadro attivo, e solo in quello, poi lo avvia,
  al vostro clic e senza conferma. Quanto avevate digitato senza eseguirlo viene messo da
  parte e ritorna al prompt successivo.
- **Inserisci** lo scrive al cursore del prompt del riquadro attivo, e solo in quello, anche
  quando la digitazione è trasmessa a più riquadri. Non viene eseguito: rileggerlo, poi
  premere `Enter`.
- **Copia** lo mette negli appunti.

**Inserisci** è disattivato, con il motivo al passaggio del mouse, quando il comando potrebbe
eseguirsi da solo: la shell non è in attesa al prompt (o non ha
l'[integrazione della shell](command-blocks.md#integrazione-con-la-shell)), il comando contiene caratteri di
controllo, o ha più righe che la shell non riceve come un incollaggio.

**Esegui** segue le stesse regole e richiede inoltre una shell capace di mettere da parte
quanto digitato: zsh, fish o bash 4.4 o successivo con il bracketed paste, con
un'[integrazione della shell](command-blocks.md#integrazione-con-la-shell) avviata da questa versione di Graphene
(aprite un nuovo riquadro dopo un aggiornamento). In un comando non terminato (riga di
continuazione) o nella ricerca della shell, non viene eseguito nulla e suona il campanello.

Un comando con caratteri nascosti (controlli bidirezionali, che riordinano il testo
mostrato, o caratteri invisibili) può non essere quello che leggete: non viene né inserito né
eseguito, in qualunque stato sia la shell. Ognuno di questi caratteri è mostrato come
`<U+202E>`, con il motivo sotto il comando, e **Copia** copia il comando così com'è
mostrato. Sono accettate le emoji e le scritture che legano o variano i loro caratteri. Sono
rifiutate le bandiere di suddivisioni, come quella della Scozia, e un legante a fine parola.

## Con il pannello di aiuto

Con aperto anche il [pannello di aiuto](getting-started.md#il-pannello-di-aiuto), la finestra
mostra il terminale, l'assistente e poi l'aiuto. Se al terminale restassero meno di 60 colonne,
condividono un solo spazio con una scheda ciascuno; passando dall'uno all'altro non si perde
nulla.
