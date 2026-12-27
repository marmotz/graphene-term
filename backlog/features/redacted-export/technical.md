# Partager un bloc sans ses secrets : conception technique

Voir [overview.md](overview.md).

## Existant

- La fenêtre d'export ([mod.rs](../../../src/app/export/mod.rs), `ExportWindow`) copie les blocs
  dans un `Document` à l'ouverture ([export/mod.rs](../../../src/timeline/export/mod.rs)) :
  `command: Option<String>` et `lines: Vec<Vec<Span>>` (lignes logiques, repliement recollé).
- Markdown, HTML, ANSI et le texte brut de repli ne lisent que ce `Document`.
- Le PNG ne le lit pas pour la sortie : `export_rows`
  ([frame.rs:772](../../../src/renderer/frame.rs)) relit la grille vivante de la timeline, et la
  `Frame` est construite une fois pour toutes à l'ouverture (`open_export`).
- [secrets.rs](../../../src/assistant/secrets.rs) : `Masker`, pur, un numéro par valeur, remplace
  par `[secret N]`. `spans()` est privé, `restored` porte sur des numéros.
- `Block::host` ([timeline/mod.rs:126](../../../src/timeline/mod.rs)) donne le `user@host` d'un
  bloc distant ; le dossier personnel distant est dans `Link::home`
  ([ssh.rs](../../../src/timeline/ssh.rs)), conservé après le `leave`.

## Conception

### Détection partagée

Déplacer `assistant/secrets.rs` (et ses tests) vers `timeline/secrets.rs`, famille dont
l'assistant dépend déjà. Exposer la recherche des portées (`spans`) et l'enregistrement d'une
valeur, `mask()` restant inchangé pour l'assistant.

Écarté : laisser le module dans `assistant` (l'export dépendrait de l'assistant) ; créer une
famille `privacy` pour un seul module.

### Masquage : `timeline/export/redact.rs` (pur)

Entrées :

- `secrets: bool`, `identity: bool` ;
- `Identity` : noms d'utilisateur, noms de machine, dossiers personnels ;
- `restored: BTreeSet<String>` : valeurs rétablies par clic ;
- `added: BTreeSet<String>` : valeurs masquées à la main.

