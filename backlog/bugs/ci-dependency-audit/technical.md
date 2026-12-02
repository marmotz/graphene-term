# No dependency vulnerability or license audit in CI : conception technique

Voir [overview.md](overview.md) pour les décisions produit.

## État actuel

- `.github/workflows/ci.yml` (déclenché sur `pull_request` et `push` vers `develop`,
  lignes 3-9, `permissions: contents: read` ligne 15) lance fmt, clippy, tests et build
  release. Aucun contrôle des dépendances.
- `.github/workflows/release.yml` ne fait pas non plus d'audit. Il fournit en revanche le
  modèle d'installation d'un outil binaire figé par version et SHA256 (`appimagetool`,
  lignes 17-18 et 93-99).
- Aucun `deny.toml` ni `audit.toml` dans le dépôt. `cargo-deny` n'est pas installé en
  local.
- `Cargo.lock` : 487 crates, toutes issues de crates.io (`cargo metadata --locked`),
  aucune dépendance git ni registre tiers.
- La branche par défaut du dépôt est `develop` (`gh api repos/marmotz/graphene-term`).
- `tests/ci_workflow.rs` et `tests/release_workflow.rs` vérifient déjà des invariants des
  workflows en lisant le YAML en texte brut.

### Licences présentes dans `Cargo.lock`

Relevé via `cargo metadata --format-version 1 --locked` (champ `license`). Une expression
`A OR B` passe dès qu'une des options est autorisée ; seuls les cas où **aucune** option
n'est dans la liste de base (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode) comptent :

| Crate | Licence | Origine | Traitement retenu |
|---|---|---|---|
| `nucleo-matcher` 0.3.1 | `MPL-2.0` | directe (`Cargo.toml:40`), palette et recherche des raccourcis | MPL-2.0 autorisée globalement |
| `epaint_default_fonts` 0.37.0 | `(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0` | feature `default_fonts` d'egui (`Cargo.toml:48`) | OFL-1.1 et Ubuntu-font-1.0 autorisées globalement |
| `notify` 8.2.2 | `CC0-1.0` | directe (`Cargo.toml:45`) | CC0-1.0 autorisée globalement |
| `webpki-roots` 1.0.12 | `CDLA-Permissive-2.0` | via `ureq`/`rustls` | CDLA-Permissive-2.0 autorisée globalement |
| `clipboard-win`, `error-code` | `BSL-1.0` | Windows seulement | BSL-1.0 autorisée globalement (hors graphe après filtrage des cibles) |

Tous les autres crates passent par MIT, Apache-2.0, BSD-2/3-Clause, ISC, Zlib ou
Unicode-3.0 (y compris `r-efi`, `MIT OR Apache-2.0 OR LGPL-2.1-or-later`, et
`self_cell`, `Apache-2.0 OR GPL-2.0-only`, qui passent par leur option permissive).

Ces ajouts à la liste ont été décidés par l'utilisateur pendant la conception technique
et sont reportés dans les décisions de l'overview.

## Conception

### 1. Outil : cargo-deny

`cargo-deny` 0.22.2 (dernière release, 2026-11-27) couvre en un seul outil les quatre
familles de contrôles décidées : `advisories` (RustSec, unmaintained, yanked),
`licenses`, `bans` (doublons) et `sources`. Documentation vérifiée :
<https://embarkstudios.github.io/cargo-deny/>.

Il est installé depuis le binaire précompilé de la release GitHub, figé par version et
SHA256, sur le modèle d'`appimagetool` dans `release.yml` :

- archive : `cargo-deny-0.22.2-x86_64-unknown-linux-musl.tar.gz`, contenant
  `cargo-deny-0.22.2-x86_64-unknown-linux-musl/cargo-deny` ;
