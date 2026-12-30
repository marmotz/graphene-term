# Conception technique : sortie conservée à la réouverture

Produit : [overview.md](overview.md). Le code cité est celui de la branche
`feature-block-history` (commit `980f70de`), pas encore fusionnée.

## État actuel

- La pile des fermetures vit en mémoire dans la fenêtre ([closed.rs](../../../src/workspace/closed.rs),
  l. 19-90). `reopen_closed` ([panes.rs](../../../src/app/panes.rs), l. 420) lance des shells
  neufs par `restored_pane` ([layouts.rs](../../../src/app/layouts.rs), l. 325-356).
- `Timeline::record` ([mod.rs](../../../src/timeline/mod.rs), l. 456-490) envoie chaque bloc
  fini au thread d'écriture de l'historique
  ([writer.rs](../../../src/state/history/writer.rs)).
- La table `blocks` ([store.rs](../../../src/state/history/store.rs)) identifie un bloc par
  son empreinte, sans lien avec un panneau.
- La commande en cours à la fermeture est perdue : sans signal `end`, aucun bloc n'est fait.

## Lien entre panneau et blocs

Retenu : **les empreintes, gardées en mémoire**. `Timeline::record` calcule
`Finished::fingerprint` pour chaque bloc envoyé et l'ajoute à une liste du panneau (1000 au
plus, les plus anciennes retirées). Cette liste suit le panneau dans la pile des fermetures.

- Écarté : une colonne « panneau » (jeton de session) dans la base. Chaque shell neuf a un
  jeton neuf : il faudrait garder la chaîne des jetons à chaque réouverture, et la pile
  n'est de toute façon jamais écrite sur disque.
- La requête ne rend que ce que la base contient : blocs exclus, hôtes non admis, blocs
  effacés ou purgés disparaissent sans règle de plus. Les blocs privés ne sont jamais
  envoyés.
- `Closed` porte les listes par panneau : `blocks: Vec<(PaneId, Vec<Fingerprint>)>`.
  `ClosedStack::reopen` rend ces listes avec la correspondance ancien → nouvel identifiant,
  qu'il calcule déjà.

## Commande interrompue

À la fermeture d'un panneau qui entre dans la pile (et seulement là), avant son retrait
([panes.rs](../../../src/app/panes.rs), l. 353-361 et 405-407), une nouvelle méthode
`Timeline::interrupt` agit si la phase est `Running` :

- si le programme est sur l'écran alternatif, la séquence `ESC [ ? 1049 l` est d'abord
  appliquée au terminal, qui va être détruit, pour revenir à la sortie principale ;
- le bloc est fait comme par `finish` (en-tête déjà figé, sortie par `detach`, statut
  `Unknown`, durée jusqu'à la fermeture), puis envoyé par le même filtre (privé, activation,
  exclusions, masquage) et son empreinte ajoutée à la liste.

La base gagne une colonne `interrupted INTEGER NOT NULL DEFAULT 0` ; la fenêtre
d'historique l'affiche « interrompue ». L'historique de blocs n'étant pas publié, la colonne
s'ajoute au schéma 1 sans migration (une base de développement est à supprimer). S'il est
publié avant cette tâche : schéma 2 avec `ALTER TABLE`.

Écarté : un code de sortie conventionnel, qui se confondrait avec un vrai code.

## Lecture et réaffichage

- Nouveau message `Fetch { fingerprints, reply }` du thread d'écriture, et événement
  `Restored`. Le canal est ordonné : le bloc interrompu est écrit avant d'être relu.
  Écarté : le thread de lecture de la fenêtre d'historique, qui n'a pas cet ordre.
- Le shell démarre sans attendre. Les blocs arrivent ensuite et s'insèrent **en tête** de la
  `Timeline`.
- Ce sont de vrais blocs : `header` et `output` reconstruits par `replay::screen`
  ([replay.rs](../../../src/state/history/replay.rs), l. 50) à la largeur du panneau, donc
  copie, repli, export et relance fonctionnent. L'éviction habituelle borne leur nombre.
- Identifiants : `BlockId` croît avec la position
  ([view.rs](../../../src/timeline/view.rs), l. 338,
  [block_actions.rs](../../../src/timeline/block_actions.rs), l. 93-99). La `Timeline` d'un
  panneau rouvert réserve à sa création les premiers identifiants (empreintes + séparateur).
- `Block::restored` : ces blocs n'ont pas de position dans la sortie du panneau. Ils sont
  exclus de `folded_offsets`, `fold_opened`, de la conservation du journal et des signets
  enregistrés. Replis et signets d'avant la fermeture ne sont pas restaurés.
- Ligne de séparation : un bloc sans commande (statut `Empty`) dont l'en-tête est le texte
  traduit, après le dernier bloc restauré. Aucun dessin particulier dans la vue. Il n'est
  ajouté que si au moins un bloc revient.

### Historique désactivé

À la réouverture, le même bloc sans commande porte l'indice « activer l'historique de blocs
conserverait la sortie ». Historique activé sans rien à montrer (aucun bloc, trousseau
verrouillé) : ni indice ni séparateur, et aucune demande de déverrouillage.

### Détacher, reprendre, redémarrer

Le journal du panneau rouvert ne contient pas les blocs restaurés. `PaneLayout`
([layout.rs](../../../src/mux/layout.rs), l. 25) garde donc leurs empreintes (champ
`restored`, `serde(default)`, `LAYOUT_VERSION` inchangé) : la fenêtre qui reprend les relit.

## Limites

- bash < 4.2 (pas d'heure du shell) : après une reprise de fenêtre, les blocs d'avant la
  reprise ne sont plus dans la liste du panneau.
- Panneaux tmux : jamais dans la pile.

## Documentation

`tabs-and-panes.md` (les cinq langues : la section dit aujourd'hui que la sortie est
perdue), le guide de l'historique de blocs, `README` si la liste des fonctions le cite.
Aucune clé de configuration.

## Tests

`closed` (les listes suivent les panneaux) ; `Timeline` (liste bornée, `interrupt` avec et
sans écran alternatif, panneau privé, insertion en tête et ordre des identifiants) ;
`store` et `writer` (colonne `interrupted`, `Fetch` dans l'ordre d'écriture, blocs exclus ou
effacés absents) ; `layout` (ancien blob sans `restored`) ; indice quand l'historique est
désactivé.

## Découpage en tâches d'implémentation

- [#772](https://github.com/marmotz/graphene-term/issues/772) : Keep each pane's history fingerprints with closed tabs and panes
- [#773](https://github.com/marmotz/graphene-term/issues/773) : Record the running command when a pane is closed
- [#774](https://github.com/marmotz/graphene-term/issues/774) : Show the previous output in reopened tabs and panes
- [#775](https://github.com/marmotz/graphene-term/issues/775) : Keep restored blocks when a window is detached or restarted
