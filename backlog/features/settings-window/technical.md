# Conception technique

Suite de [overview.md](overview.md).

## État actuel

- `SettingsTab` (`src/settings/mod.rs:57`) est dessiné dans la couche egui de la fenêtre du
  terminal. Il lit `window_event` (`:185`), écrit les fichiers de configuration (`write`) et
  le rechargement à chaud de chaque processus les applique.
- Colle avec l'application : `src/app/settings_tab.rs` (ouverture, sortie, raccourcis),
  `open_settings` et `settings_tab` (`src/app/application.rs:1090-1200`), routage egui
  (`src/app/egui.rs:214-300`).
- **Chaque fenêtre de terminal est un processus.** `App` ne connaît qu'une fenêtre
  (`route`, `src/app/application.rs:1473`).
- La fenêtre des premiers pas utilise son propre `SettingsTab`
  (`src/app/onboarding/mod.rs:89`).

## Processus dédié

`graphene --settings` (option interne) : un processus sans shell ni multiplexeur, avec une
seule fenêtre winit, son `Gpu`, son `EguiLayer`, son `config-watcher`, sa surveillance de
l'apparence, sa base de polices et son `History`.

- Unicité : `settings.lock` et `settings.sock` dans le dossier d'exécution, sur le modèle de
  `quick_terminal::control::claim` (`src/quick_terminal/control.rs:55`).
- Ouverture depuis un terminal : connexion à `settings.sock` avec la requête `Open`
  (section, motif d'un nouveau déclencheur, jeton d'activation). Sans processus, le
  terminal le lance comme `spawn_window` (`src/app/application.rs:2228`).
- Indépendant du serveur `--mux`, qui peut être absent (`Host::Local`).

## Liaison avec les terminaux

Chaque processus de terminal écoute `term-<pid>.sock` (et tient `term-<pid>.lock`) dans
`<runtime>/windows/`. Le processus de réglages se connecte à tous, et surveille ce dossier
pour les fenêtres ouvertes ensuite. Messages en JSON, une ligne chacun, champs inconnus
ignorés (versions différentes après une mise à jour).

| Sens               | Message           | Contenu                                                |
|--------------------|-------------------|--------------------------------------------------------|
| terminal → réglages | `State`          | fenêtre visible, date du dernier focus, dossiers des panneaux |
| terminal → réglages | `TriggerPreview` | réponse à `PreviewTriggers`                            |
| réglages → terminal | `Colors`         | palette en cours de choix, ou retour au thème          |
| réglages → terminal | `ThemePicked`    | le choix remplace le thème à contraste élevé           |
| réglages → terminal | `PreviewTriggers`| motif à chercher dans le panneau actif                 |
| réglages → terminal | `SaveLayout`     | nom sous lequel enregistrer la fenêtre                 |
| réglages → terminal | `OpenHelp`       | page et ancre du guide, réglage ou changelog           |
| réglages → terminal | `SettingsFocus`  | la fenêtre de réglages a ou perd le focus              |

- `Colors` et `ThemePicked` vont à tous les terminaux ; les autres au dernier qui a eu le
  focus.
- `PreviewSource` (`src/settings/trigger_editor.rs:222`) capture le `Term` local : il
  devient une requête et sa réponse, `Preview` étant sérialisable.
- `SaveLayout` passe par `Session::save_layout` (`src/app/layouts.rs:269`), qui garde sa
  confirmation de remplacement, affichée dans le terminal.
- `SettingsFocus` suspend `hide_on_focus_loss` du terminal rapide (`src/app/quick.rs:111`).

## Fermeture

La fenêtre se ferme quand plus aucun terminal connecté n'est visible. Un terminal rapide
caché (`--quick --hidden`) ne compte donc pas. Une fenêtre minimisée compte.

## Fenêtre

- `SettingsTab` devient `SettingsWindow` : la vue, le modèle et `write` ne changent pas ;
  les sorties vers le terminal (palette, thème choisi, disposition, aide) passent par une
  interface, implémentée par la liaison et par les premiers pas, qui restent dans le
  terminal.
- Taille et position : `settings-window.json` dans le dossier d'état ; la position n'est
  reprise que si son écran existe (`session::restored_position`,
  `src/state/session.rs:483`). Sous Wayland, seule la taille.
- Premier plan : `focus_window`, avec sous Wayland le jeton d'activation transmis par le
  terminal (`winit::platform::startup_notify`).
- Raccourcis : `Échap` (mêmes exceptions qu'aujourd'hui) et `CloseTab` ferment la fenêtre,
  la capture et la recherche sont inchangées. Les autres actions du terminal n'y agissent
  plus.
- Titre localisé, même identifiant d'application que le terminal.

## Retraits

`Session.settings`, `settings_memory`, `settings_effect`, `leaves_settings`,
`run_from_settings`, `settings_area` et les conditions `settings_shown()`. Le bouton des
réglages de la barre d'onglets reste : il ouvre la fenêtre et n'est plus jamais actif.
`ViewMemory` vit tant que le processus de réglages vit.

## Modules

`src/settings/window/` (boucle d'événements du processus) et `src/settings/link/`
(protocole, client, écoute côté terminal). Option `--settings` dans `main.rs`.

## Alternatives écartées

- Seconde fenêtre dans le processus qui l'ouvre : elle se fermerait avec ce terminal, et
  l'aperçu de couleur ne s'appliquerait qu'à lui.
- Relais par le serveur `--mux` : absent en `Host::Local`.
- Viewports egui : l'application pilote winit elle-même, sans eframe.

## Risques

- Au démarrage, le processus crée son propre `Gpu` : délai à l'ouverture, à mesurer.
- macOS : un second processus peut ajouter une icône au Dock. La politique d'activation
  est à essayer (accessoire, au prix de l'absence de menu).
- `History` partagé entre processus : l'effacement depuis les réglages doit être vu par les
  terminaux, à vérifier dans `state::history::writer`.
- Terminaux d'une version précédente encore ouverts : ils n'écoutent pas et gardent leur
  onglet.

## Tests

- `settings/link` : encodage, champs inconnus, découverte et perte des sockets.
- `settings/window` : unicité, fermeture selon les terminaux visibles, restauration de la
  taille et de la position.
- `settings/view` : tests existants, portés sur `SettingsWindow`.
- `app` : application de `Colors`, `SaveLayout`, `OpenHelp`, suspension du masquage du
  terminal rapide, bouton de la barre.

## Documentation

Pages de configuration, des raccourcis et de l'interface dans les cinq langues, les deux
README, `docs/dev/architecture/` (`modules.md`, `ui.md`, `threads.md`),
`docs/dev/decisions.md`, pages d'accueil du site si l'onglet y est décrit. Changeset
`feature`. Aucune clé de configuration nouvelle.

## Découpage en tâches d'implémentation

- [#786](https://github.com/marmotz/graphene-term/issues/786) : détacher la vue des réglages de la fenêtre du terminal.
- [#787](https://github.com/marmotz/graphene-term/issues/787) : processus et fenêtre dédiés (après #786).
- [#788](https://github.com/marmotz/graphene-term/issues/788) : liaison avec les terminaux (après #787).
- [#789](https://github.com/marmotz/graphene-term/issues/789) : actions vers le terminal (après #788).
- [#790](https://github.com/marmotz/graphene-term/issues/790) : ouvrir la fenêtre à la place de l'onglet (après #789).
