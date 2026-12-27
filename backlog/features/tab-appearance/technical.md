# Conception technique : reconnaître et grouper ses onglets

Voir [overview.md](overview.md). Livraison d'un bloc.

## État actuel

- `Tab` ([mod.rs:92](../../../src/workspace/mod.rs)) : arbre de volets, volet actif, titre
  manuel, origine (locale ou tmux). Ni couleur, ni icône, ni groupe.
- La barre ([tab_bar.rs](../../../src/renderer/chrome/tab_bar.rs)) suppose des cases
  toutes identiques : `slot_start(index) = start + index * step`, `drop_index` divise par
  `step`, l'index d'une case est l'index de l'onglet.
- Elle est dessinée avec `UiTextItem` (cosmic-text), pas avec egui : la police Phosphor
  n'est chargée que dans egui
  ([fonts.rs:25](../../../src/renderer/egui_layer/fonts.rs)).
- `Terminal::context()` ([context.rs](../../../src/terminal/context.rs)) donne déjà le
  programme au premier plan et l'hôte SSH. Il n'est relu que s'il y a des règles
  ([rules.rs](../../../src/app/rules.rs), [terminal_events.rs:65](../../../src/app/terminal_events.rs)).
- `TabSnapshot` ([session.rs:81](../../../src/state/session.rs)) sert à la session, aux
  layouts et au blob du serveur (`mux::layout::Layout` embarque `WindowSnapshot`).

## Couleurs

Nouveau type `TabColor` dans `src/theme/tab_color.rs` :

- `Named` : `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, prises dans les couleurs
  ANSI 1 à 6 du thème de la fenêtre (`Palette::indexed`), donc sans nouvelle clé de thème.
- `Custom(Rgb)` : `#rrggbb`.
- Sérialisé en chaîne dans les profils, la session et les layouts.

Couleur effective d'un onglet : `tab.color`, sinon `tab_color` de l'apparence du volet
actif.

- Nouvelle clé de profil `tab_color` ([profiles.rs:39](../../../src/config/profiles.rs)).
- Elle est ajoutée à `Appearance` et fusionnée dans `Appearances::load`
  ([appearance.rs](../../../src/terminal/appearance.rs)) : les règles de bascule
  automatique s'appliquent sans code propre (la première qui donne une valeur la garde).
- `apply` (`app/rules.rs`) doit signaler un changement de `tab_color` pour redessiner.
- Contrôle dans la section Profiles des réglages
  ([profiles.rs](../../../src/settings/view/profiles.rs), sélecteur de couleur existant)
  et écriture dans `config/edit`.

