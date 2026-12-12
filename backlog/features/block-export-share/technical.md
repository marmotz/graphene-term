# Conception technique : export et partage d'un bloc

Voir [overview.md](overview.md).

## Existant

- `Block` (`src/timeline/mod.rs:74`) garde la commande, l'en-tête et la sortie figés dans
  des `Term`, et le statut. Il ne garde pas la durée, calculée à la fin de la commande
  (`src/timeline/mod.rs:457`) pour la seule notification `CommandFinished`.
- À la reprise d'une fenêtre détachée, `replay` (`src/mux/client.rs:403`) relit tout le
  journal avec un seul `now` : une durée chronométrée y vaut zéro.
- `Pane.selected_block: Option<BlockId>` (`src/terminal/pane.rs:110`) ne désigne qu'un
  bloc. Elle sert à la copie, au repli, à la navigation, au défilement par page, à la
  palette de commandes et au dessin des cartes (`Frame::capture`,
  `src/renderer/frame.rs:253`).
- `margin_press` (`src/terminal/pane.rs:755`) ignore les modificateurs. `Ctrl` + clic dans
  la marge est libre : `broadcast_press` (`src/app/pointer.rs:194`) l'exclut.
- `arboard` 3.7 pose du HTML et un texte de remplacement (`set_html`). Les images passent
  par `set_text_and_image` (Linux) et `set_image` (macOS),
  `src/platform/clipboard/mod.rs:91` et `:103`.
- `Headless` (`src/renderer/mod.rs:969`) dessine un `Frame` hors écran, mais crée son
  propre périphérique GPU et ne sert qu'aux benchmarks et aux tests.
- egui n'est utilisé que par `SettingsTab` (`src/settings/mod.rs:43`), qui mêle la base
  egui (état, polices, textures, dessin) et le contenu des réglages.

## Durée

La durée vient du shell, dans un nouveau signal envoyé juste avant `end` :

```text
ESC ] 6973 ; <token> ; duration ; <durée en ms> ST
```

| Shell | Source |
|---|---|
| zsh | `EPOCHREALTIME` (module `zsh/datetime`), lu dans `_graphene_preexec` et `_graphene_precmd` |
| bash 5 et plus | `EPOCHREALTIME`, sans son séparateur décimal (`.` ou `,` selon la locale) |
| bash plus ancien | aucune : le signal n'est pas envoyé |
| fish | `CMD_DURATION`, lu dans `__graphene_postexec` |

- En bash, `_graphene_start` tourne dans un sous-shell : le début est mémorisé dans
  l'expression arithmétique de `PS0` qui pose déjà `_graphene_command_ran`
  (`shell-integration/bash/graphene.bash:111`), seulement si `BASH_VERSINFO[0] >= 5`.
- `parse` (`src/timeline/signals.rs:386`) gagne `Signal::Duration`. Une valeur invalide est
  ignorée. `Current` la retient jusqu'à `end`.
- `Block` gagne `duration: Option<Duration>` : la valeur du shell, sinon le chronomètre
  de Graphene, sinon `None` si la commande a commencé pendant une relecture. `Current`
  retient donc s'il a été ouvert par une relecture.
- `CommandFinished` utilise la durée du shell quand elle existe, sinon le calcul actuel.

Conséquences :

- Le protocole mux ne change pas : le serveur garde les octets bruts.
- Les shells déjà ouverts avant la mise à jour n'envoient pas la durée : chronomètre en
  direct, durée omise après une reprise.
- Une fenêtre d'une version antérieure ignore ce signal inconnu et garde le statut.

Alternatives écartées : un champ de plus dans `end` (une fenêtre antérieure lirait
`0;1234` comme un statut inconnu) ; le chronomètre seul (perdu à la reprise) ; des durées dans la
disposition sauvegardée (elles manqueraient pour les commandes finies sans fenêtre).

## Sélection de plusieurs blocs

`Pane.selected_block` devient `BlockSelection`, un type pur
(`src/timeline/block_selection.rs`) : un `BTreeSet<BlockId>`, une ancre et le dernier bloc
visé. Les identifiants croissent avec le temps, l'ordre de l'ensemble est donc celui du
terminal.

| Geste sur la barre de statut | Effet |
|---|---|
| Clic | Sélectionne ce bloc seul, qui devient l'ancre |
| `Maj` + clic | Sélectionne tous les blocs de l'ancre à ce bloc ; sans ancre, comme un clic |
| `Ctrl` + clic | Ajoute ou retire ce bloc, qui devient l'ancre |

- `margin_press` reçoit les modificateurs depuis `mouse_press` (`src/app/pointer.rs:125`).
- Navigation au clavier et défilement par page partent du dernier bloc visé. La navigation
  ramène la sélection à un seul bloc.
