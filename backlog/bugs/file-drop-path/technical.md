# Conception technique : insérer le chemin d'un fichier déposé

Décisions produit : [overview.md](overview.md).

## État actuel

- Seul `WindowEvent::DroppedFile` est traité (`src/app/application.rs:1285`) et il ne va
  qu'à l'assistant (`drop_on_assistant`, `src/app/assistant_panel.rs:563`).
- winit 0.30.13 émet `DroppedFile` sous X11 et macOS, un événement par fichier. Sous X11,
  le chemin est canonicalisé par winit (les liens symboliques sont résolus).
- Le backend Wayland de winit 0.30.13 n'a aucune gestion de `wl_data_device`.

## Routage (commun aux trois plateformes)

Une méthode `Session::drop_file(&Path)` remplace l'appel direct à `drop_on_assistant`,
dans un nouveau module `src/app/file_drop.rs`. La décision est une fonction pure, testée :

| État, dans cet ordre                                             | Résultat      |
|------------------------------------------------------------------|---------------|
| `overlay.is_some()` (`src/app/mod.rs:180`), réglages affichés, barre de recherche ou champ de filtre ouvert | ignoré |
| `assistant.panel.focused` et panneau affiché                     | pièce jointe  |
| sinon                                                            | chemin collé  |

L'aide ouverte à côté ne bloque pas. `drop_on_assistant` reste inchangé. La règle pour la
recherche et le filtre : le dépôt est ignoré là où un collage n'atteindrait pas le
terminal (à vérifier sur `search_key` et `filter_key`, `src/app/keyboard.rs:592`).

## Texte inséré

- Protection : `shlex::try_quote` (dépendance déjà présente), qui laisse tel quel un
  chemin sans caractère spécial, puis une espace.
- Envoi : `paste_text` (`src/app/copy_paste.rs:33`), qui vise `input_targets()` et
  respecte le mode « bracketed paste » de chaque panneau.
- Plusieurs fichiers : un collage par événement. Le résultat est bien
  `chemin1 chemin2 `, sans regroupement ni temporisation.
- Un chemin contenant un caractère de contrôle, ou non UTF-8, n'est pas inséré :
  `log::warn!`. Les autres fichiers du même dépôt le sont.

## Wayland

### Alternatives

| Option                                     | Verdict |
|--------------------------------------------|---------|
| Fil dédié avec sa propre file d'événements sur la connexion de winit | **Retenue** : même modèle que `smithay-clipboard`, déjà chargé par `egui-winit` |
| Corriger winit (fork ou `[patch]`)         | Rejetée : fork à maintenir |
| Passer à winit 0.31                        | Rejetée : changement d'API sur toute l'application, prise en charge du dépôt non vérifiée |
| Forcer XWayland                            | Rejetée : dégrade l'affichage sous Wayland |

### Module `src/platform/wayland_drop.rs` (Linux seulement)

- Connexion : `Backend::from_foreign_display` sur le `wl_display` de la fenêtre, puis
  `registry_queue_init`. Dépendances directes : `wayland-client` et `wayland-backend`
  (feature `client_system`), aux versions déjà présentes dans `Cargo.lock`. Pas de
  `smithay-client-toolkit` : le protocole `wl_data_device` est dans `wayland-client`.
- Objets liés : `wl_data_device_manager` (version 3 au moins), chaque `wl_seat` et son
  `wl_data_device`, y compris les sièges ajoutés ou retirés.
- `enter` : si l'offre propose `text/uri-list`, `accept` et `set_actions(copy, copy)`,
  sinon `accept(None)`. La surface est mémorisée par son pointeur
  (`surface.id().as_ptr()`).
- `drop` : `receive` dans un tube, `flush`, lecture complète (taille bornée à 1 Mio, avec
  délai), `finish`, `destroy`. `leave` détruit l'offre.
- Analyse de la liste : une URI par ligne, lignes `#` ignorées, `file://` avec hôte vide,
  `localhost` ou nom local, décodage avec `percent-encoding`. Les autres URI sont
  ignorées. Fonction pure, testée.
- Résultat : `UserEvent::FilesDropped { surface, paths }` via `EventLoopProxy`.
  `App::user_event` (`src/app/application.rs:1050`) retrouve la session dont la surface
  correspond, puis appelle `drop_file` pour chaque chemin. Une surface inconnue (bordure
  de décoration) est ignorée.
- Boucle : `prepare_read`, puis `polling` sur le descripteur de la connexion, réveillé
  par `Poller::notify` à l'arrêt.

### Cycle de vie

`run_app` consomme la boucle d'événements (`src/app/application.rs:1687`) alors que `App`
vit encore : le fil doit être arrêté et joint dans `App::exiting`
(`src/app/application.rs:956`), avant la fermeture de la connexion Wayland.

### Risques à lever en premier (prototype)

1. `smithay-clipboard` crée aussi un `wl_data_device` et ne fait rien à l'entrée d'un
   glisser. Vérifier qu'il n'empêche pas notre `accept` sur KDE et GNOME.
2. La surface reçue dans `enter` appartient à la file de winit : vérifier que son
   pointeur est bien celui donné par `raw-window-handle`.

Si l'un échoue, revenir sur le choix avant d'écrire la suite. Sans protocole disponible,
le fil se termine avec un `log::debug!` et rien d'autre ne change.

## Tests

- `src/app/file_drop/tests.rs` : table de routage, protection, caractères de contrôle,
  chemin non UTF-8.
- `src/platform/wayland_drop/tests.rs` : analyse de `text/uri-list`.
- Manuel : Wayland (KDE, GNOME), X11, macOS ; fichier, dossier, plusieurs fichiers,
  saisie groupée, assistant avec et sans focus, plusieurs fenêtres.

## Documentation

- `docs/en/assistant.md` (et les quatre traductions) : retirer la limite Wayland, préciser
  que le focus de l'assistant décide.
- La page du guide qui couvre le collage : décrire le dépôt sur le terminal.
- `README.md` et `README.fr.md` : liste des fonctionnalités.
- `docs/dev/architecture.md` : nouveaux modules, dépendances et fil Wayland.
- Changeset `fix`.

## Découpage en tâches d'implémentation

1. [#546](https://github.com/marmotz/graphene-term/issues/546) : insérer le chemin (routage, X11 et macOS).
2. [#547](https://github.com/marmotz/graphene-term/issues/547) : recevoir les fichiers sous Wayland (dépend de #546).
