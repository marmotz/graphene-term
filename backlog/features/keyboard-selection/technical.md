# Conception technique : sélection au clavier

Voir [overview.md](overview.md).

## Existant réutilisé

| Besoin | Code |
|---|---|
| Modes de touches, `Échap`, réglages, liste d'aide | `DEFAULT_MODES` (`src/input/keybindings.rs:470`), `KeyState` (`src/app/key_state.rs`) |
| Sélection sur plusieurs grilles (en-tête puis sortie), texte copié | `TimelineSelection` (`src/search/timeline_selection.rs`) |
| Déplacements vi (mots, début et fin de ligne) | `ViModeCursor::motion` (`alacritty_terminal` 0.26, `vi_mode.rs:74`) |
| Amener une ligne à l'écran (défilement du bloc et de l'historique) | `view::reveal_line` (`src/timeline/view.rs:670`) |
| Rendu à partir d'un terminal quelconque | `Frame::capture` (`src/renderer/frame.rs:506`) |
| Entrée, sortie et synchronisation d'un mode par panneau | `src/app/hints.rs` (`close_hints`, `sync_hints`) |

## Conception

### Entrée et sortie

- Nouvelle action `copy_mode`, `Ctrl+Shift+Y` par défaut, présente dans la palette. Elle
  entre dans un mode intégré `copy` de `DEFAULT_MODES`. `switch_mode:copy` fait de même.
- L'état du panneau (`Pane::copy`) suit le mode actif de `KeyState` : il est créé à
  l'entrée et supprimé quand le mode n'est plus `copy`.
- Le mode se ferme sur `Échap`, après une copie, au clic, au changement de panneau ou
  d'onglet, au redimensionnement, à la perte du focus et à l'ouverture d'un menu ou d'un
  dialogue. La molette fait défiler sans le fermer.
- À la sortie : effacer la sélection et revenir en bas (`scroll_to_bottom`).

### Écran figé

L'historique défile dans le mode, une image unique comme pour les hints ne suffit donc
pas. Les blocs finis ne changent plus ; seul le bloc courant bouge.

- À l'entrée : copier la grille vive (`term.grid().clone()`) dans un
  `Term<VoidListener>` de même taille, sans décaler les numéros de ligne, et retenir
  l'identifiant, la phase et l'en-tête du bloc courant.
- `view::shapes` et `view::sources` reçoivent cette limite : les blocs postérieurs sont
  ignorés et le bloc courant est lu dans la copie, même s'il est fini depuis.
- `view::follow` ne tourne pas pendant le mode. À la sortie, la vue revient en bas.
- Un bloc évincé par la limite de l'historique pendant le mode : le curseur passe au plus
  ancien bloc restant et la sélection est effacée.

Écartés :
- Suspendre la lecture du PTY : le programme serait bloqué, et les réponses aux requêtes
  du terminal aussi.
- Copier tout l'historique : double la mémoire.
- Laisser la sortie défiler : contraire à la décision produit.

### Curseur et sélection

- Module `terminal/copy_mode.rs` : état et déplacements, sans fenêtre ni presse-papiers,
  testable seul. Position : `(RowSource, Point)`.
- Le curseur reste dans son bloc. `vi_mode` déplace dans une grille ; le passage entre
  l'en-tête et la sortie du même bloc est géré par le module.
- Sélection : un `TimelineSelection` dont les deux bouts sont dans le bloc, de type
  `Simple`, `Lines` ou `Block`, posé sur les grilles par `timeline_selection::apply`.
- La sélection à la souris est effacée à l'entrée.
- Bloc replié : la ligne de résumé compte pour toute la sortie masquée, comme à la
  souris. `Z` déplie le bloc du curseur.
- Vue structurée : la grille affichée se parcourt comme une sortie.
- Sans intégration du shell, il n'y a qu'un bloc : le curseur parcourt tout.
- Programme en plein écran : le mode couvre l'écran visible seul, sans historique, saut de
  bloc ni recherche.
- Curseur de départ : dernière ligne visible, ou bloc sélectionné.
- Rendu : un curseur bloc dessiné sur la cellule, y compris dans une grille figée (nouvelle
  méthode de `Frame`, comme `with_hints`).

### Touches du mode `copy`

| Touches | Action |
|---|---|
| Flèches, `H` `J` `K` `L` | caractère, ligne |
| `Shift` + flèches | étendre la sélection (la commence s'il n'y en a pas) |
| `W` `B` `E` | mot suivant, précédent, fin de mot |
| `0` `$` `^`, `Home` `End` | début, fin de ligne, premier caractère |
| `PageUp` `PageDown` | une page |
| `G`, `Shift+G` | début, fin du bloc |
| `[` `]` | bloc précédent, suivant |
| `V`, `Shift+V`, `Ctrl+V` | sélection par caractères, lignes, rectangle |
| `Y`, `Enter` | copier et fermer (`copy, exit`) |
| `/`, `Ctrl+Shift+F` | recherche |
| `Z` | replier ou déplier le bloc |

`G` et non `gg` : un mode ne prend pas de séquence (`ValueError::SequenceInMode`).

Les déplacements sont de nouvelles actions `copy_*`, sans effet hors du mode. `copy`,
`previous_block`, `next_block`, `open_search` et `toggle_fold` existent : dans le mode,
elles agissent sur le curseur.

### Recherche

- La barre ouverte depuis le mode a le clavier : `key_press` (`src/app/keyboard.rs`) ne
  donne pas les touches au mode tant que `Pane::search_focused`.
- La recherche porte sur le contenu figé. Chaque résultat courant déplace le curseur et
  efface la sélection s'il est dans un autre bloc.
- `Échap` ferme la barre et laisse le curseur sur le résultat, dans le mode.
- Recherche déjà ouverte à l'entrée : le curseur part du résultat courant.

## Conséquences vérifiées

- Aucune nouvelle clé de configuration. La fenêtre des réglages liste déjà les modes et
  leurs touches ; il reste les libellés des actions `copy_*`.
- Un mode utilisateur déjà nommé `copy` fusionnerait avec le mode intégré : à signaler
  dans le changeset.
- `Ctrl+Shift+Y` est libre dans les raccourcis de Graphene. Non vérifié auprès des
  bureaux et des méthodes de saisie.
- Les raccourcis macOS (#581) devront prévoir l'équivalent `Cmd`.
- Mémoire : une copie de la grille vive le temps du mode.

## Tests

- `terminal/copy_mode/tests.rs` : déplacements, limites de bloc, types de sélection, texte
  copié, bloc replié.
- `timeline/tests.rs` : vue limitée quand le bloc courant finit et que d'autres arrivent.
- `input/keybindings/tests.rs` et `app/key_state/tests.rs` : mode `copy` et ses touches.
- `search` : résultats limités au contenu figé.

## Documentation

`docs/<lang>/selection-and-clipboard.md` (section du mode), `keybindings.md` (mode et
actions), `README.md` et `README.fr.md`, `docs/dev/architecture.md` (modules), changeset.

## Découpage en tâches d'implémentation

- [#631](https://github.com/marmotz/graphene-term/issues/631) Freeze the history view while new output arrives
- [#635](https://github.com/marmotz/graphene-term/issues/635) Enter a keyboard copy mode and move its cursor (après #631)
- [#639](https://github.com/marmotz/graphene-term/issues/639) Select and copy text in copy mode (après #635)
- [#643](https://github.com/marmotz/graphene-term/issues/643) Jump between blocks and fold them in copy mode (après #639)
- [#647](https://github.com/marmotz/graphene-term/issues/647) Put the copy mode cursor on search results (après #639)
