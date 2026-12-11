# Conception technique : `Ctrl+A` sélectionne la seule commande

## Cause

`select_all` (`src/input/input_editor.rs:111-120`) ancre la sélection au début de
l'invite (`Timeline::prompt_start`, `src/timeline/mod.rs:158`), puis `command_bytes`
(`src/input/input_editor.rs:48`) n'envoie que `BufferEnd`. Graphene ne connaît pas le
début de la saisie ; le shell, lui, le connaît.

## Solution retenue : `BufferStart`, ancrage, puis `BufferEnd`

`Ctrl+A` enchaîne les deux mouvements qui existent déjà (`SEQUENCES`,
`src/input/input_editor.rs:227`) :

1. Écrire `BufferStart` et mémoriser le curseur (`PendingExtend::at`).
2. Dès que le curseur a bougé, ou après **100 ms** sans mouvement (il était déjà au
   début : le shell n'écrit alors rien), ancrer la sélection au curseur.
3. Écrire `BufferEnd` et laisser `finish_extend` (`src/terminal/pane.rs:405`) étendre la
   sélection jusqu'au curseur, comme pour une extension ordinaire.

Les scripts zsh, bash et fish lient déjà les deux séquences.

### Changements

- `input_editor.rs` : `select_all` est supprimé ; `command_bytes(SelectAll)` donne
  `BufferStart`. L'état en attente distingue « attend le début » (avec échéance) de
  « attend la fin de l'extension ».
- `pane.rs` : `run_editor_command` / `start_extend` (`:344-400`) lancent la première
  étape sans sélection visible ; `finish_extend` passe à la seconde.
- Échéance : nouveau `session.select_all_tick(now)` dans la chaîne `earliest` de
  `about_to_wait` (`src/app/application.rs:870`).
- Annulation : toute frappe, clic ou `clear_selection` (`pane.rs:814`) pendant
  l'attente abandonne la seconde étape.

## Continuation des lignes

- **zsh et bash, invite `>`** : les lignes déjà validées ne sont plus dans le tampon.
  `Ctrl+A` sélectionne la ligne en cours, sans le `>` (décision produit). Rien à coder.
- **Commande multiligne (`Shift+Enter`), zsh et bash** : les lignes suivantes commencent
  en colonne 0, sans invite. Rien à coder.
- **fish** : les lignes suivantes sont indentées de la largeur de l'invite. Ces blancs
  sont de l'affichage, mais `clean_copied_text` (`src/search/selection.rs:210`) les
  garde, la première ligne n'ayant aucune indentation. Le script fish signale
  `prompt;indented` ; la copie d'une sélection dans la saisie retire alors, sur chaque
  ligne après un saut de ligne réel, au plus autant de blancs que la colonne de début de
  la saisie. L'indentation de bloc ajoutée par fish (4 espaces par niveau) reste.
  Le texte envoyé à la sélection primaire suit la même règle.

Remplacer la sélection en tapant n'est pas affecté : les retours arrière en trop sont
absorbés au début du tampon (`replacement_bytes`, `input_editor.rs:407`).

## Alternatives écartées

- **Marque de fin d'invite (OSC 133;B)** : impose d'envelopper l'invite, alors que les
  scripts ne la lisent ni ne la modifient ; les thèmes la reconstruisent.
- **Le shell renvoie la longueur et la position du curseur** : sans délai, mais ajoute
  un signal par shell, et `bind -x` de bash efface puis redessine la ligne autour de la
  fonction (à vérifier), ce qui rend la lecture de la grille incertaine.
- **Écrire les deux séquences d'un coup** : le shell peut ne redessiner qu'à la fin, le
  début n'apparaît alors jamais à l'écran.

## Conséquences

- Délai de 100 ms uniquement quand le curseur est déjà au début de la commande.
- Une invite droite n'est pas concernée : la sélection s'arrête au curseur.
- bash 3.2 (macOS) reste sans éditeur de saisie.

## Tests

- `input_editor.rs` : adapter `command_bytes` et remplacer les tests
  `select_all_is_anchored_at_the_prompt_start` et
  `select_all_with_the_cursor_at_the_end_is_complete_at_once`.
- Séquence complète : curseur à la fin, au milieu, au début (échéance), commande vide,
  frappe pendant l'attente.
- Shells réels (`check_editor`, `src/timeline/shell_integration.rs`) : zsh, bash, fish,
  sur une et plusieurs lignes ; texte copié égal à la commande.

## Documentation

- `docs/{en,fr,es,de,it}/input-editor.md` : retirer la limite « `Ctrl+A` sélectionne
  aussi le texte de l'invite » ; ajouter la limite de l'invite `>`.
- `docs/dev/decisions.md` : consigner la sélection en deux temps.
- Changeset de type `fix`.

## Découpage en tâches d'implémentation

- [#491](https://github.com/marmotz/graphene-term/issues/491) : sélectionner la seule commande avec `Ctrl+A`.
- [#492](https://github.com/marmotz/graphene-term/issues/492) : retirer l'indentation de fish du texte copié (dépend de #491).