- SHA256 : `9f831cfb5d03a5093c0810091a7bd3b5e4724a1288cbe5718d8ce8cef2590adf`
  (vérifié contre le fichier `.sha256` publié avec la release et le digest de l'asset).

### 2. Configuration : `deny.toml` à la racine

Chemin par défaut lu par `cargo deny` (`<cwd>/deny.toml`), donc aussi utilisable en
local sans option.

```toml
# Dependency audit run by .github/workflows/dependency-audit.yml.
# Docs: https://embarkstudios.github.io/cargo-deny/

[graph]
# Only the platforms Graphene is built and released for (release.yml).
targets = [
    "x86_64-unknown-linux-gnu",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
]

[advisories]
yanked = "deny"
unmaintained = "all"
unsound = "all"
unused-ignored-advisory = "warn"
# Every entry needs a `reason`: why it does not affect us, and what we wait for.
ignore = []

[licenses]
confidence-threshold = 0.95
# The allow list is the policy, not a mirror of the current graph.
unused-allowed-license = "allow"
allow = [
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "Unicode-3.0",
    "CC0-1.0",
    "CDLA-Permissive-2.0",
    "BSL-1.0",
    "MPL-2.0",
    "OFL-1.1",
    "Ubuntu-font-1.0",
]

[bans]
multiple-versions = "warn"

[sources]
unknown-registry = "deny"
unknown-git = "deny"
```

Points vérifiés dans la documentation cargo-deny :

- `[graph] targets` : une dépendance dont la contrainte de cible ne correspond à aucune
  des cibles listées sort du graphe. Les trois triples sont ceux de `release.yml`
  (Linux `ubuntu-24.04` x86_64, `aarch64-apple-darwin`, `x86_64-apple-darwin`). Les
  dev-dependencies restent dans le graphe (`exclude-dev` non activé) : tout le lockfile
  des plateformes livrées est audité.
- `[advisories]` : les vulnérabilités sont toujours bloquantes (les anciens champs
  `vulnerability`/`notice` ont été retirés en 0.16). `yanked` vaut `warn` par défaut,
  d'où `deny`. `unmaintained` vaut déjà `all` ; `unsound` vaut `workspace` par défaut et
  passe à `all` pour que tout avis RustSec, direct ou transitif, bloque.
  `unused-ignored-advisory = "warn"` signale dans le rapport une exception devenue
  inutile, ce qui sert la revue des exceptions à chaque audit.
- `ignore` accepte `{ id = "RUSTSEC-…", reason = "…" }` et
  `{ crate = "name@version", reason = "…" }` (pour un crate yanked).
- `[licenses] allow` : identifiants SPDX ; `unused-allowed-license` vaut `warn` par
  défaut, mis à `allow` car BSL-1.0 n'est utilisée que par des crates Windows, hors
  graphe.
- `[bans] multiple-versions = "warn"` (valeur par défaut, écrite explicitement car c'est
  une décision produit) : les doublons apparaissent dans le rapport sans échec.
- `[sources]` : `allow-registry` contient crates.io par défaut ; `unknown-registry` et
  `unknown-git` valent `warn` par défaut, d'où `deny`.

### 3. Workflow : `.github/workflows/dependency-audit.yml`

Un workflow séparé plutôt qu'un job de plus dans `ci.yml` : il porte un déclencheur
`schedule` et un job avec `issues: write`, qui n'ont rien à faire dans la CI de build,
et `tests/ci_workflow.rs` reste inchangé.

```yaml
name: Dependency audit

on:
  pull_request:
    branches: [develop]
  push:
    branches: [develop]
  # Weekly, to catch advisories published without any code change.
  schedule:
    - cron: "0 6 * * 1"
  workflow_dispatch:

# The event is part of the group: a push to develop must not cancel a pending weekly run,
# the only one that opens an issue.
concurrency:
  group: dependency-audit-${{ github.event_name }}-${{ github.event.pull_request.number || github.ref }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}

permissions:
  contents: read

env:
  CARGO_DENY_VERSION: 0.22.2
  CARGO_DENY_SHA256: 9f831cfb5d03a5093c0810091a7bd3b5e4724a1288cbe5718d8ce8cef2590adf

jobs:
  audit:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1

      - name: Install cargo-deny
        run: |
          archive="cargo-deny-${CARGO_DENY_VERSION}-x86_64-unknown-linux-musl"
          curl -sSfL -o "$RUNNER_TEMP/cargo-deny.tar.gz" \
            "https://github.com/EmbarkStudios/cargo-deny/releases/download/${CARGO_DENY_VERSION}/${archive}.tar.gz"
          echo "${CARGO_DENY_SHA256}  $RUNNER_TEMP/cargo-deny.tar.gz" | sha256sum --check --strict
          tar -xzf "$RUNNER_TEMP/cargo-deny.tar.gz" -C "$RUNNER_TEMP" --strip-components=1 \
            "${archive}/cargo-deny"
          echo "$RUNNER_TEMP" >> "$GITHUB_PATH"

      - name: Audit dependencies
        run: |
          set -o pipefail
          cargo deny --color never --locked check 2>&1 | tee "$RUNNER_TEMP/deny-report.txt"

      # Duplicate versions only warn: the summary is where they show up.
      # A longer fence than any the report may hold.
      - name: Report
        if: always()
        run: |
          {
            echo '## Dependency audit'
            echo '`````text'
            cat "$RUNNER_TEMP/deny-report.txt" 2>/dev/null || echo 'No report: cargo-deny did not run.'
            echo '`````'
          } >> "$GITHUB_STEP_SUMMARY"

      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        if: failure() && github.event_name == 'schedule'
        with:
          name: deny-report
          path: ${{ runner.temp }}/deny-report.txt
          # No report when cargo-deny could not be installed: the issue says so.
          if-no-files-found: ignore
          retention-days: 7

  open-issue:
    needs: audit
    if: failure() && github.event_name == 'schedule'
    runs-on: ubuntu-latest
    permissions:
      issues: write
    steps:
      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        continue-on-error: true
        with:
          name: deny-report
          path: ${{ runner.temp }}

      # Only the errors: the duplicate warnings alone exceed the size limit of an issue.
      # 60000 bytes stay under the 65536 characters of an issue body; iconv drops a
      # character cut in half.
      - name: Open or update the audit issue
        env:
          GH_TOKEN: ${{ github.token }}
          GH_REPO: ${{ github.repository }}
          RUN_URL: ${{ github.server_url }}/${{ github.repository }}/actions/runs/${{ github.run_id }}
        run: |
          report="$RUNNER_TEMP/deny-report.txt"
          errors="$RUNNER_TEMP/deny-errors.txt"
          if [[ -f "$report" ]]; then
            awk '/^(error|warning)/ { keep = /^error/ } keep || /^advisories (ok|FAILED)/' \
              "$report" > "$errors"
            [[ -s "$errors" ]] || cp "$report" "$errors"
          else
            echo 'No report: cargo-deny did not run, see the run log.' > "$errors"
          fi
          body="$RUNNER_TEMP/issue.md"
          {
            echo "The weekly dependency audit of \`develop\` failed: $RUN_URL"
            echo
            echo '`````text'
            head -c 60000 "$errors" | iconv -f UTF-8 -t UTF-8 -c || true
            echo
            echo '`````'
          } > "$body"
          gh label create dependency-audit --color B60205 \
            --description "Failure of the weekly dependency audit" --force
          issue=$(gh issue list --label dependency-audit --state open --limit 1 \
            --json number --jq '.[0].number // empty')
          if [[ -n "$issue" ]]; then
            gh issue comment "$issue" --body-file "$body"
          else
            gh issue create --title "Weekly dependency audit failed" \
              --label dependency-audit --body-file "$body"
          fi
