# Conception technique : historique compressé

Produit : [overview.md](overview.md).

## État actuel

- Un bloc fini garde son en-tête et sa sortie dans deux `Term<VoidListener>`
  (`src/timeline/mod.rs:96`), grilles `alacritty_terminal` à largeur pleine : environ 24 octets
  par cellule (à vérifier par un test), même vide.
- La grille vivante a un historique de `scrollback.lines` lignes. `detach`
  (`src/timeline/mod.rs:1228`) la fige : un bloc n'est donc jamais plus long que cette borne.
- `Timeline::evict` (`src/timeline/mod.rs`, fin de l'`impl`) compte des lignes, avec deux
  plafonds (blocs ordinaires, blocs avec signet).
- Le journal du serveur est la sortie brute, plafonnée à 64 Mo (`src/mux/journal.rs:28`), rejouée
  en un seul message `Replay` (`src/mux/server/mod.rs:1116`). Un message est limité à 80 Mio
  (`src/mux/protocol.rs:37`).

## Budget

`B` = `scrollback.memory_mb`, par panneau. Quatre bornes, chacune égale à `B` :

| Zone | Mesure |
|---|---|
| Blocs finis sans signet (en-tête courant compris) | taille compressée |
| Blocs finis avec signet (le plus récent toujours gardé) | taille compressée |
| Historique vivant de la commande en cours | `lignes = B / (colonnes × taille d'une cellule)` |
| Journal du serveur, segments compris | taille compressée |

Pire cas : environ `4 × B` par panneau, plus les blocs décompressés à l'écran. Sans signet ni
commande à grosse sortie, l'usage reste autour de `2 × B`.

- Le nombre de lignes vivantes est recalculé au redimensionnement (`grid.update_history`). La
  capture tmux (`src/terminal/mod.rs:773`) et le terminal sans fenêtre
  (`src/mux/control/headless.rs:81`) utilisent la même fonction.
- Une commande plus longue que la borne perd son début, comme aujourd'hui.
- Valeur par défaut et bornes min et max : fixées après les mesures.

## Stockage d'un bloc

Nouveau module `timeline/frozen.rs` : `Block::header`, `Block::output` et `Current::header`
deviennent des `Frozen`.

```rust
pub struct Frozen {
    packed: Box<[u8]>,            // empty until the first pack
    term: OnceCell<Term<VoidListener>>,
    lines: usize,
    columns: usize,
    blank: bool,
    selection: Option<Selection>,
}
```

- `lines`, `columns` et `blank` répondent sans décompresser à `shapes`
  (`src/timeline/view.rs:219`), `Block::rows` et `output_is_empty`.
- `term(&self) -> &Term` décompresse à la première lecture. Les lecteurs qui prennent `&Timeline`
  (rendu, liens, chemins, hints, export, assistant, CLI de contrôle) ne changent que l'accès.
- `peek(&self)` rend un terminal temporaire, sans le garder : recherche, copie et export de
  nombreux blocs.
- Après `view::prepare`, les terminaux décompressés hors de la vue et de ses voisins immédiats
  sont relâchés. Un bloc dont la grille a changé (reflow) est recompressé avant.
- `frozen` / `frozen_mut` (`src/timeline/mod.rs:529`) ne doivent plus décompresser tout
  l'historique : la sélection est rangée dans `Frozen`, posée sur le `Term` à la
  décompression, et `timeline_selection::{apply, clear, text, images}`
  (`src/search/timeline_selection.rs:255`) passent par elle, avec `peek` pour les blocs compressés.
- Les vues structurées ne sont pas compressées (grilles reconstruites depuis `Data`). La
  détection d'un bloc relâché sans vue ouverte repasse à `Pending`, pour libérer `Data`.

### Format compressé

Par ligne : le texte, puis des plages d'attributs `(fg, bg, flags, extra)`, les `extra`
(caractères de largeur nulle, soulignement, hyperliens) dans une table par bloc. Le tout passe
par `flate2` au niveau 1, déjà en dépendance.

Écartés :
- sérialiser les cellules avec `serde` : bien plus gros, sans profiter des plages ;
- `lz4_flex` ou `zstd` : nouvelle dépendance. À reconsidérer seulement si la mesure de
  décompression ci-dessous échoue.

### Décompression d'un bloc entier

La borne de la commande en cours limite un bloc à `B` octets décompressés, soit environ 13 000
lignes de 200 colonnes pour 64 Mo. On décompresse donc le bloc entier, et on précharge les
voisins de la vue dans un fil de travail.

Écarté : découper la sortie en tranches décompressées séparément. Tous les lecteurs de `&Term`
et `RegexSearch` seraient à réécrire.

Critère (mesuré dans la première tâche) : moins d'une image (16 ms) pour un bloc de la taille
maximale au budget par défaut. Sinon, revenir sur les deux choix ci-dessus.

## Recherche

`Searcher::search` (`src/search/mod.rs:223`) parcourt déjà les blocs du plus récent au plus
ancien et met les résultats en cache par bloc.

- Les blocs compressés sont lus avec `peek`.
- Chaque appel a un budget de temps (quelques ms). Au-delà, il rend les résultats trouvés avec
  `complete: false` ; le cache permet de reprendre à l'image suivante.
- La barre de recherche affiche la progression tant que `complete` est faux.

Écarté : un fil de recherche, qui obligerait à partager la timeline ou à copier les blocs.

## Journal du serveur

- Le journal devient une suite de tranches de 256 Kio de sortie brute compressées (`flate2`
  niveau 1), plus une fin non compressée. Les offsets absolus restent ceux de la sortie brute.
- `trim` supprime les tranches entières et note un décalage dans la première. `patch`
  décompresse les tranches touchées et les recompresse.
- `JOURNAL_CAP` est remplacé par `B`, compté compressé. La fenêtre l'envoie au serveur à
  l'attache et à chaque rechargement ; un panneau détaché garde la dernière valeur.
- Les segments protégés restent limités à la moitié. Conséquence : avec beaucoup de blocs à
  signet, ou des sorties très redessinées (barres de progression), la reprise peut retrouver
  moins que ce que la fenêtre affichait.
- Le passage de relais (`src/mux/server/handoff.rs`) change de format : les tranches passent
  telles quelles.

Écarté : la fenêtre envoie ses blocs compressés au serveur à la place du journal. Le format
des blocs deviendrait un format de protocole à garder compatible entre versions, et le
serveur garderait quand même la sortie brute pour la CLI de contrôle.

## Reprise : le récent d'abord

- La fenêtre ajoute à sa disposition (`src/mux/layout.rs:24`) les offsets d'ouverture des blocs
  (`serde(default)`), comme pour les plis.
- Le serveur envoie d'abord la fin du journal à partir d'un de ces offsets (quelques Mio
  compressés), puis le reste en plusieurs messages sous la limite de 80 Mio.
- La fenêtre rejoue la fin dans la timeline du panneau, utilisable aussitôt. Le reste est
  rejoué dans un fil, avec un terminal et une timeline sans fenêtre, puis les blocs sont
  ajoutés en tête.
- Les identifiants de la timeline principale partent d'une base haute en reprise, pour que les
  blocs ajoutés en tête restent inférieurs (`BlockId` croît avec le temps).
- Sans offsets connus (pas d'intégration du shell), tout est rejoué d'un coup.
- L'éviction attend la fin du rejeu des anciens blocs avant d'envoyer `Trim` ou `Keep`.

Limite : un mode de terminal posé avant la frontière et jamais répété n'est rétabli qu'à la
fin du rejeu ancien, ou pas du tout. C'est déjà le cas après un `Trim`.

Écarté : tout rejouer avant d'afficher, contraire à la décision.

## Réglage

- `scrollback.memory_mb` remplace `scrollback_lines` dans `Config`, `config/reader.rs:226`,
  `config.default.toml`, la fenêtre de réglages (`src/settings/model.rs:662`,
  `src/i18n/settings.rs:1382`) et `Timeline::set_scrollback`.
- `scrollback.lines` présent : avertissement dédié (« remplacé par `memory_mb` »), valeur
  ignorée.
- Changesets `removed` (la clé), `feature` (budget et compression), `performance`.

## Tests

- `frozen` : aller-retour exact (couleurs, drapeaux, caractères larges et combinants,
  hyperliens, lignes repliées), métadonnées, relâchement.
- `timeline` : éviction par taille, deux budgets, borne vivante et redimensionnement.
- Recherche : mêmes résultats qu'avant sur des blocs compressés, reprise après un budget
  épuisé.
- `journal` : mêmes tests d'offsets (`trim`, `patch`, `keep`) avec des tranches.
- Reprise : timeline identique entre rejeu en deux temps et rejeu d'un coup.
- Banc criterion (`benches/`) : compression, décompression, taille obtenue.
- Docs en cinq langues, `docs/dev/architecture/modules.md`, `command-blocks.md`,
  `multiplexing.md`, `decisions.md`.

## Découpage en tâches d'implémentation

1. [#688](https://github.com/marmotz/graphene-term/issues/688) : Stockage compressé des blocs et mesure.
2. [#689](https://github.com/marmotz/graphene-term/issues/689) : Garder les blocs finis compressés.
3. [#690](https://github.com/marmotz/graphene-term/issues/690) : Budget mémoire à la place du nombre de lignes.
4. [#691](https://github.com/marmotz/graphene-term/issues/691) : Recherche incrémentale avec progression.
5. [#692](https://github.com/marmotz/graphene-term/issues/692) : Journal compressé borné par le budget.
6. [#693](https://github.com/marmotz/graphene-term/issues/693) : Reprise : le récent d'abord.

#688 dépend de #634 (profilage de `startup-and-memory`). #691 peut se faire en parallèle de #690.
