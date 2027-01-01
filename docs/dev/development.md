# Development

## Toolchain

The repository pins the toolchain in `rust-toolchain.toml` (`stable`). This is needed
on machines where rustup has no default toolchain. Edition: 2024.

Building needs a C compiler, and on Linux Perl and `make`: the SQLCipher of the block
history is compiled with the OpenSSL it uses (see
[Block history](decisions.md#block-history-sqlcipher-through-rusqlite)). macOS encrypts
with CommonCrypto and needs neither.

Node.js 22 or later is only needed to run `scripts/changeset.mjs` (see
[Changesets](#changesets)), `scripts/translations.mjs` (see [Translations](#translations)),
`scripts/screenshots.mjs` and `scripts/release.mjs`, never to build Graphene. Their tests
are skipped without it.
The [site](#site) needs Node.js 22.23.4 or later.

## Commands

```bash
cargo run                         # debug build
cargo run --release               # optimized build
cargo run -- -e htop              # run a program instead of the shell in the first pane
cargo test                        # unit and integration tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo bench                       # criterion benchmarks (benches/render.rs)
```

CI runs `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked` and a release build on Linux, and the tests and release build on
Apple Silicon and Intel macOS (`.github/workflows/ci.yml`). Pull requests must also add a
[changeset](#changesets), except those of Dependabot.

A pull request only runs the jobs of the areas it changes, as `scripts/ci-scope.sh` tells:

| Changed files | Linux | macOS | Site |
|---|---|---|---|
| `backlog/`, `.changeset/` | no | no | no |
| `site/` | no | no | yes |
| `docs/`, `site/package.json` | yes | no | yes |
| `.github/`, `Cargo.toml`, `packaging/graphene.svg` | yes | yes | yes |
| anything else | yes | yes | no |

A pull request changing several areas runs the jobs of each, and a push to `develop` runs
them all. `ci-ok` fails when one of them fails or is cancelled: it is the only check that
`develop` requires, since a skipped job never reports its own.

GitHub sometimes gives no runner to a job, mostly on macOS, and fails it.
`.github/workflows/rerun-unstarted-jobs.yml` then reruns the failed jobs of the CI run, up
to three times, with `scripts/rerun-unstarted-jobs.sh`. A run holding any other failure,
or a cancellation, is left as it is.

The lints are declared in `Cargo.toml` (`[lints]`), with the exemptions of the tests in
`clippy.toml`: see [Lint policy](decisions.md#lint-policy-in-cargotoml).

`.github/workflows/dependency-audit.yml` runs the [dependency audit](#dependency-audit) on
the same events, and every Monday on `develop` to catch advisories published without any
code change. The job summary shows the whole report, warnings included. When the weekly
run fails, it opens an issue labelled `dependency-audit` with the errors, or comments on
the one already open.

The workflows reference every action by full commit SHA, with the exact version in a
comment (`uses: actions/checkout@<sha> # v7.0.1`): a tag can be moved to another commit.
`tests/workflow_actions.rs` fails on any other form. This command gives the SHA of a
version:

```bash
gh api repos/actions/checkout/commits/v7.0.1 --jq .sha
```

Dependabot (`.github/dependabot.yml`) checks the actions every week and opens one pull
request per action to update, which changes the SHA and the version in the comment.

The application is a library (`src/lib.rs`) plus a thin binary (`src/main.rs`), so the
benchmarks can reach its internals through `graphene::bench`.

Note: `cargo test` and `cargo clippy` do not rebuild `target/debug/graphene`. Run
`cargo build` before launching the binary directly.

A dev build (any build without `GRAPHENE_CHANNEL=stable`) runs beside an installed
release: it has its own runtime folder (`$XDG_RUNTIME_DIR/graphene-dev`), so its own
background process, detached windows and quick terminal. The configuration and the saved
session are shared. Its quick terminal does not start by itself while the one of the
release runs: use `cargo run -- --quick-toggle`.

## Site

The site of the user guide is an [Astro Starlight](https://starlight.astro.build) project in
`site/`, the only npm project of the repository; `cargo build` and `cargo test` do not
depend on it. It is published on `graphene.marmotz.dev` (see [Deployment](#deployment)).

```bash
cd site
npm ci
npm run dev      # writes the pages of the guide, then serves the site
npm test         # tests of the scripts
npm run build    # builds into site/dist, then checks every link and anchor
```

`docs/<lang>/` stays the only source of the guide. `site/scripts/sync-docs.mjs` writes the
pages of Starlight from it, ignored by Git: the title comes from the first `#` heading, the
line of languages is dropped, a link to a page becomes its route, and a link out of the
guide goes to GitHub at the tag of the version of `Cargo.toml`. The sidebar follows the
`##` sections of each `README.md`, which must list every page, the same ones in the five
languages. `npm run dev` does not watch `docs/`: run `npm run sync` after a change.

English is served from the root (`/docs/`), the other languages from `/<lang>/docs/`.

The landing pages (`/` and `/<lang>/`) are the site's own content, in
`site/src/content/landing/<lang>.yaml`, checked against the schema of
`site/src/content.config.ts`: each feature has a capture and links a page of the guide, and
`Showcase.astro` lists them all beside the one shown (an accordion on a narrow screen). The
five files hold the same features in the same order (`npm test`), and the anchors are those
of each language. The captures follow the theme of the page, and a language which has none shows the English one.

Starlight keeps the language and theme selectors of narrow screens in the menu of the
sidebar, which the splash pages (landing, download) do not have:
`site/src/styles/splash.css` shows the two selectors in their header, as icons.

The download pages (`/download/` and `/<lang>/download/`, content in
`site/src/content/download/<lang>.yaml`) list the files of one release, read at build time
from `site/src/data/release.json`, ignored by Git. `npm run release-data` writes it from
the latest release, or `npm run release-data -- vX.Y.Z` from that one, with the
[GitHub CLI](https://cli.github.com) signed in or `GH_TOKEN` set. Without the file, the
page links to the releases page of GitHub. `site/src/download.mjs` recognises the files by
their names, those of `scripts/package.sh` and `scripts/package-macos.sh`, and proposes
those of the visitor's system; without JavaScript every file is listed, in the same order
for everybody.

`site/scripts/check-links.mjs` fails the build on a link to a missing page or anchor, so a
heading renamed in `docs/` must be renamed in the links to it. The CI job `site` runs the
tests and the build, and Dependabot updates the packages every week.

### Deployment

`.github/workflows/pages.yml` publishes the site on GitHub Pages. The `pages` job of
`release.yml` calls it after `publish`, and **Actions → Pages → Run workflow** launches it
by hand (on `main`), for instance after a failure or a hotfix of the site. Both build
the site from `main`, which holds the latest release and its hotfixes, never the features
of `develop`.

To publish a fix of the guide or of the site without a release:

1. Branch from `main`, fix, and merge into `main`. No version bump, no tag: the
   application is not rebuilt.
2. Launch **Actions → Pages → Run workflow**, and choose `main` in **Use workflow from**
   (GitHub proposes `develop`, the default branch, which may not deploy).
3. Merge `main` into `develop`.

Between the merge of `develop` into `main` and the tag of a release, do not launch it: the
guide would describe the version being released.

The `repositories` job finds the latest release and, when its tag has
`scripts/build-repos.sh`, builds the [package repositories](#apt-and-dnf-repositories). The `build`
job checks out `main`, runs `npm ci`, `npm run release-data -- <tag>` then
`npm run build`, and adds the
repositories to the site: a deployment replaces all of it, so they are published together.
A release without files, a package which does not match its checksum or a broken link
stops the workflow, and the site already online stays. The two jobs are apart so that the
repository key never reaches the one which runs the npm packages. The `deploy` job alone
may write to Pages, through the `github-pages` environment.

To set up, once:

1. DNS: a `CNAME` record of `graphene.marmotz.dev` to `marmotz.github.io`.
2. **Settings → Pages**: source **GitHub Actions**, custom domain `graphene.marmotz.dev`,
   then **Enforce HTTPS** once the certificate is issued. No `CNAME` file is needed with
   this source.
3. **Settings → Environments → github-pages**: allow the branch `main` (manual launches)
   and add a tag rule `v*` (releases).

## Configuration

`config.toml` in `$XDG_CONFIG_HOME/graphene/`, else `~/.config/graphene/`. On first
launch, when the file is missing, the embedded `config.default.toml` (every setting
commented out, default values) is written there; a write failure is only logged.

Parsing (`src/config/`) reads the file key by key: a missing key takes its default, an
invalid value or an unknown key is logged with its line and ignored, a TOML syntax error
ignores the whole file. Every key is applied: interface language (`auto` resolves the
locale, see `Language::resolve`), font family and size, window startup mode, size,
padding and background opacity, scrollback, word separators, cursor shape and blinking,
tab bar position, theme, keybindings (`src/input/keybindings.rs`: default table, then the
configured entries; an invalid key or action is reported like any invalid value) and
the update check. The configuration directory is watched (`src/config/watcher.rs`) and a change
is applied without restarting. The settings window (`src/settings/`) writes each change
to `config.toml` (`src/config/edit/`), and the hot reload applies it.
`graphene --prune-config [--yes]` removes the keys the parser does not recognize.

The user documentation lists every key in `docs/en/configuration.md` and
`docs/fr/configuration.md`: update both pages when a key is added, removed or changes
meaning.

The cursor blinks (`src/renderer/cursor_blink.rs`) when its style asks for it (`cursor.blinking`,
or DECSCUSR from the application) and the window has the focus: the phase toggles every
500 ms, `App::about_to_wait` waits until the next toggle, and a key press or a paste
restarts the cycle on a visible phase.

In `config.default.toml`, settings and section headers are commented with `# ` and
documentation lines with `##`: a test uncomments the settings and checks that the result
equals `Config::default()`, so keep the file in sync with the code.

| Variable                       | Default | Effect                                   |
|--------------------------------|---------|------------------------------------------|
| `RUST_LOG`                     | `warn`  | Log level (`env_logger`)                 |
| `GRAPHENE_SHELL_INTEGRATION`   | unset   | `0` starts the shell without integration |

### Themes

Built-in themes are TOML files in [themes/](../../themes/), embedded in the binary
(`theme::BUILT_IN`) and parsed by `src/theme/mod.rs` into a `Palette` (`src/theme/palette.rs`
holds the palette type and the 256-color table). User themes are files in the `themes/`
subfolder of the configuration directory. A missing or invalid color keeps the value of
the base theme `graphene-night`, so a partial theme still works. `theme.light` and
`theme.dark` follow the system appearance (`src/theme/appearance.rs`), with the
`theme::HIGH_CONTRAST_*` themes when it asks for more contrast. To try it, change the
contrast setting of your desktop, which the portal reports as `contrast`. To add a built-in
theme, add its file to `themes/` and an entry to `theme::BUILT_IN`.

### Startup and redraw timing

`RUST_LOG=graphene::perf=debug` (`src/perf.rs`) logs the time of each startup step since
the start of `main`: window created, glyphs ready, shell spawned, GPU instance and
surface created, adapter ready, device ready, renderer ready, window shown, then the
first PTY output and the first frame drawn after it. The GPU steps run on their own
thread, alongside the glyphs and the shell (in sequence on macOS), so their marks
interleave. The window is created hidden and shown once the renderer is ready; a
window opened maximized also holds its first frame until it has its maximized size
(150 ms at most). It then logs the mean and longest time of each
series of 120 redraws (a redraw presented by the GPU surface includes its wait for the
monitor refresh).

```bash
RUST_LOG=graphene::perf=debug cargo run --release
```

## Shortcuts

Keyboard shortcuts and mouse gestures are user documentation: see
[keybindings](../en/keybindings.md). The default table is `keybindings::DEFAULTS`
in `src/input/keybindings.rs`.

## Tests

- **Unit tests** live next to the code, in a file of their own: `foo.rs` and
  `foo/mod.rs` end with `#[cfg(test)] mod tests;`, written in `foo/tests.rs`. Test
  helpers follow the same rule (`foo/testing.rs`). `lib.rs` uses `src/tests.rs`, and
  `main.rs`, which shares its directory, `src/main_tests.rs`. `tests/test_layout.rs`
  refuses a test module written inline. Logic is kept in pure functions (no window, GPU, PTY
  or system access) so it can be tested there; many module doc comments state what the
  module does not touch.
- **Emulator tests** (`frame`, `timeline`, `selection`, `graphics`...) build a
  `Term<VoidListener>` (often through `timeline::testing::Session`) and feed it bytes,
  so they exercise the real emulator without a PTY or GPU.
- **Renderer tests** that need a GPU (headless render read back) are skipped with a
  message when no adapter is available.
- **Integration tests** in `tests/` run the built binary (`version.rs`,
  `config_prune_command.rs`) or the scripts of `scripts/` in a sandbox with stubbed
  external tools (`package_script.rs`, `macos_package_script.rs`,
  `arch_package_script.rs`, `publish_cask_script.rs`, `changeset_script.rs`,
  `translations_script.rs`, `rerun_unstarted_jobs_script.rs`), and check invariants of the release
  and Pages workflows (`release_workflow.rs`), the pinning of the actions in every workflow
  (`workflow_actions.rs`) and the policy of the [dependency audit](#dependency-audit)
  (`dependency_audit.rs`). `test_layout.rs` checks where the unit tests are written.

- **Fuzz targets** (`fuzz/`) run the parsers of what programs write on generated input;
  `cargo test` only replays their seeds. See
  [Fuzzing](../../CONTRIBUTING.md#fuzzing).

Run one module's tests with its path, `cargo test <family>::<module>::` (for example
`cargo test terminal::pty::`), one integration file with `cargo test --test <name>`.

## Dependency audit

`deny.toml` configures [cargo-deny](https://embarkstudios.github.io/cargo-deny/), which
checks the dependencies of the released platforms:

```bash
cargo install cargo-deny --locked    # once
cargo deny check
```

It fails on a security advisory, an unmaintained or yanked crate, a license that is not in
the allowed list, and a crate that does not come from crates.io. Several versions of the
same crate only give a warning.

For an advisory, first look for a fixed version (`cargo update -p <crate>`). Without one,
add it to `advisories.ignore` with a `reason`: why it does not affect Graphene, and what
to wait for before removing the exception. `tests/dependency_audit.rs` rejects an
exception without a reason.

A license accepted for one crate only goes in `licenses.exceptions`, not in the allowed
list, with a comment saying why (`sqlcipher-src`: SQLite is in the public domain).

## Benchmarks

`cargo bench` runs `benches/render.rs` (criterion) on PTY output recorded at 120x32 in
`benches/fixtures/` (btop, `cat` of source files, vim, and the `cat` output scrolled
into the history):

| Group         | Measures                                                             |
|---------------|----------------------------------------------------------------------|
| `parse`       | the fixture bytes fed into a fresh `Term`                            |
| `frame`       | `Frame::capture` + `scene::build`                                    |
| `glyphs_cold` | glyph cache lookup of every drawn cell, cache emptied first (rasterization included) |
| `glyphs_warm` | the same lookups with the cache already filled                       |
| `frame_panes` | the frames of four shown panes when one changed, through the `FrameCache` |
| `gpu_prepare` | upload, draw and submit on a headless device: `idle` (same frame), `changed` (blank frame then the fixture) |
| `search`      | a search over 10 000 lines of history: `typed` (a new query, every grid searched), `output` (the same query, only the live grid searched again) |
| `present`     | a 1920x1080 frame: `direct` (drawn and waited for, the GPU surface), `x11` (read back and packed, the X11 presentation), `x11_async` (the part of `x11` that keeps the event loop busy), `x11_pack/rgba` and `x11_pack/bgra` (packing alone) |

`gpu_prepare` and `present` are skipped with a message when no GPU adapter is
available. Run one group
with `cargo bench -- gpu_prepare`; compare two versions with
`cargo bench -- --save-baseline before`, then `cargo bench -- --baseline before`.
Re-recording the fixtures is described in `benches/fixtures/README.md`.

### Comparing terminals

`scripts/benchmark-terminals.py` (Python 3, standard library only, Linux only) compares
Graphene with other installed terminals: Alacritty, Kitty, WezTerm, Terminator and
GNOME Terminal. It opens real windows, so run it on an idle desktop.
When Graphene is selected, the script first runs `cargo build --release` on the current
checkout and benchmarks that binary (`$CARGO_TARGET_DIR/release/graphene`, default
`target/release/graphene`); a failed build aborts.

```bash
scripts/benchmark-terminals.py run                        # every installed terminal, 5 runs each
scripts/benchmark-terminals.py run --terminals graphene,alacritty --runs 3 --out results.json
scripts/benchmark-terminals.py run --columns 120 --lines 40   # another grid (default 100x30)
scripts/benchmark-terminals.py render results.json        # print the tables again
scripts/benchmark-terminals.py compare old.json new.json  # changes between two results
```

| Metric            | How                                                                         | Unit |
|-------------------|-----------------------------------------------------------------------------|------|
| Throughput        | time of `/bin/cat shakespeare.txt` inside the terminal                      | s    |
| Refresh rate      | DOOM-fire frames (256 colors, half blocks, full window) written for 10 s    | fps  |
| Startup           | wall time of `<terminal> <exec prefix> true`                                | ms   |
| Memory idle       | PSS of the terminal's processes 3 s after start                             | MiB  |
| Memory under load | peak PSS sampled every 100 ms during the throughput run                     | MiB  |

- Each metric is the median of `--runs` runs (default 5). Raw values go to `--out`
  (default `benchmark-results.json`); the Markdown table goes to stdout, Graphene first,
  best value of each column in bold, followed by the machine (CPU, GPU, kernel, session,
  resolution), the terminal versions and the grid.
- Every terminal opens with the same grid, `--columns` x `--lines` (default 100x30), so
  each one draws as many cells whatever its font: each `TERMINALS` entry passes the grid
  with the terminal's own option. Terminator only takes `--geometry` in pixels: the
  script probes two window sizes, deduces the cell size, then corrects the size until
  the grid matches. It is also given a copy of the user's configuration with
  `window_state = normal`, as a maximized window ignores `--geometry`.
- Each payload records the grid it ran in. A grid other than the requested one (a
  tiling window manager, a too small screen) is warned about on stderr, stored in the
  JSON (`grids`) and listed as `Grid mismatch` under the table.
- Startup is the time to open the window, run `true` and close it: it compares terminals,
  but mixes the startup with the exit. Graphene is therefore launched once more per run,
  with `RUST_LOG=graphene::perf=debug` (`src/perf.rs`) and a shell that writes a line and
  stays open 2 s, and the marks are read from its stderr. The followed value is
  `first frame drawn after PTY output`, in milliseconds since the start of `main`,
  stored in the JSON as `runs.startup_first_frame`; every step is in `startup_steps`
  (step name to one value per run, `null` when a run did not log it), and a third table
  lists their medians in order. A run without the followed mark is warned about. This
  launch uses the same release binary as the others and leaves their figures alone.
- Throughput and fps measure how fast a terminal accepts output, not what it draws.
- PSS is read from `/proc/<pid>/smaps_rollup`, summed over the terminal and its
  descendants, the payload excluded.
- Graphene runs the programs in its multiplexing server, detached from the window by a
  double fork: the `--mux` process started from the measured binary after the launch is
  added, with its descendants (payload excluded). The memory figures are that total. A
  second table gives the window and server parts (each a median of its own, so they may
  not add up exactly to the total), stored in the JSON as `memory_idle_window`,
  `memory_idle_server`, `memory_load_window` and `memory_load_server`, next to the totals
  `memory_idle` and `memory_load`. Results written before have no detail, and no second
  table; their memory figures omit the server, so they do not compare with newer ones.
- The script waits for the server to end between two launches. It stops with a message
  when a dev server (`graphene-dev` runtime folder) already listens: close the windows of
  `cargo run` first. An installed Graphene does not get in the way.
- `shakespeare.txt` is downloaded once into `$XDG_CACHE_HOME/graphene-benchmark/` and
  checked against its SHA-256; a mismatch aborts.
- `compare <old.json> <new.json>` prints, for each terminal found in both files, the
  medians of the two results and the change in percent of the old one, startup steps
  included; a value missing on a side is `n/a`. It warns on stderr, without failing, when
  the machine (any field, the kernel included) or the grid differs, when a terminal is in
  one file only, and when only one result counts the multiplexing server in the memory.
  There is no threshold: the reader judges.
- The results followed from release to release are in `docs/dev/benchmarks/<version>.json`,
  Graphene alone (see [Releases](#releases)). `run` creates the folder of `--out`. They are
  measured with an empty configuration and state (see
  [performance.md](performance.md#isolated-configuration-and-state)). The profile of the
  memory and of the startup is there too.
- Missing terminals are skipped and listed on stderr. GNOME Terminal is skipped while
  another `gnome-terminal-server` runs: the script never kills the user's terminals.
- A payload that does not report within 60 s gives `n/a`; only the process the script
  started is killed.
- Each terminal's launch command is in the `TERMINALS` table at the top of the script;
  it is the only place to fix when a terminal changes its options.
- `tests/benchmark_script.rs` covers `render` (on `tests/fixtures/benchmark-results.json`),
  the `fire` and `throughput` payloads, the launch command of every terminal, the
  Terminator configuration copy, the release build that `run` starts, the detection of the
  multiplexing server, the sum of its memory, the reading and recording of the startup
  steps, and `compare`.

## Manual check on X11

The app can be driven with `xdotool` and captured with `import` (ImageMagick):

```bash
cargo build
SHELL=/bin/bash ./target/debug/graphene &
W=$(xdotool search --sync --classname graphene | head -1)
xdotool windowactivate --sync $W
xdotool type "htop"; xdotool key Return
sleep 2; import -window $W shot.png
```

Things worth checking after rendering changes: htop bottom bar (background/text
alignment), wide characters, box drawing, colors, cursor in vim.

## Screenshots

`scripts/screenshots.mjs` captures the images of the site and of the README from the real
window, into `site/src/assets/screenshots/<language>/<scene>-<dark|light>.png`. They are
committed. It needs Linux with an X11 session, `xdotool`, ImageMagick `import` and `montage`, `tmux` and `bwrap`.

```bash
node scripts/screenshots.mjs                    # English only, what a release does
node scripts/screenshots.mjs --languages en,fr  # English and French
node scripts/screenshots.mjs --out /tmp/shots   # writes elsewhere
node scripts/screenshots.mjs --themes-only      # themes.png alone
```

| Choice    | Values                                                          |
|-----------|-----------------------------------------------------------------|
| Languages | `en` by default; `--languages` must hold `en`                   |
| Themes    | `dark` (`graphene-night`), `light` (`graphene-day`)             |
| Scenes    | `overview` (the README), then one per feature of the showcase   |

`site/src/assets/screenshots/themes.png`, shown by the themes block of the landing page,
is one English capture of each built-in theme of `src/theme/mod.rs` with its name: one
instance whose theme is changed in its configuration, without typing with the keyboard.

The language folders of the output are replaced as a whole: a language left out of
`--languages` loses its folder, and the site shows the English image instead. The README
files point to `en/overview-*.png`.

It runs `cargo build --release` with `GRAPHENE_CHANNEL=stable`, so the settings window shows
the version without the stamp of a development build. Then, for each language and theme,
it starts that binary with its own temporary `HOME` and XDG folders and no access to the
session bus: the instance sees neither your configuration, your session nor your
background process. `bwrap` runs it as the user `demo` on the machine `demo`, so no image
shows your user name nor your machine name. Each scene waits for what it shows, and fails
rather than capture something else.
The demo (layout, project, commands) is in the constants at the top of the script. No
scene looks for a translated text: the settings window opens on the theme section, and the
script finds it as the second visible window of the instance, sized like the first by a
`settings-window.json`. The SSH scene uses a fake `ssh` whose "host" is a folder of the sandbox, the
assistant scene a fake model served by the script on the loopback address, and the tmux
scene its own tmux server (`TMUX_TMPDIR`). Each instance and its programs are stopped and
its folders removed, on failure too. The images are written only when every capture
succeeds.

Do not touch the keyboard nor the mouse while it runs: what you type would go into the
captured window, and the script stops when that window loses the focus. A locked screen
makes it fail too. Check the images by eye before committing them;
`tests/screenshots_script.rs` covers the script with a fake `cargo`, `graphene`,
`xdotool` and `import`.

`node scripts/release.mjs` runs this script into a temporary folder before the version
changes (see [Releases](#releases)). So that the settings window shows the version being
released, it sets `GRAPHENE_RELEASE_VERSION=X.Y.Z`, which `build.rs` then embeds instead
of the version of `Cargo.toml`. `tests/release_script.rs` covers it in a temporary
repository, with a fake `screenshots.mjs`: never try it on your checkout, it prepares a
real release.

The preview image of the site, shown when a link to it is shared, holds the `en/overview-dark`
capture. When a new capture changes it, run `npm run og-image` in `site/` and commit
`site/public/og-image.png`.

## Demo video

`scripts/demo-video.mjs` records the demo video, one clip per feature with its title, and
writes `demo.mp4` (with music), `demo-x.mp4` (the same with a short first card, for a post),
`demo-silent.mp4` and `demo.gif` into `target/demo`. It runs the same isolated instance as
the [screenshots](#screenshots), and needs `ffmpeg` (with `x11grab` and `libass`) instead of
ImageMagick.

```bash
node scripts/demo-video.mjs                            # everything, English, dark
node scripts/demo-video.mjs --language fr              # French titles and interface
node scripts/demo-video.mjs --scenes blocks,ssh        # some features only
node scripts/demo-video.mjs --music track.mp3          # your own music, or none
node scripts/demo-video.mjs --music-only --music track.mp3  # new music, no recording
node scripts/demo-video.mjs --no-build                 # reuse the release binary
```

The features, their titles and what each clip types are the `SCENES` list at the top of the
script: change it when a feature changes. The default music is generated by the script, so
it carries nobody's rights; check the license of any track given with `--music`, which is
looped or cut to the video and faded out. `timeline.txt` gives the start of each part. Do not
touch the keyboard nor the mouse while it records; it types nothing when the screen is
locked. `tests/demo_video_script.rs` covers it with fakes; watch the video before
publishing it.

## Manual check of input methods

The input method cannot be driven from the tests: check it by hand after changes to
`src/input/ime.rs`, the composition drawing or the palette, on each platform the change touches.

Platforms: fcitx5 and IBus, each on X11 and on Wayland; the Japanese and Chinese input
sources on macOS. With a Chinese (pinyin) or Japanese engine:

1. At the prompt (shell integration on): the composition is drawn at the cursor,
   underlined, and the text to its right moves over; the candidate window opens under
   the start of the composition; committing types the text, and replaces a selection
   in the command line.
2. In a full-screen program (`vim`, `htop`): the composition is drawn over the screen,
   cut at the right edge; committed text reaches the program.
3. Broadcast to several panes: committed text reaches every pane.
4. Command palette (`Ctrl+Shift+P`): the composition shows after the query without
   filtering; the candidate window sits at the composition; committing filters.
5. History search field: committed text goes into the field.
6. Moving the focus or leaving the window drops the composition; no stale text is left
   at the cursor.
7. Settings window text fields: the input method works there (egui's own support).
8. `[keyboard] ime = false`, then the switch back on in the settings window: the input
   method stops and comes back without a restart. On macOS, check that dead keys no
   longer combine while it is off.

## Translations

`scripts/translations.mjs` tells which English texts a branch changed, and whether the
translations followed (the [reason](decisions.md#translations-a-local-script-no-ai-and-no-stored-state)):

```bash
node scripts/translations.mjs list                          # diffs and places to translate
node scripts/translations.mjs check                         # fails while a language is behind
node scripts/translations.mjs check --base origin/develop   # another base than develop
node scripts/translations.mjs check --skip en-US.ftl:copy   # an English typo, nothing to follow
```

It compares the working tree, uncommitted files included, with the commit the branch
shares with the base: the sections of `docs/en/` (against `fr`, `es`, `de` and `it`) and of
`README.md` (against `README.fr.md`), paired by their rank in the page, and the messages of
`en-US.ftl` (`en-GB` and `fr-CA` only for those they hold). A translation is up to date
when its text differs from the one of the base. The content of the site is not covered:
its tests check it.

## Changesets

A changeset is a TOML file of `.changeset/` that describes one change for the users, with
its text in English. The format and the types are in
[`.changeset/README.md`](../../.changeset/README.md).

```bash
node scripts/changeset.mjs add                            # create one, with questions
node scripts/changeset.mjs check --base origin/develop    # require one on this branch
node scripts/changeset.mjs release                        # next version and its changelog
node scripts/changeset.mjs render                         # regenerate CHANGELOG.md
node scripts/changeset.mjs notes 0.6.0                    # summary and detail of one version
```

`release` adds the changesets to [`changelog.toml`](../../changelog.toml), the source of the
changelog, and regenerates from it `CHANGELOG.md`, in English. The text of the GitHub
release is the section of the version (see [Releases](#releases)).

A version also has a summary, `[[versions.summary]]`, in five languages, written after
`release` (format in [`.changeset/README.md`](../../.changeset/README.md#summary)) by the
`release-notes` skill of Claude Code (`.claude/skills/release-notes/SKILL.md`, versioned
with the repository: `git add -f` a new file of `.claude/`, which a global ignore file may
exclude). `CHANGELOG.md` and `notes` show its English text first, then the detail folded in
a `<details>` block. `notes` fails without it, which makes the release workflow refuse the
version before any build.

## Releases

Pull requests run the test suite and release build on Linux, Apple Silicon macOS and
Intel macOS. To release:

1. Run `node scripts/release.mjs` as [`docs/Release.md`](../Release.md) describes. It
   computes the version from the changesets, captures the [screenshots](#screenshots),
   updates `changelog.toml`, `CHANGELOG.md`, `Cargo.toml` and `Cargo.lock`
   (`changeset.mjs release`) and replaces the images. A failed capture changes no file.
2. Write the summary of the version with the `release-notes` skill and proofread it.
3. Measure the version, on Linux and on the same machine as the previous one, idle and
   unlocked, with the
   [empty configuration and state](performance.md#isolated-configuration-and-state), then
   read the changes (see [Comparing terminals](#comparing-terminals)):
   ```bash
   scripts/benchmark-terminals.py run --terminals graphene --out docs/dev/benchmarks/X.Y.Z.json
   scripts/benchmark-terminals.py compare docs/dev/benchmarks/<previous>.json docs/dev/benchmarks/X.Y.Z.json
   ```
   The results file is committed with the version. `release.mjs` does not do it: it opens
   windows and takes several minutes. The other terminals are compared now and then, not at
   each release.
4. Review the diff, reword `changelog.toml` if needed (then run
   `node scripts/changeset.mjs render`), and commit it as `Bump to vX.Y.Z`.
5. Merge `develop` into `main`, then create and push a `vX.Y.Z` tag on that commit.
6. Launch **Actions → Release → Run workflow** with the tag selected.

The workflow rejects branch refs, tags not on `main`, tags that do not match the
`Cargo.toml` version, and versions without a section in `changelog.toml`. It builds from the
tagged commit in the stable channel, then creates the GitHub release using that same tag.

The version is computed at build time by `build.rs`: `<crate version>-dev.<UTC
YYYYMMDDHHMMSS>` by default, `<crate version>` when built with `GRAPHENE_CHANNEL=stable`.
All release builds use the stable channel, so the app version matches the tag.

The release description is the English summary of the version in `changelog.toml`, followed by
its folded detail, printed by `node scripts/changeset.mjs notes X.Y.Z`.

Once the release is published, the `aur` job publishes the AUR package of that version
(see [AUR](#aur)), the `cask` job the [Homebrew cask](#homebrew-cask), and the `pages` job
the [site](#deployment).

Assets:

- Linux, for each `<arch>` (`x86_64` and `aarch64`; `<deb arch>` is `amd64` or `arm64`):
  - `graphene-<tag>-<arch>-linux-gnu.tar.gz`: binary, desktop entry, icon, licenses
  - `graphene-term_<version>_<deb arch>.deb`
  - `graphene-term-<version>-1.<arch>.rpm`, [signed](#package-signing)
  - `graphene-<tag>-<arch>.AppImage`
- macOS:
  - `graphene-<tag>-aarch64-apple-darwin.tar.gz` and `.dmg` for Apple Silicon
  - `graphene-<tag>-x86_64-apple-darwin.tar.gz` and `.dmg` for Intel
  - DMGs contain an ad-hoc signed, unnotarized `Graphene.app`
- `SHA256SUMS`

The `linux` job builds, tests and packages each architecture natively (`ubuntu-24.04` and
`ubuntu-24.04-arm`, same glibc), with no cross-compilation.

Before creating the release, the `publish` job attests the provenance of all these files,
`SHA256SUMS` included, with `actions/attest`: a failed attestation publishes nothing.
Users check a file with `gh attestation verify` (see
[Check a download](../en/installation.md#check-a-download)).

The macOS package is built by `scripts/package-macos.sh`; it needs the macOS tools
`sips`, `iconutil`, `codesign` and `hdiutil`. To package a local Apple Silicon build:

```bash
# Add the variables of the published binaries: performance.md#release-profile
cargo build --release --locked
scripts/package-macos.sh aarch64-apple-darwin
```

For Intel, run the same commands on an Intel Mac with `x86_64-apple-darwin`.

The AppImage icon `packaging/graphene.png` is rendered from `graphene.svg`; regenerate it
after changing the SVG with `rsvg-convert -w 256 -h 256 packaging/graphene.svg -o packaging/graphene.png`.

Packaging lives in `scripts/package.sh` (output in `dist/`) and `packaging/`. To run it
locally: `cargo install --locked cargo-deb cargo-generate-rpm`, put `appimagetool` on
`PATH` (or set `APPIMAGETOOL`), then:

```bash
# Add the variables of the published binaries: performance.md#release-profile
cargo build --release --locked
scripts/package.sh
```

The packages are those of the machine's architecture.

### Package signing

The `.rpm` files and the package repositories are signed with a GPG key dedicated to them
("Graphene Term Repository", RSA 4096, signing only, no passphrase, no expiry), of
fingerprint `B03997CFA60CFD6FB9B9FA6654D4C86148A93A13`:

- the private key is the secret `REPO_GPG_PRIVATE_KEY` of the repository;
- the public key is [`packaging/repo/graphene-term.asc`](../../packaging/repo/graphene-term.asc),
  which holds this one key.

The `publish` job signs them with `rpmsign` (`scripts/sign-rpms.sh`) before `SHA256SUMS`,
so that the checksums and the attestations are those of the signed files. The key never
reaches the jobs that build and test, hence no `cargo generate-rpm --signing-key`. The
script imports it in a temporary GPG folder, removed on exit, and fails, publishing
nothing, when the secret does not match the public key or a package has no valid
signature. `tests/sign_rpms_script.rs` covers it with a throwaway key and stubs of
`rpmsign` and `rpmkeys`. `scripts/repo-key.sh` imports the key for this script and for
`scripts/build-repos.sh`.

**Backup.** GitHub never gives a secret back: keep a copy of the private key outside
GitHub and the development machine (password manager or offline medium), exported with
`gpg --armor --export-secret-keys <fingerprint>`, and the revocation certificate that
`gpg` wrote in `~/.gnupg/openpgp-revocs.d/`.

**Rotation** (lost or leaked key):

1. `gpg --quick-generate-key 'Graphene Term Repository' rsa4096 sign never`, with an empty
   passphrase.
2. `gpg --armor --export-secret-keys <fingerprint> | gh secret set REPO_GPG_PRIVATE_KEY`.
3. `gpg --armor --export <fingerprint> > packaging/repo/graphene-term.asc`, and update the
   fingerprint here and in `docs/<lang>/installation.md`.
4. Publish a release, and tell the users to import the new key. The packages of the older
   releases keep the signature of the former key.

### apt and dnf repositories

`scripts/build-repos.sh` writes `dist/pages/`, published at the root of the site:

| File                  | Content                                                        |
|-----------------------|----------------------------------------------------------------|
| `graphene-term.asc`   | public key of the repository                                   |
| `apt/mirrors.txt`     | the site for the indexes, the GitHub releases for the packages |
| `apt/Packages`        | the `.deb` of the last 5 releases, amd64 and arm64             |
| `apt/Release`         | checksums of `Packages`, written by `apt-ftparchive`           |
| `apt/InRelease`, `apt/Release.gpg` | signatures of `Release`                           |
| `rpm/graphene-term.repo` | the file users add to `/etc/yum.repos.d/`                   |
| `rpm/repodata/`       | the signed `.rpm` of the last 5 releases, written by `createrepo_c` |
| `rpm/repodata/repomd.xml.asc` | signature of `repomd.xml`                           |

Only the indexes are on Pages. The packages stay on the releases: apt reads `mirrors.txt`
(`mirror+https`, apt 1.6 or later) and takes each `Filename: <tag>/<file>` from the
`type:deb` mirror, in a flat repository (`./` source). dnf reads the address of the
releases as the `xml:base` of each package (`createrepo_c --baseurl`), with
`<tag>/<file>` as its location.

The script downloads each package and checks it against the `SHA256SUMS` of its release,
and leaves out a release without `SHA256SUMS` or package. A `.rpm` not signed with the
repository key (unsigned, up to v0.9.0, or signed with a former key after a rotation) is
left out of the dnf repository, since `gpgcheck=1` would refuse it. The script fails when
no `.deb` or no signed `.rpm` remains. It needs `gh`, `apt-ftparchive` (package
`apt-utils`), `createrepo_c` (package `createrepo-c`), `rpmkeys` (package `rpm`), `gpg`
and the secret:

```bash
REPO_GPG_PRIVATE_KEY="$(cat <test key>)" GRAPHENE_REPO_PUBLIC_KEY=<test public key> \
  scripts/build-repos.sh
```

`tests/build_repos_script.rs` runs it with a throwaway key and stubs; one test uses the
real `apt-ftparchive` and another the real `createrepo_c` (with `rpmbuild`), each skipped
where its tools are not installed.

openSUSE has no repository: zypper ignores `xml:base`, and the `mirrorlist=` workaround
has not been verified. Its users download the `.rpm` from the releases.

### Homebrew cask

The cask `graphene-term` lives in `Casks/graphene-term.rb` of the tap
[`marmotz/homebrew-tap`](https://github.com/marmotz/homebrew-tap). It installs
`Graphene.app` from the `.dmg` of the processor (`on_arm`, `on_intel`), links the
`graphene` command, and tells in its caveats how to allow the unnotarized app.

`scripts/publish-cask.sh <tag>` renders it from `packaging/homebrew/graphene-term.rb.in`,
with the sums of the two `.dmg` read in the `SHA256SUMS` of the published release, clones
the tap, then:

| In the tap                        | Result                        |
|-----------------------------------|-------------------------------|
| No cask                           | publishes                     |
| Same cask                         | succeeds, nothing to push     |
| Same or older version, other cask | publishes                     |
| Newer version                     | fails: the tap never goes back |

Only `vX.Y.Z` tags are accepted. The `cask` job of `release.yml` runs it after `publish`,
with the write deploy key of the tap (secret `HOMEBREW_TAP_SSH_KEY`) and GitHub's SSH host
key, versioned in `packaging/homebrew/known_hosts` (Ed25519,
`SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU`, as
[GitHub publishes it](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/githubs-ssh-key-fingerprints)).
To publish it again after a failure, re-run the failed job. `GIT_SSH_COMMAND` carries the
SSH options; `GRAPHENE_TAP_URL` and `GRAPHENE_DOWNLOAD_URL` replace the tap and the
releases, which the tests use with local ones.

### AUR

The AUR package `graphene-term-bin` installs the binary of a published release. Its files
are rendered by `scripts/build-arch-package.sh` alone, from `packaging/aur/PKGBUILD.in`
and the `SHA256SUMS` of the published release. It packages the Linux tarballs
`graphene-<tag>-x86_64-linux-gnu.tar.gz` and
`graphene-<tag>-aarch64-linux-gnu.tar.gz`, each with its own `source_<arch>` and
`sha256sums_<arch>`. A release without an aarch64 tarball (up to v0.9.0) gives an x86_64
only package. Releases up to v0.5.1 named their tarball after the Rust target
(`graphene-<tag>-x86_64-unknown-linux-gnu.tar.gz`). `makepkg` builds the package of the
machine's architecture. Along with the package, it writes the files to publish on the
AUR in `dist/arch/aur/`: `PKGBUILD`, `.SRCINFO` (from
`makepkg --printsrcinfo`) and `LICENSE` (0BSD, for the packaging files only; Graphene
stays under `MIT OR Apache-2.0`). It passes `--nodeps` to `makepkg`: nothing is compiled,
so the libraries the package depends on need not be installed to build it.

The second argument is the package revision (`pkgrel`, an integer >= 1, default `1`).
Raise it to fix the packaging without a new Graphene version: `0.5.1-2` replaces
`0.5.1-1`. A new Graphene version starts again at revision `1`.

To build that package locally from a published release (needs `curl`, `jq`, `makepkg`),
pass a tag, or nothing for the most recent release (pre-releases included), then
optionally a revision:

```bash
scripts/build-arch-package.sh v0.1.0-dev.20261113205256
sudo pacman -U dist/arch/graphene-term-bin-*.pkg.tar.zst
```

With `--source`, the script packages the working tree instead, uncommitted changes
included (needs `cargo` and `makepkg`): it runs `cargo build --release --locked`, makes
the same tarball as a release, and takes the version from `graphene --version`, so a dev
build gives `<version>.r<timestamp>`. The package is for the machine's architecture
(x86_64 or aarch64) only. A revision can follow. It writes no `aur/` files.

```bash
scripts/build-arch-package.sh --source
```

`scripts/publish-aur.sh <directory>` publishes those files on the AUR
(`ssh://aur@aur.archlinux.org/graphene-term-bin.git`). It clones the AUR repository,
compares the version-revision (`pkgver-pkgrel`) of the two `.SRCINFO` files with
`sort -V`, then:

| On the AUR                                | Result                                         |
|-------------------------------------------|------------------------------------------------|
| Empty repository                          | publishes (the first push creates the package) |
| Same files                                | succeeds, nothing to push                      |
| Older version                             | publishes                                      |
| Same version-revision, other files        | fails: raise the revision                      |
| Newer version                             | fails: the AUR never goes back                 |

Only `X.Y.Z-N` versions are accepted: development versions never reach the AUR. The
AUR repository ends up holding exactly the files of the directory. The commit,
`Update to X.Y.Z-N`, has `Marmotz <contact@marmotz.dev>` as author, like the PKGBUILD
maintainer, and is pushed to `master`, the only branch the AUR accepts. The SSH key and
host checking come from `GIT_SSH_COMMAND`; `GRAPHENE_AUR_URL` replaces the repository
URL, which the tests use with a local bare repository.

The AUR's SSH host key is versioned in `packaging/aur/known_hosts` (Ed25519,
`SHA256:RFzBCUItH9LZS0cKB5UE6ceAYhBD5C8GeOBip8Z11+4`), to be used with
`StrictHostKeyChecking=yes`. If the AUR changes its key, publishing fails: compare the
new key with the fingerprints shown on <https://aur.archlinux.org/>, then replace the
file:

```bash
ssh-keyscan -t ed25519 aur.archlinux.org | grep -v '^#' > packaging/aur/known_hosts
ssh-keygen -lf packaging/aur/known_hosts
```

#### Publishing workflow

`.github/workflows/aur.yml` publishes the package from a published GitHub release, the
same way whether `release.yml` calls it (job `aur`, after `publish`) or it is launched by
hand. It is called from `release.yml` because a release created with `GITHUB_TOKEN`
triggers no other workflow. Two jobs:

1. `package`, without any secret, in the `archlinux:base-devel` container (not pinned:
   the package is checked against the Arch Linux of the day). Only the x86_64 package is
   built and run: there is no official Arch Linux image for aarch64. It rejects tags other than
   `vX.Y.Z`, runs `scripts/build-arch-package.sh <tag> <revision>` as a `builder` user
   (`makepkg` refuses root), installs the package with `pacman -U` (which also installs
   its dependencies and fails if one does not exist), and checks that
   `graphene --version` prints `graphene X.Y.Z`. It uploads `dist/arch/aur/` as the
   `aur-files` artifact (hidden files included, for `.SRCINFO`; kept 30 days).
2. `push`, the only job that sees the `AUR_SSH_PRIVATE_KEY` secret, fails with an explicit
   message when the secret is missing, then runs `scripts/publish-aur.sh` on the artifact
   with the key and `packaging/aur/known_hosts` in `GIT_SSH_COMMAND`. Runs never overlap
   (`concurrency: aur`).

A failure there leaves the GitHub release online and the Release workflow failed.
**Re-run failed jobs** runs the AUR part again without rebuilding nor re-releasing; it uses
the files of the original commit.

To publish a release that is already out (to create the package, test the key, or catch
up after a failure, including with fixed packaging files from `develop`), launch
**Actions → AUR → Run workflow** on `develop` with its tag (`v0.5.1`) and a revision.
The revision stays `1` unless the packaging changes without a new Graphene version: then
`2`, `3`, and so on. An automatic publication always uses revision `1`.

To set up the key, once:

1. Create a dedicated key: `ssh-keygen -t ed25519 -N '' -C graphene-aur -f aur-key`.
2. Add `aur-key.pub` to the SSH public keys of the AUR account
   (<https://aur.archlinux.org/>, **My Account**).
3. Store the content of `aur-key` in the `AUR_SSH_PRIVATE_KEY` repository secret
   (**Settings → Secrets and variables → Actions**), then delete the local copy.
