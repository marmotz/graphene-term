# La compilation macOS échoue sur les erreurs de raccourci global

**Statut** : en discussion

## Contexte

Depuis `feat(quick-terminal)` (#757), mergé sans validation sous macOS, les jobs
`check-macos` (arm64 et Intel) échouent sur `develop` et sur les PR qui en partent :
`cargo clippy --all-targets --locked -- -D warnings` signale que les variantes
`HotkeyError::NoPortal` et `HotkeyError::Refused` (`src/platform/hotkey/mod.rs`) ne sont
jamais construites. Elles ne le sont que par le portail de raccourcis de Wayland,
compilé sous Linux uniquement.

La compilation s'arrêtant là, les tests de #757 n'ont pas été exécutés sous macOS.

## Objectif

Les jobs `check-macos` de `develop` repassent au vert, y compris les tests.

## Décisions actées

