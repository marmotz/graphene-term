# Changesets

Each file of this directory describes one change of the next release. Add it in the pull
request that makes the change; a pull request can add several.

```bash
node scripts/changeset.mjs add
```

The command asks for the type and the description. Pass them to skip the questions:

```bash
node scripts/changeset.mjs add --type fix --message "Keep the selection when the window is resized."
```

It needs Node.js 22 or later, and nothing to install. The file can also be written by
hand, under any name ending in `.md`:

```markdown
---
type: fix
---

Keep the selection when the window is resized.
```

## Types

| Type       | For                                                                         |
|------------|-----------------------------------------------------------------------------|
| `breaking` | a change that requires an action from the users                             |
| `feature`  | a new capability                                                            |
| `change`   | an existing behaviour that works differently, or faster                     |
| `fix`      | a defect that is corrected                                                  |
| `none`     | no effect for the users: internal documentation, CI, refactoring            |

## Description

Write it in English, for the users of Graphene: what they can do or what they will notice,
not how the code changed. Markdown is allowed, except headings. With the type `none` it is
optional, and can give the reason.

## Check

This command fails when the branch adds no changeset, or when a changeset is invalid. It
also takes the files that are not committed yet into account. A branch that changes the
version of `Cargo.toml` prepares a release and needs no changeset.

```bash
node scripts/changeset.mjs check --base origin/develop
```

## Release

This command, run on `develop`, computes the next version from the types, adds its section
to `CHANGELOG.md`, updates `Cargo.toml` and `Cargo.lock`, and deletes the changesets. It
does not commit: review the result first.

```bash
node scripts/changeset.mjs release --dry-run    # only show the version and its section
node scripts/changeset.mjs release
```

| Strongest type    | From 0.5.0 | From 1.5.0 |
|-------------------|------------|------------|
| `breaking`        | 0.6.0      | 2.0.0      |
| `feature`         | 0.6.0      | 1.6.0      |
| `change` or `fix` | 0.5.1      | 1.5.1      |

`--as` sets the version instead: `release --as 1.0.0` is the only way to leave 0.x. Each
entry links to the pull request that added its changeset, or else to the commit.

This command prints the section of a version, ready for the text of a GitHub release:

```bash
node scripts/changeset.mjs notes 0.6.0
```