```

Détails :

- **Déclencheurs** : `pull_request` et `push` vers `develop` comme `ci.yml`. Un
  `schedule` s'exécute sur le dernier commit de la branche par défaut (`develop`), ce qui
  donne l'audit hebdomadaire de `develop` sans autre réglage. `workflow_dispatch` permet
  de relancer l'audit à la main.
- **Une seule exécution** `cargo deny check` (les quatre contrôles) : son code de sortie
  est un bitset des contrôles en erreur (1 advisories, 2 bans, 4 licenses, 8 sources),
  non nul dès qu'un contrôle bloquant échoue. Les avertissements (doublons, exception
  inutilisée) laissent le code à 0. `--color` est une option globale (avant `check`),
  `--locked` une option de graphe ; même ordre que celui qu'utilise
  `cargo-deny-action` (options globales puis commande).
- **Rapport** : la sortie (stderr) est recopiée dans le résumé du job
  (`$GITHUB_STEP_SUMMARY`) même en succès, pour que les doublons soient visibles.
  `pipefail` est posé explicitement : sans `shell: bash`, GitHub exécute `bash -e` sans
  `pipefail`, et `tee` masquerait l'échec.
- **Issue** : seulement pour l'exécution planifiée en échec. Le job `open-issue` est le
  seul à avoir `issues: write`. Le dédoublonnage se fait par le label
  `dependency-audit` : s'il existe une issue ouverte avec ce label, l'échec y est ajouté
  en commentaire (lien du run et rapport) ; sinon une issue est créée. `gh label create
  --force` rend la création du label idempotente. Le label n'a volontairement pas la
  forme `bug:<slug>` : `backlog-sync` rattacherait sinon ces issues au backlog.
  L'issue ne reprend que les diagnostics `error[…]` et la ligne de bilan : le rapport
  complet dépasse déjà 80 Ko à cause des seuls doublons, et une troncature en tête
  aurait fait disparaître les erreurs. Le résultat est tronqué à 60 000 octets (sous la
  limite de 65 536 caractères du corps d'une issue), `iconv -c` retirant un caractère
  UTF-8 coupé. Si l'audit échoue avant de produire un rapport (installation de
  cargo-deny, réseau), l'artifact est absent (`if-no-files-found: ignore`), le
  téléchargement est en `continue-on-error` et l'issue l'indique en renvoyant au log
  du run. `.[0].number // empty` garde la variable vide quand aucune issue n'est ouverte.
