# Signets sur des blocs : conception technique

Décisions produit : [overview.md](overview.md).

## État actuel

- Les blocs finis sont dans `Timeline::blocks` (`src/timeline/mod.rs:74`), le bloc en cours dans `Current` (`src/timeline/mod.rs:114`). `Timeline::evict` (`src/timeline/mod.rs:558`) retire les plus anciens par `pop_front` tant que les lignes figées dépassent `scrollback`.
- `evict` laisse dans `trim` l'offset du plus ancien bloc gardé. Le thread de lecture l'envoie au serveur (`Trim`), dont le journal (`src/mux/journal.rs`) est **une seule plage continue**, limitée à 64 Mio (`JOURNAL_CAP`).
- À la reprise, la fenêtre rejoue ce journal (`PaneOutput::replay`, `src/mux/client.rs:403`), puis applique les replis par offset d'ouverture (`Timeline::fold_opened`). Ces offsets viennent de `PaneLayout::folded` (`src/mux/layout.rs:21`), envoyé au plus une fois par seconde.
- Le chevron est le seul contrôle d'une carte. Il occupe la marge droite (`Chrome::new`, `src/terminal/layout.rs:85`) et répond à `Hit::Chevron`.

Deux conséquences guident la conception :

1. Garder un vieux bloc marqué crée un trou dans l'historique, que le journal ne sait pas représenter.
2. Les signets doivent être connus **avant** le rejeu : appliqués après, comme les replis, ils arriveraient une fois les blocs déjà purgés.

## Timeline

- `Block` et `Current` reçoivent `bookmark: Option<Bookmark>`, avec `Bookmark { name: Option<String> }`. `Timeline::finish` le transmet, comme `folded`. Retirer le signet retire donc son nom.
- `Block` reçoit `closed: u64`, l'offset de la fin de son signal de fermeture. C'est l'`opened` du bloc suivant, mais celui-ci peut être purgé.
- Nouveau module `src/timeline/bookmarks.rs` : marquer, retirer, nommer, dire si un bloc est marquable. Le nom est rogné ; vide, il vaut `None`.
- **Marquable** : un bloc fini autre que `Status::Empty`, ou le bloc en cours en `Phase::Running`. L'invite en attente ne l'est pas.

### Purge

`evict` applique deux plafonds indépendants, tous deux égaux à `scrollback` :

1. Lignes non marquées, en-tête du bloc en cours compris : retirer le plus ancien bloc non marqué tant qu'elles dépassent.
2. Lignes marquées : retirer le plus ancien bloc marqué tant qu'elles dépassent, en gardant toujours le plus récent (un bloc seul peut dépasser de quelques lignes par son en-tête).

Marquer ou retirer un signet n'appelle pas `evict`. Un bloc dont on retire le signet par erreur reste donc à l'écran jusqu'à la prochaine purge, en général la fin de la commande suivante.

Écartés : le budget commun, car une commande de 10 000 lignes aurait purgé tous les signets ou sa propre sortie ; la coupe du début de cette sortie.

### Vue

`view::follow` (`src/timeline/view.rs:386`) garde la vue immobile en mesurant la hauteur à partir du bloc qui était en cours. Jusqu'ici, une purge ne retirait que des blocs au-dessus de la vue. Elle peut maintenant en retirer **en dessous** d'un vieux bloc marqué affiché, et la vue sauterait.

`Timeline` compte ses purges. `Anchor` retient ce compteur, le premier bloc affiché et la hauteur de son sommet au bas de la timeline. Quand le compteur a changé, `follow` prend ce bloc comme repère ; s'il a été purgé, il garde le calcul actuel. Le repère ne change pas hors purge, pour que les replis se comportent comme avant.

Le reste supporte déjà les trous : les `BlockId` restent croissants, la recherche oublie les blocs absents (`src/search/mod.rs:224`), et les actions ignorent un bloc sélectionné disparu (`selectable`, `src/timeline/block_actions.rs`).

## Reprise d'une fenêtre

### Plages protégées

La fenêtre envoie au serveur les plages de sortie à garder, par un nouveau message :

```rust
ClientMessage::Keep { pane: ServerPaneId, ranges: Vec<(u64, u64)> } // toute la liste, JSON
```

- **`Trim`** garde son sens, mais son offset devient `tail`, le plus grand `closed` des blocs purgés : tout ce qui suit est continu. Sans signet, la valeur est la même qu'aujourd'hui.
- **`Keep`** contient `opened..closed` de chaque bloc fini qui est marqué, ou plus ancien que `tail`. Ce second cas couvre un bloc dont le signet vient d'être retiré, encore affiché.
- Le bloc en cours n'a pas de plage avant sa fin. D'ici là, seul le plafond du journal peut entamer sa sortie, comme aujourd'hui.

