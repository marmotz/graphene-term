# Conception technique : comparer deux blocs

Produit : [overview.md](overview.md).

## État actuel

- Un bloc terminé est un `Block` (deux `Term` figés, commande, dossier, hôte, statut,
  durée), [timeline/mod.rs](../../../src/timeline/mod.rs), l. 92-137.
- `Document::capture` copie des blocs terminés en lignes stylées, les lignes coupées par la
  largeur étant rejointes ([export/mod.rs](../../../src/timeline/export/mod.rs), l. 86-200).
  La comparaison ne dépend donc pas de la largeur des panneaux.
- La sélection multiple existe par panneau
  ([block_selection.rs](../../../src/timeline/block_selection.rs)).
- L'onglet des réglages est hors du `Workspace` : `Session::settings`, emplacement fixe dans
  la barre ([tab_bar.rs](../../../src/renderer/chrome/tab_bar.rs), l. 132-216), dessin egui,
  événements routés par [app/egui.rs](../../../src/app/egui.rs) (l. 232-250).
- Rien de l'historique n'est encore codé : voir
  [sa conception](../block-history/technical.md).

## Onglets de comparaison

Retenu : des vues hors du `Workspace`, comme l'onglet des réglages.

- Écarté : un onglet du `Workspace` sans PTY. `Tab` est un arbre de panneaux
  ([workspace/mod.rs](../../../src/workspace/mod.rs), l. 88-127) : il faudrait toucher la
  session sauvegardée, le multiplexeur et tmux, pour des onglets qui ne sont pas repris.
- `Session` gagne `compares: Vec<CompareTab>` et `compare_shown: Option<usize>`. Réglages et
  comparaison s'excluent : montrer l'un quitte l'autre.
- Barre d'onglets : les comparaisons suivent les onglets terminaux, dans
  `TabBarLayout::tabs`, avec le nombre d'onglets déplaçables. `drop_index` et `drag_start`
  (tab_bar.rs, l. 400-420) s'y limitent. Ni glisser, ni renommer, ni menu d'onglet, ni
  badge ou progression. Titre : « Diff: <commande> ».
- Clic, fermeture et clic du milieu
  ([overlays.rs](../../../src/app/overlays.rs), l. 1005-1040) distinguent les deux plages
  d'index. Une comparaison se ferme sans confirmation.
- `next_tab`, `previous_tab`, `go_to_tab` et `close_tab` comptent les comparaisons, à
  l'image de `settings_effect`
  ([settings_tab.rs](../../../src/app/settings_tab.rs), l. 123-142).
- Les appels à `settings_shown()` qui signifient « les panneaux sont cachés » (survol, IME,
  indices, assistant, dépôt de fichier, palette) passent à un `view_shown()`. Ceux propres
  aux réglages restent.
- `leave_settings` détruit la couche egui quand aucune vue ne l'utilise (settings_tab.rs,
  l. 185-205) : une comparaison ouverte compte.
- La fermeture du dernier panneau ferme la fenêtre, comparaisons comprises.

## Sources et déclenchement

```rust
enum Source {
    Block { pane: PaneId, block: BlockId },
    History(RecordId),
}
```

- Une comparaison copie ses deux côtés à l'ouverture (`ExportBlock` plus dossier, hôte,
  heure) : elle survit à la fermeture du panneau.
- La paire non ordonnée de `Source` identifie l'onglet : la redemander le montre.
- Le plus ancien est à gauche (`Block::started_at`, apporté par block-header-details) ;
  sans heure, le bloc marqué ou le premier sélectionné.
- Marque : `Option<Source>` unique dans la `Session`. Vérifiée à la construction du menu ;
  un bloc disparu désactive « Comparer avec le bloc marqué ».

Actions sans raccourci par défaut, dans la palette
([command_palette.rs](../../../src/renderer/chrome/command_palette.rs)) et le menu de bloc
([context_menu.rs](../../../src/renderer/chrome/context_menu.rs), l. 340-380) :

| Action                    | Disponible                                             |
|---------------------------|--------------------------------------------------------|
| `compare_blocks`          | exactement deux blocs terminés sélectionnés            |
| `compare_previous`        | un bloc terminé avec commande, et un précédent ou l'historique actif |
| `mark_for_compare`        | un bloc terminé                                        |
| `compare_with_marked`     | une marque valide, différente du bloc visé             |

### Exécution précédente

1. Dans le panneau : le bloc terminé le plus récent avant le bloc visé, de même `command`
   (texte exact), `directory` et `host`.
