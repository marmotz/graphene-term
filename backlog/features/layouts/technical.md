# Layouts et profils : conception technique

Décisions produit : [overview.md](overview.md).

## Vue d'ensemble

| Notion  | Où                                                   | Lu par                                   |
|---------|------------------------------------------------------|------------------------------------------|
| Profil  | `~/.config/graphene/profiles/<nom>.toml`              | `config::profiles`                       |
| Layout  | `~/.config/graphene/layouts/<nom>.toml`               | `config::layouts`                        |
| Règles  | `config.toml`, `[[profiles.rules]]` (ordre = priorité) | `config` + `config::rules` (expressions) |
| Défauts | `config.toml` : `profiles.default`, `layouts.default`, `window.startup` | `config`                 |

Le nom d'un profil ou d'un layout est le nom de son fichier sans `.toml`, comme pour les
thèmes (`theme::user_file`, [src/theme/mod.rs:349](../../../src/theme/mod.rs)).

## Formats de fichiers

### Profil

```toml
# profiles/prod.toml
command = ["ssh", "prod"]        # absent : le shell de l'utilisateur, avec son intégration
cwd = "~/work/api"               # absent : le répertoire du pane actif, comme aujourd'hui
theme = "dracula"                # nom d'un thème (fichier ou intégré)

[env]
AWS_PROFILE = "prod"

[font]
family = "JetBrains Mono"
size = 14                        # absolue, ou relative : "+2", "-1"

[colors]                         # surcharges, mêmes clés que les fichiers de thème
background = "#3b0000"
```

- Toutes les clés sont facultatives. Les couleurs reprennent `theme::ColorKey`
  ([src/theme/mod.rs:207](../../../src/theme/mod.rs) `path` / `from_path` / `set`) : pas de
  deuxième table de clés à maintenir.
- `font.size` relative s'ajoute à `font.size` de `config.toml` ; `Ctrl+=` / `Ctrl+-`
  restent un décalage par-dessus (`Pane::font_offset`).
- Lecture clé par clé comme `config.toml` (`config::reader`) : une clé invalide est signalée
  avec son chemin (`ConfigError`) et ignorée, le reste du profil s'applique.

### Layout

Un arbre binaire qui reprend la forme de `workspace::tree::Node` et de
`state::session::NodeSnapshot` ([src/state/session.rs:92](../../../src/state/session.rs)) :

```toml
# layouts/dev.toml
[[tab]]
title = "api"                    # facultatif
active = true                    # onglet montré à l'ouverture, le premier sinon

[tab.split]
direction = "right"              # "right" : first à gauche ; "down" : first en haut
ratio = 0.6                      # part de first, 0.5 par défaut

[tab.split.first]
profile = "server"

[tab.split.second.split]
direction = "down"

[tab.split.second.split.first]
command = ["npm", "run", "dev"]
cwd = "~/work/api/front"

[tab.split.second.split.second]
profile = "prod"
focus = true                     # pane actif de l'onglet

[[tab]]
title = "notes"
[tab.pane]                       # onglet d'un seul pane
cwd = "~/notes"
```

- Une feuille porte `profile`, et/ou `command`, `cwd`, `env` qui priment sur ceux du profil.
- `cwd` passe par `session::nearest_existing_dir` comme une session restaurée : un dossier
  disparu ne fait pas échouer le layout.
- Ratio borné comme `tree::resize` ; un split refusé (moins de 10 colonnes ou 3 lignes)
  est ramené à la taille minimale, il ne fait pas échouer l'ouverture.

### Règles et clés de `config.toml`

```toml
[window]
startup = "session"              # "session" | "layout" | "picker" | "fresh" (défaut)

[layouts]
default = "dev"                  # pour startup = "layout"

[profiles]
default = "work"                 # profil des panes ouverts sans profil explicite

[[profiles.rules]]
profile = "danger"
when = 'user == "root" || user == "admin"'

[[profiles.rules]]
profile = "big"
when = 'dir ~ "~/slides/**" && !(command == "vim")'
```

