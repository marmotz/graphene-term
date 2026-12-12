[English](../en/profiles-and-layouts.md) · [Français](../fr/profiles-and-layouts.md) · [Español](../es/profiles-and-layouts.md) · [Deutsch](../de/profiles-and-layouts.md)

> Tradotto da un'IA dalla versione inglese, non revisionato.

# Profili e layout

Un **profilo** è un insieme di impostazioni con un nome per un riquadro: il programma
che avvia, la sua cartella e il suo ambiente.

- [File dei profili](#file-dei-profili)
- [Chiavi di un profilo](#chiavi-di-un-profilo)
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
| `theme` | Nome di un tema. Controllato, non ancora applicato. |
| `[font]` | `family`, e `size`: punti da 6 a 72, oppure `"+2"` / `"-1"` rispetto a `font.size`. Controllato, non ancora applicato. |
| `[colors]`, `[ui]` | Colori che sostituiscono quelli del tema, con le chiavi di un [file di tema](themes.md). Controllati, non ancora applicati. |

Un file viene letto chiave per chiave: un errore è descritto nel banner in cima alla
finestra, con file, riga e chiave, e il resto del profilo si applica. Salvando un
profilo lo si rilegge: vale per i riquadri aperti in seguito.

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
