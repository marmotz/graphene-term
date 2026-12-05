# Conception technique : vue structurée d'une sortie

Voir [overview.md](overview.md).

## Existant

- Une carte est une suite de lignes de vue (`ViewRow`, `src/timeline/view.rs:42`), chacune
  tirée d'une source : `RowSource::Header`, `Output`, `Live` ou `Summary`
  (`src/timeline/view.rs:28`). `Shape` assemble l'en-tête et le corps d'un bloc, avec le
  plafond de hauteur et le défilement interne (`src/timeline/view.rs:116-191`).
- `view::frozen_term` (`src/timeline/view.rs:694`) rend la grille figée d'une source.
  `Frame::capture` (`src/renderer/frame.rs:253`) dessine toute source qui en a une, avec sa
  sélection de texte. La recherche (`src/search/pane_search.rs:288-315`,
  `src/search/mod.rs:149`) et les marques de carte (`src/renderer/frame.rs:582-639`)
  distinguent les sources par un `match`.
- `Block` (`src/timeline/mod.rs:74`) garde la sortie figée dans `output`. `Current`
  (`src/timeline/mod.rs:114`) n'a pas de sortie figée : pendant l'exécution, sa sortie est
  la grille vivante. `finish` (`src/timeline/mod.rs:508`) transforme l'un en l'autre.
- Le `Timeline` est partagé en `Arc<Mutex<_>>` et écrit par le thread PTY (ou le lecteur
  mux). Ordre des verrous : `Term`, puis `Timeline`, puis `ImageStore`.
- `view::prepare` (`src/timeline/view.rs:543`) remet à la largeur du pane, avant chaque
  capture, les seuls blocs affichés.
- `block_actions::text(.., Part::Output)` (`src/timeline/block_actions.rs:91`) rend le
  texte nettoyé de la sortie d'un bloc terminé.
- Le libellé d'un bloc replié est cliquable : `summary_press`
  (`src/terminal/pane.rs:891`), appelé en tête de `left_press`
  (`src/terminal/pane.rs:927`). Sa colonne suit le dernier caractère de la ligne
  (`frame::summary_column`, `src/renderer/frame.rs:155`).
- Le menu contextuel d'un bloc reçoit un `BlockState` (`src/renderer/chrome/context_menu.rs:50`),
  construit dans `src/app/overlays.rs:259`. `Item::Submenu` existe.
- `SearchField` (`src/renderer/chrome/search_field.rs`) est un champ d'une ligne avec
  curseur. Le clavier va à la barre de recherche quand `Pane::search_focused` est vrai
  (`src/app/keyboard.rs:248`).
- Dépendances déjà présentes : `serde`, `serde_json` (sans `preserve_order`), `toml` 1.2.
  Ni YAML ni CSV.

## Module `timeline::structured`

Pur, sans fenêtre ni GPU. Il rejoint la famille `timeline` (blocs de commande).

| Fichier | Rôle |
|---|---|
| `mod.rs` | `Format`, `Data`, `Detection`, constante `WARN_SIZE` |
| `detect.rs` | Reconnaissance du format d'un texte |
| `tree.rs` | `Node` ordonné, lecture JSON / JSON Lines / YAML / TOML, écriture |
| `table.rs` | `Table`, lecture CSV / TSV, typage des colonnes, tri |
| `aligned.rs` | Découpage d'un tableau aligné en colonnes |
| `state.rs` | `ViewState` : nœuds dépliés, tri, filtre |
| `render.rs` | Dessin de la vue dans une grille, et carte des zones cliquables |
| `export.rs` | Conversions vers CSV, JSON, YAML, TOML, Markdown |
| `worker.rs` | Thread d'analyse d'une fenêtre |

```rust
pub enum Format { Json, JsonLines, Yaml, Toml, Csv, Tsv, Aligned }

pub enum Data { Tree(Node), Table(Table) }

pub enum Node {
    Null, Bool(bool), Number(String), String(String),
    Array(Vec<Node>),
    Object(Vec<(String, Node)>), // document order
}

pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
    pub kinds: Vec<ColumnKind>, // Number or Text
}

pub struct Row { pub cells: Vec<String>, pub source: Range<usize> } // byte range in the output
```

- **Ordre des clés** : `Node` implémente `Deserialize` par un visiteur qui garde l'ordre
  d'arrivée. `serde_json` reste sans `preserve_order`, qui changerait l'ordre de tous ses
  `Map` dans l'application.
- **Nombres** : gardés en texte à partir de `i64`, `u64` ou `f64`. Un entier JSON au-delà
  de `u64` perd sa précision. Limite acceptée : `arbitrary_precision` changerait
  `serde_json::Value` partout.
