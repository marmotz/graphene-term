# Écritures de droite à gauche : conception technique

Voir [overview.md](overview.md). Références vérifiées sur la branche
`feature-project-security` (bab0f9b3).

## Principe

La grille d'`alacritty_terminal` reste dans l'ordre logique. Le réordonnancement est
une transformation d'affichage, et son inverse sert à la souris. La copie, la
recherche, les liens, l'export texte et le serveur `--mux` ne changent pas.

## État actuel

- `RowStyle::row` ([frame.rs:927](../../../src/renderer/frame.rs)) produit une
  `FrameCell` par colonne, avec un seul `char`. Les caractères combinés de
  `Cell::zerowidth()` sont perdus au dessin (la copie, elle, les garde).
- Avec les ligatures, `push_runs` ([scene.rs:640](../../../src/renderer/scene.rs))
  donne des suites de cases à cosmic-text, et `shape_text`
  ([glyphs.rs:703](../../../src/renderer/glyphs.rs)) suppose un caractère par case.
- `point_at` ([layout.rs:344](../../../src/terminal/layout.rs)) rend la colonne et le
  côté visuels, utilisés tels quels comme point logique (`layout.rs:326`,
  `pane.rs:1402`, `1437`, `1615`).
- `Term` ignore `CSI 8 h/l` (`Mode::Unknown`), les modes privés inconnus et SCP
  (`set_scp` reste le `Handler` vide de `vte`).
- `unicode-bidi` 0.3.18 est déjà dans `Cargo.lock` (dépendance de cosmic-text).

## Conception

### 1. Module `terminal::bidi` (pur)

`src/terminal/bidi.rs`, avec `unicode-bidi` en dépendance directe.

- Entrée : les cellules d'un paragraphe (lignes jointes par `WRAPLINE`), la direction
  par défaut et la détection.
- Sortie : par ligne, `None` si elle est inchangée, sinon la table colonne visuelle →
  colonne logique et le niveau de chaque case (impair = droite à gauche).
- Les niveaux sont calculés sur le paragraphe entier, le réordonnancement ligne par
  ligne. Les blancs de fin suivent la règle L1 : un paragraphe de droite à gauche est
  aligné à droite.
- Une case large et son spacer restent ensemble, dans le même ordre.
- Sortie rapide : aucun caractère de droite à gauche dans le paragraphe et direction
  par défaut gauche à droite → `None`, sans allocation.
- Le paragraphe est lu en entier même s'il dépasse de la vue, dans la limite de 500
  lignes de part et d'autre.

### 2. Application à la frame

Une passe finale `Frame::reorder_bidi`, après les surlignages, les indices et la
préédition ([capture.rs:305-337](../../../src/app/redraw/capture.rs),
[hints.rs:172](../../../src/app/hints.rs)) et dans `Frame::export`. Tout ce qui est
posé en coordonnées logiques (sélection, recherche, déclencheurs, liens soulignés,
curseur bloc) suit la permutation sans code propre.

- Le curseur dessiné à part (`FrameCursor`) et `ligature_break` sont convertis par la
  table. La barre verticale se place à droite d'une case de droite à gauche.
- Les caractères à miroir (parenthèses, crochets) prennent leur forme miroir dans une
  case de niveau impair. Les cadres ne sont pas concernés.
- Les badges et résumés, posés ensuite par `scene.rs`, voient la ligne visuelle : sur
  une ligne alignée à droite, la place libre est à gauche. Le résumé cherche alors
  cette place au lieu de la fin de ligne.

### 3. Lettres arabes (`terminal::bidi::shaping`)

Une forme par case : chaque lettre est remplacée, à l'affichage seulement, par sa forme
isolée, initiale, médiane ou finale (blocs Unicode *Arabic Presentation Forms*),
choisie selon ses voisines logiques. Table construite depuis `UnicodeData.txt`.

- Lam + alef : la ligature occupe la première case, la seconde reste vide mais garde
  son fond.
- Une lettre sans forme dans ces blocs est dessinée telle quelle.
- Le glyphe, issu de la police ou du repli, est étiré ou réduit à la largeur de la
  case pour que les lettres se touchent. Cela ajoute un facteur horizontal à la clé de
  rastérisation de `Glyphs`.

Écarté : mettre en forme le mot entier puis l'étirer (plus beau, mais curseur et
sélection approximatifs).

### 4. Ligatures

`runnable` ([scene.rs:620](../../../src/renderer/scene.rs)) exclut les cases de droite
à gauche et les formes de présentation, dessinées une par une. Sinon cosmic-text les
réordonnerait une seconde fois.

