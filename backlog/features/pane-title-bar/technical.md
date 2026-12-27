# Conception technique : barre de titre des panneaux

Voir [overview.md](overview.md).

## Existant

- Hauteur : `pane_bar::height` (`src/renderer/chrome/pane_bar.rs:19`) rend
  `UiMetrics::bar_height` (`src/renderer/chrome/tab_bar.rs:36`), celle des onglets :
  ligne + 2 × 6 px (30 px pour une ligne de 18 px).
- Couleurs : `pane_bar_colors` (`src/renderer/chrome/scene.rs:199`). Actif : fond
  `palette_match`, texte `palette_background`. Inactif : 15 % d'accent
  (`INACTIVE_PANE_BAR`, `scene.rs:46`) sur `tab_bar_background`, texte `tab_active_text`.
- Panneau actif : `scene::panes` (`scene.rs:1270`) dessine un cadre `ACTIVE_BORDER` à
  partir de deux panneaux, sauf dans une fenêtre tmux (`layout.title_bar`).
- Panneaux inactifs atténués : `Frame::dimmed(INACTIVE_PANE_DIM)` (`src/app/redraw.rs:421`).

## Conception

### Hauteur

Dans `pane_bar.rs`, une constante `VERTICAL_PADDING: f32 = 3.0` (pixels logiques) :

```rust
pub fn height(metrics: UiMetrics) -> f32 {
    (metrics.line_height + 2.0 * VERTICAL_PADDING * metrics.scale).round()
}
```

Soit 24 px pour une ligne de 18 px. `UiMetrics::bar_height` ne change pas (onglets).

Tous les consommateurs passent déjà par `pane_bar::height` ou `height_in` : géométrie
(`app/geometry.rs:187`), taille initiale de la fenêtre (`app/application.rs:639`), cartes
tmux (`app/tmux.rs:414`), taille minimale d'un panneau (`workspace/tree.rs:54`). Les
fenêtres tmux gardent leur barre d'une cellule (`Layout::title_bar`).

### Couleurs

`pane_bar_colors`, hors diffusion :

| Panneau | Fond                 | Texte               |
|---------|----------------------|---------------------|
| Actif   | `tab_bar_background` | `tab_active_text`   |
| Inactif | `tab_bar_background` | `tab_inactive_text` |

En diffusion, rien ne change (actif : `pane_broadcast` plein ; inactif : teinte à
`INACTIVE_BROADCAST_BAR`). `INACTIVE_PANE_BAR` est supprimée.

Mettre à jour le commentaire de `pane_bar_colors`, et ceux de `pane_progress_colors` et
`pane_badge_fill` : la barre pleine n'est plus celle du panneau actif en général. Leur code
reste correct : sur fond neutre, progression et badge prennent l'accent.

### Repérage du panneau actif

Aucun nouveau dessin. `scene::panes` ne change pas.

| Cas                    | Repère                                       |
|------------------------|----------------------------------------------|
| Panneau seul           | aucun (rien à distinguer)                    |
| Plusieurs panneaux     | cadre d'accent, titre contrasté, atténuation |
| Fenêtre tmux à plusieurs | titre contrasté, atténuation               |

## Alternatives écartées

- Liseré d'accent en haut de la barre : redondant avec le cadre ; écarté aussi pour le
  panneau seul et tmux.
- Supprimer le cadre au profit du liseré : écarté, le cadre est conservé.
- Masquer la barre pour un panneau seul : écarté, la hauteur changerait au découpage.
- Teinte d'accent sur la barre active : moins discrète.

## Tests

- `pane_bar/tests.rs` : hauteurs attendues 24 (au lieu de 30) et 48 en HiDPI (au lieu de
  60), et les rectangles de contenu qui en découlent.
- `scene/tests.rs` : remplacer
  `active_pane_bar_is_the_accent_and_an_inactive_one_a_muted_accent` par le cas neutre ;
  adapter les couleurs attendues des barres (badge : accent sur les deux barres, profil,
  ordre de dessin).

## Documentation

- `docs/<lang>/tabs-and-panes.md`, section « Pane title bar » : le panneau actif n'a plus de
  barre à la couleur d'accent ; décrire le cadre et le titre.
- `docs/dev/architecture.md` (vers la ligne 1862) : hauteur et couleurs.
- Vérifier les captures d'écran du README et du guide si elles montrent la barre.
- Changeset de type `change`.

## Découpage en tâches d'implémentation

- [#604](https://github.com/marmotz/graphene-term/issues/604) : barres de titre plus fines et neutres.
