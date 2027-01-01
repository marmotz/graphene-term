# Graphene Term

## Ticket workflow

While implementing a ticket, write English only: `docs/en/`, `README.md`, `docs/dev/`,
`i18n/en-US.ftl` and `site/` (of the landing and download page content, only `en.yaml`).
Check with
`cargo check` and targeted tests (`cargo test <module>`).
These tests fail until the translations exist, which is expected: do not fix them before
the last step.

- the missing-message tests of the `i18n` module;
- the guide structure test of `help::guide` and the anchor tests of `help`;
- the parity tests of the landing and download page content (`npm test` in `site/`).

Last step of each ticket, before stopping for review, or before the last commit of the
ticket when several tickets are implemented in a row:

1. Run `node scripts/translations.mjs list`, which shows each English section of
   `docs/en/` and `README.md` and each message of `i18n/en-US.ftl` changed since
   `develop`, with its diff and the places to translate (`en-GB` and `fr-CA` when they
   hold the message). Translate them, and `site/src/content/landing/*.yaml` and
   `site/src/content/download/*.yaml`, which the script does not cover.
2. Add the changeset (English only).
3. Run `node scripts/translations.mjs check`, which fails while a language is left
   behind. An English fix without effect on the other languages (a typo) is declared with
   `--skip <unit>`, the unit as `check` names it. Then run the full checks once:
   `cargo fmt`, `cargo clippy --all-targets` and `cargo test`, plus
   `npm test && npm run build` in `site/` when `site/`, `docs/<lang>/` or a heading
   they link to changed.

The rules below describe the state of the ticket after this last step.

## Documentation

Every change that adds, removes or changes a user-visible feature, shortcut, setting or
command-line option MUST update, in the same change:

- `docs/en/`, `docs/fr/`, `docs/es/`, `docs/de/` and `docs/it/`: the page that covers
  it, in the five languages, and the index (`docs/<lang>/README.md`) when a page or a
  topic is added. A new page is also added to the `pages!` list of `src/help/guide.rs`.
- `README.md` and `README.fr.md`: the **Features** list, and the **Comparison** table
  when the feature belongs there (verify the other terminals' support before filling
  their columns, never guess).
- `docs/dev/` (architecture, decisions) when the change affects modules, threads, data
  flow or a technical choice.
- `config.default.toml` and the configuration pages when a configuration key changes.
- `site/src/content/landing/<lang>.yaml`, the content of the landing page of the site, in
  the five languages, when a feature it highlights is added, changed or removed (same
  steps as the translations: English during the ticket, the others in the last step).
- `site/src/content/download/<lang>.yaml`, the content of the download page of the site, in
  the five languages, when a package, a supported system or an installation step changes.

The five languages stay in sync: same content, same structure (a test checks the files,
the heading levels and the number of tables). The Spanish, German and Italian pages are
translated by AI and keep their "not reviewed" note. Before considering a
change done, check that no page still describes the old behaviour (old shortcut, old
default, old option name).

## Settings

Every new configuration key MUST have its control in the settings window
(`src/settings/`), in the same change, with its label and hint and a test (in English
first, translated in the last step of the ticket). A key that has no sensible control needs the user's agreement first.

## Changesets

Every pull request MUST add at least one changeset in `.changeset/`, one per change the
users can notice (format and types in `.changeset/README.md`), created in the last step
of the ticket:

- `node scripts/changeset.mjs add --type <type> --message <text>`, with the type
  `breaking`, `removed`, `feature`, `deprecated`, `change`, `performance`, `security` or
  `fix`. The changeset is a TOML file with an English text only, like the detailed
  changelog: what the users can do or will notice, not how the code changed.
  `--guide <page.md#anchor>` links a page of the user guide. The version summaries, in
  five languages, are written at release time by the `release-notes` skill.
- `node scripts/changeset.mjs add --type none` when the pull request has no effect for the
  users (internal documentation, CI, refactoring).
- Never edit `changelog.toml`, `CHANGELOG.md` or the version by hand: the release command
  does it.

## User interface

Every change to a window, panel or dialog MUST look polished, not just work:

- Give each control a clear place: a switch or checkbox carries its label next to it, and
  a setting that governs others sits above them, apart from the grid.
- Keep explanations short and secondary (weak or small text, close to what they explain),
  never a long paragraph pushed above the controls.
- Align, space and group related items consistently with the rest of the window; reuse
  the existing helpers and styles before adding new ones.
- Check the result as a user would see it (render it, or cover the layout with a test on
  the drawn shapes) before considering the change done.

## Modules

- Every new module joins one of the families listed in
  `docs/dev/architecture/modules.md`, not the root of `src/`; update that page in the same
  change.

## Tests

- Unit tests and test helpers never go inline in a source file: `foo.rs` and
  `foo/mod.rs` declare `#[cfg(test)] mod tests;`, written in `foo/tests.rs`
  (`tests/test_layout.rs` checks it).

## Dead code

- Code waiting for its integration carries `#[expect(dead_code, reason = "...")]` on the
  item itself, never on a whole module: the compiler warns once the attribute is useless.
- `allow(dead_code)` is only for code used in some builds and not in others (platform,
  tests), inside a `cfg_attr` naming the builds where it is unused.

## Ignored errors

- An error is returned, logged (`warn` when an action of the user or of a program fails,
  `debug` for a cleanup or a secondary operation), or ignored on purpose with its reason.
- A result ignored on purpose is a `let _ =` under
  `#[expect(clippy::let_underscore_must_use, reason = "...")]`.
- The lint sees neither `.ok()` nor `drop(result)`: never use them to get around it, and
  log the error an `.ok()` loses, or say in a one-line comment why it does not matter.