Grammaire de `when` (parseur écrit à la main, descente récursive, dans `config::rules`) :

```
expr    := or
or      := and ( "||" and )*
and     := unary ( "&&" unary )*
unary   := "!" unary | "(" expr ")" | test
test    := field ( "==" | "!=" | "~" | "!~" ) string
field   := "user" | "dir" | "command"        (+ "host" avec l'intégration SSH)
string  := '"' ... '"'   (échappements \" et \\)
```

- `==` compare exactement, `~` est un glob (`*`, `?`, `**` pour `dir`, `~` développé en
  `$HOME`). Le glob est compilé à la lecture de la configuration.
- Une erreur de syntaxe donne un `ConfigError` avec la clé `profiles.rules[i].when` et la
  colonne ; la règle est ignorée, les autres s'appliquent. Le champ de l'éditeur de règles
  la montre sous l'expression (voir [Réglages](#réglages)).
- `host` n'est pas accepté tant que [ssh-shell-integration](../ssh-shell-integration/overview.md)
  n'est pas livrée : c'est elle qui l'ajoute à la grammaire et au contexte du pane.

Alternatives écartées : liste = OU / clés = ET (pas de OU entre critères différents), tables
`any` / `all` (verbeux). Choix de l'utilisateur : expression booléenne.

## Modules

Nouveaux modules, dans les familles de [docs/dev/architecture.md](../../../docs/dev/architecture.md)
(section **Modules**, à mettre à jour) :

| Module                    | Rôle                                                                     | Pur |
|---------------------------|--------------------------------------------------------------------------|-----|
| `config/profiles.rs`      | `Profile` : lecture d'un fichier, liste du dossier `profiles/`           | oui |
| `config/layouts.rs`       | `LayoutFile` : lecture, écriture (toml_edit), conversion vers et depuis `NodeSnapshot` | oui |
| `config/rules.rs`         | `Rule`, `Expr` : parseur de `when`, évaluation sur un `PaneContext`      | oui |
| `terminal/context.rs`     | `PaneContext { user, dir, command }` : lecture `/proc` ou serveur        | non |
| `terminal/appearance.rs`  | `Appearance` : fusion profil de base + règles, verrou par clé            | oui |
| `config/edit/profiles.rs` | écriture des fichiers de profil et de layout par l'éditeur (toml_edit)   | non |

`config/edit/migration.rs` reçoit la migration de `window.restore_session`.

## Profil appliqué à un pane

### Au lancement du processus

`Terminal::spawn` ([src/terminal/mod.rs:387](../../../src/terminal/mod.rs)) prend déjà `cwd` et
`program` ; il reçoit en plus `env: Vec<(String, String)>` ajouté à `env` avant `launch`
(local : `tty::Options::env` ; serveur : `remote_env`). Un nouveau type regroupe ce qui part
au processus :

```rust
pub struct SpawnSpec {
    pub cwd: Option<PathBuf>,
    pub program: Option<Vec<String>>,
    pub env: Vec<(String, String)>,
}
```

Ordre de résolution pour un nouveau pane : feuille du layout > profil demandé >
`profiles.default` > comportement actuel (répertoire du pane actif, shell). `-e` reste
prioritaire pour le premier pane (`App.first_program`).

`Pane` garde `profile: Option<String>` (le profil de base) : il est sauvegardé, sert au
retour quand une règle cesse.

### Apparence par pane

Aujourd'hui une seule `Palette` par `Session` ([src/app/redraw.rs:33](../../../src/app/redraw.rs)),
passée à `Frame::capture` et dans `FrameKey.palette` (l. 221).

- `Pane` reçoit `appearance: Appearance` (résolue) : `palette: Arc<Palette>` et
  `font: PaneFont { family: Option<String>, size: FontSize }`.
