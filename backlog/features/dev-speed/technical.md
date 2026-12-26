# Accélérer le développement des features : conception technique

Voir [overview.md](overview.md). Références relevées le 2026-12-26 sur la branche
`feature-ai-assistant`.

## 1. Tests séparés du code

### État actuel

- 272 blocs de test inline dans `src/`, environ 80 000 lignes.
- La séparation existe déjà : `src/assistant/provider/tests.rs`,
  `src/assistant/panel/tests.rs`, `src/timeline/shell_integration/ssh_tests.rs`, etc.

### Conception

- Chaque `mod xxx { ... }` de test devient `mod xxx;`, avec ses attributs `cfg`
  inchangés.
- Emplacement : pour `foo.rs`, `foo/tests.rs` ; pour `foo/mod.rs`, `foo/tests.rs` ;
  pour `lib.rs` et `main.rs`, `src/tests.rs`.
- Les modules d'aide aux tests suivent la même règle (`testing.rs`, `rule_tests.rs`),
  dont `src/terminal/pty.rs:943`, `src/renderer/graphics/mod.rs:217`,
  `src/terminal/tmux/layout.rs:212`.
- `src/mux/client.rs:3095` (`pub mod testing`, utilisé par les tests d'intégration, API
  non stable) est aussi déplacé.
- `src/platform/keychain.rs:229` : bloc imbriqué dans un autre module, à traiter à la
  main.

### Migration

Un script jetable déplace le contenu des blocs **sans le désindenter**, puis
`cargo fmt` réindente le code. Désindenter par script modifierait le contenu des chaînes
littérales multilignes.

À corriger à la compilation : les chemins de `include_str!` et `include_bytes!` situés
dans des tests, relatifs au fichier (ex. `src/renderer/effects/shader.rs:226`,
`src/settings/view/mod.rs:6763`).

Vérification : la liste `cargo test -- --list` contient les mêmes noms avant et après.

À lancer quand aucune branche n'est en cours.

### Garde-fou

- Un test refuse tout `mod ... {` de test inline dans `src/`, pour que la règle tienne.
- `AGENTS.md` énonce la règle ; `docs/dev/development.md:132` et `CONTRIBUTING.md:45`,
  qui demandent aujourd'hui des tests inline, sont mis à jour.

## 2. Traductions en fin de ticket

### Ce qui échoue tant que la traduction manque

La compilation ne dépend pas des traductions (repli à l'exécution,
`src/i18n.rs:2216`). Ces tests échouent :

| Test | Cause |
|---|---|
| `src/i18n.rs:5257`, `src/i18n.rs:5470` | message présent seulement dans `en-US.ftl` |
| `src/help/guide.rs:567` | structure différente du guide anglais |
| tests d'ancres de `src/help/mod.rs:1328` et suivants | titre absent dans une langue |
| `tests/changeset_script.rs:766` | changeset sans les 5 textes |

### Conception

Aucun changement de code, de script ni de CI. Seul `AGENTS.md` change :

- Pendant le ticket : anglais seulement pour `docs/en/`, `README.md`, `docs/dev/` et
  `i18n/en-US.ftl`. Les échecs des tests ci-dessus sont attendus et ne se corrigent pas.
- Dernière étape du ticket, **avant l'arrêt pour relecture** (`implement-issue`) ou
  avant le dernier commit (`implement-issues`) : traduire les docs, `README.fr.md` et
  tous les fichiers `i18n/*.ftl` (variantes `en-GB` et `fr-CA` comprises si nécessaire),
  puis créer le changeset dans les 5 langues, puis lancer la chaîne complète.
- Les sections "Documentation", "Settings" (libellés dans toutes les langues) et
  "Changesets" d'`AGENTS.md` sont ajustées en ce sens.

Alternative écartée : faire accepter au script un changeset anglais seul. Plus de code
pour un fichier qui peut n'être écrit qu'une fois.

Alternative écartée : traduire après la relecture. L'utilisateur veut relire un ticket
complet ; des retours peuvent donc imposer de retraduire.

## 3. Chaîne de vérification

Dans `AGENTS.md` : pendant le ticket, `cargo check` et tests ciblés
(`cargo test <module>`). `cargo fmt`, `cargo clippy --all-targets` et `cargo test`
complet une seule fois, après la traduction.

## 4. Sous-agent neuf dans `implement-issues`

Dépôt `marmotz/skills`, `skills/implement-issues/SKILL.md`, "Step 3" et le texte
d'introduction.

- Remplacer `subagent_type: "fork"` par `subagent_type: "general-purpose"`.
- Un sous-agent neuf ne voit pas la conversation. Le brief doit donc contenir : numéro et
  titre de l'issue, `TARGET_REPO` et mode (GitHub ou JIRA), nom de la branche et branche
  de base, dossier du dépôt et du backlog, instructions additionnelles, décisions prises
  avec l'utilisateur dans la conversation, résumés des issues déjà traitées, règles de
  commit, format du rapport.
- Il doit lire la skill `implement-issue` et les `AGENTS.md` lui-même.
- L'exécution reste séquentielle, avec le même résumé structuré en retour.
- La règle de traduction vient d'`AGENTS.md` : la skill reste générique.

Vérification : sur le lot suivant, comparer le contexte au démarrage des sous-agents à
la médiane actuelle (103 000 tokens).

## Découpage en tâches d'implémentation

- [#536](https://github.com/marmotz/graphene-term/issues/536) : tests séparés du code (§1).
- [#537](https://github.com/marmotz/graphene-term/issues/537) : traductions et vérifications en fin de ticket (§2 et §3).
- [#538](https://github.com/marmotz/graphene-term/issues/538) : sous-agent neuf dans `implement-issues`, dépôt `marmotz/skills` (§4).
