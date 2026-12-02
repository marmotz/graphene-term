# No dependency vulnerability or license audit in CI

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Le projet a environ 45 dépendances directes (wgpu, zbus, ICU4X, rustls via ureq, etc.)
et bien plus de dépendances transitives, mais la CI (`.github/workflows/ci.yml`) ne
vérifie ni les avis de sécurité RustSec, ni les licences, ni les sources des crates.

## Objectif

Faire échouer la CI sur une dépendance vulnérable ou de licence non acceptée, avec un
outil comme `cargo deny` ou `cargo audit`.

## Décisions actées

- **Contrôles bloquants** : avis de sécurité RustSec, crates abandonnées (avis
  `unmaintained`) ou retirées (yanked), licences non acceptées, crates venant d'une autre
  source que crates.io.
- **Contrôle non bloquant** : les doublons de versions d'une même crate sont signalés
  dans le rapport du job, sans faire échouer la CI.
- **Licences** : seules les licences permissives sont acceptées (MIT, Apache-2.0, BSD,
  ISC, Zlib, Unicode et équivalents). Toute autre licence, copyleft comprise, fait
  échouer la CI.
- **Licences acceptées en plus** (décidées à la conception technique) : MPL-2.0
  (`nucleo-matcher`), OFL-1.1 et Ubuntu-font-1.0 (polices d'egui), CC0-1.0,
  CDLA-Permissive-2.0 et BSL-1.0, autorisées pour toute crate.
- **Périmètre** : tout le `Cargo.lock`, dépendances Linux et macOS confondues ; les
  crates propres à d'autres plateformes (Windows, wasm) ne sont pas contrôlées.
- **Déclenchement** : sur chaque pull request et push vers `develop`, plus un audit
  planifié hebdomadaire sur `develop` pour détecter les avis publiés sans changement de
  code.
- **Alerte de l'audit planifié** : il ouvre une issue GitHub décrivant le problème, sans
  doublon si une issue ouverte le couvre déjà.
- **Exceptions** : un avis sans correctif disponible peut être ignoré explicitement, avec
  une justification écrite dans la configuration, revue à chaque audit.
- **Hors périmètre** : la mise à jour automatique des dépendances (PR proposées par un
  bot) ne fait pas partie de ce bug.
