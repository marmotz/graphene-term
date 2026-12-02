# GitHub Actions referenced by mutable tags : conception technique

Voir [overview.md](overview.md) pour les décisions produit.

## État actuel

Les deux workflows référencent 5 actions par tag majeur mobile :

| Action | Occurrences | Tag actuel | Release la plus récente | SHA (vérifié via l'API GitHub, 2026-12-01) |
|---|---|---|---|---|
| `actions/checkout` | `ci.yml:29`, `ci.yml:61`, `release.yml:27`, `:57`, `:128`, `:166` | `v7` | `v7.0.1` | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| `Swatinem/rust-cache` | `ci.yml:31`, `ci.yml:63` | `v2` | `v2.9.3` | `d1527c8f67ef9af357290475d4af4b0fab8f12e0` |
| `actions/cache` | `release.yml:59`, `:77`, `:130` | `v6` | `v6.1.0` | `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` |
| `actions/upload-artifact` | `release.yml:104`, `:151` | `v7` | `v7.0.2` | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` |
| `actions/download-artifact` | `release.yml:170` | `v8` | `v8.0.2` | `9000827ccba6bdab643e8b6fd33ac0654aef8333` |

Pour chacune, le tag majeur pointe aujourd'hui sur le même commit que la release la plus
récente : l'épinglage ne change donc pas le code exécuté.

Le job `publish` de `release.yml` (lignes 160-165) a `permissions: contents: write`. C'est
lui que vise le risque décrit dans l'overview. Aucun `.github/dependabot.yml` n'existe.
La branche par défaut du dépôt est `develop`.

## Conception

### 1. Épinglage des workflows

Chaque ligne `uses:` de `.github/workflows/ci.yml` et `release.yml` devient :

```yaml
- uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
```

- Le SHA est complet (40 caractères hexadécimaux). Un SHA abrégé est refusé par GitHub
  pour les actions, et il serait ambigu.
- Le commentaire porte le tag exact (`v7.0.1`), pas le majeur (`v7`). Dependabot
  reconnaît ce format et met à jour le SHA et le commentaire ensemble.
- Les SHA à utiliser sont ceux du tableau ci-dessus. Revérifie-les au moment de
  l'implémentation (`gh api repos/<owner>/<repo>/commits/<tag> --jq .sha`) si une
  nouvelle release est sortie entre-temps.

### 2. Dependabot

Nouveau fichier `.github/dependabot.yml` :

```yaml
version: 2
updates:
  - package-ecosystem: github-actions
    directory: /
    schedule:
      interval: weekly
    commit-message:
      prefix: ci
```

- Écosystème `github-actions`, répertoire `/` : Dependabot y couvre
  `.github/workflows/`.
- Fréquence hebdomadaire, une PR par action (pas de `groups`), comme décidé : chaque
  montée de version se relit et s'annule séparément.
- Pas de `target-branch` : les PR visent la branche par défaut, `develop`, comme toutes
  les autres PR du projet.
- Le préfixe `ci` produit des messages Conventional Commits (`ci: bump actions/cache
  ...`), cohérents avec l'historique.
- Hors périmètre : l'écosystème `cargo`. Le décider serait un autre sujet.

### 3. Garde-fou : test d'intégration Rust

Nouveau fichier `tests/workflow_actions.rs`, sur le modèle de `tests/release_workflow.rs`
(lecture du YAML en texte brut via `CARGO_MANIFEST_DIR`, sans dépendance YAML).

- Il parcourt tous les fichiers `.github/workflows/*.yml` (lus avec `fs::read_dir`), et
  pas une liste figée : un futur workflow est couvert sans modifier le test.
- Pour chaque ligne dont le contenu, sans l'indentation ni un éventuel `- `, commence par
  `uses:`, il exige la forme `<owner>/<repo>[/<path>]@<40 hex> # v<version>`.
- Une action locale (`uses: ./...`) est exemptée : elle est versionnée avec le dépôt.
  Il n'y en a aucune aujourd'hui.
- En cas d'échec, le message liste chaque `fichier:ligne` fautif et rappelle la forme
  attendue. Toutes les erreurs sont donc visibles d'un coup.
- Ce test tourne avec `cargo test --locked`, déjà exécuté par `ci.yml:42` et `:73`.
  Aucun job CI n'est ajouté.

Tests du test : une fonction pure `unpinned_uses(workflow: &str) -> Vec<(usize, String)>`
est couverte par des tests unitaires dans le même fichier. Ils vérifient qu'une
référence par tag, un SHA abrégé et un SHA sans commentaire de version sont refusés, et
qu'un SHA complet avec commentaire et une action locale sont acceptés. Un dernier test
l'applique aux vrais workflows.

### Alternatives écartées

- **Job CI dédié (grep dans `ci.yml`)** : invisible en local et hors de la suite de
  tests. Le projet vérifie déjà les invariants de workflow en Rust (`release_workflow.rs`).
- **Réglage du dépôt « Require actions to be pinned to a full-length commit SHA »** :
  il vit hors du code et ne se relit pas en revue. Il peut être activé en complément, mais
  ne remplace pas le test.
- **Renovate** : app tierce. Dependabot suffit pour cet écosystème.
- **PR Dependabot groupées** : écartées au profit d'une PR par action (décision
  utilisateur).
- **Parser YAML (`serde_yaml`)** : ajouter une dépendance de dev pour une simple
  vérification de lignes ne se justifie pas. `release_workflow.rs` lit déjà le YAML en
  texte.

## Conséquences

- Aucun changement de comportement de la CI ni de la release : chaque SHA est celui que
  le tag majeur résout aujourd'hui.
- Désormais, une mise à jour d'action passe par une PR Dependabot (ou par une édition
  manuelle au même format). Un `@vN` ajouté à la main fait échouer `cargo test`.
- Documentation (règle de `AGENTS.md` pour `docs/dev/` sur un choix technique) :
  - `docs/dev/development.md` : dans la section CI (vers la ligne 20), indiquer que les
    actions sont épinglées par SHA et mises à jour par Dependabot. Dans la liste des
    tests d'intégration (vers la ligne 114), ajouter `workflow_actions.rs`.
  - Pas de changement utilisateur, donc rien dans `docs/en`, `docs/fr` ni les README.

## Découpage en tâches d'implémentation

1. [#289](https://github.com/marmotz/graphene-term/issues/289) : épingler les actions par SHA (§1), test `tests/workflow_actions.rs` (§3), doc `development.md`.
2. [#290](https://github.com/marmotz/graphene-term/issues/290) : `.github/dependabot.yml` (§2) et doc. Dépend de #289.
