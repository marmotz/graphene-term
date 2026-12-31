# Conception technique : filtrer une sortie

Voir [overview.md](overview.md).

## Existant réutilisé

La vue structurée est le modèle : un état par bloc, une grille dessinée qui remplace la sortie,
des zones cliquables par ligne.

- `Structured` porté par `Block` et `Current` (`src/timeline/structured/mod.rs`,
  `src/timeline/mod.rs:131` et `:198`), conservé quand le bloc se termine
  (`Timeline::finish`).
- Substitution de la sortie par la grille de la vue : `src/timeline/view.rs:231` (blocs finis)
  et `:260` (bloc courant), source `RowSource::Structured`.
- Grille dessinée avec ses zones : `render::draw` (`src/timeline/structured/render.rs:105`).
- Champ de saisie `LineEdit` (`src/input/line_edit.rs`), routage clavier
  (`src/app/keyboard.rs:900`), focus et clics (`src/terminal/pane.rs:1503-1590`).
- Rythme d'analyse d'une commande en cours : `LiveScan`
  (`src/timeline/structured/live.rs`, 250 ms, une requête à la fois) et `Timeline::queue_live`.
- Thread `structured` (`src/timeline/structured/worker.rs`).

La recherche dans l'historique (`src/search/mod.rs`) n'est pas la base du filtre : elle
parcourt les grilles avec la regex d'alacritty et rend des positions, pas des lignes à
garder. Le filtre utilise la crate `regex`, déjà en dépendance.

## Modules

Nouveau module `src/timeline/filter/` (famille `timeline`) :

| Fichier     | Rôle                                                              |
|-------------|-------------------------------------------------------------------|
| `mod.rs`    | `Filter` (étapes, état de la vue) porté par `Block` et `Current`  |
| `apply.rs`  | Application pure des étapes texte à des lignes                    |
| `jq.rs`     | Compilation et exécution d'une étape jq                           |
| `render.rs` | Grille : lignes d'étapes puis résultat                            |
| `command.rs`| Commande shell équivalente                                        |
| `worker.rs` | Thread `filter`                                                   |

`LiveScan` sort de `structured` vers `src/timeline/live_scan.rs`, partagé par les deux.
Mettre à jour `docs/dev/architecture/modules.md`.

## Modèle

```rust
struct Filter { steps: Vec<Step>, open: bool, focus: Option<Focus>, result: Arc<FilterResult> }
enum Step {
    Text { pattern: LineEdit, regex: bool, case: bool, mode: Keep | Exclude, before: usize, after: usize },
    Jq { program: LineEdit },
}
```

- Les étapes restent dans le bloc quand la barre est fermée (`open = false`) ; elles
  disparaissent avec le bloc. Rien dans la session ni dans le serveur mux.
- Une étape vide ou invalide est ignorée : le résultat est celui des autres étapes, et
  l'erreur (regex ou jq) s'affiche sur sa ligne.

## Application

- Entrée : les **lignes logiques** de la sortie (les lignes coupées par le terminal sont
  recollées, drapeau `WRAPLINE`), chacune avec ses cellules, pour garder les couleurs.
- Étape texte : sémantique de `grep` (`-v`, `-B`, `-A`), séparateur `--` entre groupes non
  contigus quand il y a du contexte.
- Étape jq : l'entrée est le texte produit par les étapes précédentes, lu comme une suite de
  valeurs JSON (couvre JSON et JSON Lines). La sortie est du JSON indenté, sans les couleurs
  d'origine. Les étapes texte suivantes s'appliquent à ce texte.
- « + jq » est proposé quand `Detection::Found` vaut `Json` ou `JsonLines`
  (`src/timeline/structured/mod.rs:35`).
- Résultat JSON : le label `JSON` reste disponible et ouvre la vue structurée sur les données
  du résultat (`detect::detect`). La fermer revient au filtre.

## Affichage (dans la carte)

- Nouvelle source `RowSource::Filtered(BlockId)`, traitée comme `Structured` dans
  `view.rs` (formes, `frozen_term`), `Timeline::frozen` / `frozen_mut`
  (`src/timeline/mod.rs:526`), recherche, sélection et reflow.
- En haut de la grille : une ligne par étape (mode, motif, `.*`, `Aa`, contexte, `x`), puis
  `+ text`, `+ jq` et le compteur `12 / 840 lines`. Zones cliquables comme `RowZones`.
