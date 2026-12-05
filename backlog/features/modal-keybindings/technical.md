# Conception technique : raccourcis modaux et enchaînés

Voir [overview.md](overview.md).

## Existant

- La table des raccourcis est `Keybindings` (`src/input/keybindings.rs:340`) :
  `HashMap<Shortcut, Action>` construite par `Keybindings::new` (`:356`) à partir de
  `DEFAULTS` (`:97`) puis des entrées `[keybindings]` de `keybindings.toml`. Un
  `Shortcut` est une touche (`KeyId`) et des modificateurs (`:36`).
- `Keybindings::action` (`:400`) traduit un événement clavier en action en essayant
  plusieurs `Shortcut` candidats dans l'ordre : chiffre physique, touche nommée,
  caractère tapé, chiffre physique sous `Ctrl` (AZERTY), lettre physique (claviers non
  latins). `Shortcut::from_event` (`:250`) est l'inverse, utilisé par la capture des
  paramètres.
- `Action` (`src/input/mod.rs:17`) est `Copy` ; `Action::id` / `from_id` (`:126`, `:178`)
  donnent le nom utilisé dans le fichier. `parse_binding` (`keybindings.rs:328`) valide
  une entrée.
- `Session::key_press` (`src/app/keyboard.rs:133`) route une touche : overlays
  (`Overlay`, `src/app/mod.rs:135`), glisser de pane, pane en attente (`-E`), barre de
  recherche (`search_key`, `:362`), puis `keybindings.action`. `FocusPane` passe avant
  l'éditeur (`:213`). Sinon `deliver_key` (`:477`) appelle `input::resolve_key`
  (`src/input/mod.rs:256`) : commandes de l'éditeur de prompt d'abord, puis raccourci,
  puis saisie. Seule une saisie écrite au programme doit son relâchement
  (`Delivery::written`, `press_sent`).
- `Keybindings` est un champ de `Session` (`src/app/mod.rs:251`), donc par fenêtre,
  reconstruit au rechargement de la configuration (`src/app/refresh.rs:147`). Le serveur
  mux n'en sait rien.
- `keybindings.toml` est lu par `Config::parse_keybindings` (`src/config/mod.rs:234`) :
  seule la table `keybindings` est connue à la racine, chaque entrée passe par
  `reader.rs:264`. `Config.keybindings` est un `BTreeMap<String, String>`
  (`src/config/mod.rs:81`). Le modèle commenté vient de `keybindings.default.toml`,
  complété par `complete_keybindings_defaults` (`src/config/edit/completion.rs:28`).
- Les échéances (clignotement, animations) sont combinées dans `about_to_wait`
  (`src/app/application.rs:788`) par `earliest(...)`.
- La palette lit `keybindings.label(action)` (`src/renderer/chrome/command_palette.rs:241`).
- Les paramètres capturent un `Shortcut` (`Capture`, `src/settings/view/mod.rs:175` ;
  `captured_key`, `src/settings/view/shortcuts.rs:55`) et écrivent des `Change`
  (`src/settings/model.rs:99`).

## Format du fichier

```toml
[keybindings]
"Ctrl+A V" = "split_right"          # séquence : touches séparées par une espace
"Ctrl+A R" = "switch_mode:resize"   # entrer dans un mode
"Ctrl+Shift+T" = "none"             # libérer une touche pour en faire un préfixe
"Ctrl+Shift+T X" = "close_tab"

[modes.resize]
"Left" = "resize_pane_left"
"H" = "resize_pane_left"
"Enter" = "exit_mode"

[modes.git]                         # mode de l'utilisateur
"S" = "split_down, exit"            # ", exit" : sortir du mode après l'action
"R" = "switch_mode:resize"          # remplace le mode actif
```

