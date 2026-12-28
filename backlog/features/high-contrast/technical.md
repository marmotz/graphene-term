# Conception technique : contraste et information sans la couleur

Voir [overview.md](overview.md).

## Marqueurs d'échec

Aujourd'hui, la bande d'une carte est un seul `RectInstance` arrondi, coloré selon
`Status` (`src/renderer/scene.rs:171`, couleurs dans `src/renderer/frame.rs:445`).

- **Tirets** : pour `Status::Failure`, la bande devient une suite de `RectInstance`
  (tiret `cell.height / 3`, vide `cell.height / 6`, coupés au bas de la carte).
- **Croix** : nouvelle forme `Shape::Cross` (`src/renderer/rects.rs`, `rect.wgsl`), deux
  traits en diagonale dans la couleur d'échec. Carré d'une cellule de large, centré sur
  `margin + card_pad` (`src/terminal/layout.rs:93`), sur la première ligne de la carte.
  La grille ne bouge pas.
- La croix n'est pas dessinée si la carte est coupée en haut (`Card::clipped_top`), ni
  dans une grille sans marge (`GridLayout::exact`, panneaux tmux).

Alternative écartée : élargir la marge à une cellule, qui coûte une colonne à tous.

## Progression

`progress_rects` (`src/renderer/progress_bar.rs:11`) renvoie la piste et un remplissage,
pour les blocs (`src/renderer/scene.rs:197`) comme pour les onglets et barres de panneau
(`src/renderer/chrome/scene.rs:1352`). Il renvoie désormais un `Vec<RectInstance>` :

- `ProgressState::Error` : remplissage en tirets (tiret 4 épaisseurs, vide 2).
- `ProgressState::Paused` : deux entailles de 2 épaisseurs près de la fin du
  remplissage, séparées de 2 épaisseurs. Un remplissage trop court reste plein.

Pas d'autre changement : la diffusion a déjà un signe (`»` suivi du nombre,
`src/renderer/chrome/scene.rs:258`), et les triggers gardent leur seule teinte de fond.

## Thèmes à fort contraste

- Deux thèmes intégrés, `graphene-contrast-dark` et `graphene-contrast-light`, dans
  `themes/` et `BUILT_IN` (`src/theme/mod.rs:32`).
- Critère testé (`src/theme/tests.rs`) : texte et couleurs ANSI normales et vives à 7:1
  au moins sur le fond (hors noir sur sombre et blanc sur clair).

### Préférence du système

`src/theme/appearance.rs` lit seulement `color-scheme`. Le portail expose aussi
[`contrast`](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html)
(`u`, 0 normal, 1 élevé, valeur inconnue traitée comme 0).

- `Appearance` devient une structure : schéma clair ou sombre, et `high_contrast`.
- `watch` lit les deux clés avant le premier envoi (la première fenêtre attend cette
  valeur), puis suit `SettingChanged` pour les deux. Une clé `contrast` absente vaut 0.
- `ThemeConfig::active` (`src/config/values.rs:618`) rend le thème à contraste du bon
  schéma si `theme.light` et `theme.dark` sont définis et `high_contrast` est vrai.
  Sans suivi du système, rien ne change.

### Choix manuel pendant le contraste élevé

Le choix de l'utilisateur l'emporte jusqu'au prochain changement d'apparence du système.

- Un thème choisi dans le menu ou les réglages (`src/app/overlays.rs:645`,
  `src/settings/model.rs:1132`) pose un drapeau en mémoire qui ignore le contraste élevé.
- `set_appearance` (`src/app/application.rs:823`) le retire.
- Non persisté : au redémarrage, le thème à fort contraste revient.

Alternative écartée : garder le thème à contraste avec une note explicative.

## Contraste minimal

### Configuration

`theme.minimum_contrast = "off" | "readable" | "strong"` (défaut `off` ; 4,5:1 et 7:1).

### Application

- `readable_on`, `luminance` et `contrast_ratio` (`src/renderer/chrome/scene.rs:223-256`)
  passent dans `src/theme/contrast.rs`, avec le ratio en paramètre. Les barres de panneau
  gardent 4,5.
- Nouvelle passe `Frame::ensure_contrast(ratio)`, qui corrige `fg` par rapport à `bg`.
  Appelée à la fin de la capture (`src/app/redraw.rs:380-420`), après sélection,
  triggers, recherche, lien et pré-édition, avant `dimmed` : l'atténuation d'un panneau
  inactif reste voulue. Même passe dans `src/app/hints.rs:142`, avant `with_hints`.
- Cellules non corrigées :
  - `fg == bg` (texte masqué par le programme) ;
  - filets, blocs et séparateurs Powerline (U+2500–U+259F, U+E0B0–U+E0BF), dont la
    couleur dessine une forme ;
  - images.
- Le niveau entre dans `FrameKey` (`src/app/redraw.rs:39`), sinon le cache garde
  l'ancien rendu.
- Sur fond translucide, le calcul se fait avec la couleur de fond du thème.
- Les exports (HTML, image) gardent les couleurs du thème.
- L'interface (onglets, palette, réglages) n'est pas concernée.

## Réglages

| Clé | Défaut | Contrôle |
| --- | --- | --- |
| `theme.minimum_contrast` | `off` | liste à trois choix, près du thème |
| `blocks.failure_dashes` | `true` | interrupteur, section des blocs |
| `blocks.failure_symbol` | `true` | interrupteur, section des blocs |

La section `[blocks]` est aussi prévue par
[block-header-details](../block-header-details/technical.md) : la première des deux
features livrée la crée.

## Documentation

Pages des thèmes, des blocs de commande et de configuration (cinq langues),
`README.md`, `README.fr.md`, `config.default.toml`, `docs/dev/` (module
`theme/contrast`, clé `contrast` du portail).

## Découpage en tâches d'implémentation

- [#638](https://github.com/marmotz/graphene-term/issues/638) : Marqueurs d'échec
- [#642](https://github.com/marmotz/graphene-term/issues/642) : Progression en erreur ou en pause
- [#646](https://github.com/marmotz/graphene-term/issues/646) : Contraste minimal
- [#648](https://github.com/marmotz/graphene-term/issues/648) : Thèmes à fort contraste
- [#649](https://github.com/marmotz/graphene-term/issues/649) : Préférence système de contraste (dépend de #648)
