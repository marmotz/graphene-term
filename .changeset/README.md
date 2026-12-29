# Changesets

Each file of this directory describes one change of the next release. Add it in the pull
request that makes the change; a pull request can add several.

```bash
node scripts/changeset.mjs add
```

The command asks for the type, then for the description in English, French, Spanish,
German and Italian. Pass them to skip the questions:

```bash
node scripts/changeset.mjs add --type fix \
  --message "Keep the selection when the window is resized." \
  --fr "Conserve la sélection quand la fenêtre est redimensionnée." \
  --es "Conserva la selección al cambiar el tamaño de la ventana." \
  --de "Die Auswahl bleibt beim Ändern der Fenstergröße erhalten." \
  --it "Mantiene la selezione quando la finestra viene ridimensionata."
```

`--guide <page.md#anchor>` adds a link to a page of the user guide. It needs Node.js 22 or
later, and nothing to install. The file can also be written by hand, under any name ending
in `.toml`:

```toml
type = "fix"
guide = "selection-and-clipboard.md#selecting-with-the-mouse"   # optional

en = """
Keep the selection when the window is resized.
"""
fr = """
Conserve la sélection quand la fenêtre est redimensionnée.
"""
es = """
Conserva la selección al cambiar el tamaño de la ventana.
"""
de = """
Die Auswahl bleibt beim Ändern der Fenstergröße erhalten.
"""
it = """
Mantiene la selezione quando la finestra viene ridimensionata.
"""
```

The file only uses a subset of TOML: `key = value` lines whose value is a string (`"..."`,
`'...'`, or the multi-line forms `"""` and `'''`) or an integer, and comments. Any other
key than `type`, `guide`, `en`, `fr`, `es`, `de` and `it` is refused. The former
`.changeset/*.md` format is refused too.

## Types

| Type          | For                                                                 | Version |
|---------------|---------------------------------------------------------------------|---------|
| `breaking`    | a change that requires an action from the users                     | minor (major from 1.0) |
| `removed`     | a feature that is taken away                                        | like `breaking` |
| `feature`     | a new capability                                                    | minor   |
| `deprecated`  | a feature that will be removed                                      | patch   |
| `change`      | an existing behaviour that works differently                        | patch   |
| `performance` | an existing behaviour that is faster or lighter                     | patch   |
| `security`    | a vulnerability that is closed                                      | patch   |
| `fix`         | a defect that is corrected                                          | patch   |
| `none`        | no effect for the users: internal documentation, CI, refactoring    | none    |

## Description

Write it for the users of Graphene: what they can do or what they will notice, not how
the code changed. The five texts are required, except with the type `none`, where all are
optional and the English one can give the reason. They are shown as they are in the
changelog and in the application, so only inline Markdown is allowed: paragraphs, lists,
`**bold**`, `` `code` `` and links. Headings, code blocks, quotes, images and HTML are
refused.

`guide` is a page of `docs/en/`, with the anchor of one of its headings if wanted. It
must exist: the application opens it from a "Learn more" link.

## Check

This command fails when the branch adds no changeset, or when a changeset is invalid. It
also takes the files that are not committed yet into account. A branch that changes the
version of `Cargo.toml` prepares a release and needs no changeset.

```bash
node scripts/changeset.mjs check --base origin/develop
```

## Release

This command computes the next version from the types, adds it at the top of
`changelog.toml`, regenerates the Markdown changelogs, updates `Cargo.toml` and
`Cargo.lock`, and deletes the changesets. It does not commit: review the result first.

```bash
node scripts/changeset.mjs release --dry-run    # only show the version and its section
node scripts/changeset.mjs release
```

To publish a release, run `node scripts/release.mjs` instead: it also captures the
screenshots of the site and the README (see [`docs/Release.md`](../docs/Release.md)).

| Strongest type                                      | From 0.5.0 | From 1.5.0 |
|-----------------------------------------------------|------------|------------|
| `breaking` or `removed`                             | 0.6.0      | 2.0.0      |
| `feature`                                           | 0.6.0      | 1.6.0      |
| `deprecated`, `change`, `performance`, `security` or `fix` | 0.5.1 | 1.5.1   |

`--as` sets the version instead: `release --as 1.0.0` is the only way to leave 0.x. Each
entry of `changelog.toml` records the pull request that added its changeset (`pr`), or else
the commit (`commit`).

## Changelog files

`changelog.toml` is the source: one `[[versions]]` table per version, newest first, with
its `[[versions.summary]]` points and its `[[versions.entries]]` (`type`, `pr` or
`commit`, `guide`, and the five texts). The application embeds it. `CHANGELOG.md` (English), `CHANGELOG.fr.md`, `CHANGELOG.es.md`,
`CHANGELOG.de.md` and `CHANGELOG.it.md` are generated from it and never edited by hand.
After a correction of `changelog.toml`, regenerate them:

```bash
node scripts/changeset.mjs render
```

### Summary

A release adds a version without a summary. The summary is then written, before the
release commit, by the `release-notes` skill of Claude Code (see
[`docs/Release.md`](../docs/Release.md#write-the-summary)), or by hand: one
`[[versions.summary]]` table per point, after the `[[versions]]` table of the version, with
`type`, an optional `guide`, and the five texts (no `pr` nor `commit`: a point can merge
several changes).

```toml
[[versions]]
version = "0.6.0"
date = "2027-01-15"

[[versions.summary]]
type = "feature"
guide = "tmux.md"   # optional
en = "..."
fr = "..."
es = "..."
de = "..."
it = "..."
```

Every command that reads `changelog.toml` checks a summary: the five texts follow the rules
of [Description](#description), and a version with `breaking`, `removed` or `security`
entries has a point of each of these types. `render` and `notes` show the summary, then the
detail folded under "All changes"; a version without a summary only shows its detail.

This command prints the text of a version, ready for a GitHub release. It fails when the
version has no summary, or when a `guide` of its summary does not exist:

```bash
node scripts/changeset.mjs notes 0.6.0
```
