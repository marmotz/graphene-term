# GitHub Actions referenced by mutable tags

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Les workflows référencent les actions par tag (`actions/checkout@v7`,
`Swatinem/rust-cache@v2`, etc.). Un tag peut être déplacé : une action compromise
s'exécuterait alors dans `release.yml`, qui dispose de `contents: write`.

## Objectif

Épingler chaque action par SHA de commit (avec la version en commentaire) et maintenir
ces SHA à jour automatiquement, par exemple avec Dependabot.

## Décisions actées

- **Format** : chaque `uses:` des workflows (`ci.yml`, `release.yml`) référence un SHA
  de commit complet, suivi de la version en commentaire (`# v7.x.y`).
- **Mises à jour** : Dependabot, écosystème GitHub Actions, met à jour SHA et
  commentaire chaque semaine, une pull request par action. Pas de Renovate ni d'app tierce.
- **Garde-fou** : un contrôle en CI échoue si une action est référencée autrement que
  par SHA, pour qu'un tag mobile ne puisse pas revenir.
- **Périmètre** : les actions seulement. Les outils de la release (cargo-deb,
  cargo-generate-rpm, appimagetool) sont déjà figés par version ou par SHA256 et restent
  hors sujet.
