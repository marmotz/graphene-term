# Intégration tmux -CC : conception technique

Décisions produit : [overview.md](overview.md).

## Vue d'ensemble

```
pane de contrôle (shell -> ssh -> tmux -CC)
  │ sortie : octets du shell, puis ESC P1000p, puis lignes du protocole, puis %exit ESC \
  ▼
OutputReader (thread lecteur : `mux reader` ou PtyLoop)
  ├─ avant ESC P1000p : Term du pane de contrôle, comme aujourd'hui
  └─ après : tmux::Gateway
        ├─ %output %N ...      -> Term du pane tmux %N (décodé, parsé dans ce même thread)
        ├─ %begin ... %end     -> réponse à la commande en tête de file
        └─ autres notifications -> UserEvent::Tmux(pane de contrôle, TmuxEvent) -> thread UI
thread UI (app::tmux)
  ├─ TmuxEvent -> onglets et panes du Workspace
  └─ action de l'utilisateur -> commande tmux, écrite dans l'entrée du pane de contrôle
```

- Le protocole est décodé dans la fenêtre, pas dans le serveur mux : la décision
  [Remote panes: parsed in the window](../../../docs/dev/decisions.md) (le serveur ne fait
  que relayer des octets) reste vraie. Le pane de contrôle est un pane ordinaire du
  serveur ; seuls les octets qu'il reçoit changent de destination dans la fenêtre.
- tmux fait autorité : la liste des fenêtres, la disposition de leurs panes et leurs
  tailles viennent de lui. Graphene envoie des commandes et applique ce que tmux lui
  renvoie, jamais l'inverse.
- Un rattachement (après plantage, fermeture en gardant les programmes, passage à une
  nouvelle version) est traité comme un premier attachement : la fenêtre interroge tmux
  et reconstruit tout. Rien de tmux n'est gardé dans le blob de layout ni dans le
  journal.

### Alternatives écartées

| Alternative | Pourquoi non |
|-------------|--------------|
| Décoder dans le serveur mux (un pane virtuel et un journal par pane tmux) | Le serveur devrait parser, le format de handover changerait (`handoff.rs`), et le rattachement par replay n'apporte rien : tmux sait redonner son état à tout moment. |
| Graphene fait autorité sur la disposition (`select-layout` avec un layout calculé) | Deux sources de vérité ; tmux arrondit et refuse les layouts incohérents, et les autres clients tmux attachés déplaceraient tout. |
| Garder le flux du protocole dans le journal du pane de contrôle et le rejouer | Jusqu'à 64 Mio de protocole relus à chaque rattachement, et la troncature (`JOURNAL_CAP`) peut couper `ESC P1000p` : la fenêtre ne saurait plus qu'elle est en mode contrôle. |

## Version de tmux

