# Conception technique : barre d'en-tête des blocs

Produit : [overview.md](overview.md).

## État actuel

- Une carte = les lignes d'en-tête (prompt et commande figés, `Block::header`) puis la
  sortie ou la ligne de résumé ([view.rs](../../../src/timeline/view.rs), `Shape`, l. 88-192).
- `Summary` est déjà une ligne virtuelle sans grille (`RowSource`, l. 27-39).
- Chevron, signet, nom et hôte sont dessinés sur la première ligne de la carte
  (`card.rows.start`, [scene.rs](../../../src/renderer/scene.rs), l. 240-460) ; leurs zones de
  clic aussi ([layout.rs](../../../src/terminal/layout.rs), `hit`, l. 292-340).
- Durée et statut sont dans `Block` ([mod.rs](../../../src/timeline/mod.rs), l. 93-133) ;
  aucune heure de lancement.
- Les scripts zsh, bash et fish envoient `duration` avant `end`.
- Un bloc plus haut que la fenêtre garde ses lignes d'en-tête (`header_shown`, l. 139).

## Ligne virtuelle

Retenu : `RowSource::Bar(BlockId)`, première ligne de la carte.

- Écartés : écrire la barre dans la grille `header` (pollue copie, recherche, export) ;
  la dessiner dans l'intervalle ou la marge de la carte (pas de ligne dédiée).
- Présente pour la commande en cours et les blocs terminés dont le statut n'est ni
  `Empty` ni `Cancelled`, et si au moins un élément est activé. Jamais au prompt ni sur
  l'écran alternatif.
- `Shape` reçoit `bar: bool`. Sous le `cap`, la barre est prioritaire sur les premières
  lignes d'en-tête : `bar = cap - below >= 2`,
  `header = min(header_rows, cap - below - bar)`. L'en-tête épinglé montre donc barre et
  commande.
- La grille du PTY ne change pas ; `shapes`, `units`, `follow`, `reveal` intègrent la ligne.

Chevron, signet, nom et hôte s'y placent sans code de position nouveau, puisqu'ils
suivent `card.rows.start`. La ligne est vide de cellules : la commande reste libre.

À adapter (`Bar` traité comme `Summary` sans sortie) :

- `marks` : `clipped_top` faux quand la première ligne est `Bar`
  ([frame.rs](../../../src/renderer/frame.rs), l. 1008-1016) ; `scroll_bar` l'ignore.
- `bookmark_name_under` (l. 154-180) : pas de grille sur `Bar`.
- Sélection de texte ([timeline_selection.rs](../../../src/search/timeline_selection.rs),
  `grid_of`, `resolve`) : `Bar` se résout au début de l'en-tête, rien n'est copié d'elle.
- `pane_search`, `search/mod.rs`, `hints`, `path_lookup`, `trigger_editor`,
  `Pane::directories_of` : ignorer `Bar`. Les `matches!(.., Summary(_))` ne sont pas
  vérifiés par le compilateur : les relire un à un.
- `offer_assistant` : inchangé, le bouton tombe sur la ligne de commande.
- Le clic droit sur la barre ouvre le menu du bloc (`block_for_hit`).

## Heure de lancement et chrono

Nouveau signal `ESC ] 6973 ; <token> ; time ; <secondes Unix> ST`, envoyé avant `start`.

- Écarté : l'ajouter à `start` (les anciens parseurs perdraient la commande). Un genre
  inconnu est déjà ignoré ([signals.rs](../../../src/timeline/signals.rs), l. 521-522).
- zsh : `$EPOCHSECONDS`. bash 5 : `$EPOCHSECONDS` ; 4.2 à 4.4 : `printf '%(%s)T'` ;
  3.2 : rien. fish : `command date +%s` (un processus par commande, comme `base64`).
- `Current` et `Block` reçoivent `started_at: Option<SystemTime>`. Sans signal et hors
  relecture, Graphene prend sa propre horloge ; en relecture, pas d'heure.
- `permits` (ssh.rs, l. 262) traite `time` comme `start`. Sur un hôte distant, l'heure
  vient de son horloge.
- Chrono : durée = `Instant::now() - started` si connu, sinon `now - started_at`
  (relecture), affichée à partir de 1 s. Une échéance à la seconde rejoint
  `set_control_flow` ([application.rs](../../../src/app/application.rs), l. 1071),
  seulement tant qu'une barre avec commande en cours est visible et la durée activée.

## Format

- Durée : `format_duration`. Code : `Status::Failure(code)` seulement, avec la formule
  des signets.
- Heure : locale, `HH:MM` si le jour est celui d'aujourd'hui, sinon date et heure
  (`format_datetime`, [i18n.rs](../../../src/i18n.rs), l. 2125, à sortir de son
  `expect(dead_code)`), plus un formateur heure seule. Conversion `epoch -> tm` à
  ajouter dans [clock.rs](../../../src/platform/clock.rs) avec `localtime_r`.
- Disposition : code, durée, heure à gauche ; boutons, hôte, nom du signet, signet et
  chevron à droite. Faute de place, on retire l'heure puis la durée ; le code reste.

## Boutons

- Icônes `RectInstance` avec infobulle, visibles sur la carte sous le pointeur
  (`hovered_card`, [hover.rs](../../../src/app/hover.rs), l. 214-226).
- Nouveau `Hit` pour les boutons de barre ; à compléter dans `broadcast_press`
  ([pointer.rs](../../../src/app/pointer.rs), l. 275-282), `card_for_hit` et le pointeur.
- Copie : texte de `block_actions::text` (`Part::Command`, `Part::Output`) du bloc visé,
  quelle que soit la sélection. Commande en cours : pas de « copier la sortie ».
- « ... » : les seules actions du bloc (`context_menu::block_menu`), ancrées sous le
  bouton ; le clic droit garde aussi celles du panneau.

## Configuration et réglages

Section `[blocks]`, six booléens à `true` : `show_duration`, `show_exit_code`,
`show_start_time`, `copy_command_button`, `copy_output_button`, `menu_button`.

- Tous à `false` : pas de `Bar`, affichage actuel.
- Nouvelle section « Blocs » des réglages (`SettingsSection::Blocks`, après
  `Scrollback`), avec libellés et aides.
- Rechargement à chaud : la timeline reçoit le booléen « barre active ».
- `config.default.toml` et pages de configuration.

## Tests

- `view` : hauteur, `cap`, en-tête épinglé, prompt et blocs vides sans barre.
- `frame`, `scene`, `layout` : éléments sur la barre, priorité à l'étroit, zones de clic.
- Sélection, recherche : la barre n'est ni copiée ni trouvée.
- `signals`, scripts shell : `time`, relecture.
- Config et réglages : les six clés.

## Documentation

`docs/*/command-blocks.md` (nouvelle section, chevron et signet déplacés),
`configuration.md`, `README.md`, `README.fr.md`, `docs/dev/` (signal `time`, ligne
virtuelle), changeset.

## Découpage en tâches d'implémentation

- [#593 Barre d'en-tête avec durée et code de sortie](https://github.com/marmotz/graphene-term/issues/593)
- [#595 Heure de lancement](https://github.com/marmotz/graphene-term/issues/595)
- [#597 Chrono de la commande en cours](https://github.com/marmotz/graphene-term/issues/597)
- [#599 Boutons de copie et de menu](https://github.com/marmotz/graphene-term/issues/599)
