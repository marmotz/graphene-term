# Conception technique : historique de blocs persistant

Produit : [overview.md](overview.md).

## État actuel

- Un bloc terminé est un `Block` : deux `Term` figés (`header`, `output`), commande,
  dossier, statut, durée, hôte ([mod.rs](../../../src/timeline/mod.rs), l. 93-137). Tous
  les blocs passent par `Timeline::finish` (l. 1096-1130) puis sont évincés en mémoire.
- La `Timeline` vit dans la fenêtre. Le serveur multiplexeur ne garde qu'un journal
  d'octets par panneau, rejoué à la réouverture (`PaneOutput::replay`,
  [client.rs](../../../src/mux/client.rs), l. 708-775).
- Aucune heure de lancement. [block-header-details](../block-header-details/technical.md)
  ajoute le signal `time` et `Block::started_at`.
- Existant à réutiliser : trousseau ([keychain.rs](../../../src/platform/keychain.rs),
  `Keychain`, `in_background`, `keychain/fake.rs`), masquage
  ([secrets.rs](../../../src/assistant/secrets.rs), `Masker`), export
  ([export/mod.rs](../../../src/timeline/export/mod.rs), `Document`), dossier d'état
  (`config::state_dir`, `create_private_dir`,
  [paths.rs](../../../src/config/paths.rs)).

## Conséquence sur « sortie entière »

La grille vivante est plafonnée à `scrollback_lines` : la sortie enregistrée est celle que
le bloc contient encore à sa fin, pas davantage. Les images ne sont pas enregistrées.

## Stockage

Retenu : SQLCipher via `rusqlite`.

- Écarté : format maison chiffré (index, recherche, purge et accès concurrents à écrire).
- Linux : `bundled-sqlcipher-vendored-openssl` (compilation d'OpenSSL en C : `perl` et
  `make` au build, CI à adapter). macOS : `bundled-sqlcipher` (Security framework).
- À ajouter aux paquets : la licence de SQLCipher.
- Fichier `state_dir()/history/history.db`, dossier privé (`0700`), fichier `0600`, mode
  WAL et `busy_timeout` (plusieurs processus fenêtre écrivent).

