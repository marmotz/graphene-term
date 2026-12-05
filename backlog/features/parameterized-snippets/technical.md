# Snippets paramétrés : conception technique

Décisions produit : [overview.md](overview.md).

## État actuel

- **Palette** (`src/renderer/chrome/command_palette.rs`, pure). Une entrée (`Entry`, ligne 74) porte un `Command` (ligne 62 : `Action`, `Tab`, `Pane`, `Secret`), un libellé et un raccourci affiché à droite. `entries` (ligne 228) liste les actions disponibles, puis les onglets et leurs panes. `refilter` (ligne 438) fait la recherche floue (nucleo) sur le **libellé seul**. `Outcome::Run(Command)` (ligne 296) est `Copy`.
- **Ouverture et exécution** : `Session::open_palette` (`src/app/overlays.rs:95`) construit le contexte et les entrées ; `palette_outcome` (ligne 448) exécute la commande choisie. Les overlays sont l'enum `Overlay` (`src/app/mod.rs:135`) : `Confirm`, `Palette`, `RenameTab`, `Menu`, `Art`. Ils sont dessinés par la couche interface (`src/renderer/chrome/scene.rs:67`), sans egui. La saisie mono-ligne est partagée par `chrome/text_field.rs`.
- **Insertion** : `Session::paste_text` (`src/app/copy_paste.rs:27`) envoie le texte à chaque pane de `Workspace::input_targets` (la diffusion comprise). `Pane::send_paste` (`src/terminal/pane.rs:667`) l'encadre par `paste_bytes` (`src/input/mod.rs:295`) : collage protégé quand le programme l'a demandé (`\x1b` retirés), sinon les `\n` deviennent `\r`. Au prompt, zsh, bash et fish activent le collage protégé : le texte est inséré au curseur sans être exécuté.
- **Dossier courant** : `Terminal::current_dir` (`src/terminal/mod.rs:571`) lit `/proc` en local, ou demande au serveur et attend sa réponse (`Connection::current_dir`, `src/mux/client.rs:739`). `title_dir` (ligne 583) lit sans attendre, depuis un cache.
- **Actions et raccourcis** : `Action` (`src/input/mod.rs:17`), `Action::ALL` (ligne 78) pour la palette, ids (ligne 168), libellés (ligne 229). La table par défaut est `DEFAULTS` (`src/input/keybindings.rs:154` pour la palette) ; `Ctrl+Shift+S` y est libre.
- **Configuration** : `Config` (`src/config/mod.rs:69`), une section par struct. Écritures en gardant le texte : `ConfigEdit` (`src/config/edit/mod.rs:149`) et `Change::Set(path, Value)` (`src/settings/model.rs:99`). Le watcher (`src/config/watcher.rs:61`) surveille le dossier de config et `themes/`, sans récursion.
- **Onglet réglages** : sections `SettingsSection` (`src/i18n.rs:176`), corps dessiné par `View::section_body` (`src/settings/view/mod.rs:290`). L'éditeur de thèmes sert de modèle : ses changements sont des `ThemeOp` (`src/settings/model.rs:107`), écrits par `write_theme_op` (`src/settings/mod.rs:490`), avec confirmation avant suppression (`theme_editor.rs:117`).
- **Fichiers** : `write_atomic` (`src/platform/atomic_file.rs:13`). La date locale vient de `localtime_r` (`src/easter_eggs/special_days.rs:6`). Aucune dépendance de boîte de dialogue de fichiers (pas de `rfd`).

## Format des fichiers

Fichiers `*.toml` d'un dossier de snippets, sous-dossiers compris ; les autres fichiers sont ignorés.

Un seul snippet : clés à la racine. Le nom est celui du fichier sans extension, sauf si `name` est donné.

