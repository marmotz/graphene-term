# Aide dans l'application : conception technique

Retour à l'[overview](overview.md).

## Vue d'ensemble

| Bloc                     | Où                                                       | Dessiné par            |
|--------------------------|----------------------------------------------------------|------------------------|
| Panneau d'aide           | bord droit de chaque fenêtre (terminal rapide compris)    | egui, couche partagée  |
| Guide embarqué           | `docs/<lang>/*.md`, 5 langues, inclus dans le binaire     | `egui_commonmark`      |
| Aide des réglages        | ligne sous chaque champ + lien « En savoir plus »         | egui (onglet réglages) |
| Aide-mémoire             | page générée du panneau, depuis les raccourcis actifs     | egui                   |
| Palette                  | description sous la ligne sélectionnée, `F1` ouvre l'aide | chrome (rendu maison)  |
| Accueil                  | page `welcome.md` ouverte dans le panneau, une fois       | egui                   |
| Astuces                  | bulle en bas de fenêtre, une fois chacune                 | chrome (rendu maison)  |

## 1. Une couche egui partagée par fenêtre

### Constat

L'onglet réglages possède seul son contexte egui : `SettingsTab` garde un
`egui_winit::State` et un `egui_wgpu::Renderer`
([src/settings/mod.rs](../../../src/settings/mod.rs), champs `egui` et `renderer`), lance
une frame dans `prepare` ([src/settings/mod.rs:278](../../../src/settings/mod.rs)) sur un
seul rectangle (`input.screen_rect = content_in_points(content, scale)`) et la peint dans
`paint` ([src/settings/mod.rs:327](../../../src/settings/mod.rs)), appelé depuis
[src/app/redraw.rs:351](../../../src/app/redraw.rs). Le routage des événements
(`settings_route`, [src/app/settings_tab.rs:52](../../../src/app/settings_tab.rs)) suppose
une seule surface egui.

Le panneau d'aide doit pouvoir s'afficher **à côté** des réglages (décision actée).

### Alternatives

- **Deux contextes egui sur la même fenêtre** (un pour les réglages, un pour l'aide) :
  écarté. Chacun voudrait le clavier, la méthode de saisie et le presse-papiers ;
  `take_egui_input` consomme les événements d'un seul `State`.
- **Une couche egui par fenêtre, partagée** : retenu. Une seule frame egui dessine les
  réglages (zone de contenu) et le panneau (bord droit) ; egui gère le focus entre les
  deux.

### Conception

- Nouveau `renderer::egui_layer::EguiLayer` : extrait de `SettingsTab` le `State`, le
  `Renderer`, `repaint_at`, `Prepared`, la libération des textures et la peinture
  (`paint`). `prepare` reçoit le rectangle couvert (union réglages + panneau) et une
  closure `FnOnce(&mut Ui)`.
- `Session` ([src/app/mod.rs:179](../../../src/app/mod.rs)) possède un
  `Option<EguiLayer>`, créé à l'ouverture des réglages ou du panneau, détruit quand les
  deux sont fermés (pas de coût GPU quand rien n'est ouvert).
- `SettingsTab` garde son modèle et sa vue ; il ne dessine plus que dans le `Ui` qu'on lui
  donne. `settings_route` devient `egui_route` : un clic ou la molette va à egui s'il tombe
  dans la zone des réglages **ou** dans le panneau ; le clavier va à egui quand egui a le
  focus (`ctx.wants_keyboard_input()`), sinon au pane actif. Le panneau ouvert ne vole
  donc pas le clavier du terminal tant qu'on n'a pas cliqué dedans.
- Reprend l'ancienne tâche #348 de `ai-assistant` (fermée comme doublon) : les aides de
  texte `UiText` de `settings/view/text.rs` deviennent utilisables hors des réglages, et
  `EguiLayer` sert aussi à d'autres fenêtres (fenêtre d'export de `block-export-share`).
- Tests : le routage reste une fonction pure (comme
  [src/app/settings_tab.rs:52](../../../src/app/settings_tab.rs)), testée cas par cas ;
  les tests existants de `settings_route` sont adaptés.

## 2. Panneau d'aide à droite

### Place dans la fenêtre

`chrome_area` ([src/app/geometry.rs:47](../../../src/app/geometry.rs)) rend la fenêtre
sous la bannière ; `geometry` ([src/app/geometry.rs:162](../../../src/app/geometry.rs)) en
retire la barre d'onglets (`content_area`,
[src/workspace/mod.rs:54](../../../src/workspace/mod.rs)). Le panneau est retiré **avant**
la barre d'onglets : `chrome_area` rend la fenêtre sous la bannière moins la largeur du
panneau à droite. Conséquences vérifiées :

