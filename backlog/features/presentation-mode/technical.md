# Mode présentation : conception technique

Voir [overview.md](overview.md).

## Existant

- Taille d'un panneau : `grid_size(base, offset, scale)`
  ([refresh.rs:523](../../../src/app/refresh.rs)) via `pane::pane_font_size`
  ([pane.rs:1904](../../../src/terminal/pane.rs)) ; `base` vient de `base_font_size`
  ([refresh.rs:110](../../../src/app/refresh.rs)).
- Frames : `capture_live_pane` et `capture_frozen_pane`
  ([capture.rs](../../../src/app/redraw/capture.rs)), mises en cache par `FrameKey`
  ([frame_cache.rs](../../../src/renderer/frame_cache.rs)). Les en-têtes de commande, les
  sorties figées et les vues structurées sont des grilles : ils passent par les mêmes
  cellules. `FrameCell` ne garde pas l'indicateur `WRAPLINE`.
- Touches : `Session::key_press` ([keyboard.rs:172](../../../src/app/keyboard.rs)).
- Notifications : `Session::notify` ([notices.rs:20](../../../src/app/notices.rs)).
- Toast : `ToastNotice`, `show_toast` ([toast.rs](../../../src/app/toast.rs)).
- Titres : `Workspace::tab_title` / `pane_title`
  ([workspace/mod.rs:1045](../../../src/workspace/mod.rs)), lus par la géométrie des barres,
  le titre de la fenêtre et la palette.