- `block_actions::target` (`src/timeline/block_actions.rs:37`) devient `targets` et rend
  les blocs sélectionnés encore présents, sinon le dernier bloc terminé.
- Copies : les textes non vides sont joints par un saut de ligne. La sélection primaire
  reçoit le texte de tous les blocs.
- Repli : si un bloc de la sélection est déplié, tous se replient, sinon tous se déplient,
  comme `toggle_fold_all` (`src/timeline/mod.rs:403`).
- Menu contextuel : un clic droit sur un bloc de la sélection agit sur toute la sélection,
  ailleurs sur le seul bloc visé. `Command::BlockCopy` et `BlockFold`
  (`src/renderer/chrome/context_menu.rs:22`) portent `BlockTarget::Selection` ou
  `BlockTarget::One(BlockId)`, ce qui laisse `BlockState` et `MenuContext` `Copy`.

## Contenu exporté (`src/timeline/export/`)

Module pur. `Document::capture` copie les blocs à l'ouverture de la fenêtre : une sortie
qui continue ou un bloc purgé ne change pas l'export en cours.

```rust
pub struct Document { pub blocks: Vec<ExportBlock> }

pub struct ExportBlock {
    pub command: Option<String>,
    pub status: Status,
    pub duration: Option<Duration>,
    pub lines: Vec<Vec<Span>>, // text, fg and bg as `Color`, flags
}
```

- Seuls les blocs `Success`, `Failure` et `Unknown` sont exportés. Le bloc courant et les
  blocs `Cancelled` et `Empty` sont ignorés. S'il ne reste rien, l'action est désactivée.
- `command` vient de `Block::command`. Le repli de `block_actions::text` sur la dernière
  ligne de l'en-tête (`src/timeline/block_actions.rs:104`) n'est pas repris : cette ligne
  contient le prompt, que l'export exclut. Sans commande transmise, seule la sortie est
  exportée.
- Les lignes coupées par la largeur (`WRAPLINE`) sont recollées et les espaces de fin
  retirés. L'indentation commune est gardée, pour conserver l'alignement.
- Un statut inconnu et une durée absente sont omis. Les libellés passent par `Msg`, dans
  la langue de l'interface.

| Format | Fichier | Rendu |
|---|---|---|
| Markdown | `markdown.rs` | Un bloc de code `console` par commande, puis statut et durée. La clôture dépasse la plus longue suite d'accents graves du contenu |
| HTML | `html.rs` | Un `<pre>` par bloc, styles en ligne (les clients mail retirent les feuilles de style), couleurs de `Palette::cell_colors` (`src/theme/palette.rs:181`), texte échappé |
| ANSI | `ansi.rs` | Séquences SGR depuis les `Color` d'origine : une couleur nommée ou indexée reste relative au thème du lecteur |
| PNG | `src/renderer/export.rs` | Voir ci-dessous |

Les images affichées dans une sortie n'apparaissent que dans le PNG.

## Image PNG (`src/renderer/export.rs`)

- Un constructeur dédié de `Frame` assemble, pour chaque bloc, une ligne `$ commande`, les
  lignes de la sortie (`RowStyle::row`, `src/renderer/frame.rs:516`), une ligne de statut
  et une carte. Pas de curseur, de sélection, de repli ni de défilement interne. La
  largeur est celle du pane ; `Timeline::reflow` remet d'abord les blocs à cette largeur.
- `attach_images` (`src/renderer/frame.rs:388`) y ajoute les images de la sortie. Ce
  `Frame` est donc capturé avec le `Document`, à l'ouverture.
- Le dessin reprend le principe de `Headless`, sur le `Gpu` de la fenêtre : `Layers`
  dédiés en `Rgba8UnormSrgb`, police et échelle de la fenêtre, fond opaque, sans lignes de
  balayage. Les pixels lus par `OffscreenTarget` (`src/renderer/offscreen.rs:12`) passent
  à `encode_png` (`src/platform/clipboard/mod.rs:60`).
- **Limite** : `max_texture_dimension_2d` du périphérique, 8192 pixels avec les limites
  demandées aujourd'hui (`src/renderer/mod.rs:488`), soit environ 400 lignes de 20 pixels.
  Au-delà, en hauteur ou en largeur, l'aperçu est remplacé par un message et les boutons
  sont désactivés. La taille est vérifiée avant toute allocation.

