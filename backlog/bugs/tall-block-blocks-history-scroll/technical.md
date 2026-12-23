# Conception technique

## Cause

[`view::scroll_block`](../../../src/timeline/view.rs) (`src/timeline/view.rs:503`)
ne passe la main à l'historique que vers le bas :

```rust
let scrolled = scroll_output(timeline, live, id, lines, delta);
if delta < 0 && scrolled == 0 {
    scroll_timeline(timeline, live, lines, delta * ROW_UNITS as isize);
} else {
    reveal(timeline, live, lines, id);
}
```

Au début de la sortie, un cran vers le haut (`delta > 0`) donne `scrolled == 0` et
tombe dans `reveal`, qui ne fait rien puisque le bloc est déjà visible.
[`mouse::wheel_target`](../../../src/input/mouse.rs) (`src/input/mouse.rs:245`)
continue de désigner ce bloc tant que sa sortie dépasse son plafond : la molette
reste bloquée.

## Solution retenue

Dans `scroll_block`, passer à la timeline dès que la sortie n'a pas bougé, dans les
deux sens :

```rust
if scrolled == 0 {
    scroll_timeline(timeline, live, lines, delta * ROW_UNITS as isize);
} else {
    reveal(timeline, live, lines, id);
}
```

Mettre à jour le commentaire de la fonction.

Alternatives écartées :

- Changer `wheel_target` pour désigner la timeline quand le bloc est en butée : la
  règle de butée serait dupliquée hors de `view`, et `Shift+PageUp` resterait bloqué.
- Verrouiller la cible pendant un geste (comme certains navigateurs) : ajoute un état
  et un délai, sans besoin exprimé.

## Conséquences vérifiées

- **Molette** (`Pane::mouse_wheel`, `src/terminal/pane.rs:1615`) : corrigée sans
  changement, y compris sur la carte courante (commande en cours), qui passe par la
  même fonction.
- **`Shift+PageUp`** (`Pane::scroll_page`, `src/terminal/pane.rs:720`) : au début du
  bloc sélectionné, remonte aussi l'historique (décidé).
- **Palette de commandes** (`src/renderer/chrome/command_palette.rs:222`) : l'action
  « page vers le haut » est aujourd'hui grisée quand le bloc est à son début. La
  condition devient `scroll.min(max) < max || timeline_scroll < max_timeline`,
  symétrique de celle vers le bas. Mettre à jour le commentaire.
- **Reste d'un cran** : un cran qui atteint le début du bloc ne reporte pas le surplus
  sur l'historique ; le suivant le fait. C'est déjà le cas vers le bas.
- **Redescente** : quand un bloc resté à son début repasse sous le pointeur, la
  molette fait d'abord défiler sa sortie et `reveal` le montre en entier. C'est
  l'enchaînement décidé, avec le comportement actuel.
- Aucun changement de configuration, donc rien dans la fenêtre des réglages.

## Tests

- `src/timeline/view.rs` : nouveau test, au début de la sortie un cran vers le haut
  augmente `timeline.scroll` et laisse le défilement du bloc inchangé, avec un bloc
  précédent qui devient visible.
- `src/timeline/view.rs:952` (`scrolling_a_capped_block_reveals_its_header`) : la
  ligne `assert_eq!(scroll_block(timeline, live, id, 5, 1), 0)` déplace désormais la
  timeline ; le `timeline.scroll = 0` qui suit garde la suite du test valide.
- `command_palette.rs` : « page vers le haut » reste active avec un bloc à son début
  et un historique au-dessus, et grisée en haut de l'historique.

## Documentation

- `docs/{en,fr,es,de,it}/command-blocks.md`, section « Scrolling » : préciser qu'au
  début ou à la fin du bloc, le défilement continue dans l'historique.
- `docs/dev/architecture.md:1405` : même précision.
- Changeset de type `fix`, dans les cinq langues.

## Découpage en tâches d'implémentation

- [#516](https://github.com/marmotz/graphene-term/issues/516) : fix(blocks): keep scrolling the history past the top of a tall block
