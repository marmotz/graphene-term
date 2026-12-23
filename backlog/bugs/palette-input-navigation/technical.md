# Conception technique : édition du texte dans les champs d'une ligne

Voir [overview.md](overview.md).

## État actuel

Trois éditeurs d'une ligne, aux comportements différents :

| Champ | Type | Manque |
| ----- | ---- | ------ |
| Palette, boîte de nommage | `TextField` (`src/renderer/chrome/text_field.rs:8`) | pas de curseur : ajout et `Backspace` à la fin seulement |
| Barre de recherche | `SearchField` (`src/renderer/chrome/search_field.rs:12`) | sélection du texte entier seulement, ni déplacement par mot, ni copier-couper |
| Valeurs d'un snippet | `ValueField` (`src/snippets/fill.rs:24`) | idem, et pas de `Ctrl+A` ni de collage |

Les touches arrivent dans `Session::key_press` (`src/app/keyboard.rs:163`). Un overlay
ouvert les reçoit seul, sans les modificateurs (palette et boîte de nommage) ou avec
`Shift` seulement (snippet). La barre de recherche passe par `search_key`
(`src/app/keyboard.rs:453`) et `bar_key` (`src/search/pane_search.rs:37`), qui ne traite
que le collage.

## Éditeur commun

Nouveau module `src/input/line_edit.rs` (pur), `LineEdit`, qui remplace `TextField`,
`SearchField` et `ValueField`. Il va dans `input/` et non dans `renderer/chrome/` parce
que `snippets/fill.rs` s'en sert aussi.

- État : `text`, `caret` et `anchor: Option<usize>` (décalages en octets sur des limites
  de caractères). La sélection est l'intervalle entre `anchor` et `caret`. Elle remplace
  le booléen `selected`.
- `key(key, text, modifiers) -> bool` (texte modifié) :
  - `←`/`→`, `Home`/`End`, `PageUp`/`PageDown` (comme `Home`/`End`), avec `Ctrl` pour
    le mot, avec `Shift` pour étendre la sélection. Sans `Shift`, `←`/`→` sur une
    sélection placent le curseur à son début ou à sa fin ;
  - `Backspace`, `Delete`, `Ctrl+Backspace`, `Ctrl+Delete` ;
  - `Ctrl+A` sélectionne tout ; les autres combinaisons avec `Ctrl` n'insèrent rien.
- `insert(typed)` : remplace la sélection, met les retours à la ligne en espaces et
  retire les autres caractères de contrôle (règle actuelle de `SearchField::insert`).
- `selected_text()`, `cut() -> Option<String>`, `click(offset)`, `with_selected(text)`.
- Les mots sont séparés par les espaces (`word_start` actuel, plus son symétrique).

Alternatives écartées : un widget egui dans ces overlays (ils sont dessinés par
`renderer/chrome`, le changement serait une réécriture du rendu) ; compléter les trois
éditeurs séparément (trois fois le même code et des comportements qui divergent).

## Copier, couper, coller

Une fonction pure dans `line_edit.rs` classe la touche en `Copy`, `Cut`, `Paste` ou
`Edit`, à partir de l'action liée (`Action::Copy`, `Action::Paste`) et de `Ctrl+C`,
`Ctrl+X`, `Ctrl+V`. Les lettres sont comparées comme pour les raccourcis (caractère
tapé, sinon touche physique). L'application exécute, avec `Session::set_clipboard`
(`src/app/copy_paste.rs:69`) et `clipboard::text_or_log`.

- Palette, boîte de nommage, snippet : `key_press` résout le raccourci avant d'appeler
  l'overlay.
- Recherche : `BarKey` gagne `Copy` et `Cut`. Sans sélection dans le champ, le raccourci
  de copie garde son effet actuel (copie de la sélection du terminal). Une autre action
  liée à `Ctrl+C`, `Ctrl+X` ou `Ctrl+V` par l'utilisateur reste prioritaire.
- Sans sélection, `Ctrl+C` et `Ctrl+X` ne changent pas le presse-papiers.

## Dispositions et affichage

`Ctrl+←` et les autres exigent les modificateurs : `CommandPalette::key`,
`NameBox::key` et `SnippetFill::key` les reçoivent (`SnippetFill` les reçoit à la place
de `shift`). Dans la palette, `↑`, `↓`, `Enter`, `Escape` et `F1` gardent leur rôle.

- **Palette** (`command_palette.rs:962`) : le curseur est placé à `caret`, plus à la fin
  du texte. La composition de la méthode de saisie s'insère au curseur et non à la fin.
  Ajout d'un rectangle de sélection, dessiné dans `scene.rs` (`palette`).
- **Boîte de nommage** (`name_box.rs:164`) : même chose.
- **Défilement horizontal** : la palette et la boîte de nommage ne font que tronquer. Le
  calcul de `search_bar.rs:236` (retirer des caractères au début tant que le curseur
  dépasse) devient une fonction partagée par les trois champs.
- **Snippet** (`snippet_popup.rs:281`, `:429`) : la sélection ne couvre plus la valeur
  entière mais les seules cellules sélectionnées de chaque occurrence active.

## Clic

Le clic place le curseur et annule la sélection. Pas de glisser ni de double-clic.

- Fonction partagée `offset_at(texte affiché, x, mesure) -> décalage` : la limite de
  caractère la plus proche de `x`, à laquelle s'ajoute le début affiché après
  défilement.
- Palette : `PaletteHit` gagne `Field`. Boîte de nommage : un clic dans `input` place le
  curseur. Ces deux cas passent par `overlay_press`.
- Recherche : `SearchBarHit::Field` (`src/app/pointer.rs:392`) place le curseur en plus
  de donner le clavier au champ.
- Snippet : `PopupHit::Value` porte aussi le décalage de la cellule cliquée. Un clic sur
  une autre valeur la rend active et y place le curseur.

## Hors périmètre

La boîte de nommage ne reçoit pas le texte de la méthode de saisie
(`src/app/keyboard.rs:423`). Ce défaut est distinct et n'est pas corrigé ici.

## Tests et documentation

- `line_edit.rs` : déplacements, sélection, mots, UTF-8, insertion sur sélection,
  couper, classement copier-coller ; les tests des trois anciens éditeurs y sont repris.
- Dispositions : position du curseur, sélection, défilement, `offset_at`.
- `pane_search::bar_key` : `Copy` et `Cut` avec et sans sélection.
- Guide utilisateur (cinq langues) : `command-blocks.md` (champ de recherche),
  `keybindings.md`, `snippets.md`, `tabs-and-panes.md`.
- `docs/dev/architecture.md` : section **Modules**.
- Changeset de type `fix`.

## Découpage en tâches d'implémentation

1. [#509](https://github.com/marmotz/graphene-term/issues/509) : Éditeur commun, palette et boîte de nommage
2. [#510](https://github.com/marmotz/graphene-term/issues/510) : Barre de recherche
3. [#511](https://github.com/marmotz/graphene-term/issues/511) : Valeurs d'un snippet
4. [#512](https://github.com/marmotz/graphene-term/issues/512) : Curseur au clic
