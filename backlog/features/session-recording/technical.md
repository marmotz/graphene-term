# Enregistrement de session : conception technique

Voir [overview.md](overview.md).

## Existant

- Le dessin passe par `Session::draw` ([redraw.rs](../../../src/app/redraw.rs), l. 157) :
  `capture_panes` ([capture.rs](../../../src/app/redraw/capture.rs), l. 117) produit une `Frame`
  par panneau affiché ([frame.rs](../../../src/renderer/frame.rs), l. 676), puis `submit`
  ([submit.rs](../../../src/app/redraw/submit.rs)) l'envoie au GPU avec les trois étapes egui.
- `refresh_panes` (capture.rs, l. 158) oublie les frames des panneaux non affichés, et la
  sortie d'un panneau caché ne demande pas de redessin
  ([terminal_events.rs](../../../src/app/terminal_events.rs)).
- L'export PNG d'un bloc dessine une `Frame` hors écran
  ([export.rs](../../../src/renderer/export.rs), `draw`) avec `Layers` et `OffscreenTarget`
  ([offscreen.rs](../../../src/renderer/offscreen.rs)).
- `EguiLayer::prepare` tessellise toute l'interface, `EguiLayer::paint` libère la frame à la
  dernière étape ([egui_layer/mod.rs](../../../src/renderer/egui_layer/mod.rs), l. 260-384).
- La fenêtre de réglages est un processus séparé (`graphene --settings`).
- Aucune dépendance GIF.

## Conception

### Modules

- `timeline/recording/` (pur) : modèle, composition en grille, écriture `.cast`, montage
  (rognage, pauses), masquage.
- `renderer/recording.rs` : rendu hors écran des images du GIF et encodage.
- `app/recording/` : démarrage, échantillonnage, indicateur ; fenêtre d'export (`mod.rs` et
  `view.rs`, comme `app/export`).

### Modèle

Un enregistrement est une suite d'échantillons datés, en mémoire seulement :

- par panneau : rectangle en cellules, lignes de `FrameCell`, curseur, images, `WRAPLINE`
  par ligne, indicateur privé ;
- pour une fenêtre : ligne d'onglets (titres, onglet actif) et calque d'interface.

Les lignes inchangées sont partagées (`Arc`) avec l'échantillon précédent. Un échantillon
identique au précédent n'est pas gardé. Plafond de 512 Mio : arrêt, toast, fenêtre d'export.

Écarté : tee de la sortie du PTY. Fidèle pour un seul panneau, mais il faudrait un second
émulateur pour composer un onglet ou une fenêtre et masquer les secrets.
Écarté : fichier temporaire, qui écrirait les secrets en clair sur le disque.

### Échantillonnage

- 30 images par seconde au plus ; aucune au repos.
- La cible est capturée même hors écran (décision actée) : la sortie d'un panneau enregistré
  arme une échéance, comme `redraw_at`, et la capture ne dépend pas du dessin.
  `capture_live_pane` est scindé pour construire une frame sans toucher au cache des panneaux
  affichés.
- La capture n'applique pas le clignotement du curseur, l'atténuation des panneaux inactifs
  ni la sélection de la souris hors écran. À l'écran, elle reprend l'affichage.
- Panneau privé : aucune cellule n'est gardée, seulement son rectangle. La mention « privé »
  remplace le contenu et le titre. Démarrer sur un seul panneau privé est refusé.

### Fin de l'enregistrement

Commande d'arrêt, fermeture de la cible (dernier échantillon gardé) ou plafond : la fenêtre
d'export s'ouvre. Fermer la fenêtre de Graphene pendant un enregistrement demande
confirmation (`Overlay::Confirm`). Un seul enregistrement par fenêtre, perdu au redémarrage
de l'application.

### Commande et indicateur

