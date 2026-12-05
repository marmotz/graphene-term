# Raccourcis regroupés par catégorie : conception technique

Voir [overview.md](overview.md) pour les décisions produit.

## 1. État actuel

- La section **Raccourcis** est dessinée par `View::shortcuts`
  ([src/settings/view/shortcuts.rs:171](../../../src/settings/view/shortcuts.rs)) : la
  barre de filtre (`filter_bar`, ligne 117), puis une ligne par action, en une seule liste.
- Les lignes viennent de `SettingsModel::shortcut_rows`
  ([src/settings/model.rs:938](../../../src/settings/model.rs)) : `Action::ALL`, puis
  `CommandPalette`, `GoToTab(1..=9)`, puis les actions du fichier `keybindings.toml` qui
  manquent encore.
- Le filtre est un `ShortcutFilter` (`None`, `Text`, `Shortcut`)
  ([src/settings/view/mod.rs:161](../../../src/settings/view/mod.rs)), appliqué par
  `filtered` ([shortcuts.rs:22](../../../src/settings/view/shortcuts.rs)). `set_filter`
  (mod.rs:274) annule la capture et le conflit en cours ; `select_section` (mod.rs:260)
  remet le filtre à zéro.
- Un raccourci n'a qu'une action : `Keybindings` garde une `HashMap<Shortcut, Action>`
  ([src/input/keybindings.rs:341](../../../src/input/keybindings.rs)). Le seul conflit est
  `View::conflict`, temporaire, pendant une capture.
- Aucune vue de Graphene n'utilise de groupe repliable aujourd'hui. Le précédent le plus
  proche est `ColorGroup` ([src/theme/mod.rs:284](../../../src/theme/mod.rs)) : une enum
  avec `ALL` et un message traduit `Msg::ThemeColorGroup`, titres du thème éditeur.

## 2. Classement des actions

### Enum `ActionGroup`

Dans `src/input/mod.rs`, à côté de `Action`, sur le modèle de `ColorGroup` :

```rust
pub enum ActionGroup { Tabs, Panes, Clipboard, Blocks, Scroll, Font, Application }

impl ActionGroup {
    pub const ALL: [ActionGroup; N] = [...]; // ordre d'affichage
}

impl Action {
    pub fn group(self) -> ActionGroup { match self { ... } }
}
```

- `Action::group` est un `match` **sans bras par défaut** : une action ajoutée par une
  autre feature ne compile pas tant qu'elle n'a pas de groupe. C'est ce qui garde le
  classement complet malgré les features à venir.
- Le module `input` porte le classement, et non `settings` : l'aide-mémoire de
  [`in-app-help`](../in-app-help/technical.md) (section 5, `help/shortcuts.rs`) le lit
  aussi. Un seul classement pour les deux vues.
- Nom traduit : `Msg::ActionGroup(ActionGroup)`, clés `action-group-<id>` dans les 8
  fichiers de `i18n/` (comme `color_group_key`,
  [src/i18n.rs:1611](../../../src/i18n.rs)), et le compteur `Msg::ActionGroupCount`
  (« Onglets (8) ») pour les règles de pluriel et d'espace de chaque langue.

### Liste des groupes

**Provisoire.** La liste est fixée au début de l'implémentation d'après les actions
présentes à ce moment-là, puis soumise à validation avant d'être codée (décision de
l'overview). Proposition d'après les 42 actions de `Action::ALL` actuel
([src/input/mod.rs:78](../../../src/input/mod.rs)) :

| Groupe        | Actions                                                                                   |
| ------------- | ----------------------------------------------------------------------------------------- |
| Onglets       | `NewTab`, `CloseTab`, `RenameTab`, `NextTab`, `PreviousTab`, `GoToTab(1..=9)`            |
| Panes         | `SplitRight`, `SplitDown`, `ClosePane`, `NextPane`, `PreviousPane`, `FocusPane(*)`, `ResizePane(*)`, `ToggleZoom`, `ToggleBroadcastAll`, `EqualisePanes`, `DetachPane` |
| Presse-papiers| `Copy`, `Paste`, `CopyCommand`, `CopyOutput`                                              |
| Blocs         | `PreviousBlock`, `NextBlock`, `ToggleFold`, `ToggleFoldAll`                               |
| Défilement et recherche | `OpenSearch`, `ScrollPageUp`, `ScrollPageDown`, `ScrollToTop`, `ScrollToBottom` |
| Police        | `FontSizeIncrease`, `FontSizeDecrease`, `FontSizeReset`, `FontSizeResetAll`               |
| Application   | `CommandPalette`, `OpenSettings`, `Quit`, `QuitQuickTerminal`                             |

Dans un groupe, les actions gardent l'ordre de `shortcut_rows`.

## 3. Modèle

`SettingsModel::shortcut_rows` est inchangé. Une fonction pure, dans
`src/settings/view/shortcuts.rs`, range ses lignes :

```rust
/// The rows of `rows` by group, in the order of `ActionGroup::ALL`; a group without
/// row is still listed.
pub(super) fn grouped(rows: Vec<(Action, Vec<Shortcut>)>)
    -> Vec<(ActionGroup, Vec<(Action, Vec<Shortcut>)>)>;
```

Le filtre s'applique avant le regroupement (`filtered`, inchangé) : un groupe filtré à
zéro ligne reste listé, ce qui donne l'en-tête « (0) » décidé dans l'overview. Le
compteur affiché est le nombre de lignes du groupe après filtre.

## 4. État de la vue

Nouveaux champs de `View` ([src/settings/view/mod.rs:46](../../../src/settings/view/mod.rs)) :

```rust
/// Groups of the shortcuts list shown unfolded.
unfolded: BTreeSet<ActionGroup>,
/// The groups unfolded before a filter was typed, given back when it is cleared.
unfolded_before_filter: Option<BTreeSet<ActionGroup>>,
```