- **Bloc de code** : le rapport est entouré d'une clôture de cinq backticks, plus longue
  que celles qu'un avis RustSec peut contenir.
- **Concurrence** : le groupe inclut `github.event_name`, sinon un push sur `develop`
  annulerait une exécution planifiée en attente, la seule qui ouvre une issue.
- **Actions** : référencées par SHA complet + `# vX.Y.Z` (format du bug
  `ci-actions-pinned-by-sha`, déjà livré), mêmes SHA que `ci.yml` et `release.yml` ;
  `tests/workflow_actions.rs` couvre ce workflow sans modification.

### 4. Tests : `tests/dependency_audit.rs`

Test d'intégration Rust sur le modèle de `tests/ci_workflow.rs` (lecture en texte via
`CARGO_MANIFEST_DIR`, pas de dépendance YAML). `deny.toml` est lu avec le crate `toml`,
déjà dépendance du projet (`Cargo.toml`, `toml = "1.2.1"`) donc disponible aux tests
d'intégration.

Invariants de `deny.toml` :

- `advisories.yanked == "deny"`, `advisories.unmaintained == "all"`,
  `advisories.unsound == "all"` ;
- chaque entrée de `advisories.ignore` est une table avec un `reason` non vide (une
  chaîne nue est refusée) : c'est la « justification écrite » de l'overview ;
- `bans.multiple-versions == "warn"` ;
- `sources.unknown-registry == "deny"` et `sources.unknown-git == "deny"` ;
- `licenses.allow` ne contient aucune licence GPL, LGPL ou AGPL (garde-fou contre un
  ajout copyleft fort par commodité) ;
- `graph.targets` contient exactement les trois triples de la release.

Invariants de `dependency-audit.yml` :

