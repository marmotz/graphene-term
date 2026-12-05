# Conception technique : chemins de fichiers cliquables

Voir [overview.md](overview.md).

## Existant

- `links::link_at` (`src/terminal/links.rs:42`) cherche sous le pointeur un lien OSC 8, puis une URL sur la ligne logique. Fonction pure, sans accès au système.
- `Session::update_hover` (`src/app/hover.rs:95`) la rappelle quand la cellule survolée change, et à chaque `Wakeup` du panneau survolé (`src/app/terminal_events.rs`).
- `Session::release_link` (`src/app/hover.rs:168`) ouvre le lien par `opener::open` (`xdg-open`, ou `open` sur macOS) si `links::click_opens` et `links::may_open` l'acceptent.
- Un bloc (`Block`, `src/timeline/mod.rs`) garde sa commande, pas son répertoire. `Terminal::current_dir` ne donne que le répertoire actuel du shell.
- Les hooks envoient `start`, `end`, `cancel` et `prompt` par l'OSC privé 6973. `signals::parse` (`src/timeline/signals.rs`) ignore un type inconnu.
- `Terminal::spawn` (`src/terminal/mod.rs:387`) accepte déjà un programme à la place du shell. Le panneau se ferme quand ce programme se termine.
- `Terminal::foreground_program` ne voit qu'un programme différent du processus du panneau : un Vim lancé directement n'est pas vu, et `request_close` (`src/app/panes.rs`) ferme sans demander.

## Contexte envoyé par les hooks

### Répertoire d'un bloc

Les scripts zsh, bash et fish envoient un nouveau signal juste avant `start` :

```text
ESC ] 6973 ; <token> ; cwd ; <répertoire, base64> ST
```

`Block` et `Current` gagnent `directory: Option<PathBuf>`. Le signal est dans le flux du pane, donc rejoué quand une fenêtre est rattachée.

- **Écarté : un champ de plus dans `start`.** `parse` (`src/timeline/signals.rs:386`) décode tout ce qui suit `start;`. Une fenêtre encore ouverte après une mise à jour perdrait la commande. Un signal inconnu est, lui, ignoré.
- **Écarté : `current_dir` au moment du clic.** Il est faux dès qu'un `cd` suit le bloc.
- Un shell lancé avant la mise à jour n'envoie pas `cwd` : le répertoire est alors omis.

### Répertoire d'arrivée et variables d'éditeur

L'issue [#359](https://github.com/marmotz/graphene-term/issues/359) complète ce signal :

```text
ESC ] 6973 ; <token> ; cwd ; <répertoire, base64> ST     aussi avant `end`, si le répertoire a changé
ESC ] 6973 ; <token> ; env ; <NOM>=<valeur brute> ST     avant `start`, pour PATH, VISUAL et EDITOR
```

- Le répertoire de départ est retenu à l'affichage du prompt : sous bash, `PS0` s'exécute dans un sous-shell et ne peut rien retenir.
- `env` est vide si la variable n'est pas définie. Valeur brute, sans base64 : aucun processus en plus par commande. `splitn(2, ';')` garde les `;` de la valeur. Une valeur qui contient un caractère de contrôle n'est pas envoyée.
- Un signal tronqué (`overflowed`) est ignoré.

Côté Graphene :

