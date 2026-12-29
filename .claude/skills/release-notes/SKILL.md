---
name: release-notes
description: Write the summary of a version in changelog.toml, the short release notes shown first in the changelog, the application and the GitHub release. Use after `node scripts/release.mjs` and before the release commit, or when asked for release notes or the summary of a version.
argument-hint: "[version]"
---

# Release notes

Write the `[[versions.summary]]` points of one version of `changelog.toml`. The version is
the one given as argument, or else the first of the file, the one just released. The format
is described in [.changeset/README.md](../../../.changeset/README.md#summary).

The summary is what users read: the detail stays available under "All changes".

## Steps

1. Read the `[[versions.entries]]` of the version. If it already has a summary, ask before
   replacing it.
2. Add its `[[versions.summary]]` tables, between the `[[versions]]` table and its first
   entry, each with `type`, an optional `guide`, and the texts `en`, `fr`, `es`, `de`,
   `it`:
   - merge by topic: the pieces of one novelty make one point;
   - drop the minor items (details, internal changes, small fixes);
   - aim for a few points per type, the most important first;
   - write what the users can do or will notice, not how the code changed;
   - write the English text first, then the four others, with their diacritics and the
     terms of the interface (`i18n/*.ftl`) and of the guide;
   - only inline Markdown, no HTML;
   - `guide` only when one page of `docs/en/` covers the whole point.
3. `breaking`, `removed` and `security` entries may be merged too, but:
   - each of these types present in the entries has a point of the same type;
   - every action asked from the user stays written;
   - the severity of a flaw is never weakened.
4. Assert nothing that the entries do not say: no generalization, no promise, no example
   of your own.
5. Run `node scripts/changeset.mjs render`, then `node scripts/changeset.mjs notes
   <version>`, which checks the summary.
6. Show the summary to the user for proofreading, and apply the corrections (run `render`
   again after each). Do not commit.
