# Conception technique : sécurité du projet et des versions publiées

Décisions produit : [overview.md](overview.md).

## 1. Signalement des failles

État : pas de `SECURITY.md`, pas de `.github/ISSUE_TEMPLATE/`, signalement privé
désactivé (`GET repos/marmotz/graphene-term/private-vulnerability-reporting` répond
`{"enabled":false}`).

- `SECURITY.md` à la racine, en anglais : lien
  `https://github.com/marmotz/graphene-term/security/advisories/new`, dernière version
  seule corrigée, informations attendues (version, système, étapes), pas d'issue
  publique, commande de vérification d'un fichier (renvoi vers la doc d'installation).
- `.github/ISSUE_TEMPLATE/bug.yml` et `feature.yml` (formulaires, en anglais).
- `.github/ISSUE_TEMPLATE/config.yml` : `contact_links` vers le formulaire privé ;
  les issues vierges restent permises (les tickets du backlog sont créés sans modèle).
- Activation, réglage du dépôt hors code :

  ```bash
  gh api -X PUT repos/marmotz/graphene-term/private-vulnerability-reporting
  ```

  À faire avant de fusionner `SECURITY.md`, sinon le lien ne fonctionne pas.

## 2. Attestation de provenance

Dans le job `publish` de
[release.yml](../../../.github/workflows/release.yml) (ligne 161), après « Create
checksums » (ligne 175) et avant « Publish release » (ligne 192) :

```yaml
    permissions:
      contents: write
      id-token: write
      attestations: write
...
      - name: Attest the release files
        uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6 # v4.2.2
        with:
          subject-path: dist/*
```

- `SHA256SUMS` est attesté avec les paquets.
- Un échec de l'attestation bloque la publication : aucune version sans attestation.
- Dépendabot suit déjà le SHA
  ([dependabot.yml](../../../.github/dependabot.yml)).
- `artifact-metadata: write` n'est pas ajouté : il sert aux enregistrements de
  stockage d'images de conteneur.
- `actions/attest` retenu plutôt que `actions/attest-build-provenance`, qui n'est plus
  qu'une surcouche.
- L'AUR n'est pas touché ([aur.yml](../../../.github/workflows/aur.yml)).
- La vérification ne vaut que pour les versions publiées après ce changement.

Documentation : section « Check a download » de `docs/<lang>/installation.md` (cinq
langues) :

```bash
gh attestation verify <file> --repo marmotz/graphene-term
```

Changeset de type `security`.

## 3. Fuzzing

### Accès aux analyseurs

Les analyseurs sont dans des modules privés de la bibliothèque
([lib.rs](../../../src/lib.rs), lignes 19 à 26). Retenu : un module `pub mod fuzzing`
écrit dans `lib.rs`, sur le modèle de `pub mod bench` (ligne 227), sous
`#[cfg(any(fuzzing, test))]` et `#[doc(hidden)]`. Une fonction `fn(&[u8])` par cible.
`cargo fuzz` pose `--cfg fuzzing`. Écartés : rendre les modules publics, ou copier les
sources dans le crate de fuzzing.

`mod command` de kitty et `mod protocol` de tmux passent en `pub(crate)`. Si
`cfg(fuzzing)` déclenche `unexpected_cfgs`, le déclarer dans `[lints.rust]` de
`Cargo.toml` (ligne 125).

### Cibles

| Cible     | Entrées exercées                                              | Propriété vérifiée en plus de l'absence de plantage |
|-----------|---------------------------------------------------------------|-----------------------------------------------------|
| `images`  | `sequence::Splitter::feed` (découpé en deux lectures)         | aucune                                              |
| `sixel`   | `sixel::decode`                                               | dimensions dans `MAX_SIDE`, taille de `rgba` juste  |
| `kitty`   | `Kitty::handle` sur une suite de charges, `Term` en `TermSize` | budget du `ImageStore` respecté                    |
| `signals` | `Scanner::split` avec un jeton fixe, en deux lectures         | les morceaux `Bytes` redonnent l'entrée             |
| `tmux`    | `detect::Detector::feed`, `protocol::Parser::feed`, `layout::parse` | aucune                                        |

