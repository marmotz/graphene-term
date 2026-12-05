# Conception technique : hints / quick select

Voir [overview.md](overview.md).

## Existant

- `links::link_at` (`src/terminal/links.rs:42`) trouve un lien OSC 8 ou une URL **sous un point**. `URL_PATTERN` (`links.rs:18`) et `trimmed` (`links.rs:150`, ponctuation finale, parenthèses non appariées) servent à la détection des URL.
- La recherche (`src/search/mod.rs`) parcourt les grilles de la timeline avec `RegexSearch` d'`alacritty_terminal` : `find` (`search/mod.rs:429`) donne les plages d'une regex dans une grille, `is_whole_word` filtre les bornes de mot. `search::regex` (`search/mod.rs:83`) valide une regex de l'utilisateur. `regex` n'est pas une dépendance directe.
- La vue d'un panneau mélange plusieurs grilles : `ViewRow { source, line, .. }` (`src/timeline/view.rs:41`), `RowSource::Header`, `Output`, `Live` ou `Summary` (`view.rs:28`). `pane::shown_rows` donne les lignes visibles.
- `Frame` (`src/renderer/frame.rs:216`) est `Clone`. `Frame::highlight_matches` et `underline_link` (`frame.rs:703`) peignent des plages par source avec `cells_in`. `FrameCache` (`src/renderer/frame_cache.rs`) garde la trame d'un panneau tant que sa `FrameKey` (`src/app/redraw.rs:29`) ne change pas.
- `Overlay` (`src/app/mod.rs:135`) : tant qu'un overlay est ouvert, `key_press` (`src/app/keyboard.rs:133`) lui donne toutes les touches. `ContextMenu` (`src/renderer/chrome/context_menu.rs`) gère flèches, `Entrée` et `Échap`, sans touche accélératrice.
- `Pane::send_paste` (`src/terminal/pane.rs:667`) envoie un texte en collage, avec le mode bracketed du programme. `Session::paste_text` (`src/app/copy_paste.rs`) l'envoie à chaque panneau diffusé.
- Les chemins cliquables ([conception](../clickable-file-paths/technical.md)) ajoutent `paths::candidates_at` (un point) et le thread `path-lookup` (dernière demande seulement, un mot à la fois).

## Vue d'ensemble

```
Ctrl+Shift+Space ─► Action::Hints ─► Pane::hints = HintMode::new(...)
                                       │ trame figée + cibles détectées (pur)
                                       │ chemins ─► path-lookup (lot) ─► UserEvent::PathsFound
                                       ▼ (réponse ou 150 ms)
                                     étiquettes posées ─► touches ─► menu d'action ─► copier / ouvrir / insérer
```

## Détection (`src/terminal/hints.rs`, pur)

`hints::targets(timeline, live, rows, patterns) -> Vec<Target>` sur les seules lignes visibles :

- Pour chaque source de `rows` (sauf `Summary`), la plage de lignes visibles de sa grille. Une ligne repliée en haut ou en bas de la vue est prise entière, pour ne pas couper un élément.
- OSC 8 : cellules portant un `Hyperlink`, regroupées comme dans `links::explicit`.
- Motifs : `RegexSearch` sur la plage visible, avec `search::find` généralisé à une borne de fin (`find_in(term, regex, start, end)`). Les motifs intégrés sont compilés une fois par thread, comme `URL_SEARCH`.

| Type | Motif | Filtre |
|---|---|---|
| URL | `URL_PATTERN` | `links::trimmed`, rendu `pub(crate)` |
| UUID | `[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-…-[0-9a-fA-F]{12}` | mot entier |
| IPv4 | quatre nombres de 1 à 3 chiffres séparés par `.` | mot entier, chaque nombre ≤ 255, `:port` facultatif |
| IPv6 | groupes hexadécimaux séparés par `:`, `::` compris | mot entier, analysé par `std::net::Ipv6Addr` |
| Hash git | `[0-9a-f]{7,40}` | mot entier, au moins une lettre |
| Nombre | `[0-9]{4,}` | mot entier |
| Motif perso | regex de l'utilisateur | aucun |