Règles, vérifiées à la lecture et signalées comme erreurs de configuration (la liaison
fautive est ignorée, le reste du fichier s'applique) :

- **Séquence** : un ou plusieurs `Shortcut` séparés par une espace. L'espace n'est jamais
  une touche (on écrit `Space`), donc pas d'ambiguïté. `Escape` est refusé dans une
  séquence (il l'annule).
- **Conflit préfixe** : une séquence dont un préfixe est déjà lié (par défaut ou par le
  fichier) est refusée, ainsi qu'un raccourci simple qui est le préfixe d'une séquence
  liée. Pour faire de `Ctrl+Shift+T` un préfixe, il faut d'abord `"Ctrl+Shift+T" = "none"`.
  En cas de conflit entre deux entrées du fichier, la plus longue est refusée.
- **Mode** : nom en `[a-z0-9_]+`. `[modes.<nom>]` ne contient que des touches simples
  (une séquence y est une erreur). `Escape` y est refusé (il sort toujours). Une valeur
  est une action, `switch_mode:<nom>`, `exit_mode` ou `none` (retire une touche d'un mode
  intégré), suivie au besoin de `, exit`.
- `switch_mode:<nom>` doit désigner un mode intégré ou déclaré dans le fichier.
- `exit_mode` hors d'un mode n'a pas d'effet (accepté, comme `quit_quick_terminal` dans
  une fenêtre ordinaire).

Le délai et l'aide vont dans `config.toml`, section `[keyboard]` existante :

```toml
# [keyboard]
## Time to type the next key of a shortcut sequence, in milliseconds; 0 waits forever.
# sequence_timeout_ms = 1000
## Delay before the list of the next keys of a sequence or mode is shown, in milliseconds; 0 shows it at once.
# key_hints_delay_ms = 500
```

Alternatives écartées : séparateur `>` comme Ghostty (`>` est aussi une touche,
`Ctrl+>`) ; table inline `{ action, exit }` (plus verbeuse, rompt le format « chaîne →
chaîne » du fichier) ; table `["switch_mode:resize"]` (guillemets obligatoires en TOML).

## Modèle (`src/input/keybindings.rs`)

- `KeySequence(Vec<Shortcut>)`, avec `parse` (découpe sur les espaces, chaque morceau par
  `Shortcut::parse`) et `label` (labels joints par une espace : `Ctrl+A V`).
- `Command` : ce qu'une liaison déclenche, `Copy` :
  `Action(Action) | SwitchMode(ModeId) | ExitMode`. `ModeId` est l'indice du mode dans
  la table. `Action` reste inchangé : un nom de mode est une chaîne, le garder hors
  d'`Action` évite de perdre `Copy` et de toucher à `Action::ALL`, aux libellés et au
  fichier des actions récentes de la palette.
- Arbre des séquences : `HashMap<Shortcut, Node>` avec
  `enum Node { Leaf(Command), Branch(HashMap<Shortcut, Node>) }`. Les raccourcis simples
  actuels sont des `Leaf` au premier niveau : une seule structure, et le conflit préfixe
  se voit à l'insertion (insérer sous un `Leaf`, ou un `Leaf` sur une `Branch`).
- `Mode { name, builtin, keys: HashMap<Shortcut, ModeBinding> }`,
  `ModeBinding { command: Command, exit: bool }`. Les modes intégrés viennent d'une
  constante `DEFAULT_MODES` ; une table `[modes.<nom intégré>]` les modifie entrée par
  entrée, comme `[keybindings]` modifie `DEFAULTS`.
- Extraction des candidats : la logique de `Keybindings::action` devient
  `fn candidates(key, physical, mods) -> impl Iterator<Item = Shortcut>` (même ordre,
  mêmes replis AZERTY et non latins), puis une recherche dans une table donnée. Elle sert
  à l'arbre, aux modes et à la barre de recherche, sans dupliquer les replis.
- Recherche :
  - `Keybindings::step(&self, pending: &[Shortcut], event) -> Step` avec
    `enum Step { Run(Command), Pending(Shortcut), None }`.
  - `Keybindings::mode_step(&self, mode: ModeId, event) -> Option<ModeBinding>`.
  - `action()` reste pour la barre de recherche et les appels existants : `Run(Action)`
    au premier niveau.
- `shortcuts(action)` / `label(action)` rendent des `KeySequence` (la palette et les
  paramètres affichent `Ctrl+A V`). `Keybindings::modes()` liste les modes pour la
  palette, l'aide et les paramètres.
- Nouvelles actions, ajoutées à `Action`, `ALL`, aux libellés (en, fr) et à la liste du
  fichier par défaut :
  - `ScrollLineUp` / `ScrollLineDown` (`scroll_line_up`, `scroll_line_down`) : le mode
    Défilement en a besoin. `Pane::scroll_line(n)` réutilise `Pane::scroll` comme
    `scroll_page` (`src/terminal/pane.rs:522`).
  - `MoveTabLeft` / `MoveTabRight` (`move_tab_left`, `move_tab_right`) : le mode Onglets
    les demande. `Workspace::move_tab` existe déjà (`src/workspace/mod.rs:476`).
  - Aucun raccourci simple par défaut pour ces quatre actions.

## Modes intégrés (`DEFAULT_MODES`)

| Mode     | Touches                                                                                |
|----------|-----------------------------------------------------------------------------------------|
| `resize` | flèches et `H` `J` `K` `L` : `resize_pane_*` ; `=` : `equalise_panes` ; `Enter` : `exit_mode` |
| `panes`  | flèches et `H` `J` `K` `L` : `focus_pane_*` ; `V` : `split_right` ; `S` : `split_down` ; `X` : `close_pane` ; `Z` : `toggle_zoom` ; `Tab` : `next_pane` ; `R` : `switch_mode:resize` ; `Enter` : `exit_mode` |
| `tabs`   | `Left` `Right` `H` `L` : `previous_tab` / `next_tab` ; `Shift+Left` `Shift+Right` : `move_tab_*` ; `T` : `new_tab` ; `W` : `close_tab` ; `N` : `rename_tab, exit` ; `1`...`9` : `go_to_tab_N, exit` ; `Enter` : `exit_mode` |
| `scroll` | `Up` `Down` `K` `J` : `scroll_line_*` ; `PageUp` `PageDown` : `scroll_page_*` ; `Home` `End` : `scroll_to_top` / `scroll_to_bottom` ; `[` `]` : `previous_block` / `next_block` ; `Enter` : `exit_mode` |

Aucun n'est lié à une touche par défaut (opt-in) ; ils sont accessibles par la palette.

## État et routage (`src/app/keyboard.rs`)

- Nouveau champ de `Session` : `keys: KeyState`, avec
  `enum KeyState { Normal, Pending { keys: Vec<Shortcut>, since: Instant }, Mode { id: ModeId, since: Instant } }`.
  Par fenêtre : le mode survit au changement de pane, comme décidé.
- Dans `key_press`, une étape entre le pane en attente (`-E`) et `search_key` :
  - `Pending` : `Escape` annule ; sinon `step(keys, event)`. `Run` exécute la commande et
    revient à `Normal` ; `Pending` allonge la séquence ; `None` annule et avale la touche.
  - `Mode` : `Escape` sort ; sinon `mode_step`. Une liaison exécute sa commande, puis sort
    si `exit` ; une touche sans liaison est avalée.
  - `Normal` : `step(&[], event)` ; un `Pending` ouvre la séquence.
  - Avalée veut dire jamais passée à `deliver_key` : aucun octet écrit, aucun relâchement
    dû (`release_targets` ne trouve rien), aucune diffusion (broadcast).
  - Une touche de modificateur seule (`closes_hold`, `:579`) ne change pas l'état.
- Le premier niveau passe avant `search_key` et avant les commandes de l'éditeur de prompt
  : un préfixe configuré l'emporte, c'est un choix explicite de l'utilisateur. Un
  `Leaf` du premier niveau garde le chemin actuel (`deliver_key` avec
  `is_shortcut = true`), pour ne rien changer aux raccourcis simples (priorité de
  l'éditeur en mode riche, `FocusPane`).
- `run_command(Command)` : `Action` passe par `run_action` (`:27`) ; `SwitchMode`
  remplace l'état par `Mode` ; `ExitMode` revient à `Normal`.
- Sortie forcée vers `Normal` : ouverture d'un overlay (palette, dialogue, menu),
  affichage de l'onglet des paramètres, perte du focus de la fenêtre (comme
  `forget_sent_keys`), rechargement de la configuration qui supprime le mode actif.
- Délai : `Session::keys_tick(now) -> Option<Instant>` dans `about_to_wait`
  (`src/app/application.rs:788`). Échéance d'abandon de `Pending` à
  `since + sequence_timeout_ms` (aucune si 0), échéance d'affichage de l'aide à
  `since + key_hints_delay_ms`. Chaque changement d'état demande un redessin.

## Affichage (`src/renderer/chrome/key_hints.rs`)

Nouveau module pur (calcul des rectangles, sans GPU), de la famille `renderer`, comme
`tooltip.rs` et `badge.rs`. Il est dessiné par la scène de l'interface, au-dessus des
panes, sous les overlays.

- **Badge** : coin bas droit de la zone des panes, texte de l'interface. Il affiche le nom
  du mode (libellé traduit pour un mode intégré, nom brut sinon) ou les touches déjà
  tapées (`Ctrl+A …`). Couleurs du thème de la barre d'onglets.
- **Aide des touches** : passé le délai, un panneau centré en bas de la zone des panes,
  sur une ou plusieurs colonnes. Une ligne par suite possible : touche puis libellé de la
  commande (libellé de l'action, « Mode X », « Quitter le mode »). Il est tronqué à la
  hauteur disponible, avec `…`. Couvert par des tests sur les rectangles calculés.

## Palette

- Une entrée « Entrer dans le mode X » par mode (intégrés et utilisateur), exécutée par
  `run_command(Command::SwitchMode)`. La palette accueille un nouveau type d'entrée à
  côté des actions et des onglets.
- Le raccourci affiché est la première `KeySequence` liée (`label` rendu en séquence).
- Le fichier des entrées récentes garde un identifiant stable : `switch_mode:<nom>`.

## Paramètres (`src/settings/view/shortcuts.rs`)

- **Saisie d'une séquence** : `+` lance une capture qui accumule les touches en puces ;
  `Enter` valide, `Escape` annule, une seule touche suivie d'`Enter` donne un raccourci
  simple. Une séquence qui finit par `Enter` ne peut donc pas être saisie ici : elle reste
  possible dans le fichier (limite assumée). `Capture::Bind` garde les touches déjà
  saisies. « Trouver un raccourci » reste une capture d'une touche.
- **Conflits** : le conflit préfixe est affiché comme le conflit actuel (`Conflict`,
  `src/settings/view/mod.rs:186`), avec un message propre ; il n'offre pas « Remplacer »,
  seulement « Annuler », puisque la règle est le refus.
- **Modes** : sous la liste des actions, une sous-section « Modes ». Chaque mode est
  repliable et liste ses touches avec la même rangée (puces, `+`, ×) que les actions,
  plus une case « sortir après » par touche. Boutons « Nouveau mode », « Renommer » et
  « Supprimer » pour les modes de l'utilisateur ; « Rétablir » pour un mode intégré
  modifié. Le renommage réécrit aussi les `switch_mode:<ancien>` du fichier.
- Les écritures passent par `Change` sur `keybindings.toml`
  (`["modes", "<nom>", "<touche>"]`) ; `SettingsModel` gagne la lecture de
  `Config.modes`.
- Les deux délais de `[keyboard]` apparaissent dans la section Clavier existante.

## Configuration (`src/config/`)

- `Config` gagne `modes: BTreeMap<String, BTreeMap<String, String>>` et
  `keyboard.sequence_timeout_ms` / `keyboard.key_hints_delay_ms` (`u32`, avec un
  plafond à fixer à l'implémentation).
- `Config::parse_keybindings` accepte la table `modes` à la racine et lit chaque
  `[modes.<nom>]` comme `[keybindings]`, avec `parse_mode_binding`. Les règles
  inter-tables (préfixe, mode inconnu) sont vérifiées après la lecture des deux tables,
  par une fonction de `keybindings` qui rend les entrées refusées et leur raison, pour
  que l'erreur porte la position de la clé.
- `keybindings.default.toml` documente la syntaxe des séquences, `switch_mode:`,
  `exit_mode`, `, exit`, et contient les modes intégrés en commentaire
  (`# [modes.resize]`...). `complete_with` doit savoir compléter ces tables commentées :
  à vérifier et tester (test existant `default_keybindings_text_is_complete_with_an_active_header`,
  `completion.rs:803`).
- `--prune-config` (`src/config/edit/prune.rs`) : vérifier son traitement de
  `[keybindings]` et l'étendre aux tables `[modes.*]`.

## Conséquences

- Aucun changement pour qui ne configure rien : pas de préfixe par défaut, les raccourcis
  simples gardent leur chemin.
- Le hotkey global du quick terminal (`src/platform/hotkey/`) reste un `Shortcut` simple :
  une séquence y est refusée (erreur de valeur).
- `ToggleBroadcastAll` : les touches d'une séquence ou d'un mode ne sont jamais
  diffusées, puisqu'elles n'atteignent pas `deliver_key`.
- Le mux n'est pas touché : l'état est côté fenêtre.

## Documentation

- `docs/en/keybindings.md` et `docs/fr/keybindings.md` : sections « Sequences » et
  « Modes » (syntaxe, règles de conflit, modes intégrés, `exit_mode`, `, exit`, aide des
  touches), actions ajoutées.
- `docs/{en,fr}/configuration.md` : les deux clés de `[keyboard]`.
- `docs/{en,fr}/tabs-and-panes.md` : renvoi vers les modes Panes, Resize et Onglets.
- `README.md` / `README.fr.md` : Features ; tableau Comparison (key tables de Ghostty
  1.3 et de WezTerm, à vérifier pour les autres colonnes).
- `docs/dev/architecture.md` : `renderer/chrome/key_hints.rs` et l'état des touches de
  `app/keyboard.rs`. `docs/dev/decisions.md` : séquences dans l'arbre des raccourcis,
  `Command` hors d'`Action`, refus du conflit préfixe.
- `config.default.toml`, `keybindings.default.toml`.

## Tests

- `keybindings` : analyse des séquences et des modes (syntaxe, `, exit`, `Escape`
  refusé, séquence dans un mode refusée) ; conflits préfixe dans les deux sens et avec
  les défauts ; `step` sur une séquence de trois touches ; replis AZERTY et non latins
  conservés par `candidates` (les tests actuels doivent passer tels quels) ; modes
  intégrés modifiés et `none` dans un mode ; `switch_mode:` vers un mode inconnu.
- `app/keyboard` : transitions de `KeyState` (touche avalée sans relâchement dû, `Escape`,
  délai, sortie sur overlay ou perte de focus, `switch_mode` dans un mode, `exit`).
- `key_hints` : rectangles du badge et du panneau, troncature.
- Configuration : lecture de `[modes.*]` et de `[keyboard]`, complétion du fichier par
  défaut, `--prune-config`.
- Paramètres : capture d'une séquence (puces, `Enter`, `Escape`), conflit préfixe,
  gestion des modes.

## Découpage en tâches d'implémentation

1. [#388](https://github.com/marmotz/graphene-term/issues/388) Actions de défilement par ligne et de déplacement d'onglet.
2. [#389](https://github.com/marmotz/graphene-term/issues/389) Séquences et modes dans `keybindings.toml` (modèle, validation, configuration). Dépend de #388.
3. [#390](https://github.com/marmotz/graphene-term/issues/390) Routage des séquences et des modes dans la fenêtre, doc utilisateur. Dépend de #389.
4. [#391](https://github.com/marmotz/graphene-term/issues/391) Badge et aide des touches. Dépend de #390.
5. [#392](https://github.com/marmotz/graphene-term/issues/392) Modes dans la palette. Dépend de #390.
6. [#393](https://github.com/marmotz/graphene-term/issues/393) Saisie des séquences dans les paramètres. Dépend de #389.
7. [#394](https://github.com/marmotz/graphene-term/issues/394) Gestion des modes dans les paramètres. Dépend de #393.
