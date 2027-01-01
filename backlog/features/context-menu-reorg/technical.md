# Réorganiser le menu du clic droit : conception technique

Références : `develop` à `c14efacd`. Le code de [block-rerun](../block-rerun/overview.md)
n'y est pas encore (branche locale `block-rerun`, commits `c237f8aa` à `eba6caf0`) :
l'implémentation commence après son intégration, et les numéros de ligne auront bougé.

Tout se passe dans
[context_menu.rs](../../../src/renderer/chrome/context_menu.rs), qui construit les menus
sans dépendance au GPU ni à egui.

## État actuel

- `block_entries` (l. 543) produit une liste à plat : vue structurée (`view_entries`,
  l. 427), bloc, signets, sélection (`selection_entries`, l. 680), assistant.
- `pane_menu` (l. 722) y ajoute Copier, Créer un déclencheur, Coller, les panneaux, les
  onglets, puis `common_tail` (l. 394 : Réglages, Thèmes, Quitter, Quitter le terminal
  rapide).
- `block_menu` (l. 526), le bouton ⋯ d'un en-tête de bloc, est `block_entries` seul.
- `tab_menu` (l. 810) enchaîne sans séparateur. `group_choice_menu` (l. 882) mêle
  « nouveau groupe », « retirer » et la liste des groupes.

## Assemblage par sections

Un utilitaire `sections(Vec<Vec<Item>>) -> Vec<Item>` retire les sections vides et place
un `Item::Separator` entre les autres. Il remplace les séparateurs ajoutés à la fin de
chaque bloc de code et le `pop_if` de `block_menu`. `new_tab_menu` (l. 1078) fait déjà
cette boucle et l'utilise aussi.

Alternative écartée : garder les séparateurs de fin et les nettoyer après coup. Chaque
section conditionnelle ajoute alors un cas à traiter.

## Menu d'un panneau

`pane_menu` assemble, dans cet ordre :

| Section     | Contenu                                                              |
| ----------- | -------------------------------------------------------------------- |
| Surveillance | Arrêter la surveillance, si `block.watching` (voir ci-dessous)      |
| Presse-papiers | Copier, Coller                                                    |
| Panneau     | Diviser ×2, Agrandir/Réduire, Fermer, Créer un déclencheur           |
| Copies      | Copier la commande, Copier la sortie                                 |
| Sous-menus  | Bloc, Données, Assistant                                             |
| Application | `common_tail` sans son séparateur initial                            |

Les sections « Copies » et « Sous-menus » viennent d'une fonction `block_sections`,
partagée avec `block_menu`.

- **Copies** : seulement pour un bloc terminé (`block.finished`), grisées comme
  aujourd'hui selon `command_copyable` et `output_copyable`.
- **Bloc** : dans l'ordre, séparés par `sections` :
  1. Relancer, Relancer à chaque changement ;
  2. Copier la commande, Copier la sortie, Exporter, Replier/Déplier ;
  3. vue structurée, filtre et ses copies ;
  4. Ajouter/Retirer le signet, Nommer le signet ;
  5. Sélectionner/Désélectionner, Sélectionner jusqu'ici, Désélectionner tout.

  Un bloc en cours n'a que les sections 4 et 5.
- **Données** : le contenu de `view_entries`, sans son séparateur final, quand
  `context.view` existe. Ses sous-menus d'export passent au troisième niveau, déjà géré
  (`MenuLevel`).
- **Assistant** : Expliquer, Corriger, Demander.

Les entrées répétées dans « Bloc » sont construites par le même code que celles du premier
niveau, pour que libellés, raccourcis et état grisé ne divergent pas.

### Clic hors d'un bloc

Sans `context.block`, la section « Copies » et le sous-menu « Bloc » sont absents.
À leur place, quand la condition existe déjà :

- « Assistant », si du texte est sélectionné (`overlays.rs` l. 467-476, inchangé) ;
- « Désélectionner tous les blocs », en entrée directe, si `context.blocks_selected`.

### Surveillance

L'état `watching` est porté par `BlockState` dans la branche block-rerun : l'entrée
n'apparaît donc que sur un clic sur un bloc. La décision produit la veut quel que soit
l'endroit cliqué : `watching` passe dans `MenuContext`, rempli par `open_menu_of`
([overlays.rs](../../../src/app/overlays.rs), l. 454) depuis le panneau.