- Secrets : `Masker` ([secrets.rs](../../../src/assistant/secrets.rs)), déplacé en
  `timeline/secrets.rs` avec `spans` public par
  [#658](https://github.com/marmotz/graphene-term/issues/658).

## Conception

### État

`Session` gagne `presentation: Option<Presentation>` (masqueur et touches récentes). Le
mode est une surcouche : il ne modifie aucune valeur existante (tailles, décalages,
réglages), donc quitter restaure tout. Il n'est pas sauvegardé entre deux lancements.

`Action::TogglePresentationMode` (`toggle_presentation_mode`) : palette, menu des actions,
raccourci configurable, **sans raccourci par défaut**.

Un rechargement de la configuration pendant le mode s'applique aussitôt.

### Configuration

Section `[presentation]`, avec un contrôle par clé dans la fenêtre de réglages :

| Clé | Défaut | Rôle |
|---|---|---|
| `text_size` | `150` | Taille du texte en pourcentage (100 à 300 ; 100 désactive) |
| `show_keys` | `true` | Afficher les raccourcis et touches spéciales |
| `mute_notifications` | `true` | Couper les notifications |
| `mask_secrets` | `true` | Masquer les secrets reconnus |

La mention « la détection ne trouve pas tout » est placée sous la case `mask_secrets`.

### Texte agrandi

`grid_size` reçoit un facteur (1.0 hors du mode) : `pane_font_size(base, offset) * facteur`,
borné à `MAX_FONT_SIZE`. Le zoom manuel et les profils restent proportionnels. L'interface
(onglets, palette) garde sa taille. Les panneaux tmux suivent le même chemin que le zoom
manuel : tmux reçoit la nouvelle taille en cellules.

Écarté : changer les `font_offset` ou `font.size` (restauration à gérer, valeurs sauvées
dans la session).

### Touches affichées

Module pur `input/shown_keys.rs` :

- affichées : touches nommées (Entrée, Échap, Tab, Retour arrière, flèches, F1...), sauf
  Espace et les modificateurs seuls ; combinaisons avec Ctrl sans Alt ou avec Super ; Alt
  hors macOS ; toute touche consommée par un raccourci, une séquence ou un mode ;
- jamais affichées : le texte tapé, les touches mortes, Ctrl+Alt (AltGr sous Windows) et
  Option sous macOS quand elles produisent un caractère ;
- une répétition est regroupée (`×3`), les 4 dernières sont gardées, effacement après 2 s.

Libellés : ceux des raccourcis (`display_on`,
[keybindings.rs:450](../../../src/input/keybindings.rs)).

Saisie au clavier : enregistrement dans `key_press`, après le test de composition ; les
séquences et modes sont connus au retour de `route_key`. Les accélérateurs du menu macOS
ne passent pas par `key_press` : ils sont enregistrés à leur point d'entrée.

Dessin : une carte egui en bas au centre des panneaux (après
[#703](https://github.com/marmotz/graphene-term/issues/703)), au-dessus des modales.
Un redessin est programmé à l'expiration, aucun au repos.

### Notifications

Avec `mute_notifications`, `Session::notify` garde les compteurs des onglets mais n'envoie
ni notification de bureau ni badge ; les notifications en attente (limite de débit) sont
abandonnées à l'entrée. Rien n'est rejoué à la sortie ; le badge est resynchronisé. Les
autres fenêtres ne changent pas.

### Masquage

Module pur `renderer/frame/redact.rs` : à partir des cellules à afficher et des grilles
d'origine, remplace chaque caractère d'un secret par `•`. Même largeur (deux puces pour un
caractère large), donc ni repliement ni déplacement du curseur.

- Le texte analysé est celui des **lignes logiques de la grille d'origine** (repliement
  recollé via `WRAPLINE`), pas celui des seules lignes visibles : un secret coupé par le
  bord de la vue reste reconnu.
- Fenêtre d'analyse : les lignes visibles, plus 100 lignes au-dessus (clés privées).
- Le `Masker` vit le temps du mode : une valeur reconnue une fois est masquée partout,
  dans tous les panneaux de la fenêtre.
- Appliqué à la frame du panneau vivant et à celle du mode indices ; `FrameKey` gagne
  `masked`.
- API : `FrameText::read` lit le texte des grilles (à la capture ; le mode indices le lit
  avec sa frame figée), `Redactor::frame` masque la frame avant `with_preedit`,
  `Redactor::text` masque titres, palette et infobulles. `Redactor::known` croît avec les
  valeurs reconnues : à mettre dans `FrameKey`.
- Hors grille, la même fonction de masquage de texte s'applique aux titres d'onglet, de
  panneau et de fenêtre, à la palette et aux infobulles de lien. `app/control.rs`
  (sortie de la ligne de commande) n'est pas un affichage : inchangé.

Écartés : masquer à la sortie du PTY (modifie le contenu réel, copie comprise) ;
`[secret N]` (décale le texte et le curseur).

Coût : l'analyse n'a lieu qu'à la recapture d'un panneau, mais à chaque image pendant une
sortie rapide. À mesurer ; si nécessaire, mémoriser les portées par ligne logique.

### Limites, à écrire dans la documentation

- Un secret n'est masqué que dès qu'il est reconnu : les premiers caractères d'un jeton à
  préfixe (`ghp_…`) sont visibles pendant la frappe.
- Non masqués : les images, l'identité, les dialogues (aperçu d'un collage ou d'une copie
  demandée par un programme), l'assistant et la fenêtre d'export.
- La copie d'un passage masqué donne le texte réel.

### Signalement

`ToastNotice::PresentationStarted` : mode activé, et avec le masquage, « la détection ne
trouve pas tout ».

## Conséquences

- Aucun changement de comportement hors du mode.
- Documentation (5 langues) : page de configuration, raccourcis, nouvelle section dans la
  page qui couvre la fenêtre ; les 2 README ; `docs/dev/architecture/modules.md` ;
  `config.default.toml` ; changeset `feature`.

## Tests

- `redact` : repliement, secret coupé par la vue, caractères larges, clé multiligne, valeur
  répétée.
- `shown_keys` : texte jamais affiché, AltGr, Option, répétition, expiration.
- `refresh` : taille agrandie, borne, restauration.
- `notices` : rien envoyé, compteurs conservés.
- Réglages : un contrôle par clé. Dessin : formes de la carte des touches.

## Découpage en tâches d'implémentation

- [#735](https://github.com/marmotz/graphene-term/issues/735) : mode, texte agrandi et toast (après #712)
- [#737](https://github.com/marmotz/graphene-term/issues/737) : notifications coupées (après #735)
- [#739](https://github.com/marmotz/graphene-term/issues/739) : touches affichées (après #735, #703)
- [#741](https://github.com/marmotz/graphene-term/issues/741) : masquage pur des secrets dans les frames (après #658)
- [#743](https://github.com/marmotz/graphene-term/issues/743) : masquage à l'écran (après #735, #741)