- Minimum **3.2** : `refresh-client -f pause-after` (contrôle de flux) et `-B`
  (abonnements à des formats) y sont, vérifié dans les manuels 3.2a, 3.1c et 3.0a
  ([tmux-manuals](https://github.com/tmux-python/tmux-manuals/tree/master/manual)).
  Debian 12 a 3.3a, Ubuntu 22.04 3.2a.
- La taille par fenêtre (`refresh-client -C @id:WxH`, 3.3+) n'est pas utilisée : tous les
  onglets d'une fenêtre Graphene ont la même zone de contenu, et le zoom de police vaut
  pour toute la session (décision produit). Une seule taille de client suffit.
- Première commande envoyée : `display-message -p '<marqueur> #{version}'`. En dessous de 3.2 (ou
  réponse illisible), le pane de contrôle affiche « tmux 3.2 ou plus récent requis » et
  envoie `detach-client`.

## Modules

Les modules rejoignent les familles de
[docs/dev/architecture.md](../../../docs/dev/architecture.md) (section **Modules**), mise
à jour dans la même PR.

| Module | Rôle |
|--------|------|
| `terminal::tmux` (`src/terminal/tmux/mod.rs`) | `Gateway` : état du mode contrôle d'un pane, file des commandes en attente, panes tmux connus, aiguillage de la sortie (thread lecteur) |
| `terminal::tmux::detect` | Détecteur incrémental de `ESC P1000p` et de la fin `%exit` + `ESC \` dans le flux (pur) |
| `terminal::tmux::protocol` | Lignes du protocole : notifications, blocs `%begin`/`%end`/`%error`, décodage octal de `%output` et `%extended-output` (pur) |
| `terminal::tmux::layout` | Chaîne de layout tmux (`csum,WxH,X,Y{...}`, `[...]`, `,id`) : somme de contrôle, arbre n-aire en cellules, conversion en `workspace::tree::Node` binaire (pur) |
| `terminal::tmux::command` | Commandes envoyées : guillemets, `send-keys -H` découpé, `refresh-client`, `capture-pane` (pur) |
| `app::tmux` (`src/app/tmux.rs`) | Thread UI : `TmuxEvent` appliqués au `Workspace`, actions de l'utilisateur traduites en commandes |
| `renderer::chrome::tmux_card` | Carte du pane de contrôle : session, hôte, nombre de fenêtres, boutons **Détacher** et **Forcer la sortie** ; disposition et hit-testing (pur) |

## Détection et sortie du mode contrôle

- `OutputReader` ([src/terminal/pty.rs:251](../../../src/terminal/pty.rs)) gagne un
  `tmux: Option<Gateway>` et un `detect::Detector`. Dans `parse`
  ([src/terminal/pty.rs:340](../../../src/terminal/pty.rs)), avant `handle_output`
  ([src/terminal/pty.rs:131](../../../src/terminal/pty.rs)), le détecteur coupe chaque
  pièce : les octets avant `ESC P1000p` vont au `Term` comme aujourd'hui, ceux d'après à
  la `Gateway`. Le détecteur garde les octets d'une séquence coupée entre deux lectures,
  comme le `Splitter` des images.
- Le compteur `received` continue de compter tous les octets, protocole compris : les
  offsets restent ceux du journal du serveur (`Trim`, `Patch`).
- Fin : une ligne `%exit [raison]` puis `ESC \`. La `Gateway` envoie
  `TmuxEvent::Exited(raison)`, l'`OutputReader` repasse en mode normal et les octets
  suivants (le prompt du shell) vont de nouveau au `Term`.
- Le `Term` du pane de contrôle ne reçoit rien pendant la session : son écran est gelé
  sous la carte (`tmux_card`), et retrouvé tel quel après `%exit`.

### Journal du pane de contrôle

- Pane du serveur (`Backend::Remote`) : après chaque lecture, le lecteur envoie un
  `Patch` qui remplace par rien les lignes complètes du protocole qu'il vient de
  consommer (mécanisme existant, `OutputPatch`, [src/terminal/pty.rs:271](../../../src/terminal/pty.rs)).
  Le journal ne garde que la sortie du shell, `ESC P1000p` et la ligne en cours : il ne
  grossit pas pendant une longue session.
- Fenêtre absente (plantage) : le protocole s'accumule dans le journal, jusqu'à
  `JOURNAL_CAP`. Au replay, le lecteur retrouve `ESC P1000p`, passe en mode contrôle,
  et la `Gateway` ignore toutes les lignes rejouées (`ReplayGate` actif). Le premier
  `Patch` après le replay efface ce protocole. Un bloc `%begin` inachevé est gardé en entier.
- Journal tronqué au-delà de `ESC P1000p` : `PaneLayout`
  ([src/mux/layout.rs:20](../../../src/mux/layout.rs)) gagne `tmux_control: bool`
  (`#[serde(default)]`, pas de changement de `LAYOUT_VERSION`). Un pane marqué dont le
  replay est `truncated` et contient une ligne du protocole avant tout `ESC P1000p` (tmux a pu
  se terminer entre-temps) démarre en mode contrôle ; le premier `Patch` remet
  `ESC P1000p` en tête du journal.
- Hôte local (`Host::Local`) : pas de journal, pas de `Patch`.

## Gateway (thread lecteur)

- Découpe en lignes ; une ligne incomplète attend la lecture suivante.
- **Commandes** : chaque commande envoyée pousse un `Pending` (ce qu'il faut faire de la
  réponse) dans une file. tmux répond dans l'ordre et ne mélange jamais deux blocs. Les
  réponses aux commandes d'avant un rattachement sont ignorées jusqu'à celle qui commence par
  le marqueur, tiré à chaque `Started`.
- **`%output %N valeur`** et **`%extended-output %N âge ... : valeur`** : valeur décodée
  (`\ooo` octal), puis parsée dans le `Term` du pane `%N` avec son propre
  `OutputReader`, sous le verrou de son `Term`, comme `PaneOutput::parse`
  ([src/mux/client.rs:374](../../../src/mux/client.rs)) ; un `Wakeup` suit par
  l'`EventProxy` du pane tmux. Un pane que le thread UI n'a pas encore enregistré garde
  sa sortie en attente (1 Mio au plus, au-delà il sera resynchronisé par
  `capture-pane`).
- **Notifications** vers le thread UI (`TmuxEvent`) : `%layout-change`, `%window-add`,
  `%window-close`, `%unlinked-window-close`, `%window-renamed`,
  `%window-pane-changed`, `%session-changed`, `%subscription-changed`, `%pause`,
  `%exit`. Les autres (`%message`, `%paste-buffer-*`, `%config-error`...) sont tracées
  en `debug`.
- **Réponses des programmes** : tmux répond lui-même aux requêtes des programmes de ses
  panes (DA, couleurs, taille). Les `OutputReader` des panes tmux ne renvoient donc rien :
  leurs réponses (images kitty, modifyOtherKeys) et les `Event::PtyWrite` de leur `Term`
  sont jetés, sinon le programme recevrait deux réponses.
- **Contrôle de flux** : `refresh-client -f pause-after=10` à l'attachement. Sur
  `%pause %N`, `refresh-client -A '%N:continue'` puis la capture du pane (voir
  **Historique**), en une seule écriture : dans l'autre sens, ce qui arrive entre les deux
  serait perdu.

## Commandes envoyées

Les commandes s'écrivent dans l'entrée du pane de contrôle (`Terminal::write`,
[src/terminal/mod.rs:622](../../../src/terminal/mod.rs)), une par ligne, par la
`GatewayHandle` partagée entre le thread UI et le thread lecteur (file des `Pending` sous
un `Mutex`, poussée avant l'écriture).

| Action dans Graphene | Commande tmux |
|----------------------|---------------|
| Attachement, rattachement | `display-message -p '<marqueur> #{version}'`, `refresh-client -f pause-after=10`, `refresh-client -C WxH`, `refresh-client -B` sur `#{pane_current_command}` et `#{pane_current_path}` (`%*`), `list-windows -F ...` |
| Touche, collage, diffusion | `send-keys -t %N -H 1b 5b 41 ...`, découpé en commandes de 512 octets au plus |
| Nouvel onglet depuis un onglet tmux | `new-window -P -F '#{window_id}'`, pour montrer la fenêtre créée |
| Découpe | `split-window -h` / `-v -t %N` |
| Fermer un pane / un onglet | `kill-pane -t %N` / `kill-window -t @N` |
| Renommer l'onglet | `rename-window -t @N -- 'titre'`, chaque `#` doublé (tmux développe les formats) ; titre vide : `set-option -w -u -t @N automatic-rename` |
| Focus d'un pane | `select-pane -t %N` |
| Glisser un séparateur, redimensionner au clavier | `resize-pane -t %N -x C` / `-y L` |
| Égaliser | `select-layout -E -t %N` (le pane et ses voisins directs) |
| Zoom d'un pane | `resize-pane -Z -t %N` |
| Glisser un pane : échange / bord d'un pane / nouvel onglet | `swap-pane -d` puis `select-pane` / `join-pane -h\|-v [-b] -s %A -t %B` / `break-pane -s %N` ; `list-windows` ensuite, tmux 3.2 n'annonçant pas l'échange |
| Taille de la fenêtre ou de la police | `refresh-client -C WxH` |
| **Détacher**, fermer le pane de contrôle, fermer la fenêtre | `detach-client` |

- L'ordre des onglets reste local : déplacer un onglet tmux ne change pas son index dans
  tmux (pas de `move-window`).
- Glisser un pane tmux hors de sa session, ou un pane local dans un onglet tmux, est
  refusé par `Workspace::can_move_pane`
  ([src/workspace/mod.rs:547](../../../src/workspace/mod.rs)) et `workspace::drop`, qui
  ne proposent pas la cible.

## Onglets et panes côté UI

- `Tab` ([src/workspace/mod.rs:87](../../../src/workspace/mod.rs)) gagne
  `origin: TabOrigin` : `Local`, ou `Tmux { control: PaneId, window: u32 }` (pane de
  contrôle et `@id` tmux). Une session tmux = un pane de contrôle ; plusieurs sessions
  dans une fenêtre sont donc distinguées par leur `control`.
- `Backend` ([src/terminal/mod.rs:347](../../../src/terminal/mod.rs)) gagne
  `Tmux { gateway: GatewayHandle, pane: u32 }` :
  - `write` -> `send-keys -H` ; `resize` ne touche que la grille (la taille vient de
    tmux) ;
  - `foreground_program` et `current_dir` lisent le cache des abonnements `-B`
    (`pane_current_command`, `pane_current_path`) : la confirmation de fermeture suit donc
    la règle locale (`request_close`, [src/app/panes.rs:182](../../../src/app/panes.rs)) ;
  - `Drop` ([src/terminal/mod.rs](../../../src/terminal/mod.rs)) n'envoie jamais `kill-pane` :
    un `Terminal` disparaît aussi au détachement, à `%exit` ou quand tmux déplace le pane.
    Seule l'action de fermeture (`TmuxAction::Close`) envoie `kill-pane` ou `kill-window`.
- Nouvel onglet et découpe (`split`, `new_tab`, [src/app/panes.rs:91](../../../src/app/panes.rs))
  regardent l'onglet actif : tmux, ils envoient la commande et n'ouvrent rien ; le pane
  apparaît quand tmux renvoie `%layout-change` ou `%window-add`.
- **Placement** : une fenêtre tmux ajoutée devient un onglet inséré après le dernier
  onglet de sa session (ou après celui du pane de contrôle pour la première).
- **Icône** : `TabSlot` ([src/renderer/chrome/tab_bar.rs:78](../../../src/renderer/chrome/tab_bar.rs))
  gagne `tmux: bool`, dessiné comme une petite icône avant le titre ; l'info-bulle de
  l'onglet donne la session et l'hôte (`#{session_name}`, `#{host}`).
- **Fermeture du pane de contrôle ou de la fenêtre** : `detach-client`, puis les onglets
  tmux de la session sont retirés sans `kill-pane`. `App::exiting` envoie
  `detach-client` et attend la fin du mode contrôle (500 ms au plus) avant `CloseWindow` ; le serveur envoie ensuite `SIGHUP` au client
  tmux, déjà détaché. Avec `close_keeping`, rien n'est envoyé : la session reste attachée
  dans le serveur.
- **Forcer la sortie** : la `Gateway` quitte le mode contrôle localement sans rien
  envoyer à tmux ; les onglets tmux sont retirés, et la suite du flux s'affiche brute
  dans le pane de contrôle. Pour un tmux qui ne répond plus.

## Mise en page

- `layout::parse` lit la chaîne de `%layout-change` (vérifie la somme de contrôle, sinon
  ignorée avec un `warn`) en arbre n-aire de cellules (`x`, `y`, `largeur`, `hauteur`,
  `%N` aux feuilles), converti en `Node` binaire
  ([src/workspace/tree.rs:216](../../../src/workspace/tree.rs)) par imbrication gauche,
  les ratios déduits des cellules.
- Pour un onglet tmux, `Tab::layout` ([src/workspace/mod.rs:112](../../../src/workspace/mod.rs))
  ne calcule pas les rectangles à partir des ratios : il les prend des cellules de tmux,
  multipliées par la taille de cellule, pour que chaque pane ait exactement la grille que
  tmux lui donne.
- **Barres de titre** : dans un onglet tmux, la barre d'un pane fait une ligne de cellule
  (`pane_bar::height`, [src/renderer/chrome/pane_bar.rs:17](../../../src/renderer/chrome/pane_bar.rs),
  prend une hauteur imposée) et occupe la ligne de bordure tmux au-dessus de lui ; une
  ligne est réservée en haut de l'onglet pour les panes du haut. Une bordure verticale
  (une colonne) devient le séparateur.
- **Taille du client** : `refresh-client -C WxH` avec `W` = colonnes de la zone de
  contenu, `H` = lignes moins la ligne réservée. Envoyée à l'attachement, au
  redimensionnement de la fenêtre (une fois le redimensionnement calmé, 100 ms) et au
  zoom de police. Le reliquat de pixels sous la dernière ligne et après la dernière
  colonne reste vide.
- **Police** : une taille de cellule par session tmux. Le zoom de police dans un onglet
  tmux applique le même `font_offset` à tous les panes des onglets de la session, puis
  envoie la nouvelle taille du client.
- Les panes tmux n'ont pas de marges de carte (pas de blocs) : leur `GridLayout` est
  celui d'un terminal sans intégration shell.

## Historique à l'attachement

Pour chaque pane tmux nouveau (ou en pause, ou rattaché) :

1. `display-message -p -t %N` : taille, historique, curseur, écran alterné, curseur
   sauvegardé, région de défilement et modes (souris, clavier, etc.) ;
2. `capture-pane -p -e -J -S -<n> -E -1 -t %N` : l'historique ;
3. `capture-pane -p -e -J -a -q -t %N` : l'écran normal sauvegardé pendant que l'écran
   alterné est affiché (vide sans écran alterné) ;
4. `capture-pane -p -e -J -t %N` : l'écran affiché, **alterné compris**. Sans `-a`, tmux
   donne toujours l'écran affiché ; `-a` donne l'écran normal sauvegardé.

Les commandes partent en une seule écriture : rien ne change dans le pane entre deux. Le tout
est écrit dans un `Term` neuf : historique, écran normal sauvegardé puis passage à l'écran
alterné si besoin, écran affiché, modes, curseur placé (`CUP`).

`bracket_paste_flag` n'existe pas dans tmux 3.6 et antérieurs : le collage entre crochets déjà
actif à l'attachement n'y est pas connu.

- Les `%output` du pane reçus entre l'envoi de la capture et le dernier `%end` sont jetés : la
  capture contient déjà leur effet. Ceux d'après sont appliqués.
- `-J` joint les lignes repliées : l'historique se replie à la largeur Graphene.
- La capture la plus longue est bornée par `scrolling_history` : `-S -<n>`.

## Persistance et rattachement

- `Workspace::snapshot` ([src/workspace/mod.rs:904](../../../src/workspace/mod.rs))
  laisse de côté les onglets tmux : ni le blob de layout (`Session::sync_layout`,
  [src/app/attach.rs:240](../../../src/app/attach.rs)) ni la session sauvegardée
  (`window.restore_session`) ne les contiennent. Le pane de contrôle y est un pane
  ordinaire, marqué `tmux_control`, avec la taille de police de sa session
  (`tmux_font_offset`).
- **Rattachement** (`attach_workspace`, [src/app/attach.rs:112](../../../src/app/attach.rs)) :
  le replay du pane de contrôle repasse en mode contrôle (voir **Journal**) ; à la fin du
  replay (`ReplayGate::end`), la `Gateway` envoie `TmuxEvent::Started` et le thread UI
  lance la séquence d'attachement. Les onglets tmux réapparaissent dans l'ordre de tmux,
  après l'onglet du pane de contrôle.
- **Session restaurée** (fenêtre fermée normalement, puis relancée) : le pane de contrôle
  revient comme un shell neuf, sans tmux : la session tmux, détachée à la fermeture,
  attend un `tmux -CC attach`.
- Le format de handover du serveur ne change pas.

## Événements

`UserEvent` ([src/terminal/mod.rs:46](../../../src/terminal/mod.rs)) gagne
`Tmux(PaneId, TmuxEvent)`, le `PaneId` étant le pane de contrôle. Les événements d'un pane
de contrôle fermé sont jetés, comme ceux de `Terminal`.

## Conséquences vérifiées

- Le serveur mux, son protocole et le format de handover ne changent pas.
- `LAYOUT_VERSION` reste 1 : `tmux_control` est un champ par défaut ; un blob écrit par
  une version sans ce champ est lu tel quel.
- `Terminal::drop` envoie aujourd'hui `ClosePane` pour tout pane distant : pour un pane
  tmux, il doit savoir si la session se détache, sinon fermer la fenêtre tuerait toutes
  les fenêtres tmux. Couvert par un test.
- Le pane de contrôle garde le comportement d'un pane local ou distant pour tout le
  reste (titre, focus, confirmation de fermeture : le programme au premier plan est
  `ssh` ou `tmux`, la fermeture demande confirmation comme aujourd'hui).
- Les images (kitty, sixel) et les liens OSC 8 dans les panes tmux dépendent de ce que
  tmux laisse passer dans `%output` : ni promis ni testés en v1.
- Le protocole de clavier kitty dans un pane tmux passe par `send-keys -H` puis par le
  décodage de tmux : seules les touches que tmux sait relire arrivent au programme.

## Tests

- Unitaires (modules purs) : détecteur (séquence coupée entre deux lectures, octets
  avant et après), protocole (chaque notification, blocs, échappements octaux, ligne
  coupée), layout (somme de contrôle, imbrications `{}` et `[]`, conversion en arbre
  binaire et rectangles exacts), commandes (guillemets, découpage de `send-keys`),
  `Gateway` sur un flux enregistré (file des `Pending`, bloc inattendu ignoré, `%output`
  jeté pendant une capture), carte du pane de contrôle (disposition, boutons).
- Workspace : origine des onglets, déplacements refusés entre sessions, snapshot sans
  onglets tmux, rectangles d'un onglet tmux.
- Intégration : `tmux -CC` réel dans un PTY (`tests/`), sauté quand `tmux` n'est pas dans
  le `PATH` ; la CI installe tmux (Linux et macOS). Scénarios : attachement avec
  historique, découpe et fermeture dans les deux sens, `detach-client` à la fermeture,
  rattachement après fermeture du socket de la fenêtre (pane de contrôle sur le serveur).

## Documentation

- `docs/en/tmux.md` et `docs/fr/tmux.md` (nouvelle page), index `docs/en/README.md` et
  `docs/fr/README.md`, renvoi depuis `tabs-and-panes.md`.
- `README.md` / `README.fr.md` : **Features**, et ligne « tmux control mode » du tableau
  **Comparison** après vérification du support de chaque terminal comparé.
- `docs/dev/architecture.md` : modules, thread lecteur (aiguillage vers la `Gateway`),
  section dédiée au mode contrôle. `docs/dev/decisions.md` : protocole décodé dans la
  fenêtre, tmux fait autorité sur la disposition, journal du pane de contrôle allégé par
  `Patch`, tmux 3.2 minimum.
- Changeset `feature`.

## Découpage en tâches d'implémentation

| # | Tâche | Dépend de |
|---|-------|-----------|
| [#425](https://github.com/marmotz/graphene-term/issues/425) | Protocole, layout et commandes (modules purs) | — |
| [#426](https://github.com/marmotz/graphene-term/issues/426) | Détection, passerelle et pane de contrôle | #425 |
| [#427](https://github.com/marmotz/graphene-term/issues/427) | Onglets et panes tmux (affichage, saisie, historique) | #426 |
| [#428](https://github.com/marmotz/graphene-term/issues/428) | Actions sur tmux depuis Graphene | #427 |
| [#429](https://github.com/marmotz/graphene-term/issues/429) | Détachement, rattachement et persistance | #427 |