Sorties : le `Document` masqué, et pour chaque ligne les marques (portée, valeur d'origine),
utilisées par l'aperçu et par l'image.

Règles :

- Le texte analysé d'un bloc est la commande puis les lignes de sortie jointes par `\n`
  (clés privées sur plusieurs lignes). Les portées sont ensuite découpées par ligne ; une marque
  garde la valeur entière, pour que le rétablissement porte sur tout le secret.
- Deux passes sur tout le document : d'abord apprendre les valeurs, puis remplacer. Sinon une
  valeur détectée dans le second bloc resterait en clair dans le premier.
- Remplacements : secrets et valeurs ajoutées à la main `[secret N]`, utilisateur `[user]`,
  machine `[host]`, dossier personnel `~`.
- Toute correction porte sur toutes les occurrences de la valeur (décision actée).
- Les corrections manuelles s'appliquent même si les deux cases sont décochées.
- Dossier personnel : le plus long d'abord, seulement suivi de `/`, de la fin ou d'un
  caractère hors chemin (`/home/bob` ne touche pas `/home/bobby`).
- Utilisateur et machine : mot entier (voisins ni alphanumériques ni `_`), sensible à la
  casse. La machine est masquée sous son nom complet et son nom court. `root` et les noms de
  moins de 3 caractères sont ignorés : ils n'identifient personne et masqueraient trop.
- La ligne de statut n'est pas analysée.

### Identité (collectée à l'ouverture)

- Locale : `user_name(geteuid())` ([process.rs:79](../../../src/terminal/process.rs), à
  exposer), `opener::hostname()`, `HOME`.
- Distante (décision actée) : pour chaque bloc exporté avec `host`, les deux parties du
  `user@host`, et le `home` du lien correspondant, via un nouvel accesseur de `Timeline`.
- L'identité locale est masquée aussi dans un bloc distant.

### Image PNG

`Frame::export` est scindé :

1. à l'ouverture, capture des cellules de chaque bloc (après `reflow`), avec la continuation
   de ligne (`WRAPLINE`) ;
2. à chaque changement du masquage, construction de la `Frame` à partir de cette capture et
   des marques : les lignes logiques sans marque sont reprises telles quelles, les autres sont
   recomposées (remplacement, puis nouveau repliement sur `columns`). La commande masquée
   passe par `text_rows`.

La fenêtre garde l'`Arc<Mutex<ImageStore>>` de la panne pour `attach_images`. Le cache
`picture` est vidé à chaque changement, et le test de taille maximale refait.

Attention : les portées se comptent en caractères, les caractères de largeur nulle des `Span`
n'ayant pas de cellule propre. L'indice des lignes logiques doit être le même que dans
`styled_lines` : à couvrir par un test (repliement, caractères larges, combinants).

Écartés : dessiner le PNG depuis le `Document` (perd les images affichées) ; relire la
timeline à chaque changement (le bloc peut avoir été évincé).

Le contenu des images affichées dans la sortie n'est pas masqué.

### Fenêtre et aperçu

- Deux cases « Masquer les secrets » et « Masquer mon identité » sous le choix du format,
  avec la mention courte en texte faible dessous. `CHROME`
  ([view.rs](../../../src/app/export/view.rs)) augmente d'autant.
- Nouvelles `Request` : bascule de chaque case, `Restore(valeur)`, `Mask(texte)`.
- Une marque est dessinée soulignée, avec la valeur d'origine au survol ; un clic la rétablit.
  Une valeur rétablie reste repérée et un clic la masque de nouveau.
- Sélection : `LabelSelectionState` ne donne pas le texte sélectionné. Elle est remplacée par
  une sélection propre à l'aperçu (ancre et tête en (ligne, caractère), `Galley::cursor_from_pos`),
  qui conserve la copie au clavier. Un bouton « Masquer la sélection » apparaît dans la rangée
  du bas. Une sélection vide ou blanche est ignorée.
- Les marques sont positionnelles (`~` existe naturellement, on ne peut pas les retrouver par
  recherche). HTML et ANSI parcourent déjà le document ; pour Markdown, une fonction pure
  associe chaque ligne rendue à sa ligne de document.
- Onglet PNG (décision actée) : pas d'interaction sur l'image, une mention indique de corriger
  depuis un format texte.

### Mémorisation

`ExportState` ([state/export.rs](../../../src/state/export.rs)) gagne `mask_secrets` (défaut
`true`) et `mask_identity` (défaut `false`), avec `#[serde(default)]` et un `Default` écrit à la
main, pour qu'un `export.json` existant reste lu. Comme le format, ils sont enregistrés après
une copie ou un enregistrement réussi. Les corrections manuelles ne sont pas enregistrées.

Ce n'est pas une clé de `config.toml` : rien à ajouter à la fenêtre de réglages.

## Conséquences

- Comportement changé : un export masque désormais les secrets par défaut.
- L'assistant ne change pas, seul son chemin d'import.
- Traductions : libellés des deux cases, mention, bouton, mention PNG.
- Documentation : « Exporting blocks » de `command-blocks.md` (5 langues), README (2),
  `docs/dev/architecture/modules.md`, changeset `feature`.

## Tests

- `redact` : deux passes, multi-lignes, rétablir, ajouter, chaque règle d'identité.
- `frame` : ligne masquée repliée, images conservées, indices de lignes.
- Vue : cases, clic sur une marque, sélection puis masquage, formes dessinées.
- `state/export` : ancien fichier relu, défauts.

## Découpage en tâches d'implémentation

- [#658](https://github.com/marmotz/graphene-term/issues/658) : détection partagée et masquage pur
- [#659](https://github.com/marmotz/graphene-term/issues/659) : image PNG construite à partir des lignes capturées
- [#660](https://github.com/marmotz/graphene-term/issues/660) : case « Masquer les secrets » (après #658, #659)
- [#661](https://github.com/marmotz/graphene-term/issues/661) : case « Masquer mon identité » (après #660)
- [#662](https://github.com/marmotz/graphene-term/issues/662) : rétablir et masquer dans l'aperçu (après #660)