Alternatives écartées : un rendu par tuiles (l'overview prévoit un refus) ; les `Layers` de
la fenêtre (liés au format de sa surface, qui varie selon la plateforme).

## Fenêtre d'export

- **Base egui partagée** : `renderer::egui_layer::EguiLayer`, extrait de `SettingsTab` par
  [#399](https://github.com/marmotz/graphene-term/issues/399), tâche de
  l'[aide dans l'application](../in-app-help/technical.md#1-une-couche-egui-partagée-par-fenêtre).
  La fenêtre d'export l'utilise telle quelle, avec les aides de texte `UiText` rendues
  communes.
- **Contenu** : `src/app/export/` (`mod.rs` pour l'état et les effets, `view.rs` pour le
  dessin). De haut en bas : choix du format, aperçu défilant, puis Copier et Enregistrer.
- **Aperçu** : texte brut pour Markdown et ANSI (couleurs appliquées, séquences masquées
  pour ANSI), texte en couleurs pour HTML, texture pour PNG. Seules les lignes visibles
  sont mises en page. Le PNG n'est dessiné qu'à sa première sélection.
- **Ouverture** : `Overlay::Export` (`src/app/mod.rs:135`). Elle reçoit clavier, souris et
  molette avant le terminal ; `Échap` la ferme. `draw` la peint par `render_with`, comme
  les réglages (`src/app/redraw.rs:353`). Les deux ne s'affichent jamais
  ensemble. Le panneau de l'assistant, lui, peut être ouvert : la fenêtre d'export se peint
  après lui et prend les événements avant lui.
- **Accès** : `Action::ExportBlock` (`export_block`), `Ctrl+Shift+Alt+S` (`Ctrl+Shift+S` insère désormais un snippet), dans `DEFAULTS`
  (`src/input/keybindings.rs:97`). Elle figure aussi dans la palette et dans le menu
  contextuel d'un bloc terminé.
- **Dernier format** : `export.json` dans le dossier d'état, sur le modèle de
  `src/state/window_state.rs`, écrit après une copie ou un enregistrement réussi.

Alternative écartée : un dessin maison comme la palette de commandes, qui demanderait
d'écrire le défilement et l'aperçu.

## Copier et enregistrer

- **Copier** : `set_text` pour Markdown et ANSI ; `set_html` avec le texte brut en
  remplacement pour HTML ; les fonctions d'image existantes pour PNG. Une réussite ferme la
  fenêtre, un échec s'affiche dedans.
- **Enregistrer** : `rfd` 0.18 (MIT, Rust 1.92), fonctions par défaut.
  `AsyncFileDialog::save_file` est créé sur le thread principal, exigence de macOS, avec la
  fenêtre pour parent, puis attendu dans un thread. Le chemin revient par un nouveau
  `UserEvent` (`src/terminal/mod.rs:46`), ignoré si la fenêtre d'export est fermée.
- Nom proposé : `graphene-export.<md|html|ansi|png>`, sans la commande, qui peut contenir un
  secret.
- Écriture par `write_atomic` (`src/platform/atomic_file.rs:13`), étendu aux octets.
- Sous Linux, `rfd` passe par le portail XDG, puis par `zenity`. Sans l'un ni l'autre, il
  rend `None`, comme une annulation, et journalise l'erreur. Les pages d'installation
  mentionnent ce besoin.

Alternatives écartées : le portail et `NSSavePanel` appelés directement (deux
implémentations à maintenir) ; un champ de chemin dans la fenêtre.

## Tests

- Signaux : `end` précédé ou non de `duration`, durée invalide ; scripts zsh, bash et fish.
- Durée : en direct, relue avec et sans valeur du shell, commande à cheval sur une reprise.
- `BlockSelection` : clic, `Maj`, `Ctrl`, blocs purgés, navigation.
- Formats : échappement HTML, clôture Markdown, SGR, lignes recollées, commande absente,
  plusieurs blocs.
- PNG : taille limite sans GPU ; rendu avec `Headless` quand un GPU existe.
- Fenêtre : mise en page vérifiée sur les formes dessinées, comme les réglages.

## Documentation

- `command-blocks.md`, `keybindings.md`, `selection-and-clipboard.md`, `tabs-and-panes.md`
  et `installation.md`, en anglais et en français.
- `README.md` et `README.fr.md` : fonctionnalités, et comparatif après vérification des
  autres terminaux.
- `docs/dev/architecture.md` (modules, signal `duration`) et `docs/dev/decisions.md` (`rfd`,
  durée du shell).
- Raccourcis par défaut documentés et un changeset `feature`.

## Découpage en tâches d'implémentation

- [#353](https://github.com/marmotz/graphene-term/issues/353) : Durée de chaque commande
- [#354](https://github.com/marmotz/graphene-term/issues/354) : Sélection de plusieurs blocs
- [#355](https://github.com/marmotz/graphene-term/issues/355) : Contenu exporté en Markdown, HTML et ANSI
- [#356](https://github.com/marmotz/graphene-term/issues/356) : Image PNG
- [#357](https://github.com/marmotz/graphene-term/issues/357) : Fenêtre d'export et copie
- [#358](https://github.com/marmotz/graphene-term/issues/358) : Enregistrement dans un fichier

La fenêtre d'export dépend aussi de [#399](https://github.com/marmotz/graphene-term/issues/399) (`EguiLayer` partagé), tâche de l'aide dans l'application.
