# Interface cohérente : conception technique

Voir [overview.md](overview.md). Les numéros de ligne datent du 27/12/2026, avec des
changements `macos-shortcuts` non commités dans l'arbre.

## État actuel

| Élément | Modèle (pur) | Dessin et mise en page |
|---|---|---|
| Palette | `CommandPalette` ([command_palette.rs:627](../../../src/renderer/chrome/command_palette.rs)) | `PaletteLayout` (`:993`), [scene.rs:287](../../../src/renderer/chrome/scene.rs) |
| Saisie de nom | `NameBox` (`name_box.rs`) | `NameBoxLayout`, `scene.rs:386` |
| Paramètres de snippet | `SnippetFill` (`snippets::fill`) | `snippet_popup.rs`, `scene.rs` |
| Dialogues | `ConfirmClose`, `SshModeRequest`, `GuardRequest` (`dialog.rs`) | `DialogLayout`, `scene.rs` |
| Menus | `ContextMenu` (`context_menu.rs`) | `MenuLayout`, `scene.rs:116` |
| Onglets, barres, recherche, bulles | `Workspace`, état de `Session` | `*Layout` de `renderer/chrome`, `scene.rs:87` |
| Export | `export::ExportWindow` | déjà en egui, `Modal` ([view.rs:80](../../../src/app/export/view.rs)) |

- Les surcouches sont une énumération, `Overlay` ([app/mod.rs:166](../../../src/app/mod.rs)).
- La couche egui est créée à la demande ([egui.rs:113](../../../src/app/egui.rs)) et détruite
  sans vue (`:138`). Elle est peinte sous les surcouches maison (`overlay_rects`).
- Une surcouche garde le clavier et les clics pour la fenêtre (`egui_route`, `egui.rs:74`),
  sauf l'export, traité en cas particulier.

## Principes retenus

1. **Les modèles restent, seuls le dessin et la mise en page changent.** Les touches, la
   recherche floue, l'édition de ligne et les réponses des dialogues sont pures et testées.
   Les réécrire avec les widgets egui ferait perdre ces comportements.
2. **Le clavier des modales reste traité par la fenêtre**, avant egui, comme aujourd'hui.
   egui dessine et remonte les clics et la molette.
3. **Une seule passe egui par image.** Tout passe par `show_widgets`
   ([widgets.rs:195](../../../src/app/redraw/widgets.rs)). Deux passes relancent le rendu sans
   fin (constaté sur le prototype).
4. **Migration surface par surface.** Chaque étape supprime le `*Layout`, la fonction de
   `scene.rs` et les tests de géométrie qu'elle remplace.
5. **egui est au-dessus de l'interface maison et sous ses surcouches.** Pendant la
   transition, bulles, toasts et indications de touches restent au-dessus du fond assombri.

Alternative écartée : un fond assombri et une modale communs dans le rendu maison. Plus
rapide, mais à refaire lors de la migration.

## Modale commune

- Nouveau module `renderer/egui_layer/modal.rs` : fond assombri, cadre, position haute,
  largeur demandée, fermeture par clic extérieur remontée à l'appelant. Basé sur
  `egui::Modal`, comme l'export, qui l'utilise aussi.
- Nouveau module `app/redraw/overlay_view.rs` : la vue egui de chaque `Overlay`, appelée
  par `show_widgets`. Elle remplace le champ `export` de `Asked` par un résultat commun.
- `egui_areas` (`widgets.rs:121`) donne toute la fenêtre pour une modale, comme pour
  l'export.
- `EguiState` distingue « surcouche maison » (clavier et clics à la fenêtre) de « modale
  egui » (clics et molette à egui, clavier à la fenêtre).
- `open_*` appelle `ensure_egui` ; `drop_unused_egui` tient compte de `overlay`.
- La saisie (IME) reste pilotée par la fenêtre (`ImeTarget`). La couche egui ne doit pas
  appeler `set_ime_allowed` à sa place : à tester sur X11 et Wayland.

## Palette

- `Entry` gagne `group: PaletteGroup` : `Recent`, un par `ActionGroup`
  ([input/mod.rs:353](../../../src/input/mod.rs), 7 groupes), puis `Snippets`, `Tabs`
  (onglets et panneaux, fusionné avec le groupe d'actions), `Launch` (profils,
  dispositions), `Modes`, `Bookmarks`.
- Champ vide : un groupe « Récentes » de 5 actions au maximum, puis les groupes ; une
  action récente reste aussi dans le sien. La sélection et le défilement comptent des
  entrées, les titres ne sont pas sélectionnables.
- Recherche non vide : liste à plat, tri actuel inchangé (score, récence, ordre).
- **Une icône par groupe**, pas par action. Glyphes Phosphor ajoutés à
  `scripts/subset-icon-font.py`, police `fonts::ICONS`.
- Les listes dérivées (snippets seuls, choix au lancement) n'affichent pas de titres.
- Les titres de groupe sont des messages `i18n` (cinq langues).

## Autres modales et menus

- Saisie de nom, paramètres de snippet et dialogues : mêmes modèles, vue dans la modale.
  Le champ de saisie commun dessine un `LineEdit` (texte, curseur, sélection, composition)
  en egui ; un clic y place le curseur.
- La grille de commande du snippet garde les couleurs du terminal (`PopupColors`), en
  police à chasse fixe dans egui. À vérifier : caractères larges et repli des lignes.
- Menus : vue egui sans fond assombri ; `ContextMenu` garde la navigation, le sous-menu
  et l'aperçu de thème.

## Onglets, barres de titre, recherche

