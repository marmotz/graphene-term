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
