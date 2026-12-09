[English](../en/snippet-editor.md) · [Français](../fr/snippet-editor.md) · [Español](../es/snippet-editor.md) · [Deutsch](../de/snippet-editor.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Editor degli snippet

La sezione **Snippets** della [scheda delle impostazioni](configuration.md#scheda-delle-impostazioni)
crea e modifica i file degli [snippet](snippets.md), senza scrivere TOML a mano. Aprila
con `Ctrl+,`, poi fai clic su **Snippets** nella barra laterale.

- [L'albero](#lalbero)
- [Aggiungere cartelle e progetti](#aggiungere-cartelle-e-progetti)
- [Cartelle, file e snippet](#cartelle-file-e-snippet)
- [Il modulo di uno snippet](#il-modulo-di-uno-snippet)
- [Parametri](#parametri)
- [Avvisi](#avvisi)
- [Un esempio completo](#un-esempio-completo)

## L'albero

Sotto l'interruttore e il campo che aggiunge una cartella, la sezione mostra un riquadro
per ogni luogo in cui vivono gli snippet, nell'ordine in cui Graphene li legge:

1. la cartella globale (`snippets/` nella [cartella di configurazione](configuration.md#posizione-dei-file));
2. i progetti trovati a partire dalla cartella corrente di ogni pannello della finestra;
3. le cartelle che hai aggiunto.

Un riquadro elenca le sue cartelle, i suoi file e, sotto ogni file, i suoi snippet.
L'albero viene riletto all'apertura della sezione e dopo ogni tua modifica. Se modifichi un
file a mano mentre la sezione è aperta, cambia qualcosa qui o riapri la sezione per
vederlo.

**Carica gli snippet dei progetti**, in alto, è l'impostazione `snippets.project`: attiva
o disattiva le cartelle `.graphene/snippets/`.

## Aggiungere cartelle e progetti

**Aggiungi una cartella** accetta il percorso di una cartella; `~` indica la tua cartella
personale. La cartella deve esistere. Una cartella che contiene `.graphene/snippets/` viene
aggiunta come progetto, qualsiasi altra come cartella di snippet. Viene scritta in
`snippets.folders`.

Il pulsante **Rimuovi** di una cartella aggiunta la toglie dall'elenco e lascia i suoi file
intatti.

**Crea .graphene/snippets nella cartella corrente** compare quando la cartella corrente del
pannello attivo non ha ancora una cartella di progetto. Crea la cartella, pronta per gli
snippet che tieni con quel progetto.

## Cartelle, file e snippet

Ogni cartella e ogni file ha i propri pulsanti:

- su una cartella, **Nuova cartella**, **Nuovo file**, **Rinomina** ed **Elimina**;
- su un file, **Nuovo snippet**, **Rinomina** ed **Elimina**;
- su uno snippet, **Modifica** ed **Elimina**.

Una nuova cartella o un nuovo file chiede prima un nome: un nome senza barra, non ancora
usato in quel punto. Ai nomi dei file viene aggiunta l'estensione `.toml`
automaticamente.

Un'eliminazione chiede conferma. Eliminare una cartella elimina tutto ciò che contiene, ed
eliminare l'ultimo snippet di un file elimina il file. Nulla di tutto ciò si può annullare.

## Il modulo di uno snippet

**Nuovo snippet** e **Modifica** aprono il modulo sotto il file. **Salva** scrive il file
mantenendo i suoi commenti e il suo layout, e imposta `updated` alla data di oggi.
**Annulla**, oppure `Escape`, chiude il modulo senza scrivere nulla.

| Campo | Cosa inserire |
|---|---|
| Nome | Il nome mostrato nella tavolozza dei comandi. Unico nel suo file. |
| Comando | Il testo da inserire. `Invio` va a capo: un comando su più righe viene inserito così com'è. Scrivi `{{nome}}` dove va chiesto un valore. |
| Descrizione | Una frase mostrata accanto al nome e cercata insieme ad esso. |
| Tag | Parole separate da virgole, per trovare lo snippet per argomento. |
| Autore, URL, E-mail | Chi ha scritto lo snippet e come contattarlo. Facoltativi, utili in una cartella condivisa. |
| Parametri | Una riga per ogni parametro trovato nel comando: vedi sotto. |

Aggiungere un secondo snippet a un file che ne contiene uno lo trasforma in un file
`[[snippets]]`, e il primo snippet mantiene il suo nome.

## Parametri

Un parametro è un nome tra doppie parentesi graffe nel comando, come `{{contenitore}}`. Il
modulo li elenca mentre scrivi il comando, quindi non li dichiari tu. Per ciascuno puoi
impostare:

- un **valore predefinito**, selezionato nel [modulo che chiede i valori](snippets.md#compilare-i-parametri)
  quando inserisci lo snippet, così `Invio` lo accetta;
- un **testo di aiuto**, mostrato sotto il campo in quel modulo.

Un nome usa lettere, cifre, `_` e `-`, e non inizia con una cifra. Gli spazi attorno al
nome sono ammessi (`{{ contenitore }}`). Lo stesso nome usato due volte viene chiesto una
volta sola. Qualsiasi altro contenuto tra doppie parentesi graffe resta testo.

## Avvisi

Sotto un file, una riga segnala cosa non va:

- un errore di sintassi: il file viene saltato finché non lo correggi;
- uno snippet senza `name`, che viene ignorato;
- un nome che un file precedente dello stesso riquadro definisce già: questo snippet viene
  ignorato;
- un parametro dichiarato nel file (un valore predefinito o un testo di aiuto) e non usato
  nel comando.

Gli errori di lettura vengono scritti anche nel [log](configuration.md#log).

## Un esempio completo

Per salvare un comando che apre una shell in un contenitore:

1. Fai clic su **Nuovo file** sulla cartella globale e chiamalo `docker`.
2. Fai clic su **Nuovo snippet** su quel file.
3. Inserisci il nome `Shell in un contenitore`.
4. Inserisci il comando `docker exec -it {{contenitore}} {{shell}}`. I due parametri
   compaiono sotto.
5. Dai a `shell` il valore predefinito `sh`, e a `contenitore` il testo di aiuto
   `Nome o id`.
6. Fai clic su **Salva**.

Poi apri la tavolozza degli snippet con `Ctrl+Maiusc+S`, scegli lo snippet, compila il
contenitore e premi `Invio`: il comando viene inserito al prompt, non eseguito.