```toml
# snippets/docker/exec.toml
description = "Shell in a running container"
tags = ["docker"]
command = "docker exec -it {{container}} {{shell}}"
author = "Jane"            # optionnel
url = "https://…"          # optionnel
mail = "jane@example.com"  # optionnel
updated = 2026-12-05       # date TOML, écrite par l'éditeur

[params.shell]
default = "sh"
description = "Shell to start"
```

Plusieurs snippets : un tableau `[[snippets]]`, `name` obligatoire.

```toml
[[snippets]]
name = "rebase-last"
command = "git rebase -i HEAD~{{n}}"

[snippets.params.n]
default = "3"
```

- `command` est obligatoire ; une chaîne TOML multi-ligne (`"""…"""`) donne un snippet multi-ligne.
- Un fichier qui mêle `command` à la racine et `[[snippets]]` est invalide en entier.
- Dans un fichier `[[snippets]]`, un snippet sans `name` est ignoré (décision produit), même s'il est seul.
- Clés inconnues : ignorées, signalées comme avertissement par l'éditeur.

### Paramètres

- Un paramètre est `{{nom}}`, espaces tolérés autour du nom (`{{ n }}`), nom en `[A-Za-z_][A-Za-z0-9_-]*`. Toute autre suite de `{{` reste du texte : pas de caractère d'échappement à apprendre, et `${{ … }}` des fichiers GitHub Actions passe tel quel quand son contenu n'est pas un nom.
- Champs du formulaire dans l'ordre de première apparition ; un nom répété n'a qu'un champ.
- Un paramètre utilisé mais non déclaré dans `[params]` a un champ vide, sans aide. Un paramètre déclaré mais absent de la commande est signalé par l'éditeur.

## Module `snippets`

Nouvelle famille `src/snippets/`, à côté de `theme` qui gère aussi ses propres fichiers TOML. Ajoutée au tableau **Modules** de `docs/dev/architecture.md`.

| Module          | Rôle |
|-----------------|------|
| `mod.rs`        | `Snippet { name, command, description, tags, author, url, mail, updated, params, origin }`, `Param { name, default, description }`, `Origin { Global, Dir(PathBuf) }` (pur) |
| `file.rs`       | lecture d'un fichier : forme racine ou `[[snippets]]`, erreurs et avertissements par snippet (pur, texte en entrée) |
| `template.rs`   | repérage des `{{nom}}`, liste ordonnée des paramètres, remplissage (pur) |
| `discovery.rs`  | dossiers à charger pour un dossier courant, parcours récursif, résolution des noms (le plus proche gagne) |
| `edit.rs`       | écritures de l'éditeur avec `toml_edit` (texte et commentaires gardés) et `write_atomic` |

Écartés : `config::snippets`, car la famille `config` ne traite que `config.toml` et ses migrations ; un module à la racine de `src/`, interdit par `AGENTS.md`.

### Chargement

Tout est relu **à l'ouverture de la palette** et de la section de l'éditeur, sans cache ni watcher.

- Les fichiers sont petits ; la remontée coûte quelques `stat` par niveau.
- Écarté : étendre le watcher, car il faudrait surveiller récursivement des dossiers de projets qui changent avec le dossier courant de chaque pane. Un fichier édité à la main est donc pris en compte à la prochaine ouverture, sans délai.

### Découverte (`discovery.rs`)

Pour le dossier courant `cwd` du pane actif (`Terminal::current_dir`, la valeur fraîche plutôt que le cache du titre) :