Tables : `blocks` (empreinte unique, date, durée, code, commande, dossier, hôte, en-tête
et sortie en texte avec séquences SGR, texte brut, `deleted`) et `meta` (version du
schéma, date d'activation, date du dernier effacement total).

L'en-tête et la sortie sont stockés comme le produit
[ansi.rs](../../../src/timeline/export/ansi.rs). À la lecture, ils sont rejoués dans un
`Term` : l'aperçu et l'export (texte, Markdown, HTML, PNG) réutilisent le code existant.

Recherche : index FTS5 à trigrammes sur la commande et le texte brut. Vérifié
([#623](https://github.com/marmotz/graphene-term/issues/623)) : FTS5 et son découpage en
trigrammes sont compilés dans le SQLCipher embarqué par `rusqlite` 0.44. `LIKE` ne sert
qu'aux recherches de moins de trois caractères.

### Clé

- 32 octets aléatoires en hexadécimal, compte `block-history` du trousseau, créés à
  l'activation sous un verrou de fichier (deux fenêtres ne créent pas deux clés).
- `Unavailable` à l'activation : le réglage reste désactivé, avec l'explication.
- `Locked` au démarrage : l'historique est en pause ; 100 blocs au plus attendent en
  mémoire le déverrouillage.
- `Missing` alors que la base existe : rien n'est écrit ; la fenêtre propose d'effacer la
  base et de repartir.
- Aucun appel au trousseau ni à la base sur le thread UI.

## Écriture

Module `state/history/` (famille `state`) :

| Fichier        | Rôle                                                            |
|----------------|-----------------------------------------------------------------|
| `mod.rs`       | `Record`, `Sink` (canal), état (actif, en pause, indisponible)  |
| `policy.rs`    | ce qui s'enregistre : activation, statut, hôte, exclusions (pur) |
| `mask.rs`      | masquage appliqué aux lignes stylées (pur)                      |
| `store.rs`     | schéma, insertion, requêtes, effacement, purge                  |
| `writer.rs`    | thread d'écriture                                               |

- `Timeline` reçoit un `Option<Sink>` (comme `set_triggers`). `finish` y envoie une copie
  du bloc (lignes stylées). Le thread d'écriture filtre, masque, chiffre et insère.
- Écarté : passer par `PaneNotice::CommandFinished`, jeté en relecture et sans la sortie.
- `Empty`, `Cancelled` et un bloc sans ligne de commande ne sont pas enregistrés.
- Les panneaux locaux, serveur et tmux passent par le même chemin.

### Blocs rejoués à la réouverture

Empreinte : hachage de (jeton de session, heure du shell, commande, code, durée du shell).
L'insertion ignore une empreinte déjà présente.

- Écartés : la position dans le journal (déplacée par `Patch`) ; le texte de la sortie
  (varie avec la largeur).
- Un bloc rejoué n'est enregistré que s'il porte une heure du shell postérieure à
  l'activation et au dernier effacement total. Sans heure (bash < 4.2), les commandes
  terminées sans fenêtre sont perdues.
- Ni sans jeton de session (mise en page perdue : l'état privé est inconnu), ni plus vieux
  que la limite d'âge (un bloc purgé ne revient pas). Le filtre par date est appliqué par le
  thread d'écriture, qui seul connaît les dates de la base.
- Un bloc effacé garde une ligne `deleted` avec sa seule empreinte, pour ne pas réapparaître
  à la réouverture.

## Protection des secrets

- **Masquage** : ajouter à `Masker` l'accès aux intervalles détectés (`spans`, privé), les
  appliquer au texte joint (une clé privée tient sur plusieurs lignes) puis les reporter
  sur les lignes stylées, la commande et l'en-tête, avant l'ANSI et le texte brut. Un
  `Masker` neuf par bloc. Écarté : masquer l'ANSI (une séquence peut couper un secret).
- **Exclusions** : motifs sur la ligne de commande et dossiers (sous-dossiers compris).
  Les hôtes se règlent par la liste d'hôtes admis : pas de seconde liste d'exclusion.
- **Hôtes** : `Block::host` à `None` est local. Sinon `user@host` doit être dans
  `history.hosts`. La sortie d'un `ssh` sans intégration est dans un bloc local ;
  l'exclusion `ssh *` permet de l'écarter (à dire dans le guide).
- **Mode privé** : actions « panneau privé » et « onglet privé », badge visible, drapeau
  gardé dans `PaneLayout` ([layout.rs](../../../src/mux/layout.rs), l. 24-42) pour que la
  relecture ne l'ignore pas. Un bloc est privé si le mode l'est à sa fin ou l'a été
  pendant son exécution. `PaneLayout::private` garde les intervalles de sortie passés en
  mode privé (`timeline/private.rs`), pour que la relecture n'enregistre aucun bloc privé.

## Configuration et réglages

```toml
[history]
enabled = false
max_size_mb = 500
max_age_days = 90
hosts = []                 # "user@host"
exclude_commands = []      # "*" wildcard
exclude_directories = []
```

Une section « Historique » dans les réglages porte chaque clé, l'état (actif, en pause,
indisponible et pourquoi), la taille occupée et « Effacer tout ».

- La purge (âge, puis taille du fichier, les plus anciens d'abord) tourne au démarrage et
  toutes les 100 insertions, avec `auto_vacuum = incremental`.
- Désactiver arrête l'enregistrement et garde la base.

## Fenêtre de recherche

- `Overlay::History`, dessinée dans la couche egui comme l'export
  ([app/export](../../../src/app/export/mod.rs)), module `app/history/` (état et vue).
- Actions `open_history`, `toggle_pane_private`, `toggle_tab_private`
  ([input/mod.rs](../../../src/input/mod.rs)) : palette, sans raccourci par défaut.
- Liste paginée, champ de recherche, filtres (en échec, dossier du panneau actif, hôte,
  période), aperçu de la sortie. Requêtes sur un thread de lecture.
- Actions : copier commande, sortie ou les deux ; réinsérer par le chemin du collage, sans
  retour à la ligne ; effacer le bloc, la période filtrée ou tout (avec confirmation) ;
  exporter en construisant un `Document` depuis les `Term` rejoués.

## Dépend de

[block-header-details](../block-header-details/overview.md) : signal `time`
([#595](https://github.com/marmotz/graphene-term/issues/595)).

## Tests

`policy`, `mask`, empreinte et dédoublonnage (purs) ; `store` sur une base temporaire avec
une clé fixe ; trousseau factice pour `Unavailable`, `Locked`, `Missing` ; relecture d'un
journal deux fois ; réglages ; vue de la fenêtre.

## Découpage en tâches d'implémentation

- [#623](https://github.com/marmotz/graphene-term/issues/623) : Add the encrypted block history store
- [#625](https://github.com/marmotz/graphene-term/issues/625) : Record finished blocks in the history, opt-in
- [#627](https://github.com/marmotz/graphene-term/issues/627) : Mask secrets before writing blocks to the history
- [#629](https://github.com/marmotz/graphene-term/issues/629) : History exclusions and SSH host allow list
- [#632](https://github.com/marmotz/graphene-term/issues/632) : Private panes and tabs not recorded in the history
- [#636](https://github.com/marmotz/graphene-term/issues/636) : Record commands finished while no window was attached
- [#641](https://github.com/marmotz/graphene-term/issues/641) : Block history search window
- [#645](https://github.com/marmotz/graphene-term/issues/645) : Copy, reinsert, erase and export from the history window