### 5. Signes combinés

`FrameCell` porte les caractères combinés (`Option<Arc<[char]>>`, `None` pour presque
toutes les cases ; la structure n'est plus `Copy`, à adapter dans les appelants).
Ils sont dessinés par-dessus le caractère de base, dans la même case, quel que soit le
sens d'écriture et même quand le réglage `bidi` est coupé. La première tâche vérifie
que le placement par cosmic-text de la grappe « base + signes » est correct.

### 6. Modes des programmes

Nouveaux `Chunk` dans `Scanner`
([signals.rs:147](../../../src/timeline/signals.rs)), comme `ModifyOtherKeys` :

| Séquence            | Effet                                          |
|---------------------|------------------------------------------------|
| `CSI 8 h` (défaut)  | réordonnancement par le terminal               |
| `CSI 8 l`           | le programme envoie l'ordre visuel             |
| `CSI ? 2501 h/l`    | détection automatique (activée par défaut)     |
| `CSI n SP k`        | direction par défaut : 0, 1 (gauche), 2 (droite) |

Comme dans la proposition, la direction par défaut ne s'impose que si la détection
échoue ou est coupée : pour forcer, un programme envoie `CSI ? 2501 l` puis SCP.
Deux écarts avec elle : la détection est activée par défaut, et l'état n'est pas
mémorisé par paragraphe (les cellules d'alacritty ne s'y prêtent pas).

L'état vit dans `Timeline`, verrouillée à la fois par le thread PTY et la capture :

- un état par écran (principal, alternatif) ; celui de l'alternatif est remis à zéro
  quand on le quitte ;
- remis à zéro au prompt suivant et par `RIS` ;
- un bloc gelé garde l'état qu'il avait à sa fin ;
- sans intégration shell, l'état courant s'applique à tout l'historique.

Le rejeu du journal `--mux` reconstruit l'état sans code propre.

### 7. Ligne de saisie

Les paragraphes à partir de `prompt_start`
([mod.rs:254](../../../src/timeline/mod.rs)), tant que la phase est `Prompt`, et la
ligne de commande d'un bloc passé gardent la direction gauche à droite, sans
détection. Les mots arabes ou hébreux y sont réordonnés. Sans intégration shell, la
détection s'applique partout.

### 8. Souris

Une fonction unique convertit `(colonne visuelle, côté)` en `(colonne logique, côté)`,
côté inversé sur une case de droite à gauche. Elle sert à `Hit::Cell`, à la sélection,
aux liens au survol, au clic qui déplace le curseur du shell et aux coordonnées
envoyées aux programmes qui captent la souris (sauf en `CSI 8 l`).

La sélection reste logique : sa surbrillance peut être en plusieurs morceaux. Une
sélection en bloc porte sur les colonnes logiques. Les flèches ne sont pas inversées.

### 9. Réglage

`[font] bidi = true`, rechargé à chaud, avec son interrupteur dans les réglages à côté
des ligatures. `false` : ni réordonnancement ni formes arabes, les séquences sont sans
effet.

## Tests

- `terminal/bidi` : hébreu, arabe, ligne mixte, nombres, paragraphe replié, cases
  larges, direction forcée, sortie rapide.
- `shaping` : les quatre formes, lam-alef, signes entre deux lettres.
- `signals` : les quatre séquences, coupées entre deux lectures.
- `frame` : curseur, sélection en plusieurs morceaux, ligne de saisie, réglage coupé.
- `layout` : clic sur une case réordonnée.

## Documentation

Cinq langues, `README` (liste des fonctions ; les colonnes du comparatif sont à
vérifier avant d'être remplies), `config.default.toml`,
`docs/dev/architecture/modules.md` et `docs/dev/decisions.md`.

## Limites acceptées

- L'interface egui (en-têtes, palette, recherche) n'est pas concernée.
- Un programme plein écran qui ignore ces séquences peut mélanger ses panneaux.

## Découpage en tâches d'implémentation

- [#713](https://github.com/marmotz/graphene-term/issues/713) feat: draw combining marks in the grid
- [#714](https://github.com/marmotz/graphene-term/issues/714) feat: add the pure bidirectional layout module
- [#716](https://github.com/marmotz/graphene-term/issues/716) feat: display right-to-left text in logical order
- [#718](https://github.com/marmotz/graphene-term/issues/718) feat: map the mouse to right-to-left text
- [#719](https://github.com/marmotz/graphene-term/issues/719) feat: let programs control the text direction
- [#720](https://github.com/marmotz/graphene-term/issues/720) feat: join Arabic letters