- les onglets (quelle que soit `tabs.position`, y compris `right`) et les panes se
  replacent à gauche du panneau ; la bannière garde toute la largeur ;
- l'ouverture, la fermeture et le redimensionnement du panneau passent par le même
  chemin qu'un redimensionnement de fenêtre : les PTY reçoivent leur nouvelle taille ;
- `settings_area` ([src/app/settings_tab.rs:128](../../../src/app/settings_tab.rs)) suit,
  puisqu'il dérive de la même zone.

### Largeur

- Bord gauche déplaçable à la souris (poignée de 4 px, curseur `ColResize`), comme le
  déplacement des séparateurs de panes.
- Largeur bornée : au moins 280 points, au plus 60 % de la fenêtre ; si la fenêtre est
  trop étroite pour garder 20 colonnes de terminal, le panneau se réduit à ce qui reste
  (le terminal rapide en bord haut ou bas est souvent bas, pas étroit : rien de spécial).
- Mémorisée dans le fichier d'état `help.json` (section 7), une valeur commune à toutes
  les fenêtres.

### Contenu

En-tête : boutons précédent/suivant (historique de navigation), menu des pages (titres
de l'index), champ de recherche, bouton ×. Corps : la page affichée, défilable.
`Escape` quand le panneau a le focus le ferme et rend le focus au pane.

### Module

Nouvelle partie `src/help/` (même rang que `settings`, ajoutée à la phrase « The other
modules each stand for a whole part » de
[docs/dev/architecture.md](../../../docs/dev/architecture.md), section **Modules**) :

- `help/mod.rs` : `HelpPanel` (page courante, historique, recherche, largeur) et
  `HelpTopic`, l'enum des sujets qu'on peut ouvrir (page + ancre) ;
- `help/guide.rs` : les pages embarquées et leur préparation (section 3) ;
- `help/shortcuts.rs` : la page générée de l'aide-mémoire (section 5) ;
- `help/tips.rs` : déclencheurs et état des astuces (section 8).

## 3. Guide embarqué et rendu

### Embarquement

`help/guide.rs` liste les pages avec `include_str!("../../docs/<lang>/<page>.md")`, comme
les fichiers Fluent ([src/i18n.rs:726](../../../src/i18n.rs)). Pas de build script : la
liste est écrite à la main, et un test vérifie qu'elle couvre exactement les fichiers de
chaque `docs/<lang>/`. Taille : environ 100 Ko de Markdown par langue, 500 Ko en tout.

La langue suit celle de l'interface (`Lang`) : `en-US` et `en-GB` donnent `docs/en`,
`fr` et `fr-CA` donnent `docs/fr`, puis `es`, `de`, `it`.

### Rendu Markdown : `egui_commonmark` 0.26

- Vérifié sur crates.io : `egui_commonmark` 0.26.0 dépend de `egui ^0.37.0` (la version
  du projet, [Cargo.toml](../../../Cargo.toml)) ; 0.27 demande egui 0.38. Il gère les
  tableaux (`Options::ENABLE_TABLES`), les attributs de titre
  (`ENABLE_HEADING_ATTRIBUTES`), le défilement vers un titre
  (`CommonMarkCache::scroll_to_heading`) et la recherche avec surlignage.
- Déclaré avec `default-features = false` : les features par défaut (`load-images`,
  `regex`) tireraient `egui_extras/image` ; le guide n'a aucune image.
- Alternative écartée : un rendu maison sur `pulldown-cmark` (plus de code pour les
  tableaux, listes, ancres, recherche).
- Conséquence : à chaque montée d'egui, monter `egui_commonmark` en même temps ; à
  noter dans [docs/dev/decisions.md](../../../docs/dev/decisions.md).

### Ancres

`scroll_to_heading` ne connaît que les ancres écrites `{#ancre}`. GitHub n'accepte pas
cette syntaxe (elle s'afficherait). Donc, au chargement d'une page, `guide.rs` parcourt
ses titres avec `pulldown-cmark` (qui ignore les blocs de code, où des lignes comme
`## Size in points` de [docs/en/configuration.md](../../../docs/en/configuration.md)
ressemblent à des titres) et ajoute à chacun ` {#slug}`, le slug calculé comme GitHub
(minuscules, ponctuation retirée, espaces en tirets, suffixe `-1`, `-2` pour les
doublons). Les fichiers du dépôt ne changent pas ; les ancres déjà utilisées dans la doc
(`configuration.md#font`) marchent dans l'app comme sur GitHub.

### Liens

Les liens sont rendus par `ui.hyperlink_to`, qui émet `OutputCommand::OpenUrl`. La
couche egui intercepte ces commandes dans `handle_platform_output` avant de les passer à
`egui_winit` :

- `page.md`, `page.md#ancre`, `#ancre` : navigation dans le panneau ;
- lien vers une autre langue (`../fr/README.md`) ou vers `../README.md` : ouvert en ligne
  sur GitHub (doc de la version de dev, pas de la version installée : accepté) ;
- `http(s)://` : navigateur, via `platform::opener::open`
  ([src/platform/opener.rs:9](../../../src/platform/opener.rs)).

### Recherche

Recherche plein texte sur les pages de la langue courante (texte brut, insensible à la
casse et aux accents) : la liste des résultats donne page et titre de section ; un clic
ouvre la page à ce titre et surligne la correspondance avec la recherche de
`egui_commonmark`.

### Lien vers la doc en ligne

Un lien en pied de panneau ouvre la page courante sur GitHub (`blob/develop/docs/...`).

### Traduction du guide

- Création de `docs/es/`, `docs/de/`, `docs/it/` : mêmes fichiers, même structure, en-tête
  « traduit par IA, non relu », comme les fichiers Fluent de ces langues.
- La ligne de langue en tête de chaque page (`[Français](../fr/README.md)`) devient la
  liste des 5 langues.
- Test de parité : chaque langue a les mêmes fichiers et, par fichier, la même suite de
  niveaux de titres et le même nombre de tableaux.
- [AGENTS.md](../../../AGENTS.md), section **Documentation** : la règle « English and
  French stay in sync » passe aux 5 langues.

## 4. Aide des réglages

### Texte court

- Nouveau message Fluent `settings-field-hint`, sélecteur sur le même `$field` que
  `settings-field` ([i18n/en-US.ftl:105](../../../i18n/en-US.ftl)), dans les 7 fichiers
  de `i18n/`. Une ligne : l'effet et la valeur par défaut (« Par défaut : 10 000 »). Les
  nombres passent par le formatage ICU déjà en place.
- `Msg::FieldHint(SettingsField)` dans [src/i18n.rs](../../../src/i18n.rs), à côté de
  `Msg::Field` ([src/i18n.rs:1102](../../../src/i18n.rs)).
- Dessin : dans `section_body`
  ([src/settings/view/mod.rs:290](../../../src/settings/view/mod.rs)), la colonne de
  droite de la grille (`ui.vertical`) ajoute sous le contrôle la ligne
  `.weak().small()` (le style de `QuickTerminalDisabled`,
  [src/settings/view/mod.rs:352](../../../src/settings/view/mod.rs)), puis le lien.
- Test : chaque `SettingsField::ALL` a un texte dans chaque langue (le test des clés
  Fluent existant couvre les fichiers ; on ajoute la couverture par champ). Test de
  disposition sur les formes dessinées : la ligne d'aide est sous son contrôle et au-dessus
  du champ suivant (comme
  `the_quick_terminal_switch_heads_its_section_above_its_hint`).

### Lien « En savoir plus »

- `HelpTopic::Setting(SettingsField)` : page `configuration.md`, ancre de la section de
  référence de la clé (`### [font]` donne `font`, identique dans les 5 langues). Un champ
  a sa propre ancre quand la doc en a une (thème, raccourcis).
- Test : pour chaque champ et chaque langue, la page existe et contient l'ancre (via le
  même calcul de slug qu'en section 3).
- Le clic ouvre le panneau, à côté de l'onglet réglages, sur la section.

## 5. Aide-mémoire des raccourcis

- Page générée (pas un fichier Markdown) du panneau : les actions rangées par groupe, avec
  le nom traduit et les raccourcis actifs, remappages de `keybindings.toml` compris
  (`Keybindings::label`), et un champ de filtre. Les raccourcis de l'éditeur d'invite et de
  la palette y figurent en groupes à part.
- Groupes partagés avec la section **Raccourcis** des réglages
  ([`shortcut-groups`](../shortcut-groups/overview.md)) : un seul classement des actions,
  défini une fois et lu par les deux vues. Si `shortcut-groups` n'est pas encore livrée,
  cette tâche définit ce classement (liste soumise à validation) ; sinon elle le reprend.
  Dans un groupe, les actions suivent l'ordre de `Action::ALL`
  ([src/input/mod.rs:78](../../../src/input/mod.rs)).
- Les groupes suivent les décisions de `shortcut-groups` : repliés à l'ouverture, en-tête
  avec le nombre de raccourcis, dépliés quand le filtre y trouve un résultat, commandes
  « tout déplier » et « tout replier ».
- Lecture seule ; un bouton « Modifier » ouvre l'onglet réglages sur la section
  `KeyboardShortcuts`.
- Entrée en tête du menu des pages, avant le guide.

### Actions et raccourcis

Deux actions nouvelles dans `Action`
([src/input/mod.rs:17](../../../src/input/mod.rs)), avec leur id, leur nom traduit et leur
entrée de palette :

| Action          | id               | Raccourci par défaut |
|-----------------|------------------|----------------------|
| `ToggleHelp`    | `toggle_help`    | `Ctrl+Shift+F1`      |
| `ShowShortcuts` | `show_shortcuts` | `Ctrl+Shift+?`       |

- **Pas `F1`** : un raccourci passe avant le programme
  ([src/input/mod.rs:266](../../../src/input/mod.rs), `is_shortcut` donne
  `Delivery::Shortcut`) ; `F1` lié par défaut serait retiré à htop ou Midnight Commander.
- `Ctrl+Shift+?` : clé logique `?`, donc `Shift+/` en QWERTY et `Shift+,` en AZERTY.
  Test dans [src/input/keybindings.rs](../../../src/input/keybindings.rs) que les deux
  dispositions donnent `ShowShortcuts`, et qu'aucun raccourci par défaut n'est en double
  (`DEFAULTS`, [src/input/keybindings.rs:97](../../../src/input/keybindings.rs)).
- `ToggleHelp` ouvre le panneau sur la dernière page vue (l'index la première fois) ou
  le ferme.
- Une action « Revoir l'accueil » (`show_welcome`, sans raccourci) est ajoutée pour la
  palette.

## 6. Palette de commandes

- `Entry` ([src/renderer/chrome/command_palette.rs:74](../../../src/renderer/chrome/command_palette.rs))
  gagne `description: Option<UiText>` et `topic: Option<HelpTopic>`, remplis pour les
  entrées `Command::Action` (les onglets et panes n'en ont pas).
- Nouveau message Fluent `action-description`, sélecteur sur l'id d'action, dans les 7
  langues ; `HelpTopic` de chaque action donné par une table (page + ancre), testée comme
  en section 4.
- Dessin : seule la ligne sélectionnée prend une deuxième ligne de texte, en couleur
  faible, sous le libellé. La hauteur de cette ligne change ; le défilement et le calcul de
  la ligne sous la souris en tiennent compte (`VISIBLE_ROWS` reste un nombre de lignes,
  la boîte grandit d'une ligne de texte). Tests de disposition dans le module, qui est pur.
- Touches : `F1` dans la palette (gérée à côté de `Enter`,
  [src/renderer/chrome/command_palette.rs:375](../../../src/renderer/chrome/command_palette.rs))
  rend un nouveau `Outcome::Help(HelpTopic)` : la palette se ferme et le panneau s'ouvre
  sur le sujet. Ici `F1` ne prive aucun programme : la palette a le clavier.
- Un indice « F1 : aide » en pied de palette, texte faible.

## 7. État persistant : `help.json`

Nouveau `state::help` (famille `state`, à côté de
[src/state/window_state.rs](../../../src/state/window_state.rs)), fichier
`help.json` du dossier d'état (`config::state_dir`,
[src/config/paths.rs:48](../../../src/config/paths.rs)), lu et écrit par
`atomic_file::read_json` / `write_json`
([src/platform/atomic_file.rs:79](../../../src/platform/atomic_file.rs)) :

```json
{ "panel_width": 420.0, "welcome_seen": true, "tips_seen": ["split", "palette"] }
```

- Fichier absent : accueil pas vu, aucune astuce vue, largeur par défaut. C'est ce qui fait
  voir l'accueil **une fois à tous**, nouveaux comme anciens utilisateurs (décision
  actée) : le fichier n'existe pas avant la version qui l'introduit.
- Fichier illisible : journalisé en `warn`, traité comme absent.
- Le terminal rapide tourne dans un autre processus : chaque écriture relit le fichier et
  fusionne (union des astuces vues, `welcome_seen` en OU, dernière largeur) avant
  d'écrire, pour ne pas effacer ce que l'autre a noté.

## 8. Accueil et astuces

### Configuration

Nouvelle section `[help]`, clé `tips` (booléen, `true` par défaut) : `false` coupe
l'accueil et les astuces. Mise à jour, dans le même changement :
[config.default.toml](../../../config.default.toml), le modèle `Config`
([src/config/mod.rs](../../../src/config/mod.rs)), un `SettingsField::HelpTips` et une
section `SettingsSection::Help` de l'onglet réglages, la page configuration dans les 5
langues.

### Accueil

- Page `docs/<lang>/welcome.md` (nouvelle, 5 langues) : les fonctions clés en quelques
  lignes, chacune avec un lien vers sa page et son raccourci.
- Au premier dessin d'une fenêtre, si `help.tips` est vrai et `welcome_seen` faux : le
  panneau s'ouvre sur `welcome.md` et `welcome_seen` passe à vrai. Le terminal rapide aussi
  (décision « partout »), mais seulement à sa première apparition, pas à son lancement
  caché.

### Astuces

- `help::tips` : `enum Tip` avec, au départ, des déclencheurs pris sur des événements
  existants :

  | Astuce        | Déclencheur                                                        | Contenu                                                                 |
  |---------------|--------------------------------------------------------------------|-------------------------------------------------------------------------|
  | `create_split`| 5 minutes après l'ouverture de la fenêtre, toujours un seul pane dans chaque onglet | créer un pane : splits horizontal (`Ctrl+Shift+O`) et vertical (`Ctrl+Shift+E`) |
  | `split`       | deuxième pane créé                                                 | glisser un pane, zoom (`Ctrl+Shift+X`), broadcast (`Ctrl+Shift+B`)      |
  | `long`        | première commande plus longue que le seuil de notification         | blocs de commande : replier, copier commande ou sortie, bloc précédent/suivant |
  | `tabs`        | troisième onglet ouvert                                            | `Alt+1` à `Alt+9`, palette pour aller à un onglet ou un pane par son nom |
  | `search`      | défilement vers le haut de plus de trois pages                     | recherche (`Ctrl+Shift+F`) plutôt que le défilement                     |
  | `palette`     | dixième raccourci utilisé sans avoir ouvert la palette             | palette (`Ctrl+Shift+P`), qui retrouve toutes les actions               |

  Les raccourcis cités sont lus dans les raccourcis actifs (`Keybindings::label`), pas
  écrits en dur dans les textes : une action remappée affiche son raccourci, une action
  sans raccourci renvoie à la palette. `create_split` se déclenche par une minuterie de
  la fenêtre (une échéance dans la boucle d'événements, comme le clignotement du
  curseur), annulée dès qu'un split est fait ; `split` vu rend `create_split` inutile, il
  est alors marqué vu aussi.

- Une astuce à la fois, jamais pendant que la palette, un dialogue ou l'accueil est
  ouvert ; marquée vue dès qu'elle s'affiche.
- Bulle : `renderer::chrome::tip`, module pur comme
  [src/renderer/banner.rs](../../../src/renderer/banner.rs) (contenu en données, `TipLayout`
  qui place en pixels pour le dessin et la souris). En bas à droite de la zone des panes,
  par-dessus, sans décaler les panes ; texte, « En savoir plus », ×. Pas de disparition
  automatique : elle reste jusqu'au clic sur × ou sur « En savoir plus ».
- Textes dans les fichiers Fluent (`tip-text`, sélecteur sur l'id), 7 langues.

## Conséquences vérifiées

- **Réglages** : refonte du chemin egui (`SettingsTab::prepare`/`paint` remplacés par la
  couche partagée). Les tests de vue des réglages, qui lancent egui sans GPU, restent
  valides ; ceux de `settings_route` sont adaptés.
- **Raccourcis** : deux défauts ajoutés ; un utilisateur qui avait déjà lié
  `Ctrl+Shift+F1` ou `Ctrl+Shift+?` garde sa liaison (les surcharges de
  `keybindings.toml` passent avant les défauts).
- **Binaire** : +500 Ko de Markdown, + `egui_commonmark` et `pulldown-cmark` ;
  `cargo-deny` doit accepter leurs licences (MIT ou Apache-2.0).
- **Doc** : `docs/<lang>/` en 5 langues, nouvelle page `welcome.md`, nouvelle section de
  configuration `[help]`, nouveaux raccourcis dans `keybindings.md` ; README (**Features**)
  en anglais et français ; [docs/dev/architecture.md](../../../docs/dev/architecture.md)
  (modules `help`, `renderer::egui_layer`, `renderer::chrome::tip`, `state::help`) ;
  [docs/dev/decisions.md](../../../docs/dev/decisions.md) (couche egui partagée,
  `egui_commonmark`, ancres ajoutées au chargement) ; [AGENTS.md](../../../AGENTS.md)
  (synchro en 5 langues).
- **Changesets** : un `feature` par bloc livré.

## Découpage en tâches d'implémentation

| Issue | Tâche | Dépend de |
|-------|-------|-----------|
| [#399](https://github.com/marmotz/graphene-term/issues/399) | Couche egui partagée par fenêtre (refactoring, sans effet visible) | Aucune |
| [#401](https://github.com/marmotz/graphene-term/issues/401) | Panneau d'aide à droite, guide en/fr embarqué, `help.json`, `Ctrl+Shift+F1` | #399 |
| [#402](https://github.com/marmotz/graphene-term/issues/402) | Recherche dans le guide | #401 |
| [#403](https://github.com/marmotz/graphene-term/issues/403) | Traduction du guide en espagnol, allemand, italien ; synchro en 5 langues | #401 |
| [#404](https://github.com/marmotz/graphene-term/issues/404) | Texte d'aide et lien « En savoir plus » sous chaque réglage | #401 |
| [#405](https://github.com/marmotz/graphene-term/issues/405) | Aide-mémoire des raccourcis, `Ctrl+Shift+?` | #401 |
| [#406](https://github.com/marmotz/graphene-term/issues/406) | Description des actions dans la palette, `F1` ouvre l'aide | #401 |
| [#407](https://github.com/marmotz/graphene-term/issues/407) | Réglage `[help] tips` et page d'accueil | #401, #403 |
| [#408](https://github.com/marmotz/graphene-term/issues/408) | Astuces contextuelles | #407 |