- Migrés en dernier, après une nouvelle mesure (budget dans l'overview).
- La couche egui devient permanente : `drop_unused_egui` disparaît, et la base de polices
  est celle des glyphes ([glyphs.rs:247](../../../src/renderer/glyphs.rs)) au lieu d'un
  nouveau `FontSystem::new()` (`egui.rs:118`, `application.rs:982`).
- La géométrie utile au terminal (hauteur de la barre d'onglets et des barres de titre,
  qui dimensionne les PTY) reste calculée sans egui.
- Glisser d'onglets et de panneaux : le calcul des cibles (`workspace::drop`) reste.
- `egui` demande un redessin seulement sur événement ou animation : désactiver les
  animations des barres, et vérifier qu'au repos aucun redessin ne s'ajoute.

## Toasts

Aujourd'hui, `ToastTimer` ([toast.rs](../../../src/app/toast.rs)) garde un seul
`ToastNotice`, choisi parmi quatre messages fixes, pendant 5 s. Le retravail vient après
la vue egui des toasts, pour n'écrire le dessin qu'une fois.

- `ToastNotice` porte ses arguments (extrait refusé, hôte et raison, version de tmux,
  fichier) et donne son niveau : `Info` ou `Error`.
- `ToastTimer` devient une pile de 3 au plus, la plus ancienne retirée la première.
  `Info` expire après 5 s, `Error` après 10 s ; le survol suspend le décompte. Un message identique à un toast affiché
  le remplace au lieu de s'ajouter.
- Un clic ferme le toast visé ; le survol est suivi par toast.
- Icône Phosphor par niveau (`scripts/subset-icon-font.py`, `fonts::ICONS`). `Error` prend
  les couleurs d'erreur du thème.
- `Info` : `PasteCleaned`, `ProgramCopied`, `Copied`. `Error` : `ProgramCopyRefused` et
  tous les messages ajoutés.
- Bandeaux à retirer : `Shown::Refused`, `Shown::Ssh`, `Shown::Tmux`
  ([banner.rs](../../../src/renderer/banner.rs)) et les champs `refused_text`,
  `ssh_unsupported`, `tmux_too_old` de [banners.rs](../../../src/app/banners.rs). Ils ne
  déplacent plus les panneaux.
- Échecs à signaler, le `log::warn!` restant : `copy_paste.rs` (copie, image, collage
  refusé), `hover.rs` (adresse refusée), `file_drop.rs` (chemin non inséré), `panes.rs`
  (shell, éditeur, `window.json`), `overlays.rs` (fichier récent de la palette),
  `assistant_panel.rs` (commande non insérée ou non exécutée).
  `window.json` n'est écrit qu'à la fermeture de la fenêtre, quand aucun toast ne peut
  s'afficher : son échec reste seulement journalisé.
- Textes dans `i18n` (cinq langues).

## Réglages

Indépendant du reste, sans changement visible.

- `settings/view/naming.rs` : la ligne de nommage commune à `layouts.rs:161` et
  `profiles.rs:704` (libellé, champ, Confirmer, Annuler, erreur). L'appelant garde sa
  validation et ses opérations.
- Le champ de texte mémorisé (validé par `Entrée` ou perte du focus), en double dans les
  mêmes fichiers, rejoint ce module.
- `provider_form` ([assistant.rs:240](../../../src/settings/view/assistant.rs)) est découpé
  en sous-formulaires (identité, clé, modèles, test), dans `settings/view/assistant/`.

## Tests et documentation

- Vues egui testées avec `Context::run_ui` sur les formes dessinées, comme
  `settings/view/tests.rs`.
- Les tests des modèles restent inchangés ; les tests de géométrie supprimés sont
  remplacés par ceux des vues (titres de groupe, sélection, fond assombri, clic extérieur).
- `docs/dev/decisions.md` : egui pour toute l'interface, grille exceptée.
  `docs/dev/architecture/{ui,modules,rendering}.md` à chaque étape, guide utilisateur
  pour la palette.

## Risques

- Aspect différent entre surfaces migrées et non migrées pendant la transition.
- Latence de frappe de la palette et coût avec la barre d'onglets : non mesurés.
- Wayland, macOS et Windows : non mesurés.

## Découpage en tâches d'implémentation

- [#695](https://github.com/marmotz/graphene-term/issues/695) Common egui modal, first used by the name box
- [#696](https://github.com/marmotz/graphene-term/issues/696) Draw the command palette in egui
- [#697](https://github.com/marmotz/graphene-term/issues/697) Command palette: groups and an icon per group
- [#698](https://github.com/marmotz/graphene-term/issues/698) Draw the snippet parameters box in egui
- [#699](https://github.com/marmotz/graphene-term/issues/699) Draw the dialogs in egui
- [#700](https://github.com/marmotz/graphene-term/issues/700) Draw the context menus in egui
- [#701](https://github.com/marmotz/graphene-term/issues/701) Permanent egui layer and tab bar in egui
- [#702](https://github.com/marmotz/graphene-term/issues/702) Draw pane title bars, search bar and tmux cards in egui
- [#703](https://github.com/marmotz/graphene-term/issues/703) Draw banners, bubbles and key hints in egui
- [#704](https://github.com/marmotz/graphene-term/issues/704) Share the naming row and text field of the settings
- [#705](https://github.com/marmotz/graphene-term/issues/705) Split the assistant provider form of the settings
- [#712](https://github.com/marmotz/graphene-term/issues/712) Stack toasts with information and error levels
- [#715](https://github.com/marmotz/graphene-term/issues/715) Show one-off banners as toasts
- [#717](https://github.com/marmotz/graphene-term/issues/717) Report silent failures in a toast