`Timeline` note que la liste a changé (marquage, fin d'un bloc marqué, purge). Le thread UI et le thread de lecture peuvent tous deux l'envoyer. Un mutex par panneau couvre **la lecture de la liste et son envoi**, pour qu'une liste ancienne n'en écrase pas une récente. Il se prend avant le verrou de la timeline. Dans `send_parsed` (`src/mux/client.rs:891`), l'ordre est : réponses, `Patch`, `Keep`, `Trim`.

### Journal

`Journal` reçoit `protected` (les plages demandées) et `kept` (des segments `{ start, bytes }`, du plus ancien au plus récent), en plus de la plage continue actuelle.

- `forget`, appelé par `trim` et par `enforce_cap`, copie dans `kept` les plages protégées qu'il va effacer. Si la coupe tombe au milieu d'une plage, elle est repoussée à la fin de celle-ci.
- `keep(ranges)` remplace `protected` et retire de `kept` les segments qui n'y sont plus.
- `kept` est limité à la moitié du plafond (32 Mio) ; au-delà, le segment le plus ancien est oublié. La plage continue dispose du reste : le total ne dépasse jamais 64 Mio.
- `patch` ne touche pas à `kept` : il porte sur la sortie la plus récente, jamais sur un bloc fini avant elle.

### Rejeu

- Le serveur envoie, par panneau, un `ServerMessage::ReplayKept { pane, start, bytes }` par segment, puis le `Replay` actuel.
- La fenêtre ouvre le `ReplayGate` au premier de ces messages et le ferme à la fin de `Replay`. Chaque segment est rejoué avec `OutputReader::seek` et `Timeline::start_at` sur son propre offset.
- `PaneOutput` reçoit `bookmarks`, donnés à la timeline avant le premier octet. `finish` et `start_at` y cherchent l'offset du nouveau bloc en cours. La table est vidée à la fin du rejeu.
- **Fin d'un segment** : si le bloc n'est pas fini, la fenêtre quitte l'écran alternatif s'il est actif (ce qui applique les signaux en attente), puis le ferme avec le statut `Cancelled` s'il est toujours ouvert. Le cas réel est une ligne abandonnée par Ctrl+C dont le signal `prompt` précède l'offset d'ouverture : son signal `cancel` serait ignoré.
- `FULL_RESET` n'est envoyé que sans segment rejoué : le terminal est alors déjà neuf, et une remise à zéro pourrait effacer les images des blocs marqués.
- `PaneLayout` reçoit `bookmarks: Vec<BookmarkLayout { opened, name }>`. `#[serde(default)]` couvre les anciens layouts : `LAYOUT_VERSION` reste à 1.

### Versions

- `handoff::FORMAT` passe à 2 (`src/mux/server/handoff.rs:20`) : `PaneState` reçoit les plages protégées et les segments. Le format 1 garde son lecteur, et `tests/fixtures/handoff/format-2.bin` s'ajoute à l'exemple existant.
- Une fenêtre met à niveau un serveur plus ancien avant de l'utiliser. Si la passation échoue, elle continue avec lui, or un type de message inconnu est une erreur de protocole. `Keep` n'est donc envoyé que si le `Hello` du serveur annonce `handoff_format >= 2`. Sinon, les signets marchent dans la fenêtre, mais les blocs d'avant `tail` ne reviennent pas à la reprise.

### Alternatives écartées

- **Journal continu depuis le plus vieux bloc marqué** : pas de nouveau message, mais jusqu'à 64 Mio par panneau, environ 5 s de rejeu (`docs/dev/architecture.md`, mesure `blocks_64mib`), et le bloc est perdu au-delà.
- **`Patch` vide sur les plages purgées** : pas de nouveau message non plus, mais tous les offsets suivants se décalent. Un plantage avant la synchronisation suivante du layout (jusqu'à 1 s) perdrait les signets et les replis.

### Limites

- Un signet posé moins d'une seconde avant un plantage peut être perdu, comme un repli.
- Au-delà de 32 Mio de sortie brute marquée par panneau (images surtout), les plus anciens blocs marqués ne reviennent pas à la reprise. Ils restent dans la fenêtre ouverte.
- Une image transmise dans un bloc purgé et affichée dans un bloc marqué ne revient pas.

## Interface

### Place et dessin

- `Chrome` (`src/terminal/layout.rs:85`) reçoit `bookmark_width`, égal à `chevron_width`, et `card_pad_right` devient `3 * card_pad + bookmark_width + chevron_width`. `GridLayout::new` et `rect_size` en tiennent déjà compte. L'icône est à gauche, le chevron reste contre le bord.
- `chevrons` et `scroll_thumb` (`src/renderer/scene.rs:221` et `:197`) se centrent aujourd'hui sur toute la marge : ils se centrent désormais sur la zone du chevron.
- Nouvelle forme `Shape::Bookmark = 5` (`src/renderer/rects.rs`, `src/renderer/rect.wgsl`) : un ruban à encoche, plein si le bloc est marqué, en contour sinon. Même couleur que le chevron.
- `Card` (`src/renderer/frame.rs:118`) reçoit `bookmark: Option<BookmarkMark>` (`Offered` au survol, `Set { name }`). Comme le chevron, l'icône n'apparaît que si la première ligne du bloc est visible.
- **Nom** : en police de terminal, à droite de la première ligne, sur un fond opaque de la couleur de la carte. Il prend la place libre après le contenu (`summary_column`) et au moins un tiers des colonnes, même sur une invite qui va jusqu'au bord. Au-delà, il est tronqué par « … ».

### Souris

- `Hit::Chevron` est limité à sa zone, et `Hit::Bookmark { row }` couvre celle de l'icône. Les `match` sur `Hit` sont à compléter dans `src/app/pointer.rs`, `src/input/mouse.rs` et `src/terminal/pane.rs`.
- Le clic suit `chevron_press` (`src/terminal/pane.rs:784`). Il reste à Graphene même quand un programme capture la souris.
- `update_hover` (`src/app/hover.rs:95`) retient aussi la carte survolée et demande un dessin quand elle change. Elle entre dans `FrameKey` (`src/app/redraw.rs:29`), sinon le cache garderait l'ancienne image. Le pointeur devient une main sur l'icône.
- Un double-clic sur le nom ouvre la boîte. Un clic simple garde son effet actuel.

### Actions

| Action | Raccourci | Effet |
|---|---|---|
| `toggle_bookmark` | `Ctrl+Shift+M` | marque le bloc visé, ou retire son signet |
| `name_bookmark` | aucun | ouvre la boîte ; valider marque aussi le bloc s'il ne l'est pas |
| `previous_bookmark` | `Ctrl+Alt+PageUp` | sélectionne le bloc marqué précédent |
| `next_bookmark` | `Ctrl+Alt+PageDown` | sélectionne le bloc marqué suivant |

- Le bloc visé est celui de `block_actions::target` : le bloc sélectionné, sinon le dernier fini.
- Nouvelle fonction `block_actions::bookmarked_neighbour`. Sans bloc sélectionné, « précédent » donne le bloc marqué le plus récent et « suivant » rien. Sans bloc marqué dans la direction, la sélection ne change pas. `navigate_block` fait le reste : `view::reveal`, sélection, sélection primaire.
- Les actions s'ajoutent à `Action::ALL` (`src/input/mod.rs:78`) et à `PaneContext` pour la palette, qui ne les propose que si elles ont un effet.
- **Menu du clic droit** : « Marquer le bloc » ou « Retirer le signet », et « Nommer le signet ». `block_at` n'accepte aujourd'hui que les blocs finis. Il accepte aussi la commande en cours, pour laquelle le menu ne montre que ces deux entrées. Le test `block_at_accepts_only_finished_blocks_for_each_hit_kind` change en conséquence.

### Boîte du nom

`RenameTab` (`src/renderer/chrome/rename_tab.rs`) devient une boîte de saisie commune, avec un titre et une cible : onglet, ou bloc d'un panneau. Le champ est prérempli avec le nom actuel. `Enter` valide et `Escape` annule ; un nom vide laisse le bloc marqué, sans nom. Si le bloc a été purgé entre-temps, valider ne fait rien.

## Tests

- **Timeline** : deux plafonds séparés, purge au milieu, plus ancien bloc marqué purgé, signet transmis à la fin de la commande, `tail` et plages après purge et après retrait d'un signet.
- **Vue** : immobile quand des blocs sont purgés sous un vieux bloc marqué affiché.
- **Journal** : segment gardé par `trim` et par le plafond, coupe au milieu d'une plage, plafond de 32 Mio, `patch` après un segment.
- **Protocole et passation** : aller-retour de `Keep` et `ReplayKept`, formats 1 et 2, `Keep` non envoyé à un ancien serveur.
- **Rejeu** : une timeline avec trous revient identique (blocs, signets, noms, offsets), ligne abandonnée et écran alternatif compris ; un layout sans `bookmarks` se lit.
- **Interface** : zones de clic, place de l'icône et du nom sur les formes dessinées, nom tronqué, icône au survol seulement, menu, palette et raccourcis.

## Documentation

- `docs/en/` et `docs/fr/` : `command-blocks.md` (nouvelle section), `keybindings.md`, `configuration.md` (`scrollback.lines` s'applique deux fois), `tabs-and-panes.md` (reprise d'une fenêtre).
- `README.md` et `README.fr.md` : fonctionnalités, et tableau de comparaison après vérification des autres terminaux.
- `docs/dev/architecture.md` (modules, cartes, journal, protocole) et `docs/dev/decisions.md` (plages protégées, plafond séparé).
- `i18n/*.ftl` pour les nouveaux libellés, `keybindings.default.toml` s'il liste les actions, un changeset `feature`.

## Découpage en tâches d'implémentation

1. [#366](https://github.com/marmotz/graphene-term/issues/366) : signets et plafond séparé dans la timeline.
2. [#367](https://github.com/marmotz/graphene-term/issues/367) : marquer et naviguer (dépend de #366).
3. [#368](https://github.com/marmotz/graphene-term/issues/368) : nommer un signet (dépend de #367).
4. [#369](https://github.com/marmotz/graphene-term/issues/369) : plages protégées du journal.
5. [#370](https://github.com/marmotz/graphene-term/issues/370) : signets rendus à la reprise d'une fenêtre (dépend de #366, #367, #369).