2. Sinon, dans l'historique : nouvelle requête `store::previous(command, directory, host,
   before)`, sur le thread de lecture. La commande y est masquée : le critère est masqué
   de la même façon. Aucun résultat : un message l'indique.

### Historique

- La fenêtre d'historique propose les deux mêmes actions sur un résultat ; le contenu vient
  des `Term` rejoués.
- L'historique masque les secrets avant écriture. Quand un côté en vient, le même `Masker`
  est appliqué à l'autre, sinon chaque secret serait un écart. L'onglet le signale.

## Calcul

Module `timeline/compare/` (pur) : `mod.rs` (lignes, écarts, repli), `noise.rs`,
`unified.rs`.

- Bibliothèque [`similar`](https://crates.io/crates/similar) (3.3.0 au moment de la
  conception, Apache-2.0). Écarté : écrire Myers et le diff par caractères.
- Comparaison des lignes en texte brut, sans les espaces de fin :
  `TextDiff::configure().timeout(…).diff_slices(…)` sur les clés (normalisées si le bruit
  est ignoré), les index des opérations servant à relire les lignes d'origine. Passé le
  délai (2 s), le résultat est approché.
- Dans un bloc remplacé, les lignes sont appariées dans l'ordre et dites modifiées ;
  `diff_chars` donne les caractères changés. Paire trop différente (ratio < 0,4) : retrait
  et ajout, sans surlignage.
- Repli : 3 lignes de contexte, « n lignes identiques » à déplier d'un clic.
- Calcul sur un thread, résultat par `UserEvent`, l'onglet affichant « Comparaison… ».
  Relancé quand l'interrupteur de bruit ou le sens change.

### Bruit

Chaque motif est remplacé par un jeton dans la clé seulement :

- dates ISO, `JJ/MM/AAAA`, format syslog, heures avec fraction et fuseau ;
- durées (`1.23s`, `450ms`, `2m 3s`, `in 4.5 seconds`) ;
- UUID, adresses `0x…`, suites hexadécimales d'au moins 7 caractères mêlant chiffres et
  lettres, `pid=123` et `[1234]`.

Les lignes égales après normalisation s'affichent comme identiques, avec le texte de droite.
Le surlignage des lignes modifiées ignore les intervalles reconnus comme bruit.

### Copie

`unified.rs` écrit le diff unifié avec les lignes d'origine (`---`/`+++` : commande et
heure). Le formateur de `similar` n'est pas utilisé : il imprimerait les clés. Avec le bruit
ignoré, le résultat ne montre que les écarts affichés et ne s'applique pas avec `patch`.

## Vue

Module `app/compare/` (état et vue egui).

- En-tête : commande, dossier, hôte, heure, statut et durée de chaque côté.
- Barre : unifié / côte à côte, inverser, ignorer le bruit, précédent / suivant (`p` / `n`),
  compteur `+n −m`, « Copier le diff ».
- Lignes en police à chasse fixe, non coupées, défilement horizontal commun aux deux
  côtés ; seules les lignes visibles sont dessinées (`ScrollArea::show_rows`).
- Couleurs tirées du rouge et du vert du thème ; les lignes portent aussi `+` / `-`.
- Sorties identiques : un message le dit, avec le bruit ignoré le cas échéant.
- Mode de vue et interrupteur mémorisés dans un fichier d'état, comme le format d'export
  ([state/export.rs](../../../src/state/export.rs)). Pas de clé de configuration.

## Documentation

`command-blocks.md`, `keybindings.md` (noms des actions) et `tabs-and-panes.md` dans les
cinq langues, les deux README, `docs/dev/architecture/modules.md`.

## Dépend de

[block-history](../block-history/technical.md), pour les seules tâches liées aux sessions
passées (#623, #641, #645) ; `started_at` vient de
[block-header-details](../block-header-details/technical.md).

## Tests

`compare` (écarts, appariement, repli, bruit, diff unifié) ; précédent (commande, dossier,
hôte) ; disponibilité des actions ; unicité d'une paire ; barre d'onglets (clic, fermeture,
glisser borné) ; masquage de l'autre côté ; vue (formes dessinées).

## Découpage en tâches d'implémentation

- [#721](https://github.com/marmotz/graphene-term/issues/721) : Add the block comparison engine
- [#722](https://github.com/marmotz/graphene-term/issues/722) : Compare two selected blocks in a comparison tab
- [#723](https://github.com/marmotz/graphene-term/issues/723) : Side-by-side view, swap and difference navigation in the comparison tab
- [#724](https://github.com/marmotz/graphene-term/issues/724) : Ignore dates, durations and identifiers in a block comparison
- [#725](https://github.com/marmotz/graphene-term/issues/725) : Copy a block comparison as a unified diff
- [#726](https://github.com/marmotz/graphene-term/issues/726) : Compare a block with its previous run or with a marked block
- [#727](https://github.com/marmotz/graphene-term/issues/727) : Compare blocks with runs from the block history
