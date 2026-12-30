# How to release

## Prerequisites

`scripts/release.mjs` needs a clean working tree, and to capture the screenshots of the
site and the README (`scripts/screenshots.mjs`):

- Linux with an X11 session;
- `xdotool`, ImageMagick (`import`), `tmux` and `bwrap` (bubblewrap).

## Prepare code

```
git switch develop && git pull
git switch main && git pull
git merge develop
./scripts/release.mjs
# write the summary of the version and measure it (see below), then:
git add -A && git commit -m "Bump to vx.x.x"
git tag vx.x.x
git push && git push --tags
git switch develop
git merge main
git push
```

`release.mjs` stops before the commit, then prints the remaining commands with the version.
It does, in this order:

1. checks that the working tree is clean, and that the changesets give a release;
2. captures the screenshots into a temporary folder, with the new version in the settings
   tab. Do not touch the keyboard nor the mouse meanwhile;
3. turns the changesets into the version and its changelog (`changeset.mjs release`);
4. replaces the images of `site/src/assets/screenshots/`.

A failed check or capture changes no file. Check the changelog and the images by eye before
committing.

## Write the summary

The version added by `release.mjs` has no summary yet. In Claude Code, run the
`release-notes` skill of the repository before the commit:

```
/release-notes x.x.x
```

It writes the `[[versions.summary]]` points of the version in `changelog.toml`, in the five
languages (format in [`.changeset/README.md`](../.changeset/README.md#summary)),
regenerates `CHANGELOG.md` and shows the summary to proofread. The release workflow
refuses a version without summary.

| Option              | Effect                                                             |
|---------------------|--------------------------------------------------------------------|
| `--as <X.Y.Z>`      | releases this version instead of the one the changesets give       |
| `--dry-run`         | only shows the version and its section of the changelog            |
| `--no-screenshots`  | keeps the current images, on a machine without an X11 session      |
| `--languages en,fr` | captures these languages instead of English alone, see below       |

Only the English images are captured by default, and the site shows them in every language.
A language left out of `--languages` loses its images.

## Measure the version

On Linux, on the same machine as the previous release, unlocked and idle, with the dev
builds of Graphene closed, before the commit and the tag, with the
[empty configuration and state](dev/performance.md#isolated-configuration-and-state) of the
previous results:

```
scripts/benchmark-terminals.py run --terminals graphene --out docs/dev/benchmarks/x.x.x.json
scripts/benchmark-terminals.py compare docs/dev/benchmarks/<previous>.json docs/dev/benchmarks/x.x.x.json
```

`run` opens windows for several minutes: do not touch the keyboard nor the mouse
meanwhile. `compare` shows the changes in percent and warns when the machine differs;
nothing blocks the release, read the figures. The first release measured has nothing to
compare with. The results file goes into the version commit. Details in
[Comparing terminals](dev/development.md#comparing-terminals).

## Launch the release

https://github.com/marmotz/graphene-term/actions/workflows/release.yml

It also publishes the site, https://graphene.marmotz.dev (see
[Deployment](dev/development.md#deployment)). To publish it again after a failure:
https://github.com/marmotz/graphene-term/actions/workflows/pages.yml