- Mot entier : `search::is_whole_word`, rendu `pub(crate)`. `RegexSearch` n'a pas de `\b` fiable ; le filtre en code est celui de la recherche.
- Chemins : `paths::candidates_in(term, lines)` énumère les mots de la plage avec les mêmes règles que `candidates_at` (guillemets, `\ `, `:ligne:colonne`, 8 candidats par mot au plus). Mêmes exclusions : `Header`, `Summary`, `Live` pendant l'édition du prompt, blocs SSH. Le répertoire de résolution est celui du bloc de la ligne (`directory`, puis `end_directory`).

`Target { source, range, text, kind }` ; `kind` = `Explicit`, `Url`, `Path { path, line, column }`, `Pattern(nom)`, `Uuid`, `Ip`, `Hash`, `Number`. `text` est lu à la détection : l'action porte sur le texte vu, même si la grille a changé depuis.

### Chevauchements

Tri par longueur en cellules décroissante, puis par ordre de priorité : OSC 8, URL, chemin, motifs perso (dans l'ordre de la configuration), UUID, IP, hash, nombre. Une cible est gardée si aucune de ses cellules n'appartient à une cible déjà gardée. Un même texte affiché deux fois garde deux étiquettes.

Plafond : 500 cibles (les plus basses). Au-delà, l'écran est illisible de toute façon.

## Étiquettes (`hints::labels`, pur)

- Alphabet par défaut `asdfghjklqwertyuiopzxcvbnm` sans doublon (≥ 2 caractères, validé à la lecture).
- Code préfixe : avec `n` cibles et un alphabet de `k` lettres, les premières lettres servent d'étiquettes simples et les dernières de préfixes pour des étiquettes de deux lettres, autant qu'il faut (algorithme de Vimium). Aucune étiquette n'est le préfixe d'une autre.
- Les cibles sont numérotées du bas vers le haut, puis de droite à gauche : les plus récentes reçoivent les plus courtes.
- Au-delà de `k²` cibles, trois lettres.

Alternative écartée : étiquettes toutes de même longueur. Plus simple, mais deux frappes même pour trois cibles.

## État du mode (`src/terminal/pane.rs`)

`Pane::hints: Option<HintMode>`, à côté de `search`. `HintMode` (dans `hints.rs`, pur) garde :

- `base: Frame` et `rows: Vec<ViewRow>` capturés à l'entrée : **l'écran est figé**. La PTY continue d'être lue dans `Term` ; la vraie trame revient à la sortie du mode.
- les cibles, leurs étiquettes, la saisie en cours, les cibles cochées ;
- `phase` : `Waiting { deadline }` (chemins en vérification), `Labels`, `Menu`.

Touches (`HintMode::key -> HintOutcome`, pur) :

- lettre de l'alphabet : complète la saisie ; une lettre qui ne prolonge aucune étiquette est ignorée ;
- `Retour arrière` : efface la dernière lettre ;
- étiquette complète puis `Espace` : coche ou décoche la cible ; puis `Entrée` (ou étiquette complète seule) : `OpenMenu(cibles)` ;
- `Entrée` sans saisie, avec des cibles cochées : `OpenMenu(cochées)` ;
- `Échap` : `Close`.

Pendant `Waiting`, les touches sont mises de côté et rejouées à l'affichage des étiquettes.

Le mode se ferme sans action quand le panneau perd le focus, change de taille, d'onglet, ou se ferme ; un clic de souris dans le panneau le ferme aussi.

`key_press` traite le mode juste après les overlays et avant la barre de recherche (`search_key`) : tant qu'il est actif, aucune touche n'atteint le programme ni les raccourcis. L'IME est coupée pendant le mode (`ImeTarget::Other`).

## Chemins : vérification par lot

Le thread `path-lookup` des chemins cliquables reçoit un second type de demande, `Batch { clé, mots }`, chaque mot avec ses candidats et ses répertoires. Il répond `UserEvent::PathsFound { clé, trouvés }`, le premier fichier existant de chaque mot.

- Un lot n'annule pas la demande de survol, et inversement : le thread garde la dernière de chaque type.
- Une réponse dont la clé (panneau, numéro d'entrée dans le mode) n'est plus la bonne est ignorée.
- `HintMode` attend la réponse au plus 150 ms (`about_to_wait`, `ControlFlow::WaitUntil`, comme l'auto-défilement). Passé ce délai, les étiquettes sont posées sans les chemins non vérifiés, et une réponse tardive est ignorée : les étiquettes ne bougent jamais une fois affichées.
- Sans chemin candidat à l'écran, pas d'attente.

Alternative écartée : ajouter les chemins à l'arrivée de la réponse. Les étiquettes changeraient sous les doigts.

## Affichage

`Frame::with_hints(&HintView, &UiColors)` sur une copie de `base` :

- l'étiquette remplace les premières cellules de sa cible (texte `hint_label_foreground` sur `hint_label_background`, en gras) ; une étiquette plus longue que sa cible déborde sur les cellules suivantes de la ligne ;
- le reste de la cible reçoit `hint_target_background` ; une cible cochée, `hint_checked_background` ;
- les lettres déjà tapées sont estompées dans les étiquettes qui les prolongent ; les autres étiquettes disparaissent.

Dans `redraw.rs`, un panneau en mode hints ne passe pas par `Frame::capture` : la trame est `base.clone()` + `with_hints`, avec dans `FrameKey` un champ `hints: Option<u64>` (révision du mode) à la place de `revision`.

Les quatre couleurs rejoignent `UiColors` (`src/theme/palette.rs`), avec une valeur par défaut tirée des couleurs de la recherche pour les thèmes qui ne les donnent pas. L'éditeur de thème les liste.

Alternative écartée : étiquettes dessinées par `chrome::scene` en surcouche. Il faudrait recalculer la position de chaque cellule en pixels ; la trame connaît déjà les cellules.

## Menu d'action

À l'appel de `OpenMenu`, la session ouvre un `Overlay::Menu(ContextMenu)` ancré sous la dernière cellule de la première cible (`GridLayout::cell_x` / `row_top`), poussé dans la fenêtre comme les autres menus. Le mode reste ouvert dessous, écran figé.

- Entrées : **Copier**, **Ouvrir** (seulement si toutes les cibles sont des URL, des liens ou des chemins, et que `links::may_open` accepte chaque URL), **Insérer**. La première est sélectionnée : `Entrée` copie.
- `ContextMenu` gagne des **touches accélératrices** : `Item::Entry` porte `accelerator: Option<char>`, affichée dans la colonne des raccourcis ; `ContextMenu::key` reçoit aussi le texte de la touche et choisit l'entrée correspondante. Les autres menus n'en ont pas.
- `Command::Hint(HintAction)` avec `HintAction::{Copy, Open, Insert}`.
- `Échap` ferme le menu et revient aux étiquettes ; choisir une action ferme le menu et le mode.

Actions (`src/app/hints.rs`) :

- **Copier** : textes joints par un espace, `set_clipboard` ; aussi dans la sélection primaire, comme une sélection à la souris.
- **Ouvrir** : chaque cible comme un clic : URL et liens par `opener::open` après `may_open`, chemins par l'ouverture des chemins cliquables (éditeur, panneau ou externe).
- **Insérer** : textes joints par un espace, `Pane::send_paste` sur le **panneau actif seul**, même en diffusion. Au prompt comme dans un programme, c'est un collage, donc entouré du mode bracketed quand le programme l'a demandé.

Alternative écartée : menu dessiné dans la trame. `ContextMenu` gère déjà la souris, la mise en page et le thème.

## Raccourci et palette

- `Action::Hints` dans `src/input/mod.rs`, ajoutée à `Action::ALL` (la palette la liste) ; `("Ctrl+Shift+Space", Action::Hints)` dans la table par défaut de `keybindings.rs` ; identifiant `hints` dans `[keybindings]`.
- Sans effet dans l'onglet des réglages, et sur l'écran alternatif sans cible (le mode ne s'ouvre pas, rien n'est affiché).

## Configuration

```toml
[hints]
alphabet = "asdfghjklqwertyuiopzxcvbnm"
patterns = [
  { name = "ticket", regex = "[A-Z]+-[0-9]+" },
]
```

- `HintsConfig` dans `src/config/values.rs` ; `[hints]` ajouté aux sections de `Config::parse_with_unknown_keys` et à `read_section_key` (`src/config/reader.rs`).
- Un motif invalide (nom vide, regex refusée par `RegexSearch::new`, regex qui accepte le texte vide) est signalé avec sa ligne et ignoré ; les autres restent. Un alphabet invalide (moins de deux lettres, doublon) garde la valeur par défaut, avec une erreur.
- `[[hints.patterns]]` est accepté en lecture ; la fenêtre des réglages réécrit la liste en tableau de tables en ligne, comme `[links] open`.
- Rechargement à chaud : un mode ouvert garde ses cibles ; le suivant prend la nouvelle configuration.
- `config.default.toml` documente les deux clés (`patterns = []` sur une ligne).

## Fenêtre des réglages

- `Section::Hints` après `Section::Links` (`SECTION_KEYS`, `src/settings/model.rs:139`).
- En tête, le champ `alphabet`. En dessous, le tableau des motifs dans `src/settings/view/hint_patterns.rs` : nom, regex, bouton de suppression, puis un bouton d'ajout. Une regex invalide est signalée sous sa ligne. Une aide courte, en petit, rappelle que la syntaxe est celle de la recherche.
- Le tableau reprend les helpers du tableau des règles d'ouverture (`open_rules.rs`), mis en commun si besoin.
- `Value` gagne une variante pour la liste de motifs. Une ligne incomplète reste dans la vue et n'est écrite qu'une fois valide.
- Textes dans tous les fichiers de `i18n/`.

## Modules

- `terminal::hints` (pur) : détection, chevauchements, étiquettes, `HintMode` et ses touches.
- `app::hints` : entrée dans le mode, demandes à `path-lookup`, menu, actions.
- `docs/dev/architecture.md` : modules, section **Input** (ordre des touches), **Threads** (lot de `path-lookup`), **Rendering pipeline** (trame figée).

## Dépendance

Les chemins dans les hints supposent livrées les tâches des chemins cliquables [#361](https://github.com/marmotz/graphene-term/issues/361) (détection), [#362](https://github.com/marmotz/graphene-term/issues/362) (ouverture) et le thread `path-lookup` de [#364](https://github.com/marmotz/graphene-term/issues/364). Tout le reste peut être fait avant : la tâche des chemins dans les hints vient en dernier.

## Tests

- `hints` : chaque type sur des grilles de test, mot entier, IPv4 hors bornes, hash sans lettre refusé, plage visible seulement (lignes repliées aux bords), cibles dans des blocs figés et la grille live, chevauchements, plafond.
- Étiquettes : aucune n'est le préfixe d'une autre, les plus courtes en bas, 1, `k`, `k+1`, `k²+1` cibles.
- `HintMode::key` : saisie, effacement, lettre ignorée, cocher, menu, `Échap`, touches rejouées après l'attente.
- `Frame::with_hints` : étiquette sur la cible, débordement, estompage, cible cochée, source absente de la vue.
- `ContextMenu` : accélérateurs, menu sans accélérateur inchangé.
- Lot `path-lookup` : réponses par mot, clé périmée ignorée, demande de survol non annulée.
- Configuration et réglages : lecture, erreurs, écriture, disposition du tableau.
- Raccourci : table par défaut, identifiant `hints`, entrée de la palette.

## Documentation

- `docs/en` et `docs/fr` : nouvelle page `hints.md` (mode, cibles, menu, sélection multiple), `keybindings.md` (`Ctrl+Shift+Space`, identifiant `hints`), `configuration.md` (`[hints]`), `themes.md` (quatre couleurs), index.
- `README.md` et `README.fr.md` : fonctionnalités, et la ligne de comparaison après vérification de Kitty, WezTerm, Alacritty et des autres colonnes.
- `docs/dev/architecture.md` et `docs/dev/decisions.md` (écran figé, attente bornée des chemins).
- Un changeset `feature`.

## Découpage en tâches d'implémentation

- [#371](https://github.com/marmotz/graphene-term/issues/371) : Configuration `[hints]`
- [#372](https://github.com/marmotz/graphene-term/issues/372) : Touches accélératrices dans les menus contextuels
- [#373](https://github.com/marmotz/graphene-term/issues/373) : Détection des cibles des hints
- [#374](https://github.com/marmotz/graphene-term/issues/374) : Étiquettes et état du mode hints
- [#375](https://github.com/marmotz/graphene-term/issues/375) : Couleurs et dessin des étiquettes
- [#376](https://github.com/marmotz/graphene-term/issues/376) : Mode hints : raccourci, menu et actions
- [#377](https://github.com/marmotz/graphene-term/issues/377) : Section « Hints » des réglages (après [#365](https://github.com/marmotz/graphene-term/issues/365))
- [#378](https://github.com/marmotz/graphene-term/issues/378) : Chemins de fichiers dans les hints (après [#361](https://github.com/marmotz/graphene-term/issues/361), [#362](https://github.com/marmotz/graphene-term/issues/362), [#364](https://github.com/marmotz/graphene-term/issues/364))
