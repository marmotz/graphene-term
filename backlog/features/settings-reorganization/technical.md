# Réorganisation des paramètres : conception technique

## État actuel

- 21 sections à plat : `SettingsSection` et `SettingsSection::ALL`
  (`src/i18n.rs:183`), qui fixe l'ordre de la barre latérale.
- La barre latérale est dessinée par `View::show` (`src/settings/view/mod.rs`), une
  ligne par section via `section_row`.
- Les champs d'une section viennent de `model::section_groups` et
  `model::section_fields` (`src/settings/model.rs:286`). Libellé : `Msg::Field`,
  aide : `Msg::FieldHint`.
- Profils, Layouts, Snippets et Triggers ont leur propre dessin (`section_body`) ;
  Thème, Liens, Hints, SSH et Clavier ajoutent des blocs sous les champs.
- La liste des raccourcis a son filtre : `ShortcutFilter` et `filtered`
  (`src/settings/view/shortcuts.rs`), avec `fold` (casse et accents ignorés).

## Groupes de la barre latérale

Nouvel enum `SidebarGroup` dans `src/i18n.rs` :

| Groupe | Sections, dans l'ordre |
|---|---|
| `Appearance` | Theme, Font, Cursor, Effects, Window, Tabs |
| `Terminal` | Scrollback, Selection, Links, Hints, Notifications |
| `Automation` | Keyboard, Snippets, Triggers, QuickTerminal |
| `Sessions` | Profiles, Layouts, Ssh |
| `Application` | Language, Updates, Help |

- `SidebarGroup::sections()` donne les sections ; `SettingsSection::ALL` suit le même
  ordre (un test vérifie que les groupes concaténés donnent `ALL`).
- La section par défaut (`#[default]`) passe de `Language` à `Theme`, la première de la
  liste.
- Titre de groupe : texte faible et petit, non cliquable, non repliable. Traduit via
  `Msg::SidebarGroup` dans toutes les langues ; `sidebar_width` en tient compte.
- `SECTION_KEYS` et les fichiers de configuration ne changent pas.

## Recherche

### Index

Nouveau module `src/settings/search.rs` (à ajouter à la section **Modules** de
`docs/dev/architecture.md`), sans dessin, donc testable seul.

`Query` (texte replié par `fold`) et `matches(model, lang, query)`, qui renvoie par
section les cibles trouvées. Sont comparés, dans la langue de l'interface :

| Source | Cible mise en évidence |
|---|---|
| Nom de section | la ligne de la barre latérale |
| Nom de groupe de la barre latérale | toutes ses sections |
| Libellé ou aide d'un champ visible (`model.visible`) | le champ |
| Clé TOML d'un champ (`path`, jointe par des points) | le champ |
| Titre de bloc (`SettingsGroup`) et textes fixes des blocs propres (hôtes SSH, règles d'ouverture, motifs, règles de profil, couleurs du thème, triggers intégrés) | le titre ou la ligne |
| Nom d'action, de groupe d'actions et de mode | la ligne ou le titre |
| Nom de profil, de layout, de snippet, de trigger de l'utilisateur | la ligne |

Les valeurs (commandes, contenus de snippets, expressions) ne sont pas cherchées.
L'anglais n'est pas cherché quand l'interface est dans une autre langue.

L'index est recalculé à chaque image, seulement quand la requête n'est pas vide : la
taille (une soixantaine de champs et les listes de l'utilisateur) ne justifie pas de
cache. Il lit uniquement ce que le modèle a déjà chargé (`profile_names`,
`layout_names`, `snippet_roots`, `triggers`).

### Barre latérale

- Champ de recherche au-dessus de la zone défilante, avec un bouton d'effacement.
- Requête non vide : les sections sans correspondance sont masquées, ainsi que les
  groupes vides.
- Si la section affichée n'a plus de correspondance, la première qui en a est
  sélectionnée par `select_section` (la couleur en cours de choix est écrite, via
  `edits.push_theme_op`).
- Aucun résultat : un message remplace la liste, la page ne change pas.
- La requête est un champ de `View` et de `ViewMemory` ; `select_section` ne la vide
  pas.

### Mise en évidence

- Fonction `highlight(text, query) -> LayoutJob` : fond coloré sur le texte trouvé
  (`fold` associe un caractère à un caractère, les positions se reportent donc
  directement). `Shown` / `Texts` (`src/renderer/egui_layer/text.rs`) acceptent ce
  résultat.
- Correspondance sans texte visible (clé TOML) : le libellé entier est surligné.
- À l'ouverture d'une section, la page défile jusqu'à la première correspondance
  (`Response::scroll_to_me`), une seule fois par section et par requête.
- Les réglages sans correspondance restent affichés et actifs.

### Clavier

À l'ouverture de la section avec une requête qui trouve des actions, la liste reçoit
`ShortcutFilter::Text(requête)` par `set_filter`, ce qui déplie les groupes concernés.
Une requête qui ne trouve que des champs de la section ne filtre pas la liste. Le
champ de filtre des raccourcis ne prend alors pas le focus.

Alternative écartée : surligner les actions sans filtrer la liste. Les groupes sont
repliés et longs, il faudrait tous les déplier pour voir les résultats.

Les modes sont dépliés quand une de leurs touches ou leur nom correspond.

### Focus et touches

- Le champ prend le focus à l'ouverture des paramètres. Le focus du filtre des
  raccourcis à la restauration (`View::restore`) est supprimé.
- Le raccourci de `Action::OpenSearch` (Ctrl+Shift+F par défaut) redonne le focus au
  champ : `SettingsTab::window_event` (`src/settings/mod.rs`) le traite, hors capture
  d'un raccourci.
- Échap, dans le champ non vide ou sans champ actif : vide la recherche avant de
  fermer l'onglet (ajout à `View::escape`, après les confirmations en attente).

## Alternative écartée

Liste de résultats séparée avec chemin « groupe > section » : écartée au niveau produit
(voir [overview.md](overview.md)).

## Conséquences

- Tests à adapter : ordre et dessin de la barre latérale (`src/settings/view/mod.rs`,
  module de tests), `ViewMemory`, labels de section (`src/i18n.rs`).
- Tests à ajouter : correspondances de chaque source du tableau, chaque
  `SettingsField` est trouvable par son libellé, masquage des sections et des groupes,
  sélection automatique, surlignage avec accents, Échap, raccourci de recherche.
- Documentation : page des paramètres dans les cinq langues, `README.md` et
  `README.fr.md`, `docs/dev/architecture.md`, changeset `feature`.
- Aucune nouvelle clé de configuration.

## Découpage en tâches d'implémentation

1. [#520](https://github.com/marmotz/graphene-term/issues/520) : Groupes de la barre latérale
2. [#521](https://github.com/marmotz/graphene-term/issues/521) : Recherche et masquage des sections
3. [#522](https://github.com/marmotz/graphene-term/issues/522) : Mise en évidence dans les pages
4. [#523](https://github.com/marmotz/graphene-term/issues/523) : Actions clavier et modes
5. [#524](https://github.com/marmotz/graphene-term/issues/524) : Blocs propres et noms de l'utilisateur
