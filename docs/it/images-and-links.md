[English](../en/images-and-links.md) · [Français](../fr/images-and-links.md) · [Español](../es/images-and-links.md) · [Deutsch](../de/images-and-links.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Immagini e link

- [Immagini nel terminale](#immagini-nel-terminale)
- [Link cliccabili](#link-cliccabili)

## Immagini nel terminale

I programmi possono disegnare immagini direttamente nel terminale. Graphene supporta i
due formati comuni:

- il **kitty graphics protocol**, immagini fisse e animazioni, compresa la modalità a
  segnaposto usata da `tmux` e da alcuni editor;
- le immagini **sixel**.

Per provarlo, usa un programma che supporti uno dei due formati, come `chafa` o
`img2sixel` (libsixel):

```bash
chafa picture.png
img2sixel picture.png
```

Come si comportano le immagini:

- Un'immagine sta nel testo come un blocco di caratteri: scorre con l'output, resta
  nella cronologia, e viene cancellata quando il programma pulisce quella parte dello
  schermo.
- Il testo stampato sopra un'immagine ne sostituisce quella parte.
- Ingrandire il carattere (`Ctrl+=` / `Ctrl+-`) ridimensiona le immagini con il testo.
- Restringere la finestra può tagliare un'immagine; riallargarla la ripristina.
- Ogni riquadro conserva fino a 256 MiB di dati di immagine. Un'immagine o
  un'animazione molto grande oltre quel limite viene rifiutata.
- Selezionare e copiare una parte dello schermo che contiene un'immagine copia anche
  l'immagine (vedi [Selezione e appunti](selection-and-clipboard.md#cosa-viene-copiato)).

## Link cliccabili

Graphene rende cliccabili due tipi di link:

- i **link impostati dai programmi**, che marcano un pezzo di testo come link (la
  sequenza di escape OSC 8; `ls --hyperlink`, `gcc`, gli strumenti di `systemd` e altri
  possono emetterli);
- gli **URL rilevati nel testo**, che iniziano con `http://`, `https://`, `file:` o
  `mailto:`. La punteggiatura subito dopo un URL (un punto finale, una virgoletta o una
  parentesi di chiusura) ne resta fuori.

Un link sotto il puntatore del mouse è sottolineato.

| Per fare questo                            | Con                                         |
|--------------------------------------------|---------------------------------------------|
| Aprire un link                             | Farci clic (senza muovere il mouse)         |
| Aprire un link dove un programma usa il mouse | `Ctrl` + clic                            |
| Selezionare del testo dentro un link       | Trascinare, doppio o triplo clic, o `Shift` + clic |

I link si aprono con l'applicazione predefinita del tuo desktop: il browser per i link
web, il programma di posta per `mailto:`, il gestore di file o l'applicazione
corrispondente per `file:`.

Per sicurezza, un link `file://` che nomina un'altra macchina (`file://other-host/...`)
non viene aperto: si aprono solo i file della tua macchina. I link impostati dai
programmi possono usare qualsiasi altro schema (`ssh:`, `vscode:`...), purché il tuo
desktop sappia aprirlo; gli URL rilevati sono limitati ai quattro schemi di sopra.
