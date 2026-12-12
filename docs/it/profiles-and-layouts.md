[English](../en/profiles-and-layouts.md) · [Français](../fr/profiles-and-layouts.md) · [Español](../es/profiles-and-layouts.md) · [Deutsch](../de/profiles-and-layouts.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Profili e layout

Un **profilo** è un insieme di impostazioni con un nome per un riquadro: il programma
che avvia, la sua cartella, il suo ambiente e i suoi colori.

- [File dei profili](#file-dei-profili)
- [Chiavi di un profilo](#chiavi-di-un-profilo)
- [Colori di un riquadro](#colori-di-un-riquadro)
- [Carattere di un riquadro](#carattere-di-un-riquadro)
- [Profilo predefinito](#profilo-predefinito)
- [Sessioni salvate](#sessioni-salvate)

## File dei profili

Ogni profilo è un file della cartella `profiles`, accanto a `config.toml`
(`~/.config/graphene/profiles/` su Linux). Il suo nome è quello del file senza
`.toml`. Tutte le chiavi sono facoltative:

```toml
# profiles/prod.toml
command = ["ssh", "prod"]
cwd = "~/work/api"
theme = "gruvbox-dark"

[env]
AWS_PROFILE = "prod"

[font]
family = "JetBrains Mono"
size = 14

[colors]
background = "#3b0000"
```

## Chiavi di un profilo

| Chiave | Effetto |
|--------|---------|
| `command` | Programma eseguito al posto della shell, seguito dai suoi argomenti. Senza, la shell si avvia con la sua integrazione. |
| `cwd` | Cartella di partenza, `~` per la cartella personale. Senza, la cartella del riquadro attivo. Una cartella che non esiste più dà la superiore più vicina. |
| `[env]` | Variabili aggiunte all'ambiente del programma. |
| `theme` | Tema del riquadro, per nome: vedi [colori di un riquadro](#colori-di-un-riquadro). |
| `[font]` | `family`, e `size`: punti da 6 a 72, oppure `"+2"` / `"-1"` rispetto a `font.size`. Vedi [carattere di un riquadro](#carattere-di-un-riquadro). |
| `[colors]`, `[ui]` | Colori che sostituiscono quelli del tema, con le chiavi di un [file di tema](themes.md). |

Un file viene letto chiave per chiave: un errore è descritto nel banner in cima alla
finestra, con file, riga e chiave, e il resto del profilo si applica. Salvando un
profilo lo si rilegge: i colori valgono subito per i riquadri aperti, comando, cartella e
variabili per quelli aperti in seguito.

## Colori di un riquadro

`theme` e `[colors]` / `[ui]` cambiano la griglia e la barra del titolo dei riquadri del
profilo: per esempio uno sfondo rosso per la produzione. La barra delle schede, l'avviso,
i menu, le finestre di dialogo e le impostazioni mantengono il tema della finestra.

- `theme` indica un tema incluso o [un tema tuo](themes.md). Senza, il profilo parte dal
  tema della finestra.
- `[colors]` e `[ui]` sostituiscono alcuni colori di quel tema, gli altri restano.
- Un tema inesistente viene segnalato nell'avviso, e il riquadro mantiene il tema della
  finestra.

Salvare il profilo, il suo file di tema o la configurazione ricolora subito i riquadri
aperti.

## Carattere di un riquadro

`[font]` cambia il carattere della griglia dei riquadri del profilo. Le barre del titolo
e il resto dell'interfaccia mantengono il proprio.

- `family` indica il carattere della griglia. Senza, il riquadro usa `font.family`.
- `size` è un numero di punti, da 6 a 72, oppure una stringa con segno come `"+2"` o
  `"-1"` sommata a `font.size`. Senza, il riquadro usa `font.size`.
- Lo [zoom del riquadro](keybindings.md#scorrimento-e-dimensione-del-carattere) si applica
  sopra, e azzerarlo riporta alla dimensione del profilo.
- Legature e `font.features` sono quelli di `config.toml` per tutti i riquadri.

Salvare il profilo o la configurazione cambia subito il carattere dei riquadri aperti.

## Profilo predefinito

`profiles.default` indica il profilo dei riquadri aperti senza profilo: il primo
riquadro, le nuove schede e le divisioni. Sceglilo nella sezione **Profili** della
[scheda delle impostazioni](configuration.md#scheda-delle-impostazioni), o in
`config.toml`:

```toml
[profiles]
default = "work"
```

Con `graphene -e <programma>`, il programma viene eseguito nel primo riquadro al posto
del comando del profilo, nella cartella da cui l'hai avviato; le variabili del profilo
si applicano comunque.

## Sessioni salvate

Un riquadro ricorda il suo profilo: il
[ripristino della sessione](configuration.md#window) riavvia il suo comando e le sue
variabili, nella cartella in cui si trovava il riquadro. Una finestra ripresa con i
suoi programmi li conserva così come sono.