### Entrées indisponibles

`Item::Unavailable` (branche block-rerun) fonctionne déjà dans un sous-menu : le dessin
de la raison parcourt `layout.submenus`
([egui_layer/context_menu.rs](../../../src/renderer/egui_layer/context_menu.rs)). Un test
le fige dans « Bloc ».

## Menu du bouton ⋯

`block_menu` = Arrêter la surveillance (si active), puis `block_sections` : Copier la
commande, Copier la sortie, Bloc, Données, Assistant. Ni entrées de panneau, ni Réglages.

## Menu d'un onglet

`tab_menu` assemble :

1. Nouvel onglet, Fermer l'onglet ;
2. `move_menu` (l. 1002), renommé « Déplacer vers la fenêtre » ; absent sans cible ;
3. hors groupe, le sous-menu « Ajouter à un groupe » ; en groupe, « Retirer du groupe »
   au premier niveau puis le sous-menu « Déplacer vers le groupe » ;
4. Renommer, Couleur, Icône ;
5. `common_tail`.

`group_choice_menu` ne produit plus que « Nouveau groupe », un séparateur et les groupes,
sans le groupe courant. La pagination « Plus... » reste.

Conséquence : plus aucune entrée ne marque le groupe courant. `ContextMenu::set_tab_group`
(l. 1172), son champ `tab_group` et l'appel dans `overlays.rs` l. 555 sont supprimés.

Le menu d'un groupe (`group_menu`, l. 922) ne change pas.

## Textes

Nouveaux messages `ActionMsg` ([i18n/actions.rs](../../../src/i18n/actions.rs)), dans `en-US`,
`fr`, `es`, `de` et `it` (`en-GB` et `fr-CA` seulement si le texte diffère) : « Bloc », « Données », « Ajouter à un groupe »,
« Déplacer vers le groupe ». `tab-group-menu` reste utilisé par la fenêtre de réglages
(`settings/model.rs` l. 1545, `settings/view/layouts.rs` l. 476). `move-tab` est modifié
en « Déplacer vers la fenêtre ».

Le sous-menu de l'assistant réutilise un libellé existant s'il y en a un pour
« Assistant », sinon un cinquième message.

## Conséquences

- Les actions retirées du menu d'un panneau (Nouvel onglet, Fermer l'onglet) restent dans
  le menu d'onglet, la palette et les raccourcis. `only_tab` ne sert plus qu'au menu
  d'onglet.
- En vue structurée, « Copier la valeur » demande un survol de plus (sous-menu
  « Données »).
- Le menu d'un panneau sur un bloc reste sans pagination, mais passe d'environ 25 à
  environ 19 lignes, séparateurs compris.
- Pas de nouvelle clé de configuration, donc rien dans la fenêtre de réglages.
- Documentation (cinq langues) : `tabs-and-panes.md` (description des menus de panneau et
  d'onglet, **Move tab**), `command-blocks.md` (toutes les mentions « in the right-click
  menu » d'actions passées dans « Bloc » ou « Données »), `selection-and-clipboard.md`
  (Créer un déclencheur n'est plus sous Copier). `docs/dev/architecture/command-blocks.md`
  l. 236 et 347.
- Changeset de type `change`.

## Tests

Dans [context_menu/tests.rs](../../../src/renderer/chrome/context_menu/tests.rs) :

- l'arbre exact (libellés et séparateurs) d'un clic sur un bloc, hors bloc, en vue
  structurée, sur un bloc en cours, avec sélection et surveillance ;
- le menu ⋯ ;
- le menu d'onglet, dans et hors d'un groupe, avec et sans cible de déplacement ;
- `sections` : sections vides, ni séparateur en tête ou en fin ni doublé ;
- une entrée indisponible dans « Bloc ».

Les tests existants qui cherchent une entrée au premier niveau sont adaptés pour la
chercher dans son sous-menu.

## Découpage en tâches d'implémentation

1. [#817](https://github.com/marmotz/graphene-term/issues/817) : menus de panneau et du
   bouton ⋯, avec `sections`. Après #684 à #687 (block-rerun).
2. [#818](https://github.com/marmotz/graphene-term/issues/818) : menu d'un onglet. Après
   #817.
