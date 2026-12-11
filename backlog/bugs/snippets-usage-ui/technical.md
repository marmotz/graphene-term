# Conception technique : popup des snippets

Voir les décisions dans [overview.md](overview.md).

## Existant

- `Session::insert_snippet` (`src/app/overlays.rs:535`) : colle un snippet sans paramètre
  (`Snippet::insertion`, `src/snippets/mod.rs`), sinon ouvre
  `Overlay::SnippetForm` (`src/app/mod.rs:157`).
- `src/renderer/chrome/snippet_form.rs` : un `TextField` par paramètre, disposition,
  hit-test. Dessin dans `src/renderer/chrome/scene.rs:410`.
- Clavier et IME : `src/app/keyboard.rs:178`, `:265`, `:318`, `:371`. Souris :
  `src/app/overlays.rs:596`.
- `TextField` (`src/renderer/chrome/text_field.rs`) n'a pas de position de curseur : le
  caret est toujours après le texte, les flèches ne font qu'enlever la sélection.
- `template::segments` (`src/snippets/template.rs`) découpe déjà une commande en texte et
  paramètres, mais est privée.

## Alternatives écartées

- Écrire la commande dans la ligne du shell et la réécrire à chaque frappe : fragile
  (autosuggestions, bindings, trois shells).
- La dessiner dans la grille du terminal au curseur : gestion du retour à la ligne et du
  bas de pane, et deux affichages à maintenir (il en faut un hors prompt).
- Retenu : un popup unique. Aucune détection du prompt, la diffusion est déjà couverte par
  `Session::paste_text` (`src/app/copy_paste.rs:27`).

## Modèle de saisie (pur)

Nouveau `src/snippets/fill.rs`.

- `template::segments` et `Segment` deviennent `pub(super)`.
- `SnippetFill { nom, description, segments, params, values, active }`.
- `ValueField { text, caret, selected }`, propre à ce module. `TextField` n'est pas
  étendu : la palette et le renommage dessinent le caret en fin de texte et n'ont pas à
  changer.
- Touches :
  - Sélection active : `Gauche` / `Home` placent le caret au début, `Droite` / `End` à la
    fin ; taper, `Backspace` ou `Delete` remplacent la valeur.
  - Sinon : édition au caret, par caractère.
  - `Tab` / `Shift+Tab` : suivant / précédent, bornés. La valeur d'arrivée est
    entièrement sélectionnée, même déjà modifiée.
  - `Entrée` : si un paramètre sans défaut est vide, il devient actif ; sinon
    `Insert(commande remplie)`.
  - `Échap` : `Cancel`.
  - `Haut` / `Bas` et les autres raccourcis : ignorés.
- `pieces()` : suite de morceaux `Text` / `Value { param, text, placeholder }`, une entrée
  par occurrence, utilisée par la disposition. Une valeur vide d'un paramètre obligatoire
  donne le placeholder `{{nom}}`, absent de `filled()`.

## Popup

`src/renderer/chrome/snippet_popup.rs` remplace `snippet_form.rs` (supprimé, avec ses
tests). `Overlay::SnippetForm` devient `Overlay::SnippetPopup(SnippetFill)`.

Disposition, de haut en bas :

1. Nom du snippet, description en petit.
2. La commande en `UiFont::Mono`, sur le fond `Palette::background` avec le texte
   `Palette::foreground`. Retour à la ligne par colonnes (caractères larges : deux), les
   `\n` gardés, défilement vertical pour garder la valeur active visible.
3. Nom du paramètre actif, position `2/3`, aide.
4. Rappel des touches, en petit et atténué.

Largeur : plus que la palette (`MAX_WIDTH`), bornée par la fenêtre moins `MARGIN`.

Variables, sans nouvelle clé de thème :