- `Session::redraw` prend `pane.appearance.palette` au lieu de `self.palette` pour
  `FrameKey` et `Frame::capture` ; la barre du pane (`chrome::scene` / `pane_bar`) aussi.
  Barre d'onglets, bannière, overlays, réglages gardent la palette globale (décision : grille
  + barre du pane).
- Un pane sans profil ni règle partage l'`Arc` de la palette globale : pas de copie, et un
  changement de thème global se propage comme aujourd'hui.

Police par pane : `Glyphs` ([src/renderer/glyphs.rs:212](../../../src/renderer/glyphs.rs)) a une
seule `family`. Les caches sont déjà indexés par taille (`grids`, `runs`, `GlyphKey.size`).

- Retenu : une table `families: Vec<Option<String>>` dans `Glyphs` et un
  `FamilyId(u16)` ; `GridSize` devient `GridFont { family: FamilyId, size }` dans
  `GlyphKey`, `grids` et `runs`. `FamilyId(0)` est la famille de `config.toml`.
  `Renderer::cell_size_at` et `refresh::grid_size` ([src/app/refresh.rs:51](../../../src/app/refresh.rs))
  prennent `GridFont`, `relayout` le lit dans `pane.appearance.font`.
- Écarté : un `Glyphs` (et un atlas) par famille : mémoire GPU multipliée, et les glyphes
  d'interface seraient dupliqués.
- Ligatures et `font.features` restent globales (pas dans le profil).

## Changement automatique

### Contexte d'un pane

`terminal/context.rs` lit, pour chaque pane, au même rythme que le titre
(`TITLE_REFRESH` = 1 s, [src/terminal/pane.rs:49](../../../src/terminal/pane.rs)) :

| Champ     | Local (Linux)                                         | Pane du serveur                          |
|-----------|-------------------------------------------------------|------------------------------------------|
| `dir`     | `process::current_dir` (déjà là)                     | `Connection::cached_dir` (déjà là)       |
| `command` | `process::foreground_program` (déjà là), sinon le shell | `ForegroundProgram.name` (déjà là)     |
| `user`    | `Uid` de `/proc/<pgid>/status`, nom par `getpwuid_r`  | `ForegroundProgram` reçoit `user: Option<String>`, lu par le serveur |

- `ForegroundProgram` ([src/mux/protocol.rs:107](../../../src/mux/protocol.rs)) gagne un champ
  `user` facultatif (`#[serde(default)]` côté JSON) : un serveur plus ancien répond sans, la
  condition `user` ne correspond alors à rien.
- Sur macOS, `foreground_program` local renvoie `None` ([src/terminal/process.rs:29](../../../src/terminal/process.rs)) :
  `command` vaut le shell et `user` l'utilisateur courant. Les panes du serveur (cas normal)
  ne sont pas concernés.
- Le contexte n'est évalué que s'il a changé depuis la dernière lecture.

### Fusion et verrou

```
couches = [règles qui correspondent, dans l'ordre du fichier] puis [profil de base du pane]
pour chaque clé (theme, colors.<clé>, font.family, font.size) :
    valeur = première couche qui la pose
palette = thème retenu (ou thème global), puis surcharges colors retenues
```

- C'est exactement la règle actée : la première règle verrouille ce qu'elle pose, les
  suivantes posent le reste. Le profil de base passe en dernier, donc une règle le
  surcharge.
- Une règle n'applique que l'apparence de son profil (`theme`, `colors`, `font`) : `command`,
  `cwd`, `env` sont ignorés pour un processus déjà lancé.
- Quand plus aucune règle ne correspond, la fusion redonne le profil de base : le retour est
  automatique, sans état à mémoriser.
- `Appearance::resolve` est pure (tests sur les couches). Le chargement des thèmes passe par
  un cache par nom (`theme::load`, [src/theme/mod.rs:422](../../../src/theme/mod.rs)) pour ne pas
  relire un fichier à chaque seconde.
- Si la police change, `Session::relayout` refait la grille du pane (comme
  `set_pane_font_offset`).

## Layouts

### Ouvrir un layout une fois lancé