`Action::StartPaneRecording`, `StartTabRecording`, `StartWindowRecording`, `StopRecording` :
palette, menus contextuels, raccourcis configurables **sans valeur par défaut**. L'indicateur
(point et durée dans la barre d'onglets, clic pour arrêter) est exclu du calque enregistré.
Aucune clé de `config.toml`.

### `.cast` (asciicast v2)

- v2 et non v3 : v3 n'est lu que par asciinema 3.0, le lecteur 3.10 et le serveur récent.
- Grille composée : panneaux placés selon leur rectangle, séparateurs en `│` et `─`, barre
  d'onglets sur la première ligne pour une fenêtre. Panneaux de tailles de police différentes :
  leurs colonnes et lignes sont gardées, placées d'après l'arbre de découpe.
- Chaque événement `o` ne redessine que les cellules changées (séquences SGR 24 bits) ;
  un changement de taille donne un événement `r`. L'en-tête porte le thème.
- Les images (kitty, sixel) et l'interface ne sont pas dans le `.cast`.

### GIF

- Chaque échantillon est redessiné hors écran avec `Layers` et les `Frame` masquées, sans
  effets, puis le calque d'interface est composé par-dessus.
- Taille fixe : la plus grande rencontrée ; le reste est rempli de la couleur de fond.
- Une image par tour de boucle d'événements (la fenêtre reste utilisable), encodage sur un
  thread (crate `gif`, 0.14), rectangle modifié seulement, progression et annulation.

### Calque d'interface (fenêtre seulement)

Les primitives egui des trois étapes sont peintes une seconde fois dans une cible
transparente, avant que `EguiLayer::paint` ne libère la frame. Le résultat (alpha
prémultiplié) est relu sans attendre le GPU, compressé (`flate2`) et gardé seulement s'il
change. Les clips mis à `NOTHING` par `paint_range` sont restaurés.

Écarté : garder les primitives et textures egui pour les rejouer (atlas qui évolue). Écarté :
relire la fenêtre affichée (effets inclus, texte du terminal non masquable à l'export).

### Secrets

- Terminal : `Masker` de `timeline/secrets.rs`
  ([#658](https://github.com/marmotz/graphene-term/issues/658)) et masquage de cellules de
  [#741](https://github.com/marmotz/graphene-term/issues/741) (`•`, même largeur). Une valeur
  reconnue une fois est masquée dans tous les échantillons, `.cast` et GIF.
- Interface, pendant l'enregistrement d'une fenêtre : passe unique sur les formes egui avant
  tessellation. Pour chaque texte (`Galley::job.text`), les portées reconnues sont
  recouvertes d'un cache d'après la position des glyphes. Elle couvre palette, assistant,
  dialogues, toasts et titres, à l'écran et dans le calque. Un texte tronqué par une ellipse
  peut échapper à la détection.

### Fenêtre d'export

- Aperçu : la frame à l'instant choisi, lecture et pause, curseur de temps. Pas d'interface
  sur l'aperçu d'un `.cast`.
- Rognage du début et de la fin ; pauses raccourcies à 2 s par défaut (réglable, désactivable).
- « Masquer les secrets », activé par défaut ; clic sur une marque pour rétablir. Pas de
  masquage à la main dans cette version. Les masques de l'interface ne sont pas réversibles.
- Format `.cast` ou GIF, enregistrement dans un fichier. Derniers choix mémorisés dans
  `state/recording.rs`.
- Fermer sans enregistrer demande confirmation.

### Limites à documenter

La détection ne trouve pas tous les secrets ; le contenu des images n'est pas masqué ;
titres et calque d'interface restent hors du `.cast`.

## Conséquences

- Aucun changement hors enregistrement.
- Capture et compression à 30 images par seconde : coût à mesurer sur une grande fenêtre.
- Documentation (5 langues) : nouvelle section, raccourcis ; les 2 README ;
  `modules.md`, `decisions.md` ; changeset `feature`.

## Tests

- `timeline/recording` : déduplication, plafond, privé, composition, `.cast` (diff,
  redimensionnement), rognage, pauses, masquage sur tous les échantillons.
- `app/recording` : panneau caché capturé, fermeture de la cible, confirmation.
- `renderer` : rectangle modifié, encodage relu, masquage des formes egui.
- Fenêtre d'export : formes dessinées, requêtes.

## Découpage en tâches d'implémentation

- [#798](https://github.com/marmotz/graphene-term/issues/798) : Record a pane into memory
- [#799](https://github.com/marmotz/graphene-term/issues/799) : Write a recording as an asciicast v2 file
- [#800](https://github.com/marmotz/graphene-term/issues/800) : Add the recording export window
- [#801](https://github.com/marmotz/graphene-term/issues/801) : Mask secrets in the recording export
- [#802](https://github.com/marmotz/graphene-term/issues/802) : Export a recording as a GIF
- [#803](https://github.com/marmotz/graphene-term/issues/803) : Record a whole tab
- [#804](https://github.com/marmotz/graphene-term/issues/804) : Record the whole window
- [#805](https://github.com/marmotz/graphene-term/issues/805) : Mask secrets drawn by the interface while recording a window
- [#806](https://github.com/marmotz/graphene-term/issues/806) : Show the interface in the GIF of a window recording