- `Signal::Env { name, value }`, les autres noms étant ignorés. Il passe par la file `pending` de l'écran alternatif, comme les autres, pour garder l'ordre.
- `cwd` reçu en phase `Running` remplit un nouveau champ `end_directory` de `Current` et `Block` ; en phase `Prompt`, il remplit `directory` (#341).
- `Timeline` garde les dernières valeurs de `PATH`, `VISUAL` et `EDITOR`.

Conséquences :

- Les signaux sont dans le flux du panneau, donc dans le journal du serveur. Ils suivent le `opened` de leur bloc : une fenêtre rattachée les retrouve par relecture, même après un `Trim`. Ni le protocole ni le format de passation ne changent.
- Une ancienne fenêtre qui reçoit les nouveaux signaux les ignore. Un shell lancé avant la mise à jour ne les envoie pas : on applique le repli.
- Les trois scripts changent : `shell-integration/zsh/.zshenv`, `bash/graphene.bash` (`_graphene_start`, `_graphene_start_text`, `_graphene_prompt`) et `fish/vendor_conf.d/graphene.fish`.

Repli sans intégration shell : répertoire actuel du shell par `Terminal::title_dir`, qui n'attend pas le serveur, et variables de l'environnement de Graphene.

Alternatives écartées :

- Ajouter le répertoire à `start` : une ancienne version ne décoderait plus la commande.
- Lire `/proc/<pid>/cwd` à la réception de `start` : faux lors d'une relecture du journal.
- Lancer un shell interactif pour lire `$EDITOR` : lent, et recharge toute la configuration du shell.

## Détection (`src/terminal/paths.rs`, pur)

`paths::candidates_at(term, point)` renvoie les candidats qui couvrent la cellule, du plus long au plus court. Chacun porte sa plage de cellules, son texte, et sa ligne et sa colonne éventuelles.

1. Prendre le mot de la ligne logique (lignes repliées jointes), limité par les blancs. S'il est entre guillemets simples ou doubles, prendre tout le contenu. `\ ` ne termine pas le mot.
2. Proposer le mot entier, puis sans ponctuation finale ni crochets non appariés (règles de `links::trimmed`, à partager).
3. Proposer chaque préfixe suivi de `:ligne` ou `:ligne:colonne`, puis le préfixe avant le premier `:`. Cela couvre `src/a.rs:12:5:` et `src/a.rs:12:let x` de `grep -n`.

Une ligne ou une colonne nulle est ignorée. Le nombre de candidats est borné à 8.

Priorité : lien OSC 8, URL, puis chemin.

Pas de détection :

- réglage désactivé ;
- `RowSource::Header` et `RowSource::Summary`, et `RowSource::Live` pendant l'édition du prompt (`Current::editing`) : le clic y place le curseur ;
- bloc dont la commande lance une session distante (`ssh`, `mosh`, `autossh`, `sshpass`). Les mots de la commande sont lus après les affectations et les préfixes `sudo`, `env`, `exec`, `command`, pour chaque commande d'un enchaînement ;
- sans commande connue, panneau dont le programme au premier plan est l'un de ceux-ci.

Limite : un alias ou un script qui cache `ssh` n'est pas reconnu une fois la commande terminée. Seul un fichier local de même chemin serait alors cliquable.

Hors périmètre : `fichier(12,5)` et `File "x.py", line 12`. Le fichier s'ouvre, sans la ligne.

## Vérification sur le disque (`src/terminal/path_lookup.rs`)

Un thread `path-lookup` par fenêtre reçoit `{ clé, répertoires, candidats }` et renvoie `UserEvent::PathFound` avec le premier fichier trouvé :

- les candidats dans l'ordre et, pour chacun, `directory` puis `end_directory` ; `~/` est développé, un chemin absolu est pris tel quel ;
- seul un fichier ordinaire compte (`metadata().is_file()`, liens symboliques suivis).

`update_hover` n'envoie une demande que si la clé (panneau, source, plage, texte, répertoires) a changé. Le thread ne traite que la dernière demande reçue, et l'interface ignore une réponse dont la clé n'est plus celle du survol. Le soulignement arrive donc après la réponse, sans bloquer l'affichage. Un disque réseau bloqué ne gèle que ce thread.

Seul le mot survolé est vérifié, jamais tout l'écran.

`Link` devient porteur d'une cible : `Target::Uri(String)` ou `Target::File { path, line, column }`. `pointer.rs` et `release_link` comparent alors avec `hovered_link`, au lieu de rappeler `Pane::link_at`, qui ne connaît pas les fichiers. Sans réponse au moment de l'appui, le clic garde son rôle habituel.

Alternative écartée : `stat` dans `update_hover`. Rapide sur un disque local, mais un montage réseau en panne gèlerait la fenêtre.

## Ouverture (`src/platform/editor.rs`)

Au clic, le même thread lit les 8 premiers Kio et choisit l'application :

1. règle dont `extensions` contient celle du fichier, sans tenir compte de la casse ;
2. fichier non textuel (octet nul sans BOM UTF-16, ou en-tête `%PDF-`) : `opener::open` ;
3. `VISUAL`, sinon `EDITOR` ;
4. `opener::open`.

Un fichier vide est un texte. La réponse `UserEvent::OpenFile` porte le panneau cliqué et le plan : bureau, externe ou panneau.

### Commande

- Découpée par `shlex::split`, sans shell, puis `{file}`, `{line}` et `{column}` sont remplacés dans chaque mot. Un nom de fichier ne peut donc rien exécuter. `shlex` devient une dépendance directe ; elle est déjà dans `Cargo.lock`.
- Le chemin est toujours absolu : il ne peut pas être pris pour une option.
- Sans ligne connue, `{line}` et `{column}` valent 1.
- Sans `{file}`, la syntaxe de l'éditeur connu s'applique ; pour un éditeur inconnu, le chemin est ajouté à la fin, sans la ligne.
- Le programme est cherché dans le `PATH` du bloc, et lancé avec ce `PATH`, dans `directory`.

### Éditeurs connus

Reconnus par le nom du programme, sans son dossier.

| Programmes | Mode | Arguments |
|---|---|---|
| `vim`, `vi`, `nvim` | panneau | `+<ligne> <fichier>` (sans colonne) |
| `nano` | panneau | `+<ligne>,<colonne> <fichier>` |
| `micro`, `kak` | panneau | `+<ligne>:<colonne> <fichier>` |
| `hx`, `helix` | panneau | `<fichier>:<ligne>:<colonne>` |
| `emacs`, `emacsclient` | externe, panneau avec `-nw`, `-t` ou `-tty` | `+<ligne>:<colonne> <fichier>` |
| `code`, `code-insiders`, `codium`, `cursor`, `windsurf` | externe | `-g <fichier>:<ligne>:<colonne>` |
| `zed`, `zeditor` | externe | `<fichier>:<ligne>:<colonne>` |
| `idea`, `webstorm`, `phpstorm`, `pycharm`, `clion`, `goland`, `rustrover`, `rider`, `rubymine` | externe | `--line <ligne> --column <colonne> <fichier>` |
| `kate` | externe | `-l <ligne> -c <colonne> <fichier>` |
| `subl` | externe | `<fichier>:<ligne>:<colonne>` |
| `gvim`, `gedit`, `gnome-text-editor` | externe | `<fichier>` |

Syntaxes vérifiées dans l'aide des programmes installés (Vim, nano, micro, VS Code) ou dans la documentation ou le code des projets (Neovim, Kakoune, Helix, Emacs, Zed, JetBrains, Kate). **À vérifier à l'implémentation** : `subl`, les dérivés de VS Code, et l'ajout d'une ligne pour la dernière rangée du tableau.

### Panneau

- `Session` donne le focus au panneau cliqué, puis le divise : `Axis::Horizontal` (à droite) si son rectangle est plus large que haut en pixels, sinon `Axis::Vertical` (en dessous).
- `Workspace::split` refuse sous 10 colonnes ou 3 lignes (`src/workspace/tree.rs:12`). On essaie alors l'autre axe, puis un nouvel onglet. Un échec du lancement ne déclenche pas ce repli : `split` renvoie `None` dans les deux cas, il faut les distinguer.
- `pane_spawner` (`src/app/panes.rs`) reçoit un programme et des variables ; `Terminal::spawn` gagne un paramètre d'environnement.
- `Terminal` retient le nom de l'éditeur lancé. `foreground_program` le renvoie à défaut d'un autre programme, ce qui suffit à la confirmation de fermeture et à `window.on_close`.
- `PaneLayout` (`src/mux/layout.rs:21`) gagne `editor: Option<String>`, pour garder la confirmation après un rattachement. Champ `serde(default)` : les anciennes dispositions restent lisibles.
- `window.restore_session` rouvre un shell dans le répertoire du panneau, pas l'éditeur, comme pour tout programme aujourd'hui.

### Externe et erreurs

Un éditeur externe est lancé depuis un thread qui l'attend, comme dans `opener::open`. Un programme introuvable ou en échec est journalisé en `warn`, comme les liens aujourd'hui.

### Liens `file:`

Après `may_open`, l'URI est décodée (`percent-encoding`, déjà dans `Cargo.lock`, devient une dépendance directe). Un fichier suit les règles ci-dessus, sans ligne. Un dossier, ou un chemin absent, garde `opener::open`. L'interrupteur ne concerne que la détection des chemins : les liens `file:` suivent toujours les règles.

## Configuration

```toml
[links]
file_paths = true
open = [
  { extensions = ["png", "jpg"], command = "gimp {file}", mode = "external" },
  { extensions = ["md"], command = "nvim +{line} {file}" },
]
```

- `mode` : `"auto"` (défaut, éditeurs connus), `"pane"` ou `"external"`. La première règle qui correspond gagne.
- `LinksConfig` dans `src/config/values.rs` ; `[links]` ajouté aux sections de `Config::parse_with_unknown_keys` et à `read_section_key` (`src/config/reader.rs`).
- Une règle invalide (extensions vides, commande vide ou guillemets non fermés, mode inconnu) est signalée avec sa ligne et ignorée ; les autres restent. Le point initial d'une extension est retiré.
- `[[links.open]]` est accepté en lecture. La fenêtre des réglages réécrit toute la liste en tableau de tables en ligne, ce qui perd les commentaires placés dans la liste.
- `config.default.toml` documente les deux clés. `open = []` tient sur une ligne, comme l'exige la complétion (`option_lines`, `src/config/edit/mod.rs:25`).

Alternative écartée : une table par extension (`[links.open] png = "..."`). Elle répète la commande pour chaque extension et ne laisse pas de place au mode.

## Fenêtre des réglages

- Nouvelle section `SettingsSection::Links`, après `Selection`.
- L'interrupteur est en tête, sur le modèle de `quick_terminal_switch` (`src/settings/view/mod.rs:337`). Les règles restent modifiables quand il est désactivé, puisqu'elles servent aussi aux liens `file:`.
- En dessous, un tableau dans `src/settings/view/open_rules.rs` : extensions, commande, mode, bouton de suppression, puis un bouton d'ajout. Une aide courte, en petit, rappelle `{file}`, `{line}` et `{column}`.
- `Value` (`src/settings/model.rs:76`) gagne une variante pour la liste de règles. Une ligne incomplète reste dans la vue et n'est écrite qu'une fois valide.
- Textes dans tous les fichiers de `i18n/`.

## Tests

- `paths` : formes `:ligne:colonne`, `grep -n`, guillemets, `\ `, ponctuation, ligne repliée, caractères larges, commandes SSH.
- `path_lookup` : ordre des répertoires, dossier et fichier absent refusés, seule la dernière demande traitée.
- `signals` et `timeline` : `cwd` et `env`, ordre sur l'écran alternatif, mauvais jeton, valeur avec `;`, répertoires avec espaces et caractères non ASCII, shell sans `cwd`, rejeu du journal.
- `shell_integration` : signaux réellement émis par zsh, bash et fish.
- `editor` : ordre de choix, table des éditeurs, remplacement des marqueurs, nom de fichier hostile.
- Panneaux : choix de l'axe, repli sur l'autre axe puis l'onglet, confirmation de fermeture, relecture de `PaneLayout` sans `editor`.
- Configuration et réglages : lecture, erreurs, écriture, disposition du tableau.

## Documentation

- `docs/en` et `docs/fr` : `images-and-links.md`, `configuration.md`, `tabs-and-panes.md` (fermeture), index.
- `README.md` et `README.fr.md` : fonctionnalités et comparaison, après vérification des autres terminaux.
- `docs/dev/architecture.md` (modules, threads, liens, signaux) et `docs/dev/decisions.md`.
- Un changeset `feature`, et un `change` pour l'ouverture des liens `file:`.

## Découpage en tâches d'implémentation

- [#341](https://github.com/marmotz/graphene-term/issues/341) : Répertoire de chaque bloc
- [#359](https://github.com/marmotz/graphene-term/issues/359) : Répertoire d'arrivée et variables d'éditeur du shell
- [#360](https://github.com/marmotz/graphene-term/issues/360) : Configuration `[links]`
- [#361](https://github.com/marmotz/graphene-term/issues/361) : Détection des chemins dans une ligne
- [#362](https://github.com/marmotz/graphene-term/issues/362) : Choix de l'application et commande de l'éditeur
- [#363](https://github.com/marmotz/graphene-term/issues/363) : Panneau d'éditeur
- [#364](https://github.com/marmotz/graphene-term/issues/364) : Chemins cliquables et liens `file:`
- [#365](https://github.com/marmotz/graphene-term/issues/365) : Section « Liens » des réglages
