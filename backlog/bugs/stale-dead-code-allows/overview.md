# Stale `allow(dead_code)` attributes after the context menu integration

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Plusieurs attributs `#[allow(dead_code)]` justifient leur présence par l'issue #103
(intégration du menu contextuel), désormais fermée : le menu est branché
(`src/app/overlays.rs`). Ils restent pourtant en place :

- `src/chrome/mod.rs:5`, sur tout le module `context_menu` ;
- `src/chrome/scene.rs:71`, sur la variante `Menu` ;
- `src/i18n.rs:462-476`, sur sept variantes de `Msg` (`ZoomPane`, `UnzoomPane`,
  `SplitVertical`, `SplitHorizontal`, `Themes`, `FoldBlock`, `UnfoldBlock`).

L'attribut au niveau du module masque au compilateur tout code réellement mort du menu.

Vérifié avec clippy sous Linux, attributs retirés :

- les neuf attributs ci-dessus sont périmés ;
- trois autres, sans lien avec #103, sont inutiles aussi : `updates`
  (`src/config/mod.rs:78`), `len` (`src/mux/journal.rs:116`) et `received`
  (`src/pty.rs:328`) ;
- quatre éléments du menu ne servent qu'aux tests : `ContextMenu::from_context`,
  `ContextMenu::submenu_open`, `MenuLevel::MAIN` et le champ
  `MenuContext::active_theme`. Le thème actif est déjà marqué dans le menu par un autre
  chemin : aucune fonction ne manque à l'utilisateur.

## Objectif

Retirer les attributs périmés et le code mort qu'ils masquaient, sans changer le
comportement, et éviter que de tels attributs s'accumulent à nouveau.

## Décisions actées

- **Périmètre** : les douze attributs périmés (neuf liés à #103, trois autres). Les
  attributs conditionnés par plateforme ou par `test` encore utiles restent en place.
- **Code mort** : les quatre éléments du menu sont supprimés, pas branchés ni gardés
  pour les tests. Les tests concernés passent par l'API utilisée en production et
  conservent leur couverture.
- **Garde-fou** : une règle courte dans `AGENTS.md`. Le code en attente d'intégration
  porte `#[expect(dead_code, reason = "...")]` sur l'élément concerné, jamais sur un
  module entier ; le compilateur avertit dès que l'attribut devient inutile. Pas de
  nouveau lint clippy.

## Ordre des bugs

- **Avant [flat-module-layout](../flat-module-layout/overview.md)** : petit changement
  livrable tout de suite, qui laisse moins de code à déplacer.