- **YAML** : `serde-saphyr` 2.2 (MIT ou Apache-2.0), fonctions `serialize` et `deserialize`.
  `from_str_multiple` lit les flux à plusieurs documents, montrés comme un tableau de
  documents. Ses budgets d'analyse protègent des documents piégés.
- **CSV** : `csv` 1.4 en lecture et en écriture. `Position::byte` donne la plage source de
  chaque enregistrement, guillemets et sauts de ligne internes compris.

Alternatives écartées : `serde_yaml` (abandonné) ; `saphyr` seul, sans serde (une seconde
conversion vers `Node` à écrire) ; `yaml-rust2` (même raison).

## Détection (`detect.rs`)

Dans cet ordre, sur le texte nettoyé, la première règle qui réussit l'emporte :

| Format | Règle |
|---|---|
| JSON | Premier caractère non blanc `{` ou `[`, tout le texte s'analyse |
| JSON Lines | Au moins deux lignes non vides, chacune un objet ou un tableau JSON |
| CSV / TSV | Au moins deux lignes, séparateur `,` ou tabulation, même nombre de champs (au moins deux) sur tous les enregistrements |
| TOML | Au moins deux lignes, la racine contient au moins une clé, tout le texte s'analyse |
| YAML | Au moins deux lignes, racine liste ou dictionnaire, tout le texte s'analyse |
| Tableau aligné | Voir ci-dessous |

- TOML passe avant YAML : un `clé = valeur` n'est pas du YAML structuré, et un document
  TOML valide est rarement du YAML à racine dictionnaire.
- Une racine YAML scalaire est refusée : presque tout texte est un scalaire YAML valide.
- **Tableau aligné** (`aligned.rs`) : au moins deux lignes ; la première est l'en-tête. Les
  colonnes commencent là où, sur toutes les lignes, un caractère non blanc suit un blanc à
  la même position dans l'en-tête. Au moins deux colonnes, séparées par au moins deux
  espaces dans l'en-tête ; aucun en-tête purement numérique. La dernière colonne prend le
  reste de la ligne (les `COMMAND` de `ps` contiennent des espaces). `ls -l` (sans en-tête)
  et un texte libre échouent.
- La détection garde la `Data` analysée : l'ouverture de la vue est immédiate.

## Thread d'analyse (`worker.rs`)

L'analyse ne se fait ni sous les verrous ni sur le thread d'interface.

- `Block` et `Current` gagnent `structured: Structured { detection: Detection, view:
  Option<StructuredView> }` avec `Detection::{Pending, Queued, Found(Format, Arc<Data>,
  usize), None}`. La taille est celle du texte, en octets.
- **Quand** : après `view::prepare`, `Pane` parcourt les blocs affichés encore `Pending`,
  les passe à `Queued`, extrait leur texte (`block_actions::text`) et l'envoie au thread.
  Seuls les blocs visibles sont analysés, une seule fois.
- **Thread** : un par fenêtre, `std::thread` nommé `structured`, file `mpsc`, arrêté avec
  la fenêtre. Le résultat revient par `UserEvent::Structured(PaneId, BlockId, Detection)`
  (`src/terminal/mod.rs:46`), ignoré si le bloc a été purgé.
- **Commande en cours** : pour le bloc courant, seuls JSON Lines, CSV / TSV et tableau
  aligné sont cherchés, sur le texte de la sortie vivante (lignes de `view::live_part`). Le
  texte est renvoyé au plus toutes les 250 ms tant que des octets arrivent, s'il a changé.
  Un format trouvé reste proposé ; la `Data` est remplacée à chaque nouvelle analyse.
- **Fin de commande** : `finish` déplace `structured` de `Current` à `Block` et repasse la
  détection à `Pending`, pour tous les formats sur la sortie figée. Une vue ouverte reste
  ouverte, avec son état, si le format trouvé est le même.
- **Purge** : un bloc évincé emporte sa `Data`.

Alternative écartée : analyser dans `finish`, sur le thread PTY, qui retarderait la sortie
suivante de plusieurs millisecondes à chaque commande.

## Rendu dans la carte (`render.rs`)

La vue est écrite dans une grille `Term<VoidListener>`, comme une sortie figée :

- Nouvelle source `RowSource::Structured(BlockId)`. Quand la vue est ouverte, le corps du
  `Shape` d'un bloc est cette source au lieu de `Output` ou `Live`. `frozen_term` rend la
  grille de la vue. Plafond, défilement interne, repli, sélection de texte, recherche et
  barre de défilement marchent sans changement ; chaque `match` sur `RowSource` traite
  `Structured` comme `Output`.
- `StructuredView { state: ViewState, grid: Term<VoidListener>, zones: Vec<Zone>, columns:
  usize }`. La grille est redessinée quand l'état, la `Data` ou la largeur change (au même
  endroit que `timeline.reflow` dans `view::prepare`).
