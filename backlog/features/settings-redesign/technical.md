# Conception technique : amélioration des paramètres

Voir [overview.md](overview.md).

## Section Clavier unique

La variante `SettingsSection::KeyboardShortcuts`
([i18n.rs:180](../../../src/i18n.rs#L180)) est supprimée ; `ALL` passe de 16 à 15.
`Keyboard` reçoit tout.

- `SECTION_KEYS` ([model.rs:145](../../../src/settings/model.rs#L145)) : `keyboard` et
  `keybindings` pointent tous deux vers `Keyboard`.
- Verrouillage : `locked()` ([model.rs:767](../../../src/settings/model.rs#L767))
  choisit le fichier selon la section. Une section couvre désormais deux fichiers :
  - `locked(section)` ne concerne plus que `config.toml` ;
  - nouvelle `shortcuts_locked()` pour `keybindings.toml`.
- Chaque bloc de la page a donc son propre `add_enabled_ui` : une erreur dans un fichier
  ne désactive pas l'autre bloc. `file_problems`
  ([view/mod.rs:880](../../../src/settings/view/mod.rs#L880)) affiche les deux erreurs.
- `section_body` ([view/mod.rs:401](../../../src/settings/view/mod.rs#L401)) : plus de
  `return` anticipé ; le groupe du clavier est dessiné, puis `self.shortcuts(...)` sous
  un titre « Raccourcis clavier ».
- `select_section` ([view/mod.rs:309](../../../src/settings/view/mod.rs#L309)),
  `captured_key` ([shortcuts.rs:93](../../../src/settings/view/shortcuts.rs#L93)) et
  l'ouverture depuis l'aide
  ([help_panel.rs:297](../../../src/app/help_panel.rs#L297)) visent `Keyboard`. Le
  filtre garde le focus à l'entrée : il est visible sans défiler, le bloc au-dessus ne
  contenant qu'un réglage.
- `i18n/*.ftl` : la variante `[keyboard-shortcuts]` du libellé de section est retirée et
  devient le message du titre du second bloc.

Alternative écartée : garder les deux variantes en n'en listant qu'une. Elle laisserait
une section sans entrée dans la liste et des branches mortes.

## Icônes

Police [Phosphor](https://github.com/phosphor-icons/core) (MIT), graisse Regular,
réduite aux glyphes utiles et versionnée sous `assets/fonts/` avec sa licence. Pas de
dépendance Rust.

- `definitions` ([fonts.rs:70](../../../src/renderer/egui_layer/fonts.rs#L70)) installe
  une famille dédiée `ICONS`, comme `BOLD` et `ITALIC`.
- Une fonction `section_icon(section) -> char` exhaustive, dans la vue des paramètres :
  une section sans icône ne compile pas.
- Chaque ligne de la liste : icône dans une colonne de largeur fixe, puis le libellé,
  toute la ligne étant cliquable sur la largeur du panneau.

| Section | Icône Phosphor |
|---|---|
| Langue | `translate` |
| Police | `text-aa` |
| Fenêtre | `app-window` |
| Historique | `scroll` |
| Curseur | `cursor-text` |
| Effets | `sparkle` |
| Sélection | `selection` |
| Onglets | `tabs` |
| Thème | `palette` |
| Clavier | `keyboard` |
| Notifications | `bell` |
| Terminal rapide | `lightning` |
| Snippets | `code` |
| Mises à jour | `arrows-clockwise` |
| Aide | `question` |

Les noms et points de code sont à vérifier dans la version téléchargée.

Alternative écartée : dessin vectoriel avec le `Painter` egui (plus de code, rendu moins
homogène).

## Couleurs de fond

`Panel::left("settings_sections")`
([view/mod.rs:249](../../../src/settings/view/mod.rs#L249)) reçoit un `Frame` rempli de
`visuals.faint_bg_color`, soit `ui.tab_bar_background` du thème
([visuals.rs:43](../../../src/renderer/egui_layer/visuals.rs#L43)). La zone de réglage
garde `panel_fill`. Aucune nouvelle clé de thème.

La ligne sélectionnée utilise `selection.bg_fill`, le survol
`widgets.hovered.weak_bg_fill`. Le trait de séparation du panneau reste, pour les thèmes
dont les deux couleurs sont proches.

## Mise en page des réglages

### Groupes

Nouvelle `section_groups(section) -> &[(Option<Msg>, &[Field])]` dans
[model.rs](../../../src/settings/model.rs). `section_fields` reste ; un test vérifie que
les groupes mis bout à bout redonnent exactement ses champs.

| Section | Groupes |
|---|---|
| Fenêtre | Démarrage (mode, largeur, hauteur, restauration) ; Apparence (marge, opacité, progression) ; Effets (effet de fenêtre, zone) ; Fermeture (à la fermeture) |
| Notifications | Déclencheurs (programmes, commande terminée, seuil, cloche) ; Limites (rafale, par seconde) |
| Terminal rapide | Interrupteur au-dessus, hors groupe ; Affichage (bord, taille, écran, animation) ; Comportement (raccourci, masquage, démarrage auto) |
| Effets | un groupe, interrupteurs compris, sous les listes |
| Curseur | un groupe sans titre (forme, clignotement) ; Effets (effet du curseur) |
| Autres | un seul groupe, sans titre |

L'ordre d'affichage de Fenêtre et Terminal rapide suit les groupes.

### Dessin

- Un helper `group(ui, title, add)` : titre en gras au-dessus d'un `Frame` bordé
  (`widgets.noninteractive.bg_stroke`), sans remplissage pour que les contrôles restent
  contrastés, pleine largeur jusqu'à un maximum commun, marge `BOX_MARGIN`.
- La grille actuelle ([view/mod.rs:409](../../../src/settings/view/mod.rs#L409)) est
  dessinée par groupe. La colonne des libellés a la même largeur dans tous les groupes
  d'une section (`min_col_width` calculé sur le plus long libellé), pour que les
  contrôles restent alignés.
- Les explications sous chaque réglage existent déjà (`field_hint`) : elles restent,
  leurs textes trop longs sont raccourcis dans les cinq langues.
- Le bouton « Nouveautés » et le lien du guide des effets restent hors des cadres.
- L'éditeur de thème a déjà ses cadres : ils sont alignés sur `group`. La section
  Snippets n'est pas touchée (bug `snippets-settings-ui`).

## Interaction avec les autres items

`settings-position-memory` (issue 479, ouverte) modifie la même vue et teste
`section == KeyboardShortcuts`. Le corriger d'abord ; la fusion remplace alors la
condition par `Keyboard`.

## Tests

- Modèle : `section_of_key` pour les deux clés, verrouillages indépendants, cohérence
  groupes / champs.
- Vue (formes dessinées) : 15 lignes avec icône, fond de la liste différent de celui de
  la zone de réglage, bloc clavier au-dessus du filtre des raccourcis, contrôles alignés
  entre deux groupes.
- Polices : chaque icône a un glyphe dans la famille `ICONS`.

## Documentation

- `docs/{en,fr,es,de,it}/` : `keybindings.md` et `configuration.md` (nom de la section,
  verrouillage par fichier).
- `docs/dev/` : police d'icônes embarquée.
- Un changeset `change`.

## Découpage en tâches d'implémentation

1. [#480](https://github.com/marmotz/graphene-term/issues/480) : fusion des sections
   Clavier (après [#479](https://github.com/marmotz/graphene-term/issues/479)).
2. [#481](https://github.com/marmotz/graphene-term/issues/481) : icônes et fond de la
   liste des sections (après #480).
3. [#482](https://github.com/marmotz/graphene-term/issues/482) : réglages en groupes
   encadrés (après #480).
