# README périmé et sans image : conception technique

Décisions produit : [overview.md](overview.md).

## 1. Script de captures `scripts/screenshots.mjs`

Node, sans dépendance, comme `scripts/changeset.mjs`. Linux X11 uniquement ; demande
`xdotool` et `import` (ImageMagick).

### Alternatives

- **Retenu** : piloter le vrai binaire et capturer sa fenêtre, comme la procédure de
  `docs/dev/development.md:283` (« Manual check on X11 »).
- Écarté : rendu hors écran en Rust. `src/renderer/offscreen.rs` existe, mais composer
  toute la fenêtre (terminal et egui) hors écran demande un développement nettement plus
  gros.

### Déroulement

1. Vérifier `DISPLAY`, `xdotool`, `import` ; sinon erreur explicite.
2. `cargo build --release`.
3. Pour chaque thème (`graphene-night`, `graphene-day`), créer un dossier temporaire avec
   `HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_RUNTIME_DIR`, `XDG_DATA_HOME` et
   `XDG_CACHE_HOME` isolés. L'instance ne voit ni la configuration, ni la session, ni le
   processus de fond de l'utilisateur. `XAUTHORITY` doit pointer vers le fichier réel,
   puisque `HOME` change.
4. Y écrire :
   - `config.toml` : `theme` (`config.default.toml:85`), `help.tips = false`,
     `updates.check = false`, `updates.whats_new = false`, taille de fenêtre
     (`[window] width`, `height`) ;
   - un layout (`layouts/`, format dans `docs/en/profiles-and-layouts.md:171`) : deux
     onglets, le premier coupé en deux panneaux ;
   - un `.bashrc` à l'invite fixe et un petit projet factice, pour ne montrer ni nom
     d'utilisateur ni nom de machine (`SHELL=/bin/bash`).
5. Lancer `graphene --layout <nom>`, trouver la fenêtre par le PID
   (`xdotool search --sync --pid`), et non par la classe, qui désignerait aussi les
   fenêtres ouvertes de l'utilisateur.
6. Jouer le scénario avec `graphene ctl send-text` et `send-key`
   (`docs/en/remote-control.md`, « Type in a pane ») : une commande à longue sortie,
   repliée par `Ctrl+Shift+Z` envoyé avec `xdotool` (raccourci de la fenêtre, pas du
   programme), puis une commande réussie et une en échec.
7. Attendre la fin des commandes avec `graphene ctl get-text`, pas avec des délais fixes.
8. `import -window <id>` vers un fichier temporaire.
9. Arrêter l'instance et ses programmes, supprimer les dossiers temporaires, y compris en
   cas d'erreur.

Sortie : `docs/images/screenshot-dark.png` et `docs/images/screenshot-light.png`. Les deux
ne sont copiées qu'une fois les deux captures réussies.

Option `--out <dossier>` pour écrire ailleurs.

## 2. Intégration à la release

`release()` (`scripts/changeset.mjs:848`) calcule tout avant la première écriture. Les
captures s'y insèrent de la même façon :

- après les calculs et avant la première écriture, lancer `scripts/screenshots.mjs` du
  dépôt ; un échec arrête la release sans rien modifier ;
- `--dry-run` ne lance rien ;
- `--no-screenshots` permet une release depuis une machine sans session X11 ;
- `git add .` de `docs/Release.md` inclut déjà les images.

`docs/Release.md` mentionne les prérequis (X11, `xdotool`, ImageMagick, ne pas toucher au
clavier pendant la capture). Le workflow `.github/workflows/release.yml` est conservé :
il construit et publie les paquets, et ne change pas.

## 3. README (`README.md` et `README.fr.md`)

- Remplacer le commentaire de capture (lignes 9 à 12) par un `<picture>` :

  ```html
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/screenshot-dark.png">
    <img alt="Graphene Term" src="docs/images/screenshot-light.png">
  </picture>
  ```

  Le commentaire cite `docs/images/README.md`, qui n'existe pas : il disparaît.
- Supprimer le paragraphe « Performance » (`README.md:164`, `README.fr.md:180`).
- En-tête du tableau : `Graphene`, sans version.
- Ligne « Interface translated » : `(en, fr, es, de, it)` ; revérifier les cases des autres
  terminaux, le critère affiché ayant changé.
- Ajouter la colonne Ghostty et revérifier versions, cases et notes de chaque terminal sur
  leur documentation officielle. Ghostty n'est pas installé sur la machine de
  développement : aucune case n'est remplie sans source.

## 4. `docs/dev`

- `development.md` : supprimer la section « Latest results » (lignes 249 à 282). La
  méthode et `scripts/benchmark-terminals.py` restent.
- `development.md` : documenter le script de captures.

`backlog/features/startup-and-memory/overview.md` cite 461 ms et 140 Mo depuis cette page :
préciser que ces mesures ont été retirées.

## 5. Tests

- `tests/changeset_script.rs` : le bac à sable des tests de release reçoit un faux
  `scripts/screenshots.mjs`. Cas couverts : script appelé, échec qui ne modifie aucun
  fichier, `--dry-run` et `--no-screenshots` qui ne l'appellent pas.
- `tests/screenshots_script.rs` (nouveau), sur le modèle de
  `tests/benchmark_script.rs` : faux `cargo`, `graphene`, `xdotool` et `import` dans le
  `PATH` ; vérifie l'isolation de l'environnement, la configuration écrite, le nettoyage
  et l'absence d'image en cas d'échec. La capture réelle se vérifie à l'oeil.

Changeset : `none` (aucun effet sur le produit).

## Découpage en tâches d'implémentation

- [#554](https://github.com/marmotz/graphene-term/issues/554) Script that captures the README screenshots
- [#555](https://github.com/marmotz/graphene-term/issues/555) Capture the screenshots during the release (dépend de #554)
- [#556](https://github.com/marmotz/graphene-term/issues/556) Show the light and dark screenshots in the READMEs (dépend de #554)
- [#557](https://github.com/marmotz/graphene-term/issues/557) Refresh the README comparison and drop the performance figures