`Session::open_layout(name)` lit le fichier, construit chaque onglet comme
`Workspace::restore` ([src/workspace/mod.rs:312](../../../src/workspace/mod.rs)) le fait pour une
session, mais **ajoute** les onglets après le dernier et montre le premier (ou celui marqué
`active`). Rien n'est fermé. Un pane qui ne démarre pas est retiré, un onglet vide aussi ;
un layout qui n'ouvre rien affiche une bannière d'erreur.

Pour partager le code, `LayoutFile` se convertit en `NodeSnapshot` enrichi (voir
[Session et serveur](#session-et-serveur)) et passe par le même chemin que la restauration.

### Capturer la session

« Enregistrer comme layout » (palette, menu du chevron, réglages) demande un nom (boîte de
`chrome::rename_tab` réutilisée), puis écrit `Session::window_snapshot` converti en
`LayoutFile` : splits, ratios, titres, onglet et pane actifs, répertoire courant, profil de
base de chaque pane. La commande au premier plan n'est pas capturée (on ne relance pas un
`vim` sans son fichier) ; un pane ouvert avec un profil garde son profil, donc sa commande.
Un nom déjà pris demande confirmation avant de remplacer.

### Au lancement

- `--layout <nom>` rejoint `VALUED` dans [src/main.rs:165](../../../src/main.rs). Refusé avec
  `-e`, `--restore-session` et `--quick`. La fenêtre participe à la sauvegarde de session
  comme une autre (`session::participates`), mais ne restaure rien.
- Sinon `window.startup` :
  - `session` : comportement actuel de `restore_session = true` ;
  - `fresh` : comportement actuel de `restore_session = false` (défaut) ;
  - `layout` : ouvre `layouts.default` ; absent ou illisible : `fresh` et une bannière ;
  - `picker` : la fenêtre s'ouvre avec un pane frais et le sélecteur par-dessus.
- `session::participates` prend `startup` au lieu de `restore_session` : seul `session`
  restaure, mais tous les modes sauvegardent (pour qu'un passage à `session` retrouve la
  dernière fenêtre).
- Migration (`config/edit/migration.rs`, sur le modèle de `migrate_keybindings`) :
  `restore_session = true` → `startup = "session"`, `false` → `startup = "fresh"`, la clé
  est retirée avec ses commentaires. `config.default.toml` et la complétion
  (`edit/completion.rs`) suivent.

### Sélecteur au démarrage

Une `CommandPalette` ([src/renderer/chrome/command_palette.rs](../../../src/renderer/chrome/command_palette.rs))
dont les entrées sont « Restaurer la dernière session » (si une session existe), chaque
layout, puis « Fenêtre vide ». Même recherche floue, mêmes touches. Choisir un layout
remplace le pane frais s'il n'a encore rien exécuté (aucun bloc), sinon ajoute les onglets.
`Escape` garde le pane frais.

## Accès une fois lancé

### Identifiants paramétrés

`Action` est `Copy` et `Keybindings` associe `Shortcut → Action`
([src/input/keybindings.rs:340](../../../src/input/keybindings.rs)). Plutôt que de faire perdre
`Copy` à toutes les actions, un nouveau type :

```rust
pub enum Binding {
    Action(Action),
    Launch(Launch),
}
pub enum Launch {
    OpenLayout(String),
    NewTab(String),        // profil
    SplitRight(String),
    SplitDown(String),
    SaveLayout,            // sans paramètre, mais lié aux layouts
}
```

- Ids : `open_layout:<nom>`, `new_tab_profile:<nom>`, `split_right_profile:<nom>`,
  `split_down_profile:<nom>`, `save_layout`. `Binding::from_id` découpe au premier `:`.
- Un nom inconnu au moment de lier n'est pas une erreur (le fichier peut arriver après) ;
  déclenché, il affiche une bannière « profil introuvable ».
- La palette récente (`palette-recent`) stocke ces ids tels quels.
- La section Raccourcis des réglages liste une ligne par layout et par profil existants
  (ouvrir, nouvel onglet, scinder), sous les actions.

### Palette

`command_palette::Command` ([l. 62](../../../src/renderer/chrome/command_palette.rs)) gagne
`Launch(Launch)` et perd `Copy` (usage local au module et à `app/overlays.rs`). Entrées :
« Ouvrir le layout X », « Nouvel onglet : profil Y », « Scinder à droite : profil Y »,
« Scinder en bas : profil Y », « Enregistrer comme layout ». Listées à l'ouverture depuis le
dossier (pas de cache : le dossier est petit).

### Chevron de la barre d'onglets

`TabBarLayout` ([src/renderer/chrome/tab_bar.rs:102](../../../src/renderer/chrome/tab_bar.rs)) gagne
`new_tab_menu: Rect` à côté de `new_tab`, `TabBarHit::NewTabMenu`. Le clic ouvre un menu
`chrome::context_menu` : profils (le défaut en premier, marqué), séparateur, layouts,
séparateur, « Enregistrer comme layout ». En barre verticale, le chevron est sous le `+`.
Test de layout sur les rectangles dessinés (règle UI du projet).

## Réglages

Deux nouvelles sections dans `i18n::SettingsSection` ([src/i18n.rs:176](../../../src/i18n.rs)),
après Theme : **Profiles** et **Layouts**. `window.startup` rejoint la section Window, à la
place du toggle de `restore_session`.

- **Profiles** : liste à gauche (ajouter, dupliquer, renommer, supprimer), champs du profil
  sélectionné : commande, répertoire (sélecteur de dossier), variables (table clé / valeur),
  thème (combo des thèmes), police (famille, taille absolue ou relative), couleurs surchargées
  (réutilise `settings/view/theme_editor.rs`). Au-dessus, apart, le combo « Profil par
  défaut ». Puis la liste ordonnée des **règles** : profil (combo), expression (champ texte
  analysé à chaque frappe, erreur sous le champ), monter / descendre, supprimer, ajouter.
- **Layouts** : liste (ajouter vide, enregistrer la session, renommer, supprimer), « Layout
  par défaut » au-dessus. Le layout sélectionné s'affiche en aperçu à l'échelle : onglets en
  haut, panes dessinés avec egui (`Painter::rect`). Structure complète :
  - clic sur un pane : le sélectionne, ses champs s'affichent dessous (profil, commande,
    répertoire, variables, pane actif) ;
  - boutons « Scinder à droite / en bas », « Supprimer le pane » sur le pane sélectionné ;
  - glisser un séparateur change le ratio (bornes de `tree::resize`) ;
  - ajouter, renommer, réordonner, supprimer un onglet.
  L'arbre édité est un `workspace::tree::Node` ([src/workspace/tree.rs:216](../../../src/workspace/tree.rs))
  dont les feuilles sont des `PaneId` attribués à l'édition, avec une table
  `PaneId → LeafSpec` à côté : on réutilise `split`, `remove`, `resize` du module pur plutôt
  qu'un second modèle d'arbre.