`images` couvre la découpe commune à sixel et kitty. `signals` atteint aussi
`parse_progress`.

Kitty : les supports `f`, `t` et `s` lisent et suppriment des fichiers et de la mémoire
partagée ([media.rs](../../../src/renderer/graphics/kitty/media.rs), `load`). La cible
ignore toute charge dont `command::parse` donne un `medium` autre que `d`. Le support
d'un transfert en morceaux est celui de sa première charge, donc ce filtre suffit. La
lecture de fichiers reste couverte par les tests existants.

### Crate et graines

- `fuzz/` créé sur le modèle de `cargo fuzz init` : `Cargo.toml` (avec son
  `[workspace]`), `fuzz_targets/<cible>.rs`, `.gitignore` (`target`, `corpus`,
  `artifacts`, `Cargo.lock` conservé).
- `fuzz/seeds/<cible>/` : quelques entrées valides suivies par git, et chaque entrée
  qui a causé un plantage, une fois corrigé.
- Un test dans `src/tests.rs` rejoue `fuzz/seeds/` à travers `fuzzing`. `cargo test`
  sur chaque pull request couvre ainsi les régressions, sans fuzzing ni nightly.
- La toolchain reste stable ; le fuzzing s'utilise avec `cargo +nightly fuzz run`.

### Workflow hebdomadaire

Nouveau `.github/workflows/fuzz.yml` :

- `schedule` hebdomadaire et `workflow_dispatch`, `permissions: contents: read`,
  actions figées par SHA.
- Matrice d'un job par cible, `fail-fast: false`, sur Ubuntu.
- `cargo-fuzz` installé en version figée (0.13.2) avec `--locked`, toolchain nightly.
- `-max_total_time=600`, `-max_len=65536`.
- Corpus conservé d'une semaine à l'autre avec `actions/cache`.

### Rapport privé par e-mail

Le dépôt est public : journaux, artefacts et caches ne doivent rien révéler.

- La sortie de `cargo fuzz run` est redirigée vers un fichier, jamais affichée. Le
  journal n'indique que la cible en échec.
- Aucun artefact. Le cache du corpus n'est sauvegardé qu'en cas de succès.
- En cas d'échec, envoi par `curl` en SMTP avec TLS obligatoire : la trace en texte,
  le fichier déclencheur en pièce jointe (MIME construit par `curl -F`).
- Secrets à créer par le mainteneur : `FUZZ_SMTP_URL`, `FUZZ_SMTP_USER`,
  `FUZZ_SMTP_PASSWORD`, `FUZZ_REPORT_TO`.
- Secret absent ou envoi en échec : le job échoue en le disant, sans rien afficher du
  rapport. La reproduction se fait alors en local.
- Une erreur de compilation n'est pas un plantage : la compilation
  (`cargo fuzz build`) est une étape séparée, au journal visible.

Alternatives écartées : artefact chiffré avec `age` (déchiffrement manuel), tout
publier (faille visible avant le correctif), action tierce d'envoi d'e-mail (elle
recevrait les secrets).

### Conséquences

- La première campagne peut trouver des plantages : ils se corrigent en local avant
  l'activation du `schedule`.
- `CONTRIBUTING.md` décrit comment lancer une cible et ajouter une graine.
- `docs/dev/architecture/modules.md` : `fuzz/`, le module `fuzzing` et le workflow.
- Aucune configuration ni interface n'est touchée.

## Découpage en tâches d'implémentation

- [#577](https://github.com/marmotz/graphene-term/issues/577) : Add a security policy and issue forms
- [#578](https://github.com/marmotz/graphene-term/issues/578) : Attest the provenance of release files
- [#579](https://github.com/marmotz/graphene-term/issues/579) : Add fuzz targets for the output parsers
- [#580](https://github.com/marmotz/graphene-term/issues/580) : Run the fuzz targets weekly and email crashes (dépend de #579)