- Label `Filter` sur la ligne de commande, à côté du label de format (`frame::badge_under`).
- Alternative écartée : panneau egui flottant. Il masque la sortie et doit suivre le
  défilement et le repli.
- Un bloc plus haut que la fenêtre défile dans sa carte : les lignes d'étapes restent
  visibles (les compter comme des lignes d'en-tête de `Shape`, pas du corps).

## Commande en cours

- Même rythme que la vue structurée : texte des lignes complètes envoyé au thread `filter`
  toutes les 250 ms au plus, une requête à la fois.
- jq : si le texte n'est pas encore une suite de valeurs complètes, on garde le dernier
  résultat et la ligne jq affiche « en attente ».
- Indisponible sur l'écran alternatif et sans intégration shell (pas de blocs).
- Défilement : un bloc en bas suit, un bloc défilé reste en place (comme
  `set_live_detection`, `src/timeline/mod.rs:710`).

## Thread

Thread `filter` distinct de `structured` : un filtre jq lent ne doit pas bloquer la détection
des formats. Réponse par `UserEvent::Filtered(pane, block, result)`, ignorée si les étapes ont
changé depuis (numéro de génération). Mettre à jour la page des threads de `docs/dev`.

## Moteur jq

Crates `jaq-core` 3.1, `jaq-std` 3.0, `jaq-json` 2.0 (MIT, MSRV 1.70).

- Écarté : lancer le `jq` du système (pas toujours installé, et exécuter un programme externe
  pour chaque frappe).
- `jaq` diffère de `jq` sur quelques points : le documenter.
- Limiter le nombre de valeurs et la taille produites (`range(1e12)`, `repeat`).
- Limite connue : une récursion qui ne produit rien ne peut pas être interrompue ; elle
  bloque le thread `filter` de la fenêtre.
- Un débordement de pile arrêterait tout le terminal : les définitions qui s'appellent
  elles-mêmes sont refusées, l'imbrication de l'entrée est limitée à 256 niveaux et le thread
  `filter` a une pile de 32 Mio.

## Commande équivalente

`<commande> 2>&1 | grep -E ... | jq '...'`, à partir de `Block::command` ; motifs échappés
avec `shlex` (déjà en dépendance).

- Littéral : `grep -F`. Regex : `grep -E`. `-i` sans `Aa`, `-v`, `-B`, `-A`.
- Commande composée (`;`, `&&`, `||`, `&`, plusieurs lignes) : la grouper avant le tube.
  La syntaxe du groupe dépend du shell (`{ ...; }` ou `begin; ...; end` pour fish).
- Limite à documenter : la syntaxe de la crate `regex` n'est pas exactement celle de
  `grep -E` (`\d` par exemple).
- Sans commande connue (`Block::command` vide), l'entrée est grisée.

## Entrées

- Action `ToggleFilter` : `Ctrl+Shift+L`, `Cmd+Shift+L` sur macOS (libres dans
  `src/input/keybindings.rs`), configurable (`toggle_filter`), palette, menu contextuel
  (`src/renderer/chrome/context_menu.rs`). Cible : bloc sélectionné, sinon dernier bloc fini,
  sinon bloc courant (comme `toggle_structured_view`, `src/terminal/pane.rs:1594`).
- Filtre ayant le clavier : `Escape` rend le clavier au shell, `Tab` passe au champ suivant,
  `Enter` ajoute une étape texte. Rien ne va au shell tant qu'il a le clavier.
- Menu contextuel sur le résultat : **Copy result**, **Copy as command**.
- Ouvrir le filtre ferme la vue structurée du bloc.

## Conséquences

- Les copies « sortie du bloc », l'export, l'assistant et `get-text` continuent d'utiliser la
  sortie d'origine.
- Sélection et recherche dans un bloc filtré portent sur le résultat affiché.
- Nouvelle entrée dans la configuration des raccourcis : `config.default.toml`, réglages,
  page d'aide (`src/help/actions.rs`), docs dans les cinq langues, README, changeset.

## Découpage en tâches d'implémentation

1. [#675](https://github.com/marmotz/graphene-term/issues/675) : feat: filter the output of a finished block with chained text steps
2. [#677](https://github.com/marmotz/graphene-term/issues/677) : feat: copy a filtered output or the equivalent shell command
3. [#678](https://github.com/marmotz/graphene-term/issues/678) : feat: filter the output of a running command
4. [#679](https://github.com/marmotz/graphene-term/issues/679) : feat: add a jq step to the output filter