| Événement                                   | Effet                                                                                       |
| ------------------------------------------- | ------------------------------------------------------------------------------------------- |
| `select_section` (ouverture de la section)  | `unfolded` vidé : tout replié                                                               |
| `set_filter` vers `Text` ou `Shortcut`      | sauvegarde de `unfolded` (la première fois), puis `unfolded` = groupes avec au moins un résultat |
| `set_filter` vers `None`                    | `unfolded` reprend la sauvegarde                                                            |
| clic sur un en-tête                         | bascule du groupe ; replier le groupe de l'action en capture (`Capture::Bind`) ou en conflit annule la capture et le conflit, comme `set_filter` |
| « Tout déplier » / « Tout replier »         | `unfolded` = tous les groupes non vides / vide ; mêmes annulations                          |

- **Alternative écartée** : `egui::CollapsingHeader`. Son état vit dans la mémoire egui,
  par id ; le piloter depuis le filtre et les deux boutons demande de forcer `open` à
  chaque frame. Un en-tête dessiné par la vue garde l'état dans `View`, testable sans egui,
  et reprend le style des lignes existantes (marge `ROW_MARGIN`, surlignage au survol).
- **Alternative écartée** : mémoriser l'état entre deux ouvertures. L'overview veut tout
  replié à l'ouverture ; `unfolded` n'est pas persisté.
- Après un filtre, les groupes restent repliables à la main ; le filtre suivant recalcule
  `unfolded`.

## 5. Dessin

Dans `View::shortcuts` :

- **Barre de filtre** : `filter_bar` ajoute, à droite du bouton « Chercher un raccourci »,
  deux boutons « Tout déplier » et « Tout replier » (`ui.show_button`, comme les boutons
  existants), poussés à droite par un `Layout::right_to_left`. Messages
  `Msg::UnfoldAll`, `Msg::FoldAll`.
- **En-tête de groupe** : une ligne pleine largeur, cliquable, avec une flèche (`▸` repliée,
  `▾` dépliée), le nom du groupe en `strong` et le compteur en texte faible, sur le modèle
  du titre de groupe du thème éditeur
  ([src/settings/view/theme_editor.rs:236](../../../src/settings/view/theme_editor.rs)).
  Un groupe à (0) n'est pas cliquable et s'affiche en faible.
- **Lignes** : le corps de la boucle actuelle
  ([shortcuts.rs:209-303](../../../src/settings/view/shortcuts.rs)) passe dans une
  fonction `action_row`, appelée pour chaque ligne d'un groupe déplié, avec un retrait
  sous l'en-tête. L'alternance des fonds (`index % 2`) repart à chaque groupe.
- **Largeurs** : `label_width` et `slot_width` restent calculés sur toutes les lignes,
  avant filtre et regroupement : les colonnes restent alignées d'un groupe à l'autre et ne
  sautent pas quand on déplie.
- **Liste vide** : quand le filtre ne garde aucune action, `NoActionMatches` /
  `NoActionForShortcut` s'affichent sous la barre de filtre, au-dessus des en-têtes à (0).

## 6. Conséquences vérifiées

- Les tests de dessin qui cherchent une ligne d'action
  (`the_add_button_follows_the_last_shortcut_of_its_row`,
  `an_action_without_shortcut_shows_only_the_add_button`,
  [src/settings/view/mod.rs:1871](../../../src/settings/view/mod.rs)) supposent la liste
  dépliée : ils déplient le groupe de l'action avant de dessiner.
- `shortcut_rows_show_the_defaults_with_the_file_applied`
  ([src/settings/model.rs:2188](../../../src/settings/model.rs)) ne change pas : le
  modèle garde son ordre.
- Une action venue uniquement du fichier `keybindings.toml` passe par `Action::from_id`,
  donc par une variante d'`Action` : elle a toujours un groupe.
- La palette de commandes n'est pas touchée : elle garde l'ordre de `Action::ALL`.
- Les messages ajoutés entrent dans la liste exhaustive des tests de `i18n`
  ([src/i18n.rs:2100](../../../src/i18n.rs)) et dans les 8 fichiers `i18n/*.ftl`.

## 7. Tests

- `input` : chaque action d'`Action::ALL` et `GoToTab(1..=9)` a un groupe ; aucun groupe
  d'`ActionGroup::ALL` n'est vide.
- `grouped` : ordre des groupes, ordre des actions dans un groupe, groupe à 0 ligne gardé.
- État : tout replié à l'ouverture ; un filtre déplie les groupes avec résultat ; effacer
  le filtre rend l'état d'avant ; replier le groupe d'une capture l'annule ; « Tout
  déplier » / « Tout replier ».
- Dessin (avec `section_texts`) : en-têtes et compteurs affichés, aucune ligne d'action
  quand tout est replié, « (0) » sous un filtre, boutons sur la ligne de la barre de filtre.

## 8. Documentation

- `docs/en/keybindings.md` et `docs/fr/keybindings.md`, section « Changing shortcuts » :
  les groupes, le dépliage par le filtre, les deux boutons.
- `docs/dev/architecture.md` : rien, aucun module ajouté (`ActionGroup` rejoint `input`).
- `README.md` / `README.fr.md` : pas de nouvelle fonction dans **Features**, la section
  des raccourcis existe déjà.
- Changeset `feature`.

## Découpage en tâches d'implémentation

1. [#414](https://github.com/marmotz/graphene-term/issues/414) feat(input): group the
   actions by category (§2 ; liste des groupes validée avant de coder).
2. [#415](https://github.com/marmotz/graphene-term/issues/415) feat(settings): fold the
   shortcuts list by group (§3 à §8), dépend de #414.
