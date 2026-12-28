# Gestion des fenêtres et des onglets : conception technique

Voir [overview.md](overview.md). Les références de lignes sont celles de `develop` au
2026-12-27 ; elles bougeront avec [macos-shortcuts](../macos-shortcuts/overview.md), à
livrer avant.

## Actions et raccourcis

Nouvelles variantes de `Action` (`src/input/keybindings.rs`, table `DEFAULTS` ligne 101) :

| Action | Linux | macOS |
|---|---|---|
| `new_window` | `Ctrl+Shift+N` | `Super+N` |
| `toggle_fullscreen` | `F11` | `Ctrl+Super+F` |
| `reopen_closed` | `Ctrl+Alt+U` | `Super+Shift+T` |
| `move_tab_to_new_window` | aucun | aucun |
| `move_tab_to_window` | aucun | aucun |

Les raccourcis macOS vont dans la table `MAC_DEFAULTS` de `macos-shortcuts` (#581), où ils
remplacent les raccourcis Linux ; aucun n'y est déjà pris. `Cmd` y est un alias de `Super`. Aucune nouvelle clé de configuration, donc aucun contrôle
dans les réglages. Chaque action a son entrée dans la palette, l'aide et
`docs/*/keybindings.md`.

## Nouvelle fenêtre

- Options internes `--new-window` et `--cwd <dossier>` (hors aide), analysées dans
  `src/main.rs` avec `--attach`.
- Lancement par `spawn_window` (`src/app/application.rs:1764`).
- `--new-window` ne reprend aucune fenêtre détachée (`takes_back_detached`,
  `application.rs:1439`) et ne rouvre aucune session (`saved_session`, même fichier),
  mais la fenêtre reste enregistrée dans la session.
- Le dossier est celui qu'utiliserait un nouveau split (`new_pane_start`,
  `src/app/panes.rs:60`). Il est passé au premier panneau par `PaneStart.cwd`.

Écarté : `--no-restore` (la fenêtre sortirait de la session) et le dossier de travail
hérité du processus (le profil ou le dossier personnel passeraient devant).

## Plein écran

- `Window::set_fullscreen(Some(Fullscreen::Borderless(None)))`, et `None` pour sortir
  (winit 0.30.13).
- `WindowEvent::Resized` (`application.rs:1254`) : ne pas mettre `restore_size` à jour
  quand `fullscreen().is_some()`.
- `window_state()` (`panes.rs:235`) : garder l'état maximisé d'avant le plein écran. Rien
  n'est ajouté à `WindowState` : le plein écran n'est pas retrouvé au lancement suivant.
- Quick terminal : action disponible. Le plein écran est conservé quand on le masque puis
  l'affiche ; `src/app/quick.rs` ne replace pas la fenêtre tant qu'il est actif.

## Rouvrir un onglet ou un panneau

Nouveau module `src/workspace/closed.rs` : pile de 10 entrées, portée par la `Session`,
jamais écrite sur disque.

- `Tab { snapshot: TabSnapshot, index }`
- `Pane { tab: id de l'onglet, voisins: feuilles du sous-arbre frère, axis, ratio,
  côté, pane: NodeSnapshot::Pane, titre }`

Enregistrement (tout panneau disparu est réouvrable) :

- `Session::close` (`panes.rs:309`) avec `Target::Tab` : une seule entrée `Tab`, puis
  fermeture des panneaux sans nouvel enregistrement.
- `Session::close_pane` (`panes.rs:343`) : entrée `Pane`, ou `Tab` si c'est le dernier
  panneau. Couvre les gestes, `exit`, `Ctrl+D` (`terminal_events.rs:188`) et
  `graphene ctl close`.
- Non enregistrés : onglets et panneaux tmux, fermeture de la fenêtre, nettoyages
  internes qui appellent `Workspace::close_pane` directement (`attach.rs:177`,
  `layouts.rs:146`).

Dossier d'un shell terminé : le snapshot lit `title_dir` (`terminal/pane.rs:214`), qui
peut ne plus répondre après la fin du processus. `Pane` garde le dernier dossier lu et
s'en sert comme repli.

Restauration : shells neufs avec le dossier, le profil et le décalage de police
enregistrés.

- Onglet : `Workspace::append` (`workspace/mod.rs:362`) puis `move_tab` vers l'index
  d'origine (borné au nombre d'onglets).
- Panneau : réinséré autour du plus petit sous-arbre qui contient les voisins restants,
  avec l'axe, le ratio et le côté d'origine (variante de `Tree::split_with`,
  `workspace/tree.rs`). Si l'onglet ou tous les voisins ont disparu, ou si la place
  manque (10 colonnes, 3 lignes), le panneau revient dans un nouvel onglet.

Fermer le dernier onglet ferme la fenêtre : la pile est alors perdue.

Écarté : garder les processus en vie pendant un sursis (refusé au cadrage).

## Déplacer un onglet

### Principe

Les programmes vivent dans le serveur (`graphene --mux`). Déplacer un onglet revient à
changer la fenêtre serveur propriétaire de ses panneaux, puis à rejouer leurs journaux
dans la fenêtre d'arrivée, comme lors d'une reprise de fenêtre détachée
(`src/app/attach.rs`).

1. La source envoie `MovePanes { panes, layout, to }`. `layout` est un `mux::layout::Layout`
   d'un seul onglet.