- Écriture : chaque modification réécrit le fichier par toml_edit (commentaires gardés),
  comme `config::edit::write` ; le watcher recharge.

## Session et serveur

- `NodeSnapshot::Pane` ([src/state/session.rs:93](../../../src/state/session.rs)) gagne
  `profile: Option<String>` (`serde(default, skip_serializing_if)`), `SESSION_VERSION`
  inchangée : un ancien fichier se lit, un nouveau aussi par un binaire plus ancien (champ
  inconnu ignoré par serde : ni `session.rs` ni `mux/layout.rs` n'ont `deny_unknown_fields`).
- `LayoutFile ⇄ NodeSnapshot` : les feuilles de layout portent en plus `command` / `env` ;
  la conversion vers `NodeSnapshot` produit une `SpawnSpec` par feuille, passée à la closure
  de `Workspace::restore` (aujourd'hui `|id, cwd, font_offset|`,
  [src/app/application.rs:562](../../../src/app/application.rs)).
- Fenêtres détachées : `WindowSnapshot` est déjà dans le blob (`mux::layout::Layout`), le
  profil y voyage avec `NodeSnapshot`. Rien à ajouter à `PaneLayout`.
- Le serveur reçoit `env` dans le `Spawn` existant (déjà une liste de variables) : pas de
  changement de protocole hors `ForegroundProgram.user`.

## Rechargement à chaud

`config::watcher` ([src/config/watcher.rs:62](../../../src/config/watcher.rs)) surveille
`themes/` dès qu'il existe ; on ajoute `profiles/` et `layouts/` de la même façon. Sur
`UserEvent::ConfigChanged` :

- profils relus, `Appearance` de chaque pane recalculée (apparence à jour tout de suite) ;
  commande, répertoire, variables ne valent que pour les panes suivants ;
- règles relues avec `config.toml` ;
- layouts non mis en cache (lus à l'ouverture).

## Conséquences vérifiées

- `Session.palette` reste la palette de l'interface ; tous les appels qui colorent une grille
  passent par le pane. À vérifier : `frame_cache` invalide bien sur `FrameKey.palette`
  (déjà le cas, la clé contient la palette).
- `GridSize → GridFont` touche `renderer` (glyphs, cells, mod), `app/refresh.rs`,
  `app/redraw.rs`, `benches/render.rs`.
- `window.restore_session` disparaît : `settings/model.rs`, la doc de configuration (en / fr),
  `config.default.toml`, les tests de `config/mod.rs` (l. 1019) changent.
- `-e` + `--layout` refusé : message dans `platform::cli_output`.
- Quick terminal : pas de `--layout`, pas de sélecteur ; profils et règles s'y appliquent.

## Documentation

- `docs/en|fr/` : nouvelle page « Profiles and layouts » (profils, layouts, règles et leur
  grammaire, démarrage), index, `configuration.md` (nouvelles clés, migration),
  `keybindings.md` (ids paramétrés), `tabs-and-panes.md` (chevron), `command-blocks.md` non.
- `README.md` / `README.fr.md` : Features, et Comparison (profils, layouts, profil
  automatique : vérifier Kitty, WezTerm, Alacritty, Ghostty, iTerm2, Warp avant de remplir).
- `docs/dev/architecture.md` (modules, apparence par pane, démarrage) et `decisions.md`
  (expression booléenne, `GridFont` plutôt qu'un `Glyphs` par famille, `Binding`).
- Changesets : `feature` pour profils, layouts, profil automatique ; `change` pour
  `window.startup`.

## Découpage en tâches d'implémentation

| # | Tâche | Dépend de |
|---|-------|-----------|
| [#379](https://github.com/marmotz/graphene-term/issues/379) | Profils : fichiers, profil par défaut et lancement d'un pane | — |
| [#380](https://github.com/marmotz/graphene-term/issues/380) | Profils : thème et couleurs par pane | #379 |
| [#381](https://github.com/marmotz/graphene-term/issues/381) | Profils : police par pane | #380 |
| [#382](https://github.com/marmotz/graphene-term/issues/382) | Layouts : fichiers, ouverture à chaud et capture de la session | #379 |
| [#383](https://github.com/marmotz/graphene-term/issues/383) | Layouts : démarrage, option --layout et sélecteur | #382 |
| [#384](https://github.com/marmotz/graphene-term/issues/384) | Profils et layouts : raccourcis, palette et menu du bouton + | #379, #382 |
| [#385](https://github.com/marmotz/graphene-term/issues/385) | Profils : changement automatique par règles | #380, #381 |
| [#386](https://github.com/marmotz/graphene-term/issues/386) | Réglages : section Profils et règles | #379, #380, #381, #385 |
| [#387](https://github.com/marmotz/graphene-term/issues/387) | Réglages : section Layouts et éditeur de structure | #382 |

La condition `host` des règles arrive avec [ssh-shell-integration](../ssh-shell-integration/overview.md).