1. Pour chaque ancêtre `a` de `cwd`, de `cwd` à `/` : `a/.graphene/snippets/` s'il existe et si `snippets.project` vaut `true`.
2. Pour chaque dossier de `snippets.folders` qui est un **dossier de snippets** (il n'a pas de `.graphene/snippets/`) et dont `cwd` est un descendant : chargé au niveau de ce dossier. Un dossier de projet de cette liste n'ajoute rien : l'étape 1 le trouve déjà.
3. Le dossier global `<config_dir>/snippets/`.

Priorité : un niveau plus profond gagne, puis le global. Deux snippets de même nom à un même niveau : le premier dans l'ordre des chemins triés gagne, l'éditeur signale le doublon. Sans dossier courant lisible (`None`), seul le global est chargé.

Le parcours suit les liens symboliques, garde les chemins canoniques déjà vus pour éviter les boucles, et ignore les dossiers illisibles (`debug`). Un fichier invalide est ignoré par la palette avec un `warn` dans le journal ; l'éditeur montre son erreur.

## Palette

- `Command::Snippet(usize)` : index dans la liste des snippets résolus. La liste est gardée par l'overlay : `Overlay::Palette` devient `Palette { palette, snippets: Vec<Snippet> }`.
- `Entry` reçoit `keywords: String` (description et tags). `refilter` cherche sur `libellé + "\u{1f}" + keywords` et garde pour le surlignage les seuls indices du libellé.
- Libellé : le nom du snippet. À droite, à la place du raccourci : `global`, ou le dossier du niveau abrégé (`~/dev/api`). Les snippets viennent après les actions, avant les onglets.
- Nouvelle action `Action::Snippets` (id `snippets`, `Ctrl+Shift+S`) : ouvre la palette avec les seuls snippets. Comme `CommandPalette`, elle n'est pas dans `Action::ALL`. Une entrée **Insérer un snippet** n'est donc pas listée ; les snippets le sont directement.
- Les snippets n'entrent pas dans le fichier des actions récentes (`palette-recent`) en V1 : ses ids sont des ids d'action.

## Formulaire

Nouvel overlay `Overlay::SnippetForm(SnippetForm)`, module pur `src/renderer/chrome/snippet_form.rs`, dessiné par `chrome/scene.rs` comme la palette.

- Mise en page centrée comme la palette (`MAX_WIDTH`, `TOP`, `PADDING`). En haut, le nom du snippet et sa description en texte secondaire. Puis une ligne par paramètre : nom, champ `TextField` pré-rempli avec le défaut, aide en petit sous le champ. En bas, l'aperçu de la commande remplie, sur plusieurs lignes au besoin, tronqué à quelques lignes.
- Touches : `Tab` / `Shift+Tab` changent de champ, `Entrée` insère, `Échap` ferme sans rien insérer. Le clic choisit un champ. L'IME passe par le champ actif, comme pour la palette (`ime_area`).
- Un snippet sans paramètre est inséré dès qu'on le choisit, sans formulaire.
- Insertion : `Session::paste_text(&filled)`, donc au curseur au prompt, comme un collage ailleurs, et vers tous les panes de la diffusion. Le texte est le même pour tous : les snippets sont résolus depuis le pane actif.
- Multi-ligne sans collage protégé : envoyé tel quel (décision du 2026-12-05), les lignes s'exécutent une à une, comme un collage ordinaire.

## Configuration

Section `[snippets]` dans `Config` et `config.default.toml` :

| Clé       | Défaut | Rôle |
|-----------|--------|------|
| `project` | `true` | charger les `.graphene/snippets/` des projets |
| `folders` | `[]`   | dossiers ajoutés dans l'éditeur, écrits par lui |

Le dossier global est fixe : `<config_dir>/snippets/`. Écarté : une clé pour le déplacer, non retenue (décision du 2026-12-05).

## Éditeur (onglet réglages)

Nouvelle `SettingsSection::Snippets`, module `src/settings/view/snippets.rs`, modèle des opérations `SnippetOp` dans `settings/model.rs`, écrites par `snippets::edit` comme `write_theme_op`.

- **En haut**, l'interrupteur `project` avec son libellé, au-dessus du reste.
- **Racines**, dans un arbre à gauche : Global ; chaque dossier de projet trouvé depuis les panes de la fenêtre (`title_dir`, sans attendre le serveur, dédoublonné) ; les dossiers de `snippets.folders`. Pour un projet, la racine affichée est son `.graphene/snippets/`.
- **Ajouter un dossier** : un champ texte (`~` développé) et un bouton. Le chemin doit exister. S'il contient `.graphene/snippets/`, c'est un projet, sinon un dossier de snippets. Il est ajouté à `snippets.folders`, et retiré par un bouton de sa ligne. Écarté : une boîte de dialogue de fichiers (`rfd`), nouvelle dépendance et portail XDG pour un usage rare.
- **Créer `.graphene/snippets/`** dans le dossier courant du pane actif, quand il n'en a pas.
- **Opérations** : créer, renommer, supprimer un dossier ou un fichier ; ajouter, modifier, supprimer un snippet. Suppression confirmée comme pour un thème.
- **Formulaire d'un snippet** : nom, commande (zone multi-ligne), description, tags, auteur, URL, mail, puis la liste des paramètres détectés dans la commande, avec défaut et aide. `updated` est mis à la date locale du jour à chaque enregistrement. `local_now` quitte `easter_eggs` pour `platform` afin d'être partagé.
- **Passage à plusieurs snippets** : ajouter un snippet à un fichier de forme racine le réécrit en `[[snippets]]` ; le premier reçoit `name` = nom du fichier s'il n'en avait pas, pour garder son nom.
- **Problèmes** : erreurs de fichier, snippets sans `name`, doublons, paramètres déclarés mais inutilisés, affichés près du fichier concerné, comme `theme_errors`.

## Conséquences

- `Overlay::Palette` change de forme : `palette_layout`, `overlay_press` et le routage des touches (`src/app/overlays.rs`, `keyboard.rs`) suivent.
- `Action::Snippets` : tests de `Action::ALL` (`src/input/mod.rs:494`), table des raccourcis, page des raccourcis de l'onglet réglages.
- i18n : libellés (action, section, champs, origine `global`, messages d'erreur) dans les neuf fichiers de `i18n/`.
- Documentation, selon `AGENTS.md` : nouvelle page `docs/en/snippets.md` et `docs/fr/snippets.md` et les deux index, `configuration.md` (`[snippets]`), `keybindings.md` (`Ctrl+Shift+S`), `tabs-and-panes.md` (palette), `README.md` / `README.fr.md` (Features, et Comparison après vérification des autres terminaux), `docs/dev/architecture.md` (famille `snippets`, overlay).
- Changeset `feature`.
- Aucune migration : la section `[snippets]` est ajoutée commentée par la complétion de `config.toml`.

## Tests

- `template.rs` : repérage, noms répétés, espaces, `{{` qui ne sont pas des paramètres, remplissage.
- `file.rs` : forme racine, `[[snippets]]`, nom par défaut, `name` manquant, fichier mixte, multi-ligne, date.
- `discovery.rs` (dossiers temporaires) : remontée complète, `project = false`, dossier de snippets de `folders` sous et hors du `cwd`, priorités et doublons, lien symbolique en boucle.
- `command_palette.rs` : recherche sur description et tags, surlignage limité au libellé, ordre des entrées, mode snippets seuls.
- `snippet_form.rs` : champs, touches, aperçu, mise en page (formes dessinées).
- `edit.rs` : création, modification avec commentaires gardés, passage à `[[snippets]]`, `updated`.
- Onglet réglages : rendu de la section (formes dessinées), comme les sections existantes.

## Découpage en tâches d'implémentation

1. [#395](https://github.com/marmotz/graphene-term/issues/395) : format, paramètres, découverte et section `[snippets]`.
2. [#396](https://github.com/marmotz/graphene-term/issues/396) : snippets dans la palette, `Ctrl+Shift+S`, insertion sans paramètre (dépend de #395).
3. [#397](https://github.com/marmotz/graphene-term/issues/397) : formulaire des paramètres (dépend de #396).
4. [#398](https://github.com/marmotz/graphene-term/issues/398) : écritures des fichiers de snippets (dépend de #395).
5. [#400](https://github.com/marmotz/graphene-term/issues/400) : éditeur dans l'onglet réglages (dépend de #398).