- déclenché sur `pull_request` et `push` vers `develop` et sur `schedule` ;
- `permissions: contents: read` au niveau du workflow, `issues: write` seulement dans
  `open-issue` ;
- `open-issue` ne s'exécute que sur `failure() && github.event_name == 'schedule'` ;
- l'étape d'audit pose `pipefail` et le SHA256 est vérifié avec `sha256sum --check`.
- le groupe de concurrence inclut `github.event_name` ;
- l'upload du rapport porte la même condition que `open-issue`, et l'étape `Report` est
  en `if: always()`.

La fonction de validation des exceptions (`ignore` sans `reason`) est une fonction pure
couverte par des tests unitaires sur des TOML en ligne (entrée valide, chaîne nue,
`reason` vide), puis appliquée au vrai `deny.toml`.

### Alternatives écartées

- **cargo-audit** (`rustsec/audit-check`) : ne couvre que les avis RustSec, ni les
  licences ni les sources ; il faudrait un second outil.
- **`EmbarkStudios/cargo-deny-action`** (v2.1.5) : action Docker qui reconstruit son
  image à chaque exécution et n'écrit que dans le log ; il faudrait relancer cargo-deny
  pour obtenir le rapport du résumé et de l'issue. Le binaire figé par SHA256 suit le
  modèle existant de `release.yml`.
- **`cargo install cargo-deny --locked`** : compilation de plusieurs minutes à chaque
  exécution, ou un cache à maintenir.
- **Job dans `ci.yml`** : y ajouterait un `schedule` et des permissions d'écriture sur les
  issues, sans rapport avec le build.
- **Audit sur tout le lockfile, Windows et wasm compris** : écarté par l'utilisateur au
  profit des cibles réellement livrées.
- **Exceptions par crate pour MPL-2.0 et les licences de polices** : écartées par
  l'utilisateur au profit d'autorisations globales.
- **Commentaire ou issue à chaque PR en échec** : l'échec du check suffit sur une PR ;
  l'issue sert l'audit planifié, que personne ne surveille.

## Conséquences

- Un nouveau check apparaît sur les PR. Un avis RustSec publié sur une dépendance
  fait échouer toutes les PR jusqu'à correction (`cargo update -p <crate>`) ou exception
  justifiée dans `deny.toml`. C'est le comportement décidé.
- Le premier passage doit être vert avec la configuration ci-dessus d'après le relevé des
  licences et des sources. Les avis RustSec n'ont pas pu être vérifiés en local
  (cargo-deny non installé) : la tâche d'implémentation lance `cargo deny check` et
  traite chaque avis trouvé (mise à jour, ou exception avec `reason`).
- GitHub désactive les workflows planifiés d'un dépôt public après 60 jours sans
  activité ; sans effet tant que `develop` reçoit des commits.
- Développement local : `cargo install cargo-deny --locked` puis `cargo deny check`
  reproduit le contrôle.
- Documentation (règle d'`AGENTS.md` pour `docs/dev/` sur un choix technique) :
  - `docs/dev/development.md` : dans le paragraphe CI (ligne 20), mentionner l'audit des
    dépendances (`.github/workflows/dependency-audit.yml`, `deny.toml`), l'issue
    hebdomadaire et la commande locale ; dans la liste des tests d'intégration
    (lignes 112-114), ajouter `dependency_audit.rs`.
  - Pas de changement visible par l'utilisateur : rien dans `docs/en`, `docs/fr` ni les
    README.

## Découpage en tâches d'implémentation

1. [#300](https://github.com/marmotz/graphene-term/issues/300) : configuration
   `deny.toml`, premier `cargo deny check` vert, invariants de `deny.toml` dans
   `tests/dependency_audit.rs`, commande locale dans `docs/dev/development.md`.
2. [#301](https://github.com/marmotz/graphene-term/issues/301) : workflow
   `.github/workflows/dependency-audit.yml` (audit, rapport, issue hebdomadaire),
   invariants du workflow, paragraphe CI de `docs/dev/development.md`. Dépend de #300.
