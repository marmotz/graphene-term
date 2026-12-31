[English](../en/snippet-editor.md) · [Français](../fr/snippet-editor.md) · [Español](../es/snippet-editor.md) · [Deutsch](../de/snippet-editor.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Editor degli snippet

La sezione **Snippets** della [finestra delle impostazioni](configuration.md#finestra-delle-impostazioni)
crea e modifica i file degli [snippet](snippets.md), senza scrivere TOML a mano. Aprila
con `Ctrl+,`, poi fai clic su **Snippets** nella barra laterale.

Le scorciatoie dell'applicazione citate in questa pagina sono quelle di Linux. Su macOS usano `Cmd`: vedi [Scorciatoie su macOS](keybindings.md#scorciatoie-su-macos).

- [La posizione](#la-posizione)
- [Aggiungere posizioni](#aggiungere-posizioni)
- [Categorie e snippet](#categorie-e-snippet)
- [Cercare](#cercare)
- [Il modulo di uno snippet](#il-modulo-di-uno-snippet)
- [Parametri](#parametri)
- [Avvisi](#avvisi)
- [Un esempio completo](#un-esempio-completo)

## La posizione

Sotto l'interruttore, un selettore sceglie la posizione di cui vedi gli snippet, nell'ordine
in cui Graphene li legge:

1. **Snippet globali**, la cartella globale (`snippets/` nella [cartella di configurazione](configuration.md#posizione-dei-file));
2. **Cartella corrente:** seguita dal percorso della cartella corrente del pannello attivo;
3. **Progetto** seguito dal nome della sua cartella, per ogni progetto trovato a partire
   dalla cartella corrente di ogni pannello della finestra;
4. le cartelle che hai aggiunto, con il nome della loro cartella.

Due posizioni con lo stesso nome mostrano accanto il loro percorso. Il percorso della
posizione scelta compare sotto il selettore, con **Rimuovi** quando l'hai aggiunta.

**Snippet globali** è la posizione mostrata all'apertura della sezione. Scegli **Cartella
corrente** per conservare gli snippet insieme alla cartella in cui stai lavorando:
`.graphene/snippets/` non deve esistere, viene creata con il primo snippet o la prima
categoria. La voce segue il pannello attivo finché le impostazioni sono aperte: cambiando
cartella o pannello cambiano gli snippet che vedi. Mentre scrivi uno snippet o un nome,
sposti una categoria o confermi un'eliminazione, la sezione resta sulla cartella da cui sei
partito. Viene proposta anche una cartella all'interno di un progetto, accanto al progetto
stesso. La voce non c'è quando la cartella corrente è già di per sé una posizione (la
cartella globale, o una cartella di snippet che hai aggiunto), né quando il pannello attivo
non ha una cartella locale.

Sotto ci sono un campo di ricerca e i pulsanti **Nuova categoria** e **Nuovo snippet**, poi
l'albero: ogni categoria è un'intestazione che elenca i suoi snippet (il nome, la prima
riga del comando, **Modifica** ed **Elimina**), e gli snippet che non sono in nessuna
categoria stanno sotto **Senza categoria**. I file non vengono mai mostrati: una categoria
è una cartella, e ogni snippet è salvato nel proprio file.

L'albero viene riletto all'apertura della sezione e dopo ogni tua modifica. Se modifichi un
file a mano mentre la sezione è aperta, cambia qualcosa qui o riapri la sezione per
vederlo.

**Carica gli snippet dei progetti**, in alto, è l'impostazione `snippets.project`: attiva
o disattiva le cartelle `.graphene/snippets/`.

## Aggiungere posizioni

**Aggiungi una posizione** apre un campo che accetta il percorso di una cartella; `~`
indica la tua cartella personale. La cartella deve esistere. Una cartella che contiene
`.graphene/snippets/` viene aggiunta come progetto, qualsiasi altra come cartella di
snippet. Viene scritta in `snippets.folders`.

Il pulsante **Rimuovi** di una posizione aggiunta la toglie dall'elenco e lascia i suoi
file intatti.

## Categorie e snippet

Una categoria è una cartella della posizione e può contenere altre categorie. Ognuna ha i
propri pulsanti:

- **Nuovo snippet**, per scrivere uno snippet in quella categoria;
- **Sottocategoria**, per creare una categoria al suo interno;
- **Rinomina**;
- **Sposta**, per metterla, con tutto ciò che contiene, in un'altra categoria o nella
  radice della posizione. Non viene proposto quando non c'è nessun posto dove andare, e
  viene rifiutato quando la destinazione ha già una categoria con quel nome;
- **Elimina**.

**Nuova categoria**, accanto al campo di ricerca, crea una categoria nella radice della
posizione. Uno snippet ha **Modifica** ed **Elimina**.

Una nuova categoria chiede prima un nome: un nome senza barra, non ancora usato in quel
punto. Il nome di uno snippet è unico in tutta la posizione, qualunque sia la sua
categoria.

Un'eliminazione chiede conferma. Eliminare una categoria elimina tutto ciò che contiene, ed
eliminare uno snippet elimina il suo file. Nulla di tutto ciò si può annullare.

## Cercare

Il campo di ricerca filtra l'albero sul nome, il comando, la descrizione e i tag degli
snippet, senza distinguere maiuscole e minuscole. Durante la ricerca, le categorie senza
risultati sono nascoste e le altre sono aperte.

## Il modulo di uno snippet

**Nuovo snippet** e **Modifica** aprono il modulo: al posto dello snippet per **Modifica**,
in fondo alla categoria (o a **Senza categoria**) per uno nuovo. **Salva** scrive il file
mantenendo i suoi commenti e il suo layout, e imposta `updated` alla data di oggi.
**Annulla**, oppure `Escape`, chiude il modulo senza scrivere nulla.

| Campo | Cosa inserire |
|---|---|
| Nome | Il nome mostrato nella tavolozza dei comandi. Unico nella sua posizione. |
| Categoria | **Senza categoria**, o una categoria della posizione, scritta `docker / compose`. Sceglierne un'altra sposta lo snippet. |
| Comando | Il testo da inserire. `Invio` va a capo: un comando su più righe viene inserito così com'è. Scrivi `{{nome}}` dove va chiesto un valore. |
| Descrizione | Una frase mostrata accanto al nome e cercata insieme ad esso. |
| Parametri | Una riga per ogni parametro trovato nel comando: vedi sotto. |

Le **Opzioni avanzate**, chiuse per impostazione predefinita, contengono i campi facoltativi:
i tag (parole separate da virgole, per trovare lo snippet per argomento), e l'autore, l'URL
e l'e-mail, che dicono chi ha scritto lo snippet e come contattarlo, utili in una cartella
condivisa.

Un nuovo snippet viene salvato nel proprio file, con il suo nome, nella cartella della sua
categoria. Uno snippet che vive in un file scritto a mano con più snippet viene modificato
sul posto, e gli altri restano intatti.

## Parametri

Un parametro è un nome tra doppie parentesi graffe nel comando, come `{{contenitore}}`. Il
modulo li elenca mentre scrivi il comando, quindi non li dichiari tu. Per ciascuno puoi
impostare:

- un **valore predefinito**, selezionato nel [popup che chiede i valori](snippets.md#compilare-i-parametri)
  quando inserisci lo snippet, così `Invio` lo accetta;
- un **testo di aiuto**, mostrato sotto il campo in quel modulo.

Un nome usa lettere, cifre, `_` e `-`, e non inizia con una cifra. Gli spazi attorno al
nome sono ammessi (`{{ contenitore }}`). Lo stesso nome usato due volte viene chiesto una
volta sola. Qualsiasi altro contenuto tra doppie parentesi graffe resta testo.

## Avvisi

Sotto l'albero, un blocco elenca ciò che non va nei file della posizione, una riga ciascuno
con il percorso del file. È l'unico punto in cui compare il nome di un file, perché un file
illeggibile non ha nessuno snippet da mostrare:

- un errore di sintassi: il file viene saltato finché non lo correggi;
- uno snippet senza `name`, che viene ignorato;
- un nome che un file precedente della stessa posizione definisce già: questo snippet viene
  ignorato;
- un parametro dichiarato nel file (un valore predefinito o un testo di aiuto) e non usato
  nel comando.

Gli errori di lettura vengono scritti anche nel [log](configuration.md#log).

## Un esempio completo

Per salvare un comando che apre una shell in un contenitore:

1. Fai clic su **Nuova categoria** e chiamala `docker`.
2. Fai clic su **Nuovo snippet** sulla categoria `docker`.
3. Inserisci il nome `Shell in un contenitore`.
4. Inserisci il comando `docker exec -it {{contenitore}} {{shell}}`. I due parametri
   compaiono sotto.
5. Dai a `shell` il valore predefinito `sh`, e a `contenitore` il testo di aiuto
   `Nome o id`.
6. Fai clic su **Salva**.

Poi apri la tavolozza degli snippet con `Ctrl+Maiusc+S`, scegli lo snippet, compila il
contenitore e premi `Invio`: il comando viene inserito al prompt, non eseguito.