2. Le serveur crée une fenêtre détachée avec ces panneaux et ce `layout`, les retire de
   la source et répond `Moved { window }`.
3. La source retire l'onglet sans arrêter les programmes (nouvelle méthode qui libère un
   `Terminal` sans `ClosePane`, à l'inverse de `Drop`, `terminal/mod.rs:1254`).
4. Nouvelle fenêtre : la source lance `--attach <window>` (`spawn_attached_window`).
5. Fenêtre existante : le serveur envoie `Offered { window }` à la cible. Elle prépare ses
   terminaux (`Connection::adopt`), puis envoie `Merge { window }`. Le serveur ajoute les
   panneaux à la fenêtre de la cible, supprime la fenêtre temporaire et rejoue.

La cible enregistre les panneaux avant de demander le rejeu : aucune sortie ne peut
arriver avant que son destinataire existe.

En cas d'échec après l'étape 2, l'onglet reste une fenêtre détachée, récupérable par
l'icône de notification. Un message le signale.

### Protocole et serveur

- Messages : `MovePanes`, `Merge`, `ListWindows` (client) ; `Moved`, `Offered`,
  `Merged`, `OtherWindows` (serveur), dans `src/mux/protocol.rs`.
- `MOVE_HANDOFF_FORMAT = 4`. Serveur plus ancien : actions masquées. Fenêtre cible plus
  ancienne : absente de la liste.
- `Registry` (`src/mux/server/registry.rs`) : `split_off(client, panes, layout)` et
  `merge(source, client)`. `merge` ne détache pas la fenêtre de la cible, contrairement à
  `attach`.
- `Connection` : `merge` distinct de `attach`, qui vide tous les panneaux en cas d'échec
  (`mux/client.rs:1016`).
- `ListWindows` renvoie les autres fenêtres attachées, sans le quick terminal
  (`WindowKind::Quick` du layout), avec pour libellé le titre ou le dossier de l'onglet
  actif et le nombre d'onglets. Le layout est synchronisé chaque seconde
  (`attach.rs:23`), le libellé peut avoir ce retard.
- Arrivée : `Workspace::append`, onglet activé, fenêtre amenée au premier plan quand la
  plateforme le permet.

Écarté : un dialogue direct entre fenêtres (second canal IPC, alors que le serveur
possède déjà les PTY) et un `graphene ctl` interne (soumis aux réglages de contrôle à
distance).

### Interface

- Menu d'onglet (`src/renderer/chrome/context_menu.rs`) : sous-menu « Déplacer
  l'onglet » avec « Nouvelle fenêtre » et une ligne par autre fenêtre.
- Palette : « Déplacer l'onglet vers une nouvelle fenêtre » et « Déplacer l'onglet vers
  une fenêtre… », cette dernière affichant la liste des fenêtres.
- Glisser : au relâchement d'un `Drag::Tab` (`src/app/pointer.rs:483`) hors de la surface
  de la fenêtre, l'onglet part dans une nouvelle fenêtre. Le relâcher au-dessus d'une
  autre fenêtre crée aussi une nouvelle fenêtre.

### Disponibilité

Masqué pour : onglet tmux ou pilotant tmux, quick terminal, panneaux exécutés dans la
fenêtre (`Host::Local`). « Nouvelle fenêtre » est aussi masqué quand l'onglet est seul.
Déplacer le seul onglet vers une autre fenêtre ferme la source, sans confirmation.

### Ce qui n'est pas transporté

Comme à la reprise d'une fenêtre détachée : scrollback, blocs, plis, signets et liens
`ssh` suivent (`PaneLayout`). La conversation de l'assistant, la diffusion (broadcast),
les notifications non vues et l'attente de `-E` sont perdues.

## Tests

- `workspace` : pile des fermetures, réinsertion d'un panneau, replis.
- `mux` : encodage des nouveaux messages ; `split_off` et `merge` du registre ; test
  serveur d'un déplacement avec rejeu, et de l'échec qui laisse une fenêtre détachée.
- `app` : disponibilité des actions, arguments de `--new-window`, `restore_size` en plein
  écran.
- `input` : raccourcis par défaut, sans conflit.

## À vérifier à la main

- `Ctrl+Shift+U` était prévu au départ : IBus le prend pour la saisie Unicode, d'où `Ctrl+Alt+U`.
  Si Graphene ne la reçoit pas, choisir un autre raccourci avant de livrer.
- Relâchement hors de la fenêtre sous Wayland et X11 : les coordonnées doivent arriver.
  Sinon, le détachement au glisser est retiré sur la plateforme concernée.

## Découpage en tâches d'implémentation

- [#592](https://github.com/marmotz/graphene-term/issues/592) : feat: open a new window from a shortcut or the palette
- [#594](https://github.com/marmotz/graphene-term/issues/594) : feat: toggle full screen
- [#596](https://github.com/marmotz/graphene-term/issues/596) : feat: reopen closed tabs and panes
- [#598](https://github.com/marmotz/graphene-term/issues/598) : feat(mux): move panes between server windows
- [#600](https://github.com/marmotz/graphene-term/issues/600) : feat: move a tab to another window
- [#601](https://github.com/marmotz/graphene-term/issues/601) : feat: detach a tab by dragging it out of the window