Dessin : fond de la case teinté (plus fort pour l'onglet actif), texte inchangé. Le bord
bas reste à la barre de progression. Le contraste se vérifie avec une couleur libre.

Alternative écartée : une clé par couleur dans les thèmes (tous les thèmes à compléter).

## Icônes

`TabIcon` (liste fermée, nom stable en `snake_case`) dans
`src/renderer/chrome/tab_icon.rs`, avec la table programme vers icône (shell, éditeur,
`ssh`, `docker`/`podman`, `git`, langages, repli générique).

Icône effective : `tab.icon` (manuelle), sinon automatique depuis le volet actif si
`tabs.icons`, sinon aucune. En session SSH sans commande en cours (`host` présent) :
icône `ssh`.

- Condition de lecture du contexte : « il y a des règles **ou** `tabs.icons` », à la place
  de `rules.is_empty()` aux deux endroits cités plus haut. Le cache `pane.context` est
  réutilisé, sans lecture `/proc` pendant le dessin.
- Hors Linux, un volet local sans serveur ne connaît pas le programme : icône du shell
  (limite déjà documentée pour les règles).
- Dessin : variante `UiFont::Icons`, la police embarquée étant chargée dans la base
  cosmic-text de `glyphs.rs` (famille Phosphor). Les glyphes sont indexés par caractère,
  ce qui convient à la zone privée.
- Glyphes ajoutés par [subset-icon-font.py](../../../scripts/subset-icon-font.py)
  (demande `Phosphor.ttf` de `@phosphor-icons/web` 2.1.2, à télécharger avec accord ; les
  codes se lisent dans son `style.css`).
- Même gabarit que l'icône tmux (`add_tmux_icon`) : omise si la case est trop étroite. Un
  onglet tmux garde sa marque et n'affiche une seconde icône que si elle est manuelle.

Nouvelle clé `tabs.icons` (booléen, `true`) : `TabsConfig`, `config.default.toml`,
`Field::TabIcons` dans `settings/model.rs` avec libellé et aide.

## Groupes

### Modèle (`workspace`)

- `Workspace.groups: Vec<TabGroup { id, name, color, collapsed }>` et
  `Tab.group: Option<Uuid>`. La logique va dans `src/workspace/groups.rs` (`mod.rs` fait
  déjà 1181 lignes).
- Invariants, rétablis après chaque mutation : les onglets d'un groupe sont contigus, un
  groupe vide est supprimé, les noms sont uniques dans la fenêtre (suffixe ` 2`).
- Glisser un onglet : il rejoint le groupe s'il tombe entre deux de ses onglets ou sur son
  étiquette ; il garde le sien s'il reste adjacent ; sinon il en sort.
- `move_active_tab` : au bord de son groupe, le premier pas l'en sort sans le déplacer ;
  face à un autre groupe, il le rejoint, ou saute par-dessus s'il est replié.
- `detach` hérite du groupe de l'onglet source, `move_pane_to_new_tab` et un nouvel onglet
  sont hors groupe, un onglet tmux inséré entre deux onglets d'un groupe le rejoint.
- `select`, `next`, `previous` et `Alt+1..9` comptent tous les onglets et déplient le
  groupe visé.
- Replier le groupe de l'onglet actif sélectionne l'onglet visible le plus proche ;
  s'il n'y en a aucun, le repli est refusé.

### Barre

- `TabBarLayout` produit `tabs` (chaque `TabSlot` porte son index dans le workspace) et
  `groups: Vec<GroupSlot>`. Les positions viennent d'un parcours cumulé des éléments, à
  la place du calcul par `step` ; `drop_index` et `dragged` comparent des rectangles.
- Nouveau `TabBarHit::Group(id)` ; `Tab(index)` reste l'index du workspace. Dans
  [drop.rs:117](../../../src/workspace/drop.rs), une étiquette n'est pas une cible de volet.
- Étiquette : nom et couleur ; repliée, nom, nombre d'onglets, somme des notifications
  non vues et progression en erreur des onglets cachés.
- Liseré du groupe sur le bord extérieur de ses onglets (opposé à la progression).
- Clic : replie ou déplie ; glisser : déplace le groupe (`Drag::Group`) ; double clic :
  renomme.
- Barre latérale : l'étiquette est une ligne au-dessus de ses onglets.

## Commandes

- Menu d'onglet ([context_menu.rs:530](../../../src/renderer/chrome/context_menu.rs)), avec
  `Item::Submenu` existant :
  - **Couleur** : les six couleurs (avec pastille, à ajouter à `Item::Entry`),
    **Autre…** (saisie `#rrggbb` dans `NameBox`), **Par défaut** ;
  - **Icône** : la liste, **Automatique** ;
  - **Groupe** : **Nouveau groupe…**, les groupes existants, **Retirer du groupe**.
- Menu d'étiquette : renommer, couleur, replier, dissoudre.
- `Action` : entrées de palette pour l'onglet actif et son groupe, raccourcis liables,
  aucun par défaut.

## Persistance

- `TabSnapshot` : `color`, `icon`, `group` ; `WindowSnapshot` : `groups`. Tous en
  `#[serde(default)]` : `SESSION_VERSION` et `LAYOUT_VERSION` ne changent pas, les anciens
  fichiers se relisent. Une version antérieure ignore ces champs.
- `Workspace::snapshot` rend aussi les groupes ; `restore` et `append`
  ([mod.rs:348](../../../src/workspace/mod.rs)) les recréent. `append` tire de nouveaux ids.
- Onglets tmux : couleur, icône et groupe possibles, non enregistrés (absents du snapshot).
- Layouts ([layouts.rs:59](../../../src/config/layouts.rs)) :

```toml
[[group]]
name = "api"
color = "green"
collapsed = false

[[tab]]
group = "api"
color = "#aa3355"
icon = "docker"
[tab.pane]
```

Un groupe inconnu ou une valeur invalide est signalé dans la bannière, le reste
s'applique ; des onglets d'un même groupe non contigus sont rapprochés.

- Éditeur de layouts des réglages et `config/edit/layouts.rs` : couleur, icône et groupe
  d'un onglet, gestion des groupes.

## Hors périmètre

`graphene ctl` (`TabInfo`), icône par profil, fermeture d'un groupe entier.

## Tests

- `workspace` : invariants, déplacements, repli, restauration.
- `tab_bar` : positions avec étiquettes, groupe replié, barre latérale, hit, drag.
- `session`, `layouts` : aller-retour et fichiers anciens.
- `appearance`, `rules` : `tab_color` par profil et par règle.
- Table programme vers icône ; réglage `tabs.icons`.

## Documentation

`tabs-and-panes.md`, `profiles-and-layouts.md`, `configuration.md` (cinq langues),
READMEs, `docs/dev/architecture/{modules,ui}.md`, `decisions.md`.

## Découpage en tâches d'implémentation

Une seule pull request pour l'ensemble.

- [#706](https://github.com/marmotz/graphene-term/issues/706) feat: give a tab a color
- [#707](https://github.com/marmotz/graphene-term/issues/707) feat: take the tab color from the profile and the switching rules (après #706)
- [#708](https://github.com/marmotz/graphene-term/issues/708) feat: show an icon of the running program on each tab (après #706)
- [#709](https://github.com/marmotz/graphene-term/issues/709) feat: add named tab groups to the workspace and the session (après #706)
- [#710](https://github.com/marmotz/graphene-term/issues/710) feat: show and edit tab groups in the tab bar (après #709)
- [#711](https://github.com/marmotz/graphene-term/issues/711) feat: keep tab colors, icons and groups in layouts (après #708, #709)