- **Couleurs** : couleurs nommées de la palette (`Color::Named`), le thème s'applique. Clés
  en bleu, chaînes en vert, nombres en jaune, `null` et booléens en magenta, en-têtes en
  gras.
- **Arbre** : une ligne par nœud, indentée de deux colonnes par niveau, `▸` / `▾` devant
  un nœud replié ou déplié, `{3}` ou `[12]` après un nœud replié. À l'ouverture : racine et
  premier niveau dépliés.
- **Tableau** : une ligne d'en-tête, `▲` / `▼` sur la colonne triée, nombres alignés à
  droite. La largeur d'une colonne est celle de sa plus longue cellule, réduite
  proportionnellement quand le total dépasse le pane ; une cellule coupée finit par `…`.
- **Ligne de filtre** : première ligne de la vue, `Filtre : ` puis le texte du champ.
- **Zones** : pour chaque ligne de la grille, les plages de colonnes cliquables (`Toggle(path)`,
  `Sort(column)`, `Filter`) et ce que la ligne représente (`Node(path)`, `Row(index)`,
  `Header`), pour les clics et le menu.

Alternative écartée : un widget egui dans la carte, qui demanderait d'y réécrire la
hauteur, le défilement, la sélection et la recherche (choix de l'utilisateur).

## État de la vue (`state.rs`)

- Nœuds dépliés : ensemble de chemins (`Vec<PathStep>`, clé ou index).
- Tri : `Option<(colonne, ordre)>`. Un clic sur l'en-tête passe croissant, décroissant,
  aucun. Une colonne `Number` (toutes ses cellules non vides se lisent comme un nombre) se
  trie numériquement, une colonne `Text` sans casse ; les cellules vides en dernier.
- Filtre : texte du `SearchField`, sans casse. Tableau : lignes dont une cellule contient
  le texte. Arbre : nœuds dont la clé ou la valeur le contient, avec leurs ancêtres,
  dépliés.
- L'état vit avec le bloc, et disparaît quand la vue se ferme : pas de mémoire.

## Bascule

- **Étiquette** dans la dernière ligne de l'en-tête (celle de la commande) : `JSON`,
  `YAML`, `TOML`, `CSV`, `TSV`, `JSONL`, `Tableau`, après le dernier caractère comme le
  libellé du repli. Une ligne trop pleine (prompt de droite) la reçoit sur un fond plein à
  son extrémité droite. Vue ouverte, l'étiquette devient `Texte`.
- Au-delà de `WARN_SIZE` (1 Mio) : l'étiquette porte `⚠`, et une infobulle
  (`src/app/hover.rs`) dit que l'affichage peut être lent.
- Dessin : `RowDecoration` (`src/renderer/frame.rs:582`) gagne `badge: Option<Badge>`,
  dessiné par la scène comme le libellé du repli.
- Clic : `structured_press`, appelé dans `left_press` à côté de `summary_press`.
- `Action::ToggleStructuredView` (`toggle_structured_view`), `Ctrl+Shift+J`, libre dans
  `DEFAULTS` (`src/input/keybindings.rs:97`) et dans le backlog. Il agit sur le bloc
  sélectionné, sinon le dernier bloc terminé, sinon le bloc courant. Sans format trouvé, rien.
- Menu contextuel : `BlockState` gagne `structured: Option<(Format, bool)>` ; entrée
  « Afficher en JSON » (ou le format trouvé) ou « Afficher le texte ».
- Palette de commandes : l'action y figure, comme les autres.

## Interactions dans la vue

- **Clic gauche** sur une zone `Toggle` : déplie ou replie ; sur `Sort` : change le tri ;
  sur `Filter` : donne le clavier au champ. Ailleurs : sélection de texte, comme
  aujourd'hui.
- **Clavier** : `Pane.structured_focus: Option<BlockId>`. Tant qu'il est posé, les touches
  vont au `SearchField` du bloc, comme pour `search_focused`. `Échap`, `Entrée`, un clic
  hors du champ ou la fermeture de la vue rendent le clavier au terminal. Pas d'autre
  navigation au clavier (choix de l'utilisateur).
- **Clic droit** dans la vue : le menu du bloc ajoute, selon la zone sous le pointeur :

| Entrée | Arbre | Tableau |
|---|---|---|
| Copier la valeur | Scalaire du nœud ; JSON compact pour un objet ou un tableau | Cellule |
| Copier la ligne | – | Texte d'origine de l'enregistrement (`Row::source`) |
| Copier le sous-arbre | JSON indenté du nœud | – |
| Copier le chemin | `.items[0].name`, clés non identifiantes en `["a b"]` (syntaxe `jq`) | – |
| Copier tout | Format d'origine | Texte d'origine |
| Exporter ▸ | Formats applicables | Formats applicables |

- **Affiché ou tout** : quand un tri ou un filtre est actif, « Copier tout » et
  « Exporter » sont doublés : « … l'affichage » (lignes filtrées dans l'ordre du tri,
  nœuds filtrés) et « … tout » (données complètes, ordre d'origine). Sans tri ni filtre,
  une seule entrée.

## Export (`export.rs`)

| Vers | Depuis un arbre | Depuis un tableau |
|---|---|---|
| JSON | `serde_json` indenté | Tableau d'objets, clés = en-têtes |
| YAML | `serde_saphyr::to_string` | Liste de dictionnaires |
| TOML | `toml::to_string_pretty`, si la racine est un objet sans `null` | `[[rows]]` |
| CSV | Si l'arbre est tabulaire | Writer `csv` |
| Markdown | Tableau si tabulaire, sinon bloc de code JSON | Tableau, `|` échappés |

- **Tabulaire** : un tableau d'objets aux valeurs scalaires (colonnes = union des clés, dans
  l'ordre de première apparition), ou un tableau de tableaux de scalaires.
- Une conversion impossible n'apparaît pas dans le sous-menu. Les cellules d'un tableau
  restent du texte : pas de typage implicite en JSON, YAML ou TOML.
- Résultat dans le presse-papiers par `set_text` (`src/app/copy_paste.rs`). L'export de
  plusieurs Mio est fait par le thread d'analyse, comme l'analyse.

## Conséquences

- Mux : rien ne change dans le protocole. Une fenêtre reprise relit les sorties, ses blocs
  repartent en `Pending`, vues fermées, ce qui suit « pas de mémoire ».
- Mémoire : une `Data` par bloc détecté et visible au moins une fois, libérée avec le bloc.
  La sortie d'un bloc est bornée par `scrolling_history` : une sortie dont le début a été
  coupé ne s'analyse plus et n'est pas proposée.
- Les libellés (étiquettes, entrées de menu, infobulle, `Filtre`) passent par `Msg`, dans
  les fichiers de `i18n/` de toutes les langues.

## Tests

- Détection : un cas positif et des faux positifs par format (texte libre, `ls -l`,
  `key: value` d'une ligne, CSV aux champs inégaux, YAML scalaire), ordre des règles.
- `Node` : ordre des clés JSON, YAML, TOML ; flux YAML à plusieurs documents ; nombres.
- `Table` : CSV avec guillemets et sauts de ligne, plages source, typage, tri, filtre.
- Tableau aligné : `ps aux`, `docker ps`, `kubectl get pods`, dernière colonne avec espaces.
- Rendu : texte et couleurs de la grille, zones, coupure des colonnes, filtre d'arbre.
- Export : chaque conversion, conversions refusées, affiché et tout.
- Vue : `RowSource::Structured` dans `view::rows`, plafond, repli, passage du bloc courant
  au bloc terminé avec vue ouverte.
- Bascule : clic sur l'étiquette, raccourci, menu ; mise en page vérifiée sur les formes
  dessinées.

## Documentation

- `docs/en/command-blocks.md` et `docs/fr/command-blocks.md` : section « Structured view »
  (formats, bascule, interactions, copies, export, limite).
- `docs/en/keybindings.md` et `docs/fr/` : `toggle_structured_view`, `Ctrl+Shift+J`.
- `README.md` et `README.fr.md` : ligne dans **Features** ; colonne du tableau
  **Comparison** à remplir après vérification des autres terminaux.
- `docs/dev/architecture.md` : module `timeline::structured`, thread `structured`,
  `RowSource::Structured`, `UserEvent::Structured`.
- Changeset `feature`.

## Découpage en tâches d'implémentation

1. [#443](https://github.com/marmotz/graphene-term/issues/443) : détection et analyse (`Node`, `Table`, tableau aligné, `detect`).
2. [#444](https://github.com/marmotz/graphene-term/issues/444) : conversions vers CSV, JSON, YAML, TOML, Markdown. Après #443.
3. [#445](https://github.com/marmotz/graphene-term/issues/445) : détection des blocs affichés hors du thread d'interface. Après #443.
4. [#446](https://github.com/marmotz/graphene-term/issues/446) : vue structurée dans la carte, bascule, raccourci. Après #445.
5. [#447](https://github.com/marmotz/graphene-term/issues/447) : replier, trier, filtrer. Après #446.
6. [#448](https://github.com/marmotz/graphene-term/issues/448) : copies et export. Après #444 et #447.
7. [#449](https://github.com/marmotz/graphene-term/issues/449) : vue d'une commande en cours. Après #446.