| État | Rendu |
|---|---|
| Valeur inactive | texte `ui.palette_match` sur une pastille `ui.palette_selection_background` |
| Valeur active (toutes ses occurrences) | pastille et bordure `ui.palette_match` |
| Sélection | fond de sélection du terminal |
| Placeholder | `ui.tab_inactive_text` |

Le caret est sur la première occurrence. Le contraste est à vérifier sur les thèmes
intégrés.

Souris : `Value(param)` active et sélectionne ; reste de la boîte : rien ; dehors :
`Cancel`. IME : `ImeTarget::Form` conservé, zone candidate au caret, composition affichée
après le caret.

## Effets

- **Effet fenêtre** (`Layers::draw` et `prepare_window`, `src/renderer/mod.rs:255-480`) :
  aujourd'hui les portées `terminal` et `interface` s'appliquent avant l'overlay. Quand le
  popup est ouvert, l'effet s'applique après l'overlay (comme `window`) et le rectangle du
  popup est ajouté en dernier aux zones. Les autres dialogues ne changent pas.
  Conséquence : un effet à déformation (CRT) traite le popup comme un écran à part ;
  vérifier que le décalage reste compatible avec le clic.
- **Effet de curseur** : quand le popup est ouvert, l'`EffectCursor`
  (`src/app/effects.rs:18`, construit en `src/app/redraw.rs:135`) vient du popup : `zone`
  = boîte, `rect` = caret, `block` = `None`. La passe de l'effet est alors enregistrée
  après l'overlay, et non après les panes. Pour les effets qui dessinent le curseur
  (`draws_cursor`), le popup ne dessine pas son caret. Le clignotement et
  `reduced_motion` suivent le terminal.
- Les shaders utilisateur réagissent aux frappes via `Effects::typed`
  (`src/app/refresh.rs`) : vérifier qu'une frappe dans le popup l'appelle.
- La liste des effets intégrés est en cours de modification (retrait de `laser` et
  `lightning`) : relire `src/app/effects.rs` et `src/renderer/` avant d'implémenter.

## Entrée de palette

- `Action::Snippets` est hors de `Action::ALL` : `command_palette::entries`
  (`src/renderer/chrome/command_palette.rs:264`) ajoute son entrée après les actions,
  avant les snippets.
- Son libellé (`src/input/mod.rs:254`) devient `Msg::InsertSnippet` (« Insérer un
  snippet »), dans toutes les langues de l'application, donc aussi dans l'aide des
  raccourcis et les réglages. `Msg::Snippets` reste pour ses autres usages.
- `run_action` ouvre déjà `open_snippets`.

## Tests

- `fill.rs` : touches, bornes de `Tab`, `Entrée` avec obligatoire vide, caret, noms
  répétés, placeholder absent du résultat.
- `snippet_popup.rs` : disposition, retour à la ligne, défilement, hit-test.
- `scene.rs` : formes dessinées, variables distinctes du texte.
- `renderer/mod.rs` : effets appliqués au popup, autres dialogues inchangés.
- `command_palette.rs` : entrée présente dans la palette complète.

## Documentation

- `docs/{en,fr,es,de,it}/` : `snippets.md` (remplace « Filling the parameters »),
  `tabs-and-panes.md` (palette), `effects.md` et `configuration.md` (`window_scope` et le
  popup), `keybindings.md` si le libellé y figure.
- `docs/dev/architecture.md` (palette, modules), `README.md` / `README.fr.md` s'ils
  décrivent le formulaire, un changeset.

## Découpage en tâches d'implémentation

1. [#486](https://github.com/marmotz/graphene-term/issues/486) : Entrée « Insérer un snippet » dans la palette
2. [#487](https://github.com/marmotz/graphene-term/issues/487) : Modèle de saisie (pur)
3. [#488](https://github.com/marmotz/graphene-term/issues/488) : Popup à la place du formulaire (dépend de #487)
4. [#489](https://github.com/marmotz/graphene-term/issues/489) : Effets visuels sur le popup (dépend de #488)
