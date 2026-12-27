# Réglages de police : conception technique

Décisions produit : [overview.md](overview.md).

## Existant

- `line_height` (`src/renderer/glyphs.rs:66`) vaut `ceil(taille × 1,3)`, pour la grille et
  l'interface.
- `measure` (`glyphs.rs:401`) tire la largeur de cellule de l'avance du « M ».
- `GridFont { family, size }` (`glyphs.rs:100`) indexe métriques et caches. `FamilyId`
  est attribué par `family_id` (`glyphs.rs:450`).
- Le gras et l'italique sont demandés par `Weight::BOLD` et `Style::Italic` sur la même
  famille (`grid_attrs`, `glyphs.rs:507`).
- Cadres et Powerline viennent de la police ou du secours du système.
- Un profil ne change que `family` et `size` (`config/profiles.rs:32`), fusionnés dans
  `terminal/appearance.rs:151`.

## Configuration

| Clé de `[font]` | Type | Défaut | Bornes |
| --- | --- | --- | --- |
| `line_height` | nombre | 1.3 | 1.0 à 2.0 |
| `letter_spacing` | nombre, pixels logiques | 0.0 | -2.0 à 10.0 |
| `fallback` | liste de familles | `[]` | |
| `bold_family`, `bold_style` | texte | `""` | |
| `italic_family`, `italic_style` | texte | `""` | |
| `bold_italic_family`, `bold_italic_style` | texte | `""` | |

- Hors bornes : valeur ramenée à la limite et signalée, comme `font.size`
  (`config/reader.rs`, clés `font.*`).
- Famille vide : `font.family`. Style vide : `Bold`, `Italic` ou `Bold Italic`.
- Chaque clé est indépendante : le gras italique ne reprend ni `bold_family` ni
  `italic_family`.
- Un style s'écrit comme une graisse (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`,
  `SemiBold`, `Bold`, `ExtraBold`, `Black`), suivie ou non de `Italic` ou `Oblique`. Un
  style illisible est signalé et ignoré.
- Une famille ou une face absente suit le choix le plus proche de `fontdb`, comme
  `font.family` aujourd'hui.

Alternative écartée : une table par face (`[font.bold]`). Les clés plates passent par
`read_section_key` et par les réglages (`["font", clé]`) sans nouveau mécanisme.

## Rendu

### Jeu de polices

`FamilyId` devient `FaceSetId` : il désigne un jeu enregistré dans `Glyphs` (famille,
faces gras, italique et gras italique, liste de secours, interligne, espacement en pixels
physiques). `GridFont { faces, size }` reste la clé des métriques et des caches, et deux
profils différents ne partagent pas de glyphes à tort.

- L'application enregistre un jeu par combinaison effective (configuration + profils).
  Un changement d'échelle de fenêtre enregistre un jeu avec le nouvel espacement.
- `set_font` (`glyphs.rs:491`) vide le registre. `detached` (`glyphs.rs:354`) le copie,
  pour l'export d'image.

Alternative écartée : ajouter chaque valeur à `GridFont`, qui est `Copy` et `Hash` et ne
peut pas porter une liste.

### Interligne et espacement

- `measure` : hauteur `ceil(taille × line_height)`, largeur
  `max(1, avance + espacement)`. Aux défauts, le résultat est identique à aujourd'hui.
- Le glyphe est décalé de la moitié de l'espacement, dans `shape_char` et `shape_text`.
  Une ligature qui couvre N cellules est décalée de `N × espacement / 2`.
- L'interface garde `line_height(taille)` : `ui_metrics` ne change pas.
- Soulignement (`renderer/scene.rs:819`) et curseurs restent calés sur la cellule : avec
  un grand interligne, le soulignement s'éloigne du texte. Aux défauts, rien ne change.
- La vue d'aide et la bannière suivent la cellule de base, donc le nouvel interligne.

### Cadres, blocs et Powerline

Nouveau module `src/renderer/glyphs/builtin.rs` : il produit le masque alpha, à la taille
de la cellule, de U+2500 à U+259F et de U+E0B0 à U+E0B3.

- `Glyphs::get` (`glyphs.rs:621`) le place dans l'atlas, avec un cache par
  `(caractère, largeur, hauteur)` vidé avec l'atlas. Gras et italique sont ignorés.
- Les bords sont calculés en pixels entiers : deux cellules voisines se touchent, y compris
  quand la largeur de cellule est fractionnaire (largeur arrondie au pixel supérieur).
- `runnable` (`scene.rs:621`) exclut ces caractères des suites à ligatures.
- L'export d'image en profite sans changement.

Alternative écartée : des `RectInstance` (`renderer/rects.rs`). Les arcs, diagonales et
trames demandent de nouvelles formes dans le shader et un second chemin de dessin.

### Polices de secours

Le `Fallback` de cosmic-text 0.19 ne prend que des `&'static str`, pour tout le
`FontSystem` : il ne permet ni une liste lue dans la configuration ni une liste par profil.

Retenu : `Glyphs` choisit lui-même la famille.

1. La face demandée a le caractère : rien ne change.
2. Sinon, la première famille de `fallback` qui l'a sert à le dessiner.
3. Sinon, le secours du système s'applique, comme aujourd'hui.

Le résultat est mis en cache par `(jeu, caractère, gras, italique)`. Les caractères
servis par la liste sont exclus des suites à ligatures.

### Gras et italique

`grid_attrs` prend la famille, la graisse et la pente de la face du jeu. L'interface ne
change pas.

## Application, profils et réglages

- `FontOptions` (`glyphs.rs`), `font_options` et `font_changed`
  (`app/application.rs:154` et `:164`) reprennent les nouvelles clés. Un changement
  recalcule les cellules et redimensionne les terminaux, comme un changement de taille.
- `ProfileFont` et `read_font` (`config/profiles.rs:32` et `:331`) acceptent les mêmes
  clés, toutes optionnelles. `Appearances::load` les fusionne clé par clé, le premier
  profil gagnant. Une liste `fallback` remplace la liste globale, sans s'y ajouter.
- `pane_font` (`app/refresh.rs`) construit le jeu effectif. Les panneaux tmux gardent le
  jeu global.
- Réglages (`settings/model.rs`, section `Font`) :
  - interligne et espacement : champs numériques ;
  - faces : une liste de familles à chasse fixe, puis une liste des styles de la famille
    choisie ;
  - secours : liste ordonnée avec ajout, retrait, monter et descendre, parmi toutes les
    familles installées (les polices d'emoji ne sont pas à chasse fixe).
- L'éditeur de profil (`settings/view/profiles.rs`) propose les mêmes contrôles, avec
  l'entrée « réglage global ».

## Tests

- Lecture et bornes des clés, style illisible, fusion des profils.
- Cellule aux défauts identique à l'actuelle ; interligne et espacement appliqués.
- Masques des cadres : les traits atteignent les bords de la cellule à plusieurs tailles.
- Secours : ordre de la liste, puis système, avec des polices de test.
- Réglages : écriture de chaque clé.

## Découpage en tâches d'implémentation

- [#633](https://github.com/marmotz/graphene-term/issues/633) : Interligne et espacement des caractères
- [#637](https://github.com/marmotz/graphene-term/issues/637) : Cadres, blocs et Powerline tracés par le terminal
- [#640](https://github.com/marmotz/graphene-term/issues/640) : Polices de secours (après #633)
- [#644](https://github.com/marmotz/graphene-term/issues/644) : Faces du gras et de l'italique (après #633)
