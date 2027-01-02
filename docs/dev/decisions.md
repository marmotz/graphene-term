# Technical decisions

Each entry states a technical choice and the reasons behind it. How the code works is in
[architecture.md](architecture.md).

## Contents

- [Stack](#stack)
  - [Rust + wgpu, native](#rust--wgpu-native)
  - [`alacritty_terminal` for emulation](#alacritty_terminal-for-emulation)
  - [Own PTY loop](#own-pty-loop)
  - [Environment for the shell](#environment-for-the-shell)
  - [Remote panes: one connection per window, parsed in the window](#remote-panes-one-connection-per-window-parsed-in-the-window)
  - [tmux control mode: decoded in the window, tmux 3.2 at least](#tmux-control-mode-decoded-in-the-window-tmux-32-at-least)
  - [Detached windows: replayed, offsets at string terminators](#detached-windows-replayed-offsets-at-string-terminators)
  - [Runtime folder: checked and closed through its descriptor](#runtime-folder-checked-and-closed-through-its-descriptor)
  - [Remote control: routed through the server](#remote-control-routed-through-the-server)
  - [Ids shown to the user: UUID v7](#ids-shown-to-the-user-uuid-v7)
  - [Lint policy in `Cargo.toml`](#lint-policy-in-cargotoml)
  - [Release profile: whole program, function names kept](#release-profile-whole-program-function-names-kept)
  - [Explicit imports](#explicit-imports)
- [Images](#images)
  - [Image splitter before the block signal scanner](#image-splitter-before-the-block-signal-scanner)
  - [Images anchored by placeholder cells](#images-anchored-by-placeholder-cells)
  - [Kitty animations: frames stored whole, played on the UI thread](#kitty-animations-frames-stored-whole-played-on-the-ui-thread)
  - [Kitty graphics: unnamed placements and replies](#kitty-graphics-unnamed-placements-and-replies)
  - [Kitty graphics: one error for every unusable source](#kitty-graphics-one-error-for-every-unusable-source)
  - [Sixel: square pixels, images padded to whole cells](#sixel-square-pixels-images-padded-to-whole-cells)
- [Command blocks](#command-blocks)
  - [One terminal per block: live grid and frozen blocks](#one-terminal-per-block-live-grid-and-frozen-blocks)
  - [Card space always reserved](#card-space-always-reserved)
  - [Cards replace the gutter marks](#cards-replace-the-gutter-marks)
  - [Chevron inside the card](#chevron-inside-the-card)
  - [Gaps between cards keep the PTY size](#gaps-between-cards-keep-the-pty-size)
  - [Bookmarked blocks have a scrollback cap of their own](#bookmarked-blocks-have-a-scrollback-cap-of-their-own)
  - [Scroll positions owned by Graphene](#scroll-positions-owned-by-graphene)
  - [Block history: SQLCipher through `rusqlite`](#block-history-sqlcipher-through-rusqlite)
  - [Block history: written by a thread of the window, from the timeline](#block-history-written-by-a-thread-of-the-window-from-the-timeline)
  - [Block history: private panes are filtered by the timeline, from output offsets](#block-history-private-panes-are-filtered-by-the-timeline-from-output-offsets)
  - [Block history: the window reads on a thread of its own](#block-history-the-window-reads-on-a-thread-of-its-own)
- [Rendering](#rendering)
  - [Own glyph pipeline on `cosmic-text` (glyphon dropped)](#own-glyph-pipeline-on-cosmic-text-glyphon-dropped)
  - [Exact cell width, glyphs anchored per cell](#exact-cell-width-glyphs-anchored-per-cell)
  - [Box drawing and Powerline drawn without the font](#box-drawing-and-powerline-drawn-without-the-font)
  - [Block cursor baked into cells](#block-cursor-baked-into-cells)
  - [Inactive panes dimmed in the frame](#inactive-panes-dimmed-in-the-frame)
  - [Interface font separate from the terminal font](#interface-font-separate-from-the-terminal-font)
- [Input, selection and clipboard](#input-selection-and-clipboard)
  - [Hint mode: a frozen screen](#hint-mode-a-frozen-screen)
  - [Selection and copy](#selection-and-copy)
  - [Copy with an image: own clipboard offers next to `arboard`](#copy-with-an-image-own-clipboard-offers-next-to-arboard)
  - [IME composition drawn in the frame](#ime-composition-drawn-in-the-frame)
  - [Input editor: shell bindings for private sequences](#input-editor-shell-bindings-for-private-sequences)
  - [Input editor: rich mode at the prompt](#input-editor-rich-mode-at-the-prompt)
  - [Links: a simple click opens, `xdg-open`, local files only](#links-a-simple-click-opens-xdg-open-local-files-only)
  - [Dropped files under Wayland: our own data device](#dropped-files-under-wayland-our-own-data-device)
  - [Quick terminal under Wayland: XWayland](#quick-terminal-under-wayland-xwayland)
  - [Global hotkey under Wayland: the XDG portal](#global-hotkey-under-wayland-the-xdg-portal)
- [Interface](#interface)
  - [Tabs and splits: binary split tree](#tabs-and-splits-binary-split-tree)
  - [Window identifier: the name of the desktop entry](#window-identifier-the-name-of-the-desktop-entry)
  - [Current directory and foreground program from `/proc`](#current-directory-and-foreground-program-from-proc)
  - [Translations in Fluent files](#translations-in-fluent-files)
  - [Numbers and dates of the language: ICU4X](#numbers-and-dates-of-the-language-icu4x)
  - [Command palette: `nucleo-matcher` and a recent actions file](#command-palette-nucleo-matcher-and-a-recent-actions-file)
  - [Notifications: a burst then a rate, limited on the UI thread](#notifications-a-burst-then-a-rate-limited-on-the-ui-thread)
  - [One egui layer per window](#one-egui-layer-per-window)
  - [Settings window in a process of its own](#settings-window-in-a-process-of-its-own)
  - [egui for the whole interface, except the terminal grid](#egui-for-the-whole-interface-except-the-terminal-grid)
  - [Help panel: a Markdown view of our own on `pulldown-cmark`](#help-panel-a-markdown-view-of-our-own-on-pulldown-cmark)
  - [Help panel: a light and a dark palette of its own](#help-panel-a-light-and-a-dark-palette-of-its-own)
  - [Version log: icons drawn from egui shapes, entries drawn by the guide's engine](#version-log-icons-drawn-from-egui-shapes-entries-drawn-by-the-guides-engine)
  - [Settings icons: a subset of Phosphor, embedded](#settings-icons-a-subset-of-phosphor-embedded)
- [Configuration](#configuration)
  - [Configuration parsed key by key](#configuration-parsed-key-by-key)
  - [Light/dark appearance from the XDG desktop portal](#lightdark-appearance-from-the-xdg-desktop-portal)
  - [Triggers in their own file](#triggers-in-their-own-file)
  - [Highlights computed at drawing](#highlights-computed-at-drawing)
- [Project tooling](#project-tooling)
  - [Changesets: own Node.js script](#changesets-own-nodejs-script)
  - [Changelog: TOML source, generated Markdown, TOML changesets](#changelog-toml-source-generated-markdown-toml-changesets)
  - [Translations: a local script, no AI and no stored state](#translations-a-local-script-no-ai-and-no-stored-state)
  - [Dependency audit: `cargo-deny`](#dependency-audit-cargo-deny)

## Stack

### Rust + wgpu, native

Chosen over Tauri/Electron + xterm.js and GTK4/VTE: lowest latency and memory, full
control over the look. Cost: UI elements (tabs, palette, blocks) must be drawn by hand.

The window renderer creates its wgpu instance with the Vulkan backend alone first, then
tries GL on Linux (every other backend elsewhere) (`BACKEND_ATTEMPTS`): probing every
backend at once cost ~100 ms at startup. The first backend whose surface can be
transparent wins; when none can, the first working opaque one is kept, and on X11
`renderer/x11_presenter.rs` presents the frames through an ARGB window instead.

### `alacritty_terminal` for emulation

A correct VT emulator is a large amount of work (escape sequences, alternate screen,
scroll regions, wide chars, reflow on resize). `alacritty_terminal` provides it, plus
the PTY, and is battle-tested. We only depend on its public API (`Term`, `tty`, `vte`).
Graphene-specific features (blocks, input editor, images)
are layered on top.

### Own PTY loop

alacritty's `event_loop::EventLoop` parses whole read buffers, sometimes several reads
at once, inside its own thread: the cursor position at a given byte of the stream is
unknown. Command blocks need it (a block signal must be applied where the shell emitted
it, and `vte` 0.15 drops unknown OSC without a callback). Graphene therefore runs its
own PTY thread (`src/terminal/pty.rs`), a close copy of alacritty's loop on `polling`, whose
parse step `pty::feed` can be split around signals. alacritty's `tty` module still spawns the
shell and owns the PTY file descriptors. Poller keys `0` (read/write) and `1` (child
event) mirror alacritty's unix `tty`, where they are `pub(crate)`.

### Environment for the shell

`TERM=xterm-256color`, `COLORTERM=truecolor`, `TERM_PROGRAM=graphene`,
`TERM_PROGRAM_VERSION` (`crate::VERSION`, the version of the binary, which tells the
pre-releases apart, unlike `CARGO_PKG_VERSION`). They replace the values inherited from
a parent terminal. The name stays `graphene` in debug builds, unlike the window
identifier. Programs that do not get these variables (remote ones) can ask with
XTVERSION (`CSI > q`), answered `DCS > | graphene(<VERSION>) ST`: see
[modifyOtherKeys caught by the block signals scanner](#modifyotherkeys-caught-by-the-block-signals-scanner),
which finds that query too. We do not call `alacritty_terminal::tty::setup_env`, which would select the
`alacritty` terminfo.

A pane of the multiplexing server gets the whole environment of its window (the server
was started by another window, whose variables may differ), less
`XDG_ACTIVATION_TOKEN` and `DESKTOP_STARTUP_ID`, with `USER` and `HOME` filled from the
password database when missing, as alacritty does for a local PTY. Without `-e`, the
window names the shell itself (`$SHELL`, else the password database, else `/bin/sh`),
through `/usr/bin/login -flp` on macOS like alacritty, since the server has no default.

### Remote panes: one connection per window, parsed in the window

Each window opens its own connection to the server, and all its panes share it: the
server attaches one client to one window, and a window that crashes detaches all its
panes at once when its socket closes. A reader thread per connection parses the output
of every pane with the same `pty::OutputReader` as the local PTY thread, so the parse
stays in the window (the server only relays bytes, see the design in
`backlog/features/multiplexing/technical.md`). The answers that a window waits for
(`Spawned`, `Foreground`, `Cwd`) are matched by their request number; a pane is
registered by the reader thread as soon as its `Spawned` arrives, before any of its
output. The current folder used by titles is read in the background and cached for
250 ms, since titles are computed on every frame and a round trip from the UI thread
could wait for a reader thread busy parsing; new panes and close requests ask the
server and wait for its answer (500 ms at most).

### tmux control mode: decoded in the window, tmux 3.2 at least

The protocol of `tmux -CC` is decoded by the reader of the control pane, in the window: the
multiplexing server only relays bytes, as for every pane. Decoding it there would need a
terminal and a journal per tmux pane in the server, and another handover format, for nothing:
tmux gives its state back at any time.

tmux 3.2 is required: `refresh-client` gained there the flow control (`-f pause-after`) and the
subscriptions to formats (`-B`). An older one is left at once, and an error toast says why: the
control pane goes back to its shell, a message shown in its card would vanish with it.

The protocol is read once the terminal of the control pane is released, not while it is
parsed: the output of the tmux panes goes to terminals of their own, and no thread ever holds
two of them.

tmux is the only one to decide of the windows, layouts and sizes: a tmux tab keeps the
rectangles it gave, in cells, instead of the ratios of a split tree. Its title bars take the
line of the borders, so that no cell is lost but the first line. A program in such a pane gets
its answers from tmux: those of Graphene are dropped, or it would read them twice.

Closing a tmux pane sends `kill-pane` from the action of the user, not when its `Terminal` is
dropped as for the panes of the multiplexing server: a terminal is dropped for many reasons, a
detach among them, and a kill sent by mistake would destroy remote work.

`tmux -CC` in a pane of tmux is left at once: its gateway would sit behind another one, whose
keys are commands written one byte at a time.

The end of the control mode is `ESC \` at the start of a line. A tmux killed without writing it
leaves the pane in control mode: that is what **Force exit** is for, no timeout can tell it from
a quiet session.

The journal of the control pane does not keep the protocol: the window takes the messages it
read out of it with `Patch`, as it rewrites the images. Replaying it would read again up to
64 MiB of a state that is no longer true, and the cap would cut the start of the mode. tmux
gives its state back at each attach, so nothing of it is saved with the window, but the font
size.

Closing waits for tmux to leave, half a second at most, rather than write `detach-client` and
stop the programs at once: the command would still be in the input of the pane when its program
is killed. tmux survives that too, seeing its terminal gone; the wait makes the end clean, and
its limit keeps a dead connection from holding the window.

The replies carry nothing of the command they answer. After a crash, those asked by the window
before would be taken for the ones to the new window: the first command prints a marker, and
what comes before it is ignored. Counting them is not possible, nobody knows how many are left.

A paused pane goes on before it is captured, not after: tmux drops what the pane writes while
it is paused, and what came between the capture and the resumption would be lost.

### Detached windows: replayed, offsets at string terminators

A window taken back replays the raw journal of each pane into a fresh terminal rather
than receiving a snapshot: `Term` cannot be serialized, and the replay reuses the read
path as is. The events whose effects already happened are held back by a `ReplayGate`
that the pane's `EventProxy` asks, since the listener of a `Term` is fixed at its
creation and the same `Term` goes on with the live output after the replay.

The block offsets (where to `Trim` the journal) must be exact: replaying from a byte
too early would put the end of an evicted block into the first block kept. The splitter
and the scanner both hold bytes across reads, so the stream offset of a signal is not
known from their output. Instead the reader cuts its bytes after each string terminator
(`BEL`, `ESC \`), which ends every signal: a signal found in a piece ends with the
piece, whose end offset is known. The cut costs nothing measurable (the replay of 64 MiB
without blocks runs at the speed of `parse/cat`).

The layout blob reuses the `WindowSnapshot` of session restore (both features need the
same tabs, trees and titles), with what only a pane taken back needs (its server pane,
its block token, its folds by block offset, since block ids start again at the replay).
An ordinary launch connects to the server before creating its window, so that the size
and place of a window taken back are known when it is created, and so that it knows
before the session starts whether the saved session must be left alone. The first
launch pays the server start there (about 7 ms) instead of alongside the GPU setup.

### Runtime folder: separate for dev builds

`0.5.0-dev.<timestamp>` is older than `0.5.0` in semver. In a shared folder, a dev build
found the server of the installed release newer than itself and ran its programs in the
window. With a higher version (`0.5.1-dev`), it would instead hand that server over to the
dev binary, with the programs in use, and the installed release would be the one left
without a server. Dev builds therefore have their own folder, so their own server, quick
terminal and detached windows.

Both read the same configuration, so the same global hotkey: a window of a dev build does
not start its quick terminal hidden while the one of a release listens
(`config::release_runtime_dir`). `--quick-toggle` still starts it.

### Runtime folder: checked and closed through its descriptor

The runtime folder can be in `/tmp`, where another user may create its path first. It is
opened with `O_DIRECTORY | O_NOFOLLOW`, then its owner is read (`fstat`) and its mode set
to `0700` (`fchmod`) on the descriptor: checking then changing the path would leave time
to replace the folder with a link, which `chmod` follows.

A folder of the user that is too open is closed rather than refused, so that one left by
an older version does not prevent the start. When the folder cannot be opened, its path is
read only to tell the reason, since the error code is not enough: with these two flags
Linux gives `ENOTDIR` for a link, and a closed folder of another user gives `EACCES`.

### Bookmarks in the journal: protected ranges

Keeping an old bookmarked block leaves a hole in the history, which a journal made of one
continuous range cannot hold. The window names the ranges to keep (`Keep`), and the
server moves them to segments when it forgets them, at most half of the 64 MiB.
Rejected: a continuous journal from the oldest bookmarked block (up to 64 MiB per pane,
seconds of replay, and the block is lost past it), and an empty `Patch` over the evicted
ranges (it shifts every offset after it, so a crash before the next layout sync would
lose the bookmarks and folds).

### Restart on demand: server identity by socket file, controller on two connections

An explicit handover to the same version cannot be told from a crash by the version, so
`Session::follow_server` compares a `ServerIdentity` (device, inode and modification time
of the mux socket file, read with `std::fs::metadata`, no `unsafe`). The listener crosses
the `exec`, so the file stays the same, while `bind` removes and recreates it after a
crash. The date is part of the identity because a recreated socket can reuse the inode. An
unreadable or missing socket is an unknown, hence different, identity.

`Upgrade` does not answer whether the `exec` worked: a failure closes only the asker's
connection, a success closes all of them. `restart_server` therefore opens two
connections: an observer `O`, whose `Hello` from the server proves it was accepted, and a
command connection `C` sending `Upgrade`. Once `C` is closed, `O` closed means the `exec`
happened, `O` still open after a short grace means the server refused or failed. A
controller never starts a server, and a newer server than the binary is refused.

### Remote control: routed through the server

`graphene ctl` talks to the multiplexing server only, which relays to the windows. The
server is the single process that knows every window, those kept in the background included,
and its socket is already private (folder in `0700`, uid of each peer checked). A socket per
window would reach the windows that run their programs themselves, but not the detached
ones, and would need a listening thread in each. The protocol stays internal: a public one
would be a contract to maintain, where the command line and its JSON are enough for
scripts.

The server answers from its single `poll` loop, so a request waits in a list for the windows
instead of blocking. What the server can read itself (directory, foreground program) is not
asked to the window, whose UI thread would have to ask the server back.

A new window is started by `graphene ctl`, not by the server: it has the display, the
folder and the environment of the shell or script that asks, where those of the server date
from the first window. The server still decides (setting, need of a window) and draws the
token, so nothing starts when it refuses. The token goes through `CreateWindow` rather than
matching the process id, which an AppImage or a wrapper script would change.

An unknown message closes the connection, so a peer is only sent the messages of the remote
control when its `Hello` reads the handover format that shipped with them, as for `Keep`:
the version string does not tell, since development builds can carry any version.

The events of `graphene ctl watch` come from comparing states (the registry in the server,
the tabs, panes and focus in a window) rather than from a call at each place that changes
them: a new shortcut or gesture cannot forget one, and each change is told once. A window
only does so while someone watches. A watcher that does not keep up is dropped with an error
rather than slowed down for (it would hold back the windows) or served with holes (a script
could not tell).

The arguments are parsed by hand like the other options: `clap` would be a dependency for a
table of a few actions.

### Ids shown to the user: UUID v7

Windows, tabs and panes are named by a UUID v7 outside of Graphene, drawn by who creates
them. The numbers of the server (`WindowId`, `ServerPaneId`) start again with each server and
a tab has none: an id kept by a script would then designate something else. Version 7 sorts
by creation date, which orders windows that never had the focus.

### Lint policy in `Cargo.toml`

The `[lints]` section applies to every target, locally as in CI:

- `unsafe_op_in_unsafe_fn` and `clippy::undocumented_unsafe_blocks`: every `unsafe` block
  has its own `// SAFETY:` comment, right above it.
- `clippy::unwrap_used` and `clippy::expect_used`: a panic takes every pane of the window
  down, so an error is returned or logged.
- `clippy::print_stdout` and `clippy::print_stderr`: messages go through `log`. The output
  of the command-line options goes through `platform/cli_output.rs`, the only module
  allowed to print.
- `clippy::let_underscore_must_use`: no error disappears without a trace. It is returned,
  logged (`warn` when an action of the user or of a program fails, `debug` for a cleanup or
  a secondary operation), or ignored on purpose with the reason written down.
- `clippy::wildcard_imports`: each module names what it uses, see
  [Explicit imports](#explicit-imports).
- `clippy::dbg_macro`, `clippy::todo` and `clippy::unimplemented`: no leftovers.
- `clippy::too_many_lines`: a function stays under 100 lines (the default threshold), tests
  included. A longer one carries `#[expect(clippy::too_many_lines, reason = "...")]`, which
  warns once the function is short enough.

The level is `warn`, so that work in progress still compiles; CI runs clippy with
`-D warnings`, which makes them blocking. The `pedantic` group and the lints on casts are
left out: too much noise for what they find.

Where the code proves that a panic cannot happen (embedded data, a list that is never
empty), `#[expect(clippy::expect_used, reason = "...")]` on the statement, or on the
smallest function around it, states why. Unlike `allow`, it warns once it is useless.

A result ignored on purpose is a `let _ =` under
`#[expect(clippy::let_underscore_must_use, reason = "...")]`. The lint sees neither `.ok()`
nor `drop(result)`: they must not be used to get around it, and an `.ok()` that loses an
error worth knowing logs it first, or says in a comment why it does not matter. This part
is left to the review.

Tests may panic and print: `clippy.toml` exempts the `#[test]` functions and the
`#[cfg(test)]` modules, and an `#![allow(...)]` at the top of each file of `tests/` and
`benches/` covers their helpers, which `clippy.toml` does not reach.
`clippy.toml` has no option for `let_underscore_must_use`: `src/lib.rs` allows it under
`cfg(test)`, and the files of `tests/` that need it list it in their `#![allow(...)]`. The
library is also compiled without `cfg(test)`, so its production code stays checked.

### Release profile: whole program for what is published only

The published binaries are built with fat LTO and one codegen unit: a binary about a fifth
smaller and a little less memory. `Cargo.toml` does not set them, as they make each rebuild
after a change take almost five minutes against fifteen seconds
([figures](performance.md#release-profile)): `release.yml` adds them by environment
variables, so a build from the source is not optimized that far. `strip` stops at
`debuginfo`: removing the symbols too would save a few more MB but leave the backtraces of
a crash report without function names. The packages strip nothing themselves.

### Explicit imports

Each module lists what it uses, so that its dependencies can be read at its top and an
import that is no longer used is reported:

- A name is imported from its original path (`crate::...`, `std::...`, an external crate).
  `super::` is only for what the parent defines and for the sibling modules: a `mod.rs`
  that gathers the imports of its submodules would hide their dependencies again.
- A `mod.rs` re-exports by name, and only what is used outside the submodule: the API of a
  module is read in its parent.
- An import used on one platform only carries the `#[cfg]` of the code that uses it.

`clippy::wildcard_imports` refuses the glob imports outside the test modules, which keep
`use super::*;`. It ignores the re-exports (`pub use self::module::*`, `pub(crate)`
included): for them, the explicit list is a convention left to the review.

## Images

### Image splitter before the block signal scanner

`vte` 0.15 drops APC strings and `alacritty_terminal` only logs DCS, so kitty graphics and
sixel never reach Graphene through the parser. `graphics::sequence::Splitter` cuts them
out of the raw PTY bytes first, before `signals::Scanner`: an image payload (megabytes of
base64 or sixel data) is never scanned for block signals, and the scanner sees the VT bytes
around an image as one contiguous stream. Only `ESC _ G` and DCS with final byte `q` and no
intermediate are extracted; other APC / DCS strings pass through byte for byte, so `vte`
keeps its behaviour (DECRQSS `ESC P $ q` included). A payload over 256 MiB (the image store
budget) is dropped up to its terminator; `ESC`, `CAN` or `SUB` inside a payload abort it,
as in `vte`. `Term` reports no full reset, so the splitter flags `ESC c` in the passed
bytes.

### Images anchored by placeholder cells

Every image, kitty or sixel, is anchored in the grid by kitty's Unicode placeholder cells
(`U+10EEEE`, ids in the foreground and underline colors, row and column as diacritics)
rather than kept in a side table with line anchors. `Term` then handles scrolling,
scrollback, erase, the alternate screen and the full reset for images exactly as for
text, which a side table could not follow (`Term` exposes no scroll or erase event), and
kitty's virtual placements (`U=1`, printed by tmux or editors) render through the same
path. Accepted limits, inherent to the cell model: text printed over an image replaces
that part of it (like sixel, unlike kitty which keeps the image above the text); no image
is drawn under the text (`z < 0` is drawn like `z >= 0`); a column resize reflows the
placeholder rows like text, which can cut an image on a narrow window (growing it back
restores it); an image is clipped to 297 rows and columns (the diacritics table). The
image is scaled to fit its box of cells, so a font zoom rescales it with the text.
Textures are keyed on the pixels' uid and dropped when no store holds them, so an
animation frame or a replaced image needs no explicit invalidation.

### Kitty animations: frames stored whole, played on the UI thread

Each animation frame is stored as a full RGBA canvas, composed when it arrives (`a=f`,
`a=c`), instead of kitty's lazily applied operations: drawing a frame is then a plain
texture upload, at the cost of memory (the 256 MiB budget counts every frame, and a
frame that does not fit is refused with `EFBIG`). Playback state lives in the
`ImageStore` with the frames, and the UI thread advances it from `about_to_wait`
(`ControlFlow::WaitUntil` on the next frame deadline) rather than on a timer thread:
only shown panes advance, nothing wakes the loop while nothing plays, and the PTY thread
only changes the state. A paused or hidden animation resumes from the current time.
When its loop count runs out it stops on the first frame, and a new `s=3` plays it
again. An animation control (`a=a`) gets no `OK` reply, as in kitty.

### Kitty graphics: unnamed placements and replies

A kitty direct placement without `p` gets its own placement id, counting down from
`0xFFFFFF` (the placement id travels in a 24-bit underline color), instead of sharing
placement 0: each unnamed placement keeps its own box and source rectangle, as kitty
keeps them apart, and deleting one does not erase the others. Client placement ids above
`0xFFFFFF` are refused (`EINVAL`) rather than truncated into another placement's cells.
Replies are kept by the graphics handler and pushed to the PTY write queue after each
parsed read, so the handler needs no access to the loop's writer and stays testable on
a plain `Term`.

### Kitty graphics: one error for every unusable source

A program can name any path in `t=f`, `t=t` or `t=s`, and may run on another machine
(SSH), so the replies must not describe the local files. Every failure of such a source
gives the same `EBADF:Failed to read image file`, kitty's own text, as the protocol
requires. Graphene also gives it when the content is not a valid image, which would tell
that the file exists. The reason goes to the log, at the `debug` level so that a program
cannot fill it by default. Data sent in line (`t=d`) keeps its detailed errors.

Replies are reduced to printable ASCII where they are built, since the program in the
foreground reads them as typed text.

The resolved path is opened one directory at a time without following links, rather than
with `O_NOFOLLOW` alone (it only covers the last name) or by reading back the path of the
descriptor (it opens before checking, and does not cover the deletion of `t=t`).

Accepted limit: a file that can be read as an image is answered `OK`, and a few bytes of
any readable file make a raw image (`f=24`), so a program can still tell that such a file
exists. Refusing `t=f` in remote panes would need to recognise them reliably (`tmux`,
aliases, containers), and refusing it everywhere would break local programs.

### Sixel: square pixels, images padded to whole cells

Sixel encoders (libsixel `img2sixel`, `chafa`) target xterm, foot and mlterm, which draw
square pixels: the VT340 aspect ratio of `p1` and of the raster attributes is ignored.
The renderer scales an image to fit its box of cells, so a sixel image is padded with
transparent pixels to whole cells of the cell size it is decoded with: it keeps its
pixel size at the top-left of its cells instead of being stretched and centered. Unset
pixels of a filled image (`p2` other than 1) take color register 0, the VT340
background, rather than the theme background, which the PTY thread does not know. Each
sixel is its own image: images that no cell shows any more are left to the store's
budget, since scanning the grid and history after every sixel would cost more than it
saves.

## Command blocks

### One terminal per block: live grid and frozen blocks

The first implementation cut one grid into blocks with the OSC 133 marks the shell
puts around its prompt, and anchored them in the cells with internal hyperlinks.
Prompt themes (powerlevel10k) rebuild the prompt and their own marks after every hook,
so the blocks broke, and any cursor move up from a command could overwrite older
blocks. Each block is now its own terminal: the session's `Term` is the live grid of
the current block, detached into a frozen `Term<VoidListener>` when the shell signals
that a command starts (the header: prompt and typed command) and ends (the output).
One parser and one set of modes stay with the session (nothing to replay into a new
`Term`), and frozen blocks keep alacritty's selection, copy and reflow. The only
signals are two private OSC sequences carrying a session token (`start` with the
command line, `end` with the status), so the 133 marks of fish, powerlevel10k, a remote
shell or a printed file never matter. The prompt is never wrapped or parsed.

A shell without the integration (nushell, `GRAPHENE_SHELL_INTEGRATION=0`) had no blocks at
all, so its `133;C` and `133;D` marks are read, and only there: a pane which received a
signal of the integration ignores those of its own shell, so the marks of themes still
never matter there. The prompt marks (`A`, `B`) are not read, the themes
rewriting them being what broke the first implementation. The marks carry no token: a
block cut at them has no command, no editor and no history entry. A setting
(`scrollback.standard_marks`) turns them off.

A shell run by a command of an integrated shell (`sudo -i`, `docker exec`) is cut at its
marks too, up to the `end` of that command. The marks of the integrated shell (fish 4,
powerlevel10k with its shell integration) are told apart by their place: its `133;C`
comes before any output, the one of an inner shell after its prompt and typed line, and
only a `133;C` opens a nesting. Reading the foreground process was rejected (no use for a
replay or a remote host), as was turning the marks of the themes off from the integration
scripts, which is the fragility of the first implementation again. The prompt of the inner
shell is not delimited, so the first cut keeps only its last line as header.

`/proc` gives the directory of the shell Graphene started, which is wrong in a shell run
inside it, so OSC 7 is read there. As any program can print it, only a directory of this
machine is taken, and only where the marks cut: an integrated shell already sends `cwd`.

### Durations measured by the shell

A window taken back replays the whole journal of a pane at once, so a command timed by
Graphene would last zero there. The shell measures instead and sends a `duration` signal
of its own just before `end`; the journal keeps it and the mux protocol does not change.
A field added to `end` was rejected: an older window would read `0;1234` as an unknown
status, while it ignores a signal it does not know. Timing by Graphene alone would be
lost on a replay, and storing durations in the saved layout would miss the commands that
ended with no window. Before Bash 5 there is no precise clock without a process, so no
signal is sent and Graphene's own time is used while it is live.

### Card space always reserved

The command blocks are drawn as cards: a margin for the status stripe and half a cell
of card padding left of the grid, and a wider card padding holding the fold chevron
right of it. This space is reserved from the start, even when the shell sends no signal,
so the first block never changes the column count: no reflow mid-session. The cost is
about three columns fewer for every user.

### Cards replace the gutter marks

The first rendering put a one-cell gutter bar, a 1 px separator over the grid and a font
chevron (`▸` / `▾`) on the command row. With a real prompt (powerlevel10k) it read as
console content, and the chevron glyph came from a fallback font, a few pixels wide,
half under the status bar. Each block is now a card: a rounded background derived from
the palette, a status stripe in the margin and a chevron drawn as an SDF shape in the
rect pipeline, so it is crisp at any size and needs no font.

### Chevron inside the card

The chevron was first a disc with a triangle straddling the card's top-right corner,
half outside the card. It is now a slight V stroke inside the card, in a right card
padding widened for it, animated through a straight line when the fold changes. The
wider padding costs about one and a half columns, in exchange for a chevron that belongs to
its card and never covers the command row.

### Gaps between cards keep the PTY size

Half a line separates two cards. The PTY size never changes: the gaps push the top rows
of the view out, reachable by scrolling, rather than shrinking the PTY per block (which
would reflow and redraw full-screen programs). The view is laid out in half-lines with
whole rows only; a block is capped one line short of the view, so the gap above it
always fits and a capped block is always shown whole.

### Bookmarked blocks have a scrollback cap of their own

Unmarked and bookmarked blocks are each capped at `scrollback.lines`, so memory is at
most doubled. A shared budget was set aside: a command printing 10,000 lines would have
evicted every bookmark, or its own output. Cutting the start of that output was set
aside too: blocks are dropped whole. The protection is not absolute: past their own
cap, the oldest bookmarked blocks go.

### Scroll positions owned by Graphene

The view spans several grids, and a block shows at most a view height (its header
pinned, its output scrolled), which is not alacritty's viewport. The scroll positions
are Graphene's: one for the timeline (half-lines from its bottom) and one per block
(output rows hidden below). The live grid stays at `display_offset` 0. When scrolled
up, the timeline offset grows by what was added below (`view::follow`), so the view
stays still while output arrives, which alacritty used to do for its viewport. Folding
a block replaces its output with one summary row; the grids are untouched.

### Block history: SQLCipher through `rusqlite`

The history of the blocks is searched weeks later, written by several window processes at
once and purged: a database does all of it, where an encrypted format of our own would
have to write the index, the search and the concurrent writes. SQLCipher encrypts the
whole database, its index and its WAL included, with 32 random bytes kept in the system
keychain (a raw key, with no key derivation). Nothing is written without it: opening fails
when the SQLite in use answers no `cipher_version`.

SQLCipher is compiled with the binary, so that every package has the same one:
`bundled-sqlcipher-vendored-openssl` on Linux, which compiles OpenSSL too (Perl and `make`
at build time) rather than depend on the `libcrypto` of the distribution, and
`bundled-sqlcipher` on macOS, which encrypts with CommonCrypto. Its license
(`packaging/LICENSE-SQLCIPHER`) is shipped in the packages.

The bundled SQLCipher has FTS5 and its trigram tokenizer (the tests of the store use
them), which finds a text anywhere in a command or an output, whatever the case. A search
shorter than a trigram uses `LIKE`.

Removed content must not stay in the file: `secure_delete` blanks the freed pages, the
index is rewritten (`optimize`) after an erasure or a purge, `incremental_vacuum` gives
the pages back and the WAL is truncated. Since the rewrite costs as much as the index is
big, a purge for the size goes a tenth below the limit.

### Block history: written by a thread of the window, from the timeline

`Timeline` hands each finished block to the `history` thread with its styled lines, so that
what is filtered or changed works on the text before it becomes SGR sequences and plain
text. Rejected: going through `PaneNotice::CommandFinished`, dropped during a replay and
without the output.

A block is identified by the SHA-256 of the session token of its pane and of what its shell
said (time, command, status, duration): replaying the journal of a pane gives the same one.
Rejected: its position in the journal (moved by `Patch`) and its output (depends on the
width).

The setting is only written once the key and the database are ready, so that a system
without keychain leaves it off.

The timeline leaves out what can never be recorded (empty and abandoned commands, replayed
ones without a shell time or a session token); the listed hosts and the exclusions are applied by the thread, which holds the
`[history]` section, on the command and directory as the shell said them, before masking.
So the blocks waiting for the keychain follow a change of the settings too. A remote host is
matched exactly against the `user@host` announced by the `ssh` wrapper; there is no list of
excluded hosts. A leading `~` of an excluded directory is the home of this computer: the
timeline does not keep the home of a remote block.

Secrets are masked with the `Masker` of `timeline::secrets`, a new one per block, so that the
numbers say nothing about other blocks. It reads the text of the command, header and
output (a private key spans several lines), twice, so that a value recognised in one place
is masked in the others, and the ranges are then replaced in the styled lines. Rejected:
masking the SGR text, where a sequence may cut a secret. Detection is not exhaustive, which
the guide says. The fingerprint is taken on the command before masking, from what the shell
said, so that a replayed command stays the same whatever the detection recognises.

### Export: redaction of a copy, with marks by line

The secret detection lives in `timeline::secrets`, a family the assistant already depends
on; the export would otherwise depend on the assistant, and a `privacy` family would hold a
single module. `timeline::export::redact` masks a `Document` and gives the marks of each of
its original lines, since the preview and the picture cannot find a replaced part again by
searching (`~` occurs by itself). It reads the whole document twice, so that a value
recognised in a later block is masked in the earlier ones. A value spanning several lines
leaves its placeholder on the first one and the lines it covers whole are dropped.
Overlapping values are hidden as one, so that no part of either shows.

### Block history: replayed blocks are dated by the shell, checked by the writer

The commands finished while no window watched are read again from the journal when a window
takes the pane back, and go the same way as live ones, with `Finished::replayed` set. The
writer records such a block only if its shell time is after the last activation and the last
full erasure (both kept in the database, hence on the `history` thread, the blocks waiting
for the keychain included) and within the age limit, so that what a purge removed does not
come back. The fingerprint then ignores a command already recorded or erased. Without a
shell time nothing can date the command, and its fingerprint would use the date of the
window: it is dropped. Without the session token (a layout lost, `Layout::fallback`), so is
it, since which commands were private is lost too. The `Sink` is given to the timeline of an
attached pane before the server is asked for its journal (`append_attached`), the replay
running on the reader thread. Rejected: giving it only when the window is idle
(`sync_history`), which may come after the replay. The shell time of a remote block is the
clock of its host: a host ahead of this computer may bring back blocks erased by **Erase
all**.

### Block history: private panes are filtered by the timeline, from output offsets

The private mode of a pane is kept as stretches of its output, in absolute offsets
(`timeline/private.rs`), saved in the `PaneLayout` of the pane. A command is private when a
stretch meets the range from its `start` signal to its `end` signal; the timeline then
never hands it to the history. A later window gets the stretches back before it replays the
journal, so that the commands run in private mode, the ones finished while no window was
attached included, stay out. A mode changed while the replay is pending is applied at its
end, since the timeline is not at the present yet. Rejected: a flag alone, which would
record on replay the commands of a mode since left, and removing the history sink from the
pane, which says nothing to a replay. A new shell restored from a saved session or reopened
from a closed pane keeps the mode through `NodeSnapshot`; saved layouts do not.

### Block history: the window reads on a thread of its own

The history window asks a `history-reader` thread of its own rather than the `history`
thread, so that a long search never delays the recording, nor a recording the typing in the
window. WAL lets it read while any window writes. It lists the `limit` most recent blocks
again, rather than the next page by offset: a command recorded late (on reattach) or
erased by another window would shift the pages. The preview replays the stored SGR text into
a terminal as wide as it needs, so that wrapped rows are joined into the recorded lines.

The window keeps the keyboard and edits its search field itself (`LineEdit`), like the
command palette; egui only takes the pointer.

Its erasures go to the `history` thread, the only writer. **Erasing a period** erases what
the filters keep, not the whole period: nothing goes that the list did not show.
**Reinsert** uses the insertion of the assistant (`Pane::insert_command`) rather than a
plain paste, which turns line breaks into Enter without bracketed paste. **Export** builds
a `Document` from the replayed text and, for the picture, replays it again into a screen
at the width of the active pane (`ExportOutputs`, which a `Timeline` implements too),
rather than adding recorded blocks to a timeline.

## Rendering

### Own glyph pipeline on `cosmic-text` (glyphon dropped)

glyphon was used first: it handles shaping, font fallback and a glyph atlas through
`cosmic-text`. But it shapes text runs, and a terminal frame where a full screen changed
(btop) cost 60 to 90 ms of reshaping and `prepare`. A grid needs no shaping: one cell,
one glyph. Graphene now keeps `cosmic-text` for font loading, fallback and
rasterization, caches one rasterized glyph per `(char, bold, italic)` and draws one
instanced quad per glyph (see [architecture.md](architecture/rendering.md#glyphs)). Single
characters are still shaped with `Shaping::Advanced` so that fallback fonts work.
Consequence: programming-font ligatures are never drawn.

### Exact cell width, glyphs anchored per cell

`cosmic-text` 0.19 `Buffer::set_monospace_width` does not force glyph advances to the
cell width (it divides a pixel advance by an em width, so the rounding is ineffective).
Combined with a rounded cell width, text drifted to the right of its background.

Fix:

- the cell width is the exact advance of `M`, not rounded;
- each glyph is positioned at its own cell origin (see [architecture.md](architecture/rendering.md#glyphs)).

### Flat keys for the bold and italic faces

`font.bold_family`, `font.bold_style` and the others are flat keys rather than a table per
face (`[font.bold]`): they are read, reported and written by the settings like any key of
`[font]`, without a new mechanism. Each is independent: the bold italic face takes nothing
from the bold nor the italic one.

The styles offered by the settings come from the faces of the family, and for a variable
font from the range of its weight axis, read with `ttf-parser` (already a dependency of
`fontdb`) without loading the font into the `FontSystem`.

### Box drawing and Powerline drawn without the font

Font glyphs of frames rarely fill a cell once the line height or the letter spacing
changes, and fallback fonts have other metrics. `renderer/glyphs/builtin.rs` draws them as
alpha masks in the glyph atlas. Instead of rectangles in `renderer/rects.rs`, which would
need new shapes for arcs, diagonals and shades in the shader and a second drawing path,
they go through the same quads as the other glyphs.

- A mask is as wide as the pixels between the rounded edges of its cell and of the next
  one, not the cell width rounded up: an overlap of one pixel would show as stripes in
  the shades.
- The thickness of the strokes follows the cell height alone, as the widths of the cells
  of one row differ by a pixel.
- Shades are an even alpha rather than a dot pattern, which would not tile across cells.

### Block cursor baked into cells

Drawing the block cursor as a rect under the text and recoloring the glyph keeps the
text renderer unaware of the cursor. Non-block shapes are drawn as rects over the text.

### Inactive panes dimmed in the frame

When a tab shows several panes, the inactive ones are captured then passed through
`Frame::dimmed`, which mixes every color 30 % toward the background. A translucent rect
over the pane would cost an extra draw and leave glyph colors untouched; a pure
function on the frame is free at draw time and unit tested.

### Interface font separate from the terminal font

The tab bar, the pane title bars and the dialog use a sans-serif font at a fixed 13 px
times the window scale, the command palette and the context menus the same font at
16 px (the palette is read and typed in, 13 px was too small), independent of the
terminal font and its zoom. Their
text is shaped as lines at free positions, not cells, but its glyphs go through the
same cache and atlas as the grid (keys marked `ui`), so no second text renderer is
needed.

### `GridFont` rather than one `Glyphs` per family

A profile can give its panes a font family, a line height, a letter spacing, a fallback
list and the fonts of bold and italic text. `Glyphs` keeps a registry of face sets (family,
line height, letter spacing in physical pixels, fallback list, faces) and
its caches are keyed by `GridFont { faces, size }`, `FaceSetId(0)` being the set of
`config.toml`. One `Glyphs` per family would multiply the atlas textures in GPU memory and
duplicate the glyphs of the interface. The values do not go into `GridFont` itself, which
is `Copy` and `Hash` and cannot carry a list of families. A change of the
configured font or of the window scale empties the registry, so ids are asked for again
rather than kept. Ligatures and `font.features` stay global.

## Input, selection and clipboard

### Hint mode: a frozen screen

The hint mode draws its labels over the frame captured when it was entered, not over the
live screen: output arriving meanwhile would move the targets under the labels already
read. The PTY is still read, so nothing is delayed, and the real frame comes back on
exit. Labels are drawn into the cells of a copy of that frame rather than as an overlay,
which would have to place each cell in pixels again. The actions use the text read at
detection, so they act on what was seen even if the grid changed since.

A label is a badge drawn over the frame (`HintBadge`), never in its cells: moving the text
broke the columns of tables and TUI, and writing over the target hid its first characters.
It takes the blank cells before the target, the margin counting as one, and covers the
target only when text is glued to it. A checked target is told by the color of its badge.
The text out of the targets is dimmed, the labels keep the same amber in every theme that
sets none, a strip over the tab bar says which keys the mode takes, and a tip explains the
mode the first time.

Prompts are not labelled. The shell signals where a prompt starts, not where typing does, so
a header keeps the targets found inside the writing of its command line (from the `start`
signal) and the prompt being edited keeps none.

Paths need the disk, checked on the `path-lookup` thread. The mode waits for the answer at
most 150 ms before showing any label, then does without the paths: adding them when a late
answer arrives would move labels being typed.

### Rules: a boolean expression

`when` is one expression with `&&`, `||`, `!` and parentheses, read by a small recursive
descent parser. Alternatives: a list as OR and keys as AND (no OR across criteria), or
`any` / `all` tables (verbose). A test on a value the context lacks is false, `!=` and
`!~` included, so that a rule never applies on a guess. Globs are matched in-house
(`*`, `?`, `**`): no dependency for three tokens. `~` stands for the home of the context,
hence of the host in an ssh session.

### Selection and copy

- The selection is `alacritty_terminal`'s `Term::selection`: it follows its text when
  the content scrolls, and handles word, line and block selection, wide characters and
  wrapped lines for free.
- Copied text is cleaned: trailing whitespace removed from every line, common
  indentation removed, no trailing newline (a paste never runs a command by itself).
- Releasing a drag copies to the primary selection; `Ctrl+Shift+C` copies to the
  clipboard. Without a selection, `Ctrl+Shift+C` is still swallowed so it never sends
  `^C`. The primary selection may be unsupported by a Wayland compositor: logged at
  debug level, clipboard copy is unaffected.
- Word separators are alacritty's defaults without `:`, so a URL or `host:port` is one
  word on double-click.
- When the application enabled mouse reporting, left and middle clicks over its rows
  (the live grid, the whole window on the alternate screen) are reserved for it;
  `Shift` forces a local selection. Over frozen blocks the mouse stays Graphene's.
- Keystrokes sent to the shell and pastes clear the selection; app shortcuts keep it.
- A paste loses every control character but tab and newline (`CR` and `CRLF` become
  newline first), with or without bracketed paste: the line discipline and the line
  editor take them as key presses, inside the brackets too. Filtered in
  `input::paste_bytes`, which every paste goes through and which reports whether
  something was removed.
- A program may write the clipboard (OSC 52) only from the active pane of a focused
  window, so output read in the background or printed by a file cannot replace what the
  user copied unseen. The default allows it, for copy from Neovim or tmux over SSH, and a
  toast tells of it. Refusing it in `alacritty_terminal` (`Osc52::Disabled`) was rejected:
  no toast and no `ask` mode would be possible.
- A paste with a line break into a program without bracketed paste asks first: it may run
  each line at once. `Cancel` has the focus, so a key typed in a hurry allows nothing.
  Snippets and the commands of the assistant are not asked: the user chose them in
  Graphene. The dialog is not a banner, which would resize the panes.
- Program output clears the selection only when the selected text really changes. `Term`
  clears it on erase sequences even when the same text is redrawn (prompt redraws,
  status lines), and keeps it when a cell is overwritten by a different character.
  Graphene keeps a shadow `SelectionSnapshot` (selection + cleaned text) taken on
  release: on each `Wakeup` it restores the selection if `Term` dropped it, then
  compares the selected text with the snapshot and clears both when it differs. Cost:
  one `selection_to_string` per wakeup while a selection exists. Known limit: content
  scrolled and erased in the same PTY batch leaves stale coordinates; the text then
  differs and the selection is cleared, the safe outcome.

### Copy with an image: own clipboard offers next to `arboard`

`arboard` 3.7 sets one format at a time, so text and image cannot be offered together.
A copy holding exactly one image therefore offers its PNG and its text itself:
`wl-clipboard-rs` `copy_multi` on Wayland, and on X11 a dedicated `x11rb` connection
whose thread owns `CLIPBOARD` until another client takes it (the two crates were
already built through `arboard` and `winit`). Text-only copies, the primary selection
and paste stay on `arboard`. Several images copy the text only, since a clipboard
holds one image. The image copied is the part the placement shows (its source
rectangle) of the frame shown at copy time; a sixel image keeps the transparent
padding to whole cells. When the window closes, the X11 owner thread dies with the
process and the image offer is lost (no clipboard manager handoff).

### IME composition drawn in the frame

The text being composed by the input method is drawn into the captured `Frame` of the
active pane (`Frame::with_preedit`), never written into the terminal grid: the grid
holds the program's state, and a composition written there would be selected, copied
and reflowed with it. Double input (key text plus commit) is avoided by ignoring the
keys while a composition is in progress and by delivering only the committed text.

### Keyboard encoder written in-house

`src/input/keyboard_protocol.rs` encodes keys for the kitty keyboard protocol, xterm's
modifyOtherKeys and the legacy xterm encoding, written from the kitty specification
and the xterm control sequences, with no dependency. Alacritty's encoder lives in its
binary under the Apache licence only, which does not fit Graphene's MIT/Apache dual
licence; `termwiz` is a large dependency with its own key types to convert.

- In kitty mode the cursor keys and F1-F4 always use their `CSI` form, never `SS3`:
  the specification lists only `CSI` forms once a flag is on.
- modifyOtherKeys level 1 only covers what the legacy encoding cannot tell apart
  (Ctrl+Shift+letter, Ctrl with a key that has no control code); level 2 covers every
  key with Ctrl or Alt, and Enter, Tab, Backspace, Escape, Space with Shift too, but
  Shift+Tab keeps `CSI Z`.
- winit 0.30 does not report the Caps Lock and Num Lock states: `KeyInput` carries
  them, its constructor from a winit event leaves them off. The bit of a modifier key
  follows its own event (set on press, cleared on release), whatever winit reports at
  that time.
- A release is sent only for a key whose press was written to the program, to the
  pane that got it (kitty does the same): a release of a shortcut key would reach a
  program that never saw it go down. The keys are kept per pane by physical key; a key
  winit cannot identify is not kept, its release could not be matched. Leaving the
  event mode is noticed at the next key of that pane, not when the program sends it:
  until then the kept keys can produce nothing, since a release is only encoded with
  `REPORT_EVENT_TYPES`.

### modifyOtherKeys caught by the block signals scanner

`vte` parses `CSI > 4 ; n m` and `CSI ? 4 m` and calls `set_modify_other_keys` /
`report_modify_other_keys`, but `alacritty_terminal`'s `Term` leaves both empty.
`signals::Scanner`, which already collects the CSI parameters for the screen clears,
reports them as `Chunk::ModifyOtherKeys(level)` and `Chunk::ModifyOtherKeysQuery`; the
bytes still reach `vte`. Wrapping `Term` in a `vte::ansi::Handler` of our own was set
aside: the trait has dozens of methods to forward, for two sequences.

- The level lives in an `Arc<AtomicU8>`: the PTY thread writes it, the keyboard path
  reads it at each key without taking the `Term` lock.
- Only levels 0, 1 and 2 are taken; a left-out level means 0, as in xterm. Another
  value, or more parameters, leaves the level unchanged.
- As in xterm, the level is global to the terminal, not per screen; a full reset
  (`ESC c`) sets it back to 0.
- Checked against Vim 9.2 (`TERM=xterm-256color`): it writes `CSI > 4 ; 2 m` at start
  and `CSI > 4 ; m` at exit; the test `vim_9_modify_other_keys_start_and_exit` replays
  those bytes.
- XTVERSION (`CSI > q`, `CSI > 0 q`), handled by neither `vte` nor `alacritty_terminal`,
  takes the same path (`Chunk::VersionQuery`). Its reply leaves from the PTY thread,
  while the DA1 reply of `alacritty_terminal` goes through the event loop: a program
  sending XTVERSION then DA1 as a sentinel gets the version first, the reverse order is
  not guaranteed. In tmux panes and when a window replays the output of the server, the
  replies are dropped.

### Input editor: shell bindings for private sequences

The shell keeps the command line buffer; Graphene never edits it. Editor moves are
private `CSI <code> u` sequences (code points 59136 to 59149, Unicode private use
area, table in `src/input/input_editor.rs`) bound by the integration scripts in the emacs
and vi insert keymaps.

- Every move is passive: clamped at both ends of the buffer, never leaving it for the
  history, never accepting an autosuggestion. A plain `Right` at the end of the buffer
  would accept it (fish, zsh-autosuggestions).
- zsh: own widgets calling the builtin (dot) widgets (`.forward-word`,
  `.end-of-line`, ...), which zsh-autosuggestions does not wrap, so none of them
  accepts its suggestion. Bound again before each prompt, after the user's files and
  plugins.
- bash: `bind -x` functions on `READLINE_LINE` / `READLINE_POINT`, readline
  functions for words. Verified on bash 5.3: `READLINE_POINT` counts characters in a
  UTF-8 locale, like `${#READLINE_LINE}` and substring expansion (bytes in the C
  locale, consistently for both), so the functions never mix units.
- fish: a raw sequence starting with `\e` keeps the old `bind` syntax in fish 4
  (verified on 4.9.3, per the 4.0 changelog), so one syntax covers fish 3 and 4.
  `forward-char-passive` / `backward-char-passive` exist since fish 4.0; older fish
  falls back to `backward-char` / `forward-char`, detected with
  `bind --function-names`. `forward-word`, `kill-word`, `end-of-line` and
  `end-of-buffer` accept the autosuggestion at the end of the buffer, the only place
  it shows: they only run when the cursor is not there. Bound again before a prompt
  when gone (`fish_vi_key_bindings` erases bindings). fish 4 turns the kitty keyboard
  protocol on at its prompt once the terminal answers `CSI ? u`: the raw bindings
  still match the private sequences in that mode (verified on 4.9.3, emacs and vi,
  by `fish_editor_sequences_with_kitty_keyboard`), so `graphene.fish` needs no
  second form.

### Input editor: rich mode at the prompt

- The shell keeps the buffer: Graphene never knows its content. A click, a shortcut or
  a selection becomes private sequences only (see above); every edit is the shell's.
- The rich mode needs to know the shell's line editor is reading a command line with
  Graphene's bindings. Since each block is its own terminal, the hooks no longer mark
  the prompt, so they send one more signal, `prompt`, before each prompt (zsh
  `precmd`, bash's first `PROMPT_COMMAND` entry, fish `fish_prompt`). The current block
  is then `editing` until its command starts. Without the integration (shell started by
  hand, `ssh`), no `prompt` comes: every key behaves as in a plain terminal.
- Only distances are read from the grid (`input_editor::buffer_distance`): a click
  writes as many `CharLeft` / `CharRight` as buffer characters lie between the cursor
  and the click, in one PTY write. The shell clamps them at the buffer ends, so a click
  on the prompt or past the end of the text lands on the nearest buffer end. Where the
  prompt starts (the cursor when `prompt` came) bounds a click on the output above it.
- The prompt and the input are not told apart in the grid (bash has no hook between
  drawing the prompt and reading the line): a click on the prompt counts its
  characters, all absorbed by the clamp.
- Keyboard selection follows the shell's cursor: `Shift+` motions start a selection at
  the cursor (or grow the one on the live grid), write the motion, and move the
  selection end to the cursor on the first PTY wakeup where the cursor moved (compared
  with its line from the top of the live history, so a scroll is not a move). The text
  is then kept (`SelectionSnapshot`) and written to the primary selection, as a mouse
  release does. A motion clamped by the shell moves nothing: the selection stays.
- `Ctrl+A` selects in two steps, since the grid does not know where the command starts
  but the shell does: it writes `BufferStart` and waits for the cursor to move
  (`input_editor::SelectAllWait`), anchors the selection there, then writes `BufferEnd`
  and extends it like a `Shift+` motion. A cursor already at the start moves nothing, so
  the wait gives up after 100 ms (`Session::select_all_tick`, in `about_to_wait`). A key
  typed, a click, or any editor command during the wait abandons the second step. Writing
  both sequences at once was rejected: the shell may redraw only at the end, so the start
  would never show on the screen. Only the current line of a `>` continuation prompt is
  selected: the lines already entered are not in the shell's buffer any more.
- fish indents the lines after the first one of a command by the width of the prompt.
  Those blanks are drawn, not typed, but the grid holds them, so a copy would carry
  them. fish sends `prompt;indented` (zsh and bash send plain `prompt`, their lines
  start at column 0) and `Current::prompt_indented` keeps it. A copy of a selection that
  lies in the input (`timeline_selection::text`: the live grid at the prompt, the start
  at or after the prompt start, not a block selection) then removes, after each real
  line break, at most as many blanks as the column where the selection starts, which is
  the width of the prompt for `Ctrl+A`. A wrapped line has no break in the copied text,
  so it is untouched. The block indentation fish adds (four blanks per level) stays. A
  selection that starts in the middle of the first line therefore removes up to its
  start column: the only case where a blank the user typed may go.
- Typing over a selection in the input replaces it, in one PTY write so no shell
  redraw interleaves: `CharLeft` / `CharRight` to the selection end, one `0x7f` per
  selected character, then the typed text (nothing for `Backspace`, `Delete` and the
  word deletions, the `InsertNewline` sequence for `Shift+Enter`). Distances are
  buffer distances read from the grid (`input_editor::replacement_bytes`).
- "In the input" means on the live grid alone, not stale, from where the prompt starts
  on: the input start is not known (see above). A selection starting on the prompt
  text is therefore replaced too: its prompt characters add backspaces the shell
  absorbs at the buffer start, so the selected part of the input is erased. A
  selection reaching the output above the prompt, or a block selection, keeps the
  normal path (cleared, the key sent as is).
- Known limit: an autosuggestion is drawn in the grid but not in the buffer; a
  selection dragged over it counts extra characters, so the replacement may erase more
  than selected. The shell's undo restores the buffer.

### Links: a simple click opens, `xdg-open`, local files only

A simple click without movement on a link opens it, like in a browser: selecting
inside a link stays possible by dragging, double or triple-clicking, or holding
`Shift`, and a click is no less deliberate than `Ctrl` + click. Where the application
captures the mouse the click is its own, so only `Ctrl` + click opens there and is
never reported. Links open with `xdg-open` (`open` on macOS) from a detached thread that waits for it,
like the update banner: the desktop's handler for each scheme, no zombie.

A click must not let what is on screen act outside the terminal unnoticed, and the
address of an OSC 8 link need not be its text. `links::may_open` therefore gives a
`Verdict`: `http`, `https`, `mailto` and `file` open at once (a `file://` URI naming a
host other than empty, `localhost` or this machine's (`gethostname`) is refused: the
file would be looked up locally under a remote name). Another scheme is refused for a
detected URL and asks first for an OSC 8 link: opening any scheme at once was the
former rule, dropped because a handler may run a program; refusing them all would lose
`ssh:` or `vscode:` links. An address without a valid scheme is refused, so that one
starting with `-` cannot be read as an option by `open` on macOS. The box writes every
byte but printable ASCII as `%XX` (no look-alike or reordering character), and folds
the address instead of cutting its end, where the telling part often is. The
assistant's links need no question: only `http` and `https` open, and what is clicked
is the address itself.

### Remote shells: the `ssh` command as transport, in POSIX sh

The integration reaches a remote host in the remote command of `ssh` itself, sent by a
function wrapping the `ssh` the user types. Sending the scripts through the terminal,
as the kitty `ssh` kitten does, would hide them from `ps` but needs the bootstrap to
read 40 KiB from a raw terminal. The wrapper and the bootstrap are POSIX sh, not Rust:
they also run on every nested host, where Graphene does not exist. The package travels
on each connection in both modes, since knowing whether a cache exists would take a
first connection.

A host only gets a token drawn for its connection, never the session token, and the
timeline decides what each token may do: what a host sends acts on its own connection and
on those opened from it. The wrapper draws it and announces it in `ssh-mode`, since
deriving it from the session token would need cryptography in sh. It stays in the
arguments of the local `ssh`, visible in `ps`, for as long as the connection lasts, and
goes through the remote command on the host. Sending it through the terminal instead
would make the bootstrap more fragile, and all it allows is to draw blocks for that
connection. The window layout keeps the connections of each pane, tokens included, beside
the session token it already holds: the server keeps it in memory, sends it over its
socket and hands it over in a `memfd`, never in a file. Restoring them is what lets a
replay cut after the start of a connection keep its integration. Their number is bounded,
for a host announces as many as it wants.

### Sub-shells: functions around the command typed, not the marks

A shell typed inside an integrated one gets the whole integration, as a host reached by
`ssh` does: a function wraps the command, announces the new shell with a token of its own
and starts it with the scripts. Reading only the OSC 133 marks was not enough, most shells
not sending them, and asking the user to edit their startup files was rejected. The marks
stay the fallback for the other shells.

The functions only act for an interactive shell on a terminal; a POSIX sh script decides
it once for the three shells, and anything else runs in the calling shell as typed. The
setting is a file the script looks for, not a variable given to the shells, so that it
applies to the ones already open. A level of a sub-shell of this machine is told apart
from a remote one, whose paths must never be opened.

For `sudo`, the command given to it is the shell (or `su`) the user asked for, with `-c`:
a restrictive sudoers allows it like the command typed, where `sh` would be refused. The
scripts are not carried by the command line as for `ssh`: `sudo` logs it, and some 70 KB
of base64 would flood the authentication log. The target user reads them from a folder of
`/tmp` which only the invoking user can write. Running them from there gives nothing to
someone who can change them, since that takes the account of the user, who can as well
redefine `sudo` in a startup file.

For `su`, the loader goes to the shell of the target as arguments after `--`, not through
the `-c` of `su`, which calls `setsid` and leaves the shell without job control. Only
the `su` of util-linux is taken, recognized by its `--version`: how the other ones (BSD,
macOS, BusyBox, shadow) treat these arguments was not checked, and guessing wrong would
break `su` itself.

### Dropped files under Wayland: our own data device

The Wayland backend of winit 0.30 has no `wl_data_device`, so `platform::wayland_drop`
binds one itself, on a thread with its own event queue on the connection of winit, as
`smithay-clipboard` does. A fork of winit would have to be maintained, winit 0.31 changes
the API of the whole application and its drop support was not checked, and forcing
XWayland would degrade the display.

The data device of `smithay-clipboard`, which the egui layer of the window holds, belongs to
the same client. Checked on mutter 51 (headless): our device receives the drag whether it
was created before or after it, and the surface of `enter` is the pointer given by
`raw-window-handle`. KDE was not checked.

### Quick terminal under Wayland: XWayland

A Wayland window cannot place itself against a screen edge without `layer-shell`, which
winit 0.30 does not support
([issue 2582](https://github.com/rust-windowing/winit/issues/2582)). The `--quick`
process therefore forces the X11 backend of winit whenever `DISPLAY` is set, on every
compositor, so it runs through XWayland; the ordinary windows stay native Wayland ones.
The environment is not changed, so the shells of the quick terminal stay on Wayland.

Rejected: `layer-shell` outside winit (keyboard, mouse, IME and egui would have to be
abstracted again), a fork of winit on the unmerged
[PR 4044](https://github.com/rust-windowing/winit/pull/4044) (to maintain and
resynchronise) and a GNOME extension. `layer-shell` can come back once winit supports it.

Because the ordinary windows stay on Wayland, whether the quick terminal is supported is
`quick_terminal::supported` (not Wayland, or an X server), not the backend of the window
that asks. Seen working on GNOME 51; KDE, Sway and Hyprland were not checked. XWayland
may blur the quick terminal under fractional scaling (not checked either).

### Global hotkey under Wayland: the XDG portal

A key grab made through XWayland does not see the keys typed in Wayland windows. Under
Wayland (`WAYLAND_DISPLAY` set, since the quick terminal process runs on XWayland and its
event loop cannot tell) the hotkey is therefore asked to the desktop through
`org.freedesktop.portal.GlobalShortcuts`, and the X11 grab is not made: with both, one
press would toggle twice while an X11 window has the focus.

- The application identifier is given with `org.freedesktop.host.portal.Registry` before
  any other call. A portal without that interface is accepted.
- `quick_terminal.hotkey` becomes the `preferred_trigger`: the desktop asks the user and
  may choose another key. The shortcut has a fixed identifier, so a desktop that
  remembers it may keep its key when the configuration changes.
- A session binds once, so each hotkey has its own session, connection and thread.
- A desktop without the portal gets an error that asks to bind
  `graphene --quick-toggle`.

The portal client is tested against a fake portal on a private peer to peer socket, not
against a real desktop: the confirmation dialog, the activation and the change of an
existing shortcut were not checked on GNOME or KDE.

## Interface

### Tabs and splits: binary split tree

Each tab is a binary tree whose leaves are panes and whose nodes split their rectangle
along one axis at a ratio. Every operation (split, remove, resize, equalise) only
touches one node and its children, where an n-ary tree would have to rebalance siblings.
Equalise computes the ratios from leaf counts, so three columns made of two splits
still get equal widths. Positions are rounded to whole cells, and a split is refused
when a pane would get fewer than 10 columns or 3 rows.

### Window identifier: the name of the desktop entry

On Linux, the Wayland `app_id` and the X11 class of every window, quick terminal
included, are `graphene`, the file name of the installed `graphene.desktop`: this is how
the desktop finds the icon and groups the windows, without `StartupWMClass`. Debug builds
use `graphene-dev` so that they are not grouped with the installed version, and have no
desktop entry, hence no icon. The test is `debug_assertions` and not the build channel:
packaged pre-releases are on the `dev` channel and must be `graphene`. Since the name is
given to winit, `RESOURCE_NAME` no longer changes the X11 instance name.

### Current directory and foreground program from `/proc`

The directory a new pane starts in is `/proc/<shell pid>/cwd`, and the program a close
confirmation names is the `tpgid` field of `/proc/<shell pid>/stat` (the terminal's
foreground process group) then `/proc/<tpgid>/comm`. This works with every shell,
needs no shell integration (OSC 7 is not sent by every shell) and no libc call on the
PTY descriptor. Lookups happen on close requests, new panes and title refreshes, never
per frame. On macOS the current directory comes from
`proc_pidinfo(PROC_PIDVNODEPATHINFO)` (`pvi_cdir`), which needs no shell integration
either; the foreground program lookup returns nothing there, so closing never asks for
confirmation in a window that runs its programs itself. Panes of the multiplexing
server ask it instead (`QueryCwd`, `QueryForeground`): it reads the foreground with
`tcgetpgrp` on the PTY master, which works on macOS too.

### Translations in Fluent files

Interface labels are an `i18n::Msg` enum, the API of the code. Their texts live in one
Fluent file per language under `i18n/` (`en-US.ftl`, the reference, `fr.ftl`, and the
regional variants `en-GB.ftl` and `fr-CA.ftl`, then `es.ftl`, `de.ftl` and `it.ftl`),
embedded by `include_str!` and parsed once into `fluent_bundle::concurrent::FluentBundle`s
(`Sync`: notifications are formatted on another thread), with Unicode isolation marks
turned off since the interface has no right-to-left text. A bundle is parsed the first
time a text is looked up in its language, so that the languages the user does not read
cost no memory: a test parses every file instead. One exhaustive `match`
(`i18n::fluent`) gives the identifier and the arguments of each variant, so a new variant
does not compile until it has an identifier. A domain has its own enum, held by a variant
of `Msg` (`Msg::Assistant(AssistantMsg)`) and declared in its module of `i18n` with the
`messages!` macro, which writes the variant, its fields and its identifier in one place
and generates its `fluent` method (a `derive` would need a proc-macro crate for the same
result); a computed identifier or argument is left to a function. The tests then require each identifier in
the file of every base language, formatting without error, and reject any identifier
unknown to `en-US.ftl`. A regional variant (`Lang::EnGb`, `Lang::FrCa`) only holds the
messages that differ from its `Lang::parent()`, and a test rejects a copied one:
`i18n::text` looks the message up in the language, then its parent, then `en-US`.
Translations carry no review status: a file or page marked as not reviewed told the reader
nothing they could act on, and mistakes are fixed by contributions, whatever the language
(`i18n/CONTRIBUTING.md`). Fluent was chosen over gettext and a TOML table: CLDR plurals and selectors
(direction, close target, settings field...) are written in the file, the syntax reads
without knowing Rust, and translation tools handle it. Generating `Msg` from `en-US.ftl`
in a `build.rs` was rejected: the generated code is harder to read and review. The
language is read from `LC_ALL`, `LC_MESSAGES` then `LANG`, then on macOS the first
preferred language of the system settings (an app launched from Finder has no locale
variable), with its region: a region without a variant gives the base language
(`es_MX` gives Spanish). The
`language` setting takes BCP 47 tags (`en-US`, `fr-CA`), case ignored, and keeps `en` as
an alias so that existing files stay valid.

The entries of the choice lists of the settings are labelled by an `i18n::ChoiceMsg`
(one variant per enum of `config`, built from its `VALUES`); the value written to the
file stays the raw one. Language names come from `i18n/languages.ftl`, added to every
bundle so that a language reads the same in all of them (`Français (Canada)`); only
`auto` is translated. A test rejects a language file that defines one of these names.

Configuration errors are translated too: `ConfigError.detail` is an `i18n::ConfigMsg`
(boxed, to keep the `Result`s that carry it small), shown by `ErrorMsg::Config`, and
`ConfigError::text(lang)` prefixes it with the file name and line. A rejected value
carries an `i18n::ValueError`, a selector of the single `config-invalid-value` message,
so the parsers of the values (`Shortcut::parse`, `FontFeatureList::parse`...) return it
instead of an English string. The texts the application does not write, the detail of
the `toml` crate and of an `io::Error`, are inserted untranslated after a translated
prefix. The logs keep English (`Lang::EnUs`).

A hardcoded text is refused by the types. The display fields (`Banner.text` and
`actions`, `context_menu::Item.label`, `command_palette::Entry.label`, the title, message
and buttons of `dialog`, the texts of the search bar, the title and body of the
notifications) are an `i18n::UiText`, which only `i18n::text` builds from a message,
`UiText::user` from content the application does not write (tab title, program, theme
or font name, command, path) and `UiText::symbol` from a symbol (`×`); it reads as a
`str` and turns into a `String`, but no `String` turns into it, so a literal does not
compile there. egui's `Ui::label`, `button`, `heading`, `selectable_label` and `strong`
take any `&str`: `clippy.toml` lists them in `disallowed-methods` (CI runs
`cargo clippy -- -D warnings`), and the egui views call the wrappers of
`renderer/egui_layer/text.rs` (`Texts::show_label`...), which take a `UiText` styled through
`Style` (`weak`, `strong`, `small`...). A test scanning the code for literals was
rejected: false positives, and easy to get around. Key names of shortcuts (`Ctrl+T`)
stay English, as written in the `keybindings` file.

### Numbers and dates of the language: ICU4X

Numbers and dates follow the conventions of the interface language through ICU4X 2.4
(`icu_decimal`, `icu_datetime`, `icu_locale`), with its compiled data: the locale is
parsed from `Lang::tag()`. Each bundle gets a `FluentBundle::set_formatter` hook that
writes every `FluentValue::Number` with an `icu_decimal::DecimalFormatter`, built once per
bundle by its `intl-memoizer`, while the plural still selects on the raw number
(`1,234 lines hidden`, `1 234 lignes masquées`). Outside Fluent, `i18n::format_number`
and `i18n::parse_number` write and read the number fields of the settings
(`SettingsModel::set_lang`): a typed number takes the decimal separator of the language
or a point, and the group separator of the language is ignored (any space when it is a
space); a point that groups digits in the language stays a group separator. The file
always keeps the point. The separators are read from the formatting of a seven-digit
number, since `DecimalFormatter` does not expose its symbols. Durations
(`notifications::format_duration`) are Fluent messages, so their numbers and units
follow the language. `format_datetime` (`i18n::format`) writes a Gregorian date and time
(`FixedCalendarDateTimeFormatter`, medium date with hours and minutes), with no caller
yet: fixing the calendar and the field set leaves the data of the others out of the
binary. `icu_provider`'s `sync` feature makes the formatters `Sync`, as the bundles must
be. ICU4X was chosen over hand-written separators per language: CLDR data covers every
language added later, and Fluent's own `NUMBER` has no locale formatting in Rust. The
release binary grows by about 120 KB (36.98 MB to 37.10 MB).

### Command palette: `nucleo-matcher` and a recent actions file

The palette matches its query with `nucleo-matcher` (the matcher of the helix editor):
proven fuzzy scoring, smart case, Unicode normalization and the matched indices used
for highlighting. Recently run actions are kept in a state file
(`$XDG_STATE_HOME/graphene/palette-recent`), so they survive restarts and are shared by
every window; tab and pane entries are not stored since they do not outlive the
session.

### Notifications: a burst then a rate, limited on the UI thread

A program that loops on OSC 9, OSC 777 or the bell would make one call to the desktop per
notice. `[notifications.rate_limit]` allows a burst, then a steady rate (as Synapse does):
a minimum delay between two notifications would hold back two close messages. Each pane
has its bucket, so a looping pane does not delay the others; the badge and the attention
requests have theirs, for the window.

Past the limit, the pane keeps only its latest notification: a desktop notification
replaces the previous one of its pane, so the ones in between would not stay on screen
anyway. It is dropped when the pane is watched or closed. A late badge needs no queue, the
total is read again when it is due, and an attention request has nothing to catch up with.

The limit is applied on the UI thread (`notifications::limit`), not in the backends: it is
written once for Linux and macOS, also covers the attention requests, and keeps the
unbounded queue of the Linux thread short, so a `Close` does not wait behind late
notifications. A crate such as `governor` would replace a few lines of arithmetic without
the rule that keeps the latest.

### One egui layer per window

The egui views of a window (the help panel, the assistant panel, the boxes) share
one egui context: `renderer::egui_layer::EguiLayer` holds the `egui_winit::State`, the
`egui_wgpu::Renderer` and the frame, and runs one frame over the area the shown views
cover, each view drawing in the `Ui` it is given. Two contexts on the same window were
rejected: each would want the keyboard, the input method and the clipboard, and
`take_egui_input` drains the events of a single `State`. With one frame, egui moves the
focus between the views itself.

The layer lives as long as its window, since the tab bar is drawn by it (it was first
created only while one of its views was shown). The route of the window events stays a pure
function (`app::egui::egui_route`): presses and the wheel go to egui over the areas it
draws, the keyboard when it has it, so an egui view that has not been clicked does not
take the keyboard from the terminal. Another window (the export window of the block
export) builds its own layer.

### Settings window in a process of its own

The settings window is a process without shell nor multiplexer, with one window and its
own GPU context, kept single by a lock and a socket like the quick terminal. Rejected: a
second window in the terminal process which opened it (it would close with that terminal,
and the color preview would only reach it), a relay through the `--mux` server (absent for
local panes), and egui viewports (the application drives winit itself, without eframe).
The cost is a GPU start at each opening, about 0.2 s on the development machine (X11,
release build).

Bringing the open window to the front cannot rely on `Window::focus_window`: X11 window
managers only flag a window whose application asks by itself, so the request is sent as
made for the user (`_NET_ACTIVE_WINDOW`, source 2), and Wayland needs the activation
token of the process which asked, which winit only takes for a window it creates.

### egui for the whole interface, except the terminal grid

Two interface systems lived side by side: egui (settings, help, export) and a renderer of
our own (tabs, palette, menus, dialogs), with the text fields and styles written twice.
The whole interface moves to egui, one surface after the other; only the terminal grid
keeps our renderer. The models (keys, fuzzy search, line editing, dialog answers) stay
pure and tested, only drawing and layout move: rewriting them with egui widgets would
lose those behaviours. The window keeps handling the keyboard and the input method of the
modal boxes, before egui, which draws them and reports the clicks and the wheel. The
context menu is only painted by egui: the window keeps its pointer too, since a press acts
at once, outside to close it, and egui-winit drops a press in a layer it just created
before the pointer moved. A whole window fits in one egui frame: two passes per redraw never stop asking for frames.

The layer is permanent once the tab bar is egui's. The tab bar is only painted: the window
keeps its pointer, and `TabBarLayout` stays the single model of its geometry (terminal
size, hit tests, drags). Its shapes are tessellated apart from the views and painted
first, under the interface still drawn by our renderer. The pane title bars, the search
bars and the tmux cards follow the same way (painted from their layouts, under that
interface), so the active pane border and drop highlight stay over them. The banners, the
bubbles and the help of the hint mode are painted last by egui as well, so the renderer
draws no text of the interface any more. They stay readable over a modal box, between its
dimming and itself: painted over the whole box, a banner or a toast could hide its field.
The fonts come from the database
the glyphs already scanned: a second scan cost about 30 ms of startup. Budget of egui: at
most 10 MB more at rest, 10 ms more on the first frame and no extra redraw at rest.
Measured with the permanent layer and the tab bar (release, Linux X11, medians of 16
launches, window process): +6.6 MB (PSS 130.7 to 137.3 MB), first frame after shell
output within the noise (258 to 246 ms), no extra redraw at rest. With a cold GPU shader
cache (first launch after an install or a driver update), compiling egui's shader takes
about 45 ms: it is done on a thread while the rest of the window starts
(`egui_layer::precompile`), which brought the first frame from +54 ms to between -9 and
+14 ms of `develop` over three series, the spread between series.
Rejected: a dimmed background and a shared modal box in our renderer, quicker but to be
written again during the move.

egui has no font of the system: a character its fonts lack (CJK above all) would show as a
box, while our renderer draws it. A `FontProvider` of the layer asks cosmic-text for a font
holding it, the first time it is met. Color emoji are rasterized by cosmic-text through a glyph
rasterizer, as in the grid: egui's own emoji fonts are monochrome, and its color fonts
feature is off. Rejected: installing a CJK font when the layer is
created, several megabytes paid by everyone and one script covered.

### Help panel: a Markdown view of our own on `pulldown-cmark`

The user guide is drawn by a view of our own (`help::markdown`, `help::view`) on
`pulldown-cmark`, rather than by `egui_commonmark`, which the first version used.
`egui_commonmark` lays its tables out with no space between cells
(`item_spacing.x = 0`) and cannot wrap their text, so a table of the configuration
reference ran past the panel or cut its words; its copy button is a glyph the interface
font may lack; and its highlight of the search needed its `regex` feature, which pulls
`fancy-regex`. Our view shares the width of a table between its columns by what each
needs (a word is never cut, a code word only after its punctuation), draws its icons,
and highlights byte ranges given by the search. Cost: the code of the blocks the guide
uses (headings, paragraphs, lists, code, quotes, tables, rules), and no images, which
the guide does not have. It also frees the panel from following `egui_commonmark`'s
egui version.

The files of the repository keep no `{#anchor}`, which GitHub would show:
`help::guide::with_anchors` adds ` {#slug}` after each heading when a page is first
parsed, the slug computed as GitHub does (lowercase, punctuation dropped, spaces as
`-`, `-1`, `-2` for repeats), so the links between pages (`configuration.md#font`) work
in the panel as on GitHub. The headings are found by `pulldown-cmark`, so that a line
of a code block that looks like a heading is left alone.

The search of the guide finds its matches itself, over every page, accents ignored
(`ecran` finds `écran`), and gives the view the bytes to highlight. The characters
are folded by `unicode-normalization` (canonical decomposition, combining marks
dropped) rather than a table of accented letters, which
would miss those of the languages to come. A match is placed in the bytes of the page
the way the view places its own, from the start of each text event, so its highlight
falls on the text shown, inline code included.

The pages are embedded with `include_str!` from a list written by hand, like the Fluent
files, rather than by a build script; a test checks that it covers exactly the files of
each `docs/<lang>/`.

### Help panel: a light and a dark palette of its own

The help panel is read for long stretches, so it gets the colors of a document rather
than those of the terminal: two palettes of its own (`help::theme::LIGHT` and `DARK`),
warm off-white and blue-gray, set on the panel's `Ui` only. Taking the terminal's egui
visuals would tie the reading comfort to a color scheme chosen for a shell; letting the
panel change the whole window would change the dialogs too. By
default the panel follows the terminal's appearance; a button of its header switches
it, and the choice is kept in `help.json` (`panel_shade`) rather than `config.toml`:
it is a state of the panel, like its width, not a setting to write by hand. A test
holds every text color of both palettes to WCAG AA against the backgrounds it is drawn
on (AAA for the body text). Cost: egui's popups and tooltips take the style of the
context, not of the `Ui`, so the menu of pages gets the panel's colors through its
`popup_style` and the tooltips keep the terminal's.

### Version log: icons drawn from egui shapes, entries drawn by the guide's engine

The version log marks each kind of change with an icon on a colored badge. The icons are
`egui::Shape`s computed by a pure function (`help::whats_new::icon_shapes`, from the kind,
a rectangle and a color), not glyphs or image files. A glyph depends on what the
interface font holds (the help header already draws its icons for that reason), an image
would be a second asset to scale and to recolor for both shades, while shapes follow the
badge size and the palette for free, and a test can check what they draw (the number
and kind of shapes, their bounds inside the badge, a single color). Cost: eight small
hand-made drawings, kept simple (two crossed diamonds for the star, a zigzag line for the
bolt) because egui fills convex polygons only. The colors are the `hues` of the panel
palettes, each held to 3:1 against the background by a test (the icon is the background
color on the badge, so the one ratio covers both).

The entries are inline Markdown (the `check` of `scripts/changeset.mjs` limits them to
that), and the page draws them with the guide's own engine (`markdown::Document::parse`,
`View::paragraph`) rather than a second, lighter renderer: links, code and emphasis look
and behave exactly as in the guide, and a link goes through the same `HelpPanel::follow`.
A test reads every entry of the embedded journal and requires a single paragraph.

The date of a version is written by a new `i18n::format_date` (date only, medium length)
rather than `format_datetime`: a version has a day, not a time, and the latter would show
`12:00 AM`.

### Settings icons: a subset of Phosphor, embedded

The sections list draws its icons from Phosphor Regular (MIT), reduced to the glyphs used
(6 kB, `assets/fonts/phosphor-subset.ttf`) and installed as an egui family of its own.
`scripts/subset-icon-font.py` rebuilds it from the official `@phosphor-icons/web` package,
with the Python standard library alone. A crate such as `egui-phosphor` was left out: it
embeds the whole font and ties its version to egui's. Drawing the icons with egui shapes,
as in the version log, was left out too: more code and a less even look for so few icons.

### Launches: a `Binding` next to `Action`

Shortcuts and palette entries also open a layout or a pane of a profile, which are named
after files. Giving `Action` a name would have cost it `Copy`, used everywhere. A shortcut
maps instead to a `Binding`, an `Action` or a `Launch(String)` (`src/input/keybindings.rs`),
and only the places that run launches see it: `Keybindings::action` still answers actions.
A name without file is not a configuration error, the file may come later: it is reported
when the shortcut is pressed.

The export window saves through `rfd` (MIT), with its default features: the XDG desktop
portal then `zenity` on Linux, `NSSavePanel` on macOS. Calling the portal and AppKit
directly was rejected (two implementations to maintain), as was a path field in the
window. Without a portal or `zenity`, `rfd` answers like a dismissed dialog and only logs
the error, so Graphene cannot report it: the installation page states the need.

The assistant panel is drawn in the same egui layer as the help panel, the two laid out from
the width of the window alone (`assistant::panel::layout`): side by side, or sharing one
area with tabs, without any state to restore. Its preview scrolls with the conversation and
only the question field stays at the bottom: in a bottom panel, a long preview hid **Send**.
Like the help panel, resizing it resizes the panes during the drag. The conversation is in
the pane and is taken out of it for the frame that draws it, since the panes being drawn
borrow the workspace.

An answer is drawn by Graphene from the events of `pulldown-cmark`, with its own blocks
rather than those of the guide (`help::markdown`), which follow its search and take the text
as trusted. `egui_commonmark` was rejected: it needs another version of egui. A command is
inserted with the paste of the pane of the conversation alone, after `answer::insertion`: the
shell must be at its prompt as told by its integration, without control characters, and on one
line unless bracketed paste is on. Only a fenced shell block received whole has **Insert**,
so a half-streamed or truncated command is never offered.

### Hidden characters: the command is refused, not cleaned

A bidirectional control or an invisible character makes a command read differently from what
it holds, and an answer may repeat what a program printed. `answer::insertion` refuses it
first, so the reason does not depend on the shell; the panel writes each one as `<U+XXXX>`,
in the block and in what **Copy** takes. Removing them was rejected: what would be inserted
would still not be what the model wrote. The rule is in `input::hidden`, for any text the user
did not type: the commands of the assistant, the snippets (personal ones too) and the Insert
action of the hints. A refused snippet or hint shows an error toast with an excerpt: a modal dialog
would interrupt typing, and the log alone would make the action seem to do nothing. The
clipboard is not concerned.

- bidirectional controls and most default ignorable code points are always refused;
- U+200C and U+200D pass between two characters beyond ASCII which are not joiners (emoji,
  Indic and Persian scripts);
- a variation selector passes after a character beyond ASCII which is neither a selector nor a
  joiner, or before U+20E3 (keycaps);
- control characters keep their own rule, and non-ASCII spaces show as blanks.

Accepted consequences: subdivision flags (tag characters) and a Persian U+200C at the end of a
word are refused. The list is written in the module: `unicode-normalization` and
`unicode-width` do not give `Default_Ignorable_Code_Point`.

## Configuration

### Configuration parsed key by key

`config.toml` is read as a TOML table, key by key, rather than deserialized at once
with `serde` and `deny_unknown_fields`: one invalid value or unknown key must not
discard the rest of the file. `serde` still deserializes each value. A missing key
takes its default, an invalid one keeps its previous value (the default at startup,
the applied one on hot reload) and is reported with its line in the log and the error
banner; only a TOML syntax error ignores the whole file. Themes are read the same way,
on top of `graphene-night`.

### Light/dark appearance from the XDG desktop portal

winit 0.30 documents `Window::theme` and `ThemeChanged` as unsupported on X11 and
Wayland, so the appearance comes from the XDG desktop portal
(`org.freedesktop.portal.Settings`, `org.freedesktop.appearance` `color-scheme`) through
`zbus`, on a dedicated thread that reads it then listens to `SettingChanged`. The
thread only runs when the configuration sets both `theme.light` and `theme.dark`; with
no portal or no preference, `dark` is used.

The `contrast` key of the same namespace is read and watched with it. When it asks for
high contrast, the built-in high contrast theme of the scheme replaces `theme.light` or
`theme.dark`. A theme picked in the menu or the settings goes over it until the
appearance changes, through a flag in memory: saving it would keep the high contrast
theme away after the user forgot the choice. Rejected: keeping the high contrast theme
and explaining why the picked one does not show.

### Editor context from the shell hooks: raw `env` signals

Opening a clicked path needs the `PATH`, `VISUAL` and `EDITOR` of the shell that ran the
command, and the directory it ended in (`cd x && ...`). The hooks send them in the pane's
output (`env`, and a second `cwd` before `end`), so a reattached window gets them back
from the journal, with no change to the protocol, and older windows ignore them. The
values are raw, not base64, to start no process per command; one holding a control
character is not sent. Rejected: starting an interactive shell to read `$EDITOR` (slow,
reloads the whole configuration), and adding fields to `start` (an older window would no
longer decode the command line). Without the integration, the environment of Graphene is
the fallback.

### Opening a file: command lines without a shell

The command of a rule, `VISUAL` or `EDITOR` is split with `shlex` and `{file}`, `{line}`
and `{column}` are replaced in each word afterwards, so a file name shown by a program
cannot run anything. The line syntax of the editors known by name is built in; an unknown
one gets the file only. Rejected: running the command through `sh -c`.

### Paths checked on a thread of their own

A path is underlined only when it names a file, which takes a `stat`. It runs on the
`path-lookup` thread, for the hovered word only, and the underline appears with the
answer. Rejected: `stat` in `Session::update_hover`, fast on a local disk but freezing the
window on a broken network mount. Also rejected: checking the whole screen, which would
read the disk on every output.

### Triggers in their own file

Triggers live in `triggers.toml`, not in `[[trigger]]` tables of `config.toml`: its
editing code (`ConfigEdit`, completion of the defaults, pruning) only knows tables of
keys, and would have had to learn arrays of tables. A built-in trigger is written by its
name (`preset`), its pattern is not copied: it follows the version of Graphene.

### Two passes of the trigger scanner

The triggers that notify or bookmark are searched twice. After each read, the screen of the running
command down to the cursor line: a password prompt ends with no newline and is notified at
once. On the `end` signal, the whole output, history included: it catches the lines that
left the screen between two reads, without counting lines. A match seen twice does nothing
more, each trigger acting once per command. Following the last line searched is wrong once
the history of the live grid is full (alacritty does not count the dropped lines), and
searching the raw bytes would see escape sequences and overwrites.

The replay of a journal is not a separate pause: the timeline already knows it replays
(`set_replaying`), and a match then uses its trigger up without a notice or a bookmark,
so a running command is not notified again after a window attaches back, and a removed
bookmark does not return.

The `triggers` benchmark reads the `cat` recording in 4 KiB reads: 1.5 ms without
triggers, 3.2 ms with the four built-in ones, about 80 µs per read. The cost follows the
number of reads, not their size, and ends for a trigger once it has matched.

### Highlights computed at drawing

The highlights of the triggers are not stored: each new frame searches the logical lines
of the output it shows (`triggers::highlights`). A reloaded `triggers.toml` thus applies
to the whole history at once, and nothing is searched again as output arrives beyond the
rows on screen. A `Searcher` per trigger over the history would search the whole live grid
at each read. The generation of the set is in the key of the cached frames.

Logical lines are searched one at a time (`search::find_in`, also used by the history
search): the regex engine of the terminal stops at the first line that does not match when
every alternative of a pattern is anchored with `^`.

## Project tooling

### Changesets: own Node.js script

Each change is described for the users in its own file (`.changeset/`), since commit
subjects are written for developers and give one line per pull request. The author gives
the nature of the change (`breaking`, `removed`, `feature`, `deprecated`, `change`,
`performance`, `security`, `fix`, `none`), which decides both its section and the version:
in 0.x, a minor version for `breaking`, `removed` and `feature`, a patch for the others.

No existing tool does this for a single crate: changesets (npm) has fixed Major / Minor /
Patch sections and only knows `package.json`, Knope gives a patch version to a feature in
0.x, and Sampo orders the sections by appearance and leaves the version level to the
author. `scripts/changeset.mjs` only uses the Node.js standard library: it needs no
`package.json`, lockfile or `node_modules` (the only ones are those of the
[site](#site-of-the-user-guide-astro-starlight)).

The version of `Cargo.lock` is replaced in the text rather than with `cargo update
--workspace`: it is a single line, and `--locked` in CI already rejects a lockfile that
does not match `Cargo.toml`.

### Changelog: TOML source, generated Markdown, TOML changesets

The application shows what changed after an update, in the language of its interface, so
the changelog is data before it is a document. `changelog.toml` (at the root, so that
`include_str!` finds it without build configuration) is the source: each entry has its
type, the pull request or commit that added it, an optional page of the user guide, and
its English text. A version also has a short summary in the five languages, grouped by the
same types, whose points merge several entries and so have no pull request. The application
shows the summary alone, with a link to the release on GitHub for the detail, and does
not read the entries: a version may hold dozens of them, which hide what matters.
`CHANGELOG.md`, in English, is generated from it by `changeset.mjs release` (and `render`),
and says so in its first line.

The changesets and the detail are in English only: translating every change in each pull
request cost more than it brought, since users read the summary, which is translated once
per release.

Alternatives that were not kept:

- **A Markdown file per language read by the application**: the type of an entry would be
  found by recognising the translated title of its section, and the pull request links
  removed by pattern. TOML gives them as fields.
- **A Markdown changeset** (the type in a front matter): one more hand-written parser. The
  TOML changeset has its fields as keys, and a mistyped key (`en_`) is an error.

The script reads and writes a fixed subset of TOML (strings, integers, `[[versions]]`,
`[[versions.summary]]` and `[[versions.entries]]`) instead of depending on a parser, to stay without `package.json`.
A test has the `toml` crate, which the application uses, read what the script wrote, so
the two readers cannot drift apart. The texts are written on their own lines inside `"""`,
which adds an end of line that the readers trim.

### Translations: a local script, no AI and no stored state

Tests catch a missing message or page, not an English text changed without its
translations. `scripts/translations.mjs` compares the sections of `docs/en/` and
`README.md` and the messages of `en-US.ftl` between the base branch and the working tree,
lists them for the author of the ticket to translate, then checks that each translation
changed too. It does not judge the translation.

Rejected: hashes of the English text stored in each translation (they also catch old
delays, but every file would carry metadata to maintain), a call to an AI API from the
script (a key and a cost, while the agent of the ticket can translate) and a CI job (the
check runs before the commit, on the machine of the author).

### Dependency audit: `cargo-deny`

One tool covers the security advisories, the licenses, the sources and the duplicate
versions, where `cargo-audit` only covers the advisories. Any RustSec advisory on a direct
or transitive dependency blocks, unmaintained crates included; duplicate versions only
warn, since they mostly come from dependencies Graphene does not control.

Only the released platforms are audited: the Windows and wasm crates of `Cargo.lock` are
never built. The allowed licenses are the permissive ones, plus MPL-2.0
(`nucleo-matcher`), whose copyleft stops at its own files, and the licenses of the fonts
embedded by egui (OFL-1.1, Ubuntu-font-1.0). The icon font of the settings (Phosphor,
MIT) is a file of the repository, not a crate: cargo-deny does not see it, and its license
(`assets/fonts/LICENSE-PHOSPHOR`) is shipped in the packages by hand.

The audit has its own workflow, apart from `ci.yml`: it is the only one with a schedule and
with the right to write issues, given to its `open-issue` job alone. cargo-deny is the
prebuilt release binary, pinned by version and SHA256 like `appimagetool` in
`release.yml`: `cargo install` would compile it on every run, and `cargo-deny-action`
builds a Docker image on every run and only writes to the log, where the job summary and
the issue need the report. Only the weekly run opens an issue: a pull request already
shows its failed check, while nobody watches the scheduled runs.

### Window effect: two textures

A window effect reads the scene, and wgpu cannot read the target of the pass it writes:
the scene is drawn into a texture, the effect writes a second one, which is copied to the
window. A single pass reading its target is impossible, and `copy_texture_to_texture` at
the end needs `COPY_DST` on the surface texture, which is not always there.

The hidden theme takes the built-in `crt` instead of rects of its own, only while
`effects.window` is `off`: a choice of the user wins, even a broken file, which then
shows no effect at all.

### Cursor effects: one shader contract

A cursor effect is a WGSL fragment function drawn over the active pane, with a common
uniform and vertex shader put before it. The built-in effects use the same contract as
the user shaders: they are its examples and its tests.

A user shader is compiled in a wgpu validation error scope, and its error line is counted
back from the prefix. A file that cannot be read or compiled leaves no effect: keeping the
last pipeline that worked would show something the file on disk no longer says. What a
user shader draws is unknown, so it is painted on every frame, but only redrawn with the
activity of the window unless `animated` asks for more.

A cursor effect costs nothing when no effect runs: the pipeline is only built when the
configuration asks for one. A trail effect was built then removed after trying it.

`glide` and `fade` replace the cursor instead of adding to it: the scene then leaves its
shape out. A block cursor is part of the colors of its cell, which a shader painting over
the pane cannot fade without hiding the character: `fade` keeps the block baked in the
captured frame and the scene blends the two colors of the cell with the blink opacity.
`fade` makes the cursor blink whatever its style says: without a blink it would show
nothing, and cursors do not blink by default.

### Shortcut sequences and modes: one tree, no ambiguity

The shortcuts are a tree of keys: a single shortcut is a leaf of the first level, a
sequence a path of branches. Both live in one structure, so a conflict is seen when an
entry is inserted. A key that is both a shortcut and the start of a sequence is refused
(the longer entry is dropped and reported) rather than resolved by a timeout: the first
key would otherwise be delayed or lost. A user frees it with `"none"` first.

A tree leaf is a `Command`: what an action or a launch does, entering a mode or leaving
it. Modes are not an `Action`: they are named by strings of the file, and `Action` stays
`Copy` with a fixed list.

### Providers of the assistant: all or nothing

Everywhere else an invalid value of the configuration falls back key by key. A provider of
`[ai.providers.<name>]` does not: without its `base_url` the content would go to the public
API, and without its `preview` it could leave unseen. One invalid value ignores the whole
provider, or keeps the one before a reload. For the same reason an `ai.provider` that names
nothing gives no provider rather than another one.

### System keychain: one crate per platform

The secrets go through `secret-service` 6 on Linux and `security-framework` 3 on macOS,
behind the `Keychain` trait. The `keyring` crate covers both, but its Linux backend depends
on `zbus` 5, a second copy next to the `zbus` 6 of Graphene. `security-framework` brings a
second `core-foundation` on macOS, next to the one of winit.

The session with the Secret Service is encrypted (`EncryptionType::Dh`): the bus and its logs
only see encrypted values. A `Secret` does not show its value with `Debug` and has no
`Display`, so neither a log nor an error can quote it by accident.

An unlock dialog the user closes is a locked keychain, not a failure: nothing is retried.
Writing replaces the item that reading returns, whichever collection it is in, so an older
copy never hides the new value.

### Assistant APIs: `ureq` and no SDK

There is no official Rust SDK for all the accepted services, and both formats come down to one
JSON request and one stream of server-sent events: `ureq`, already used by the update check,
on a thread per request. The Anthropic requests use the API version `2026-10-21`, which refuses
`temperature`, `top_p` and `top_k`: none is sent.

- No limit on the whole request, which would cut a long answer: 10 s to connect, then 120 s
  for each read.
- No redirect is followed, so the key and the content only reach the configured host.
- The header of the key (`auth`) is separate from the format: compatible services
  expect either `Authorization: Bearer` or `x-api-key` with any of them. Unset, it is the
  usual one of the format, so that existing files keep their behaviour.
- Configured headers (`headers`) replace those Graphene sends under the same name, and are
  merged before the request is built, since `ureq` adds a repeated header. Those carrying a
  credential are refused in clear, as `api_key` is. A table of names and values is used rather
  than an array of `name`/`value`/`secret` entries, which would let a secret sit in the file.
- Secret headers are only names in the file (`secret_headers`). Their values are keychain
  entries under `<provider>/<header in lowercase>`, which no key account can be since a
  provider name holds no `/`. A missing one stops the request before it is sent, and one of
  the authenticating headers makes the key optional. The settings never read a value back.
- `{session_id}` is a UUID v7 kept by the conversation of the pane: services may ask for an
  identifier stable over a conversation, which a fixed value cannot give.
- No proxy of the environment is used to reach this computer.
- An error body is masked, the key removed, then cut at 500 characters. The logs only get the
  kind of the failure, since a server may quote the request.

### Running a proposed command: the shell puts the typed line aside

**Execute** is a click of the user: the assistant runs nothing. The command must run alone
even when a line is half typed, and Graphene cannot read that line reliably from the grid,
so the shell integration handles it (`timeline::run`):

- Graphene sends a private sequence only. The script saves the line, empties it, leaves vi
  command mode and answers `stashed`; the command is pasted and entered only then. A shell
  which does not answer (binding removed, continuation line, pager) is sent nothing to run.
- Scripts offer it with `prompt;run`, so a shell started by an older version, without the
  binding, has the button disabled. Without it Graphene never runs a command: it cannot
  tell whether something is typed.
- zsh restores the line in `zle-line-init` and fish on `fish_prompt`. readline cannot be
  filled before it reads, so bash says `prompt;restore` and Graphene answers with a second
  sequence once bracketed paste is on, which is readline reading. bash therefore offers to
  run only with bracketed paste.
- `Ctrl+U` and the kill ring are not used: their meaning depends on the keymap and they
  would replace what the user killed.
- A command block of its own, outside the shell, was rejected: the command must run in the
  user's shell, with its directory and variables.

Running a block in its directory (`rundir`) uses the same emptied line: the path is pasted
on it, and a second widget goes there for one command. Rejected: a `cd … &&` prefix, which
shows and moves the shell; a subshell, which loses the variables the command exports; a
path read by the widget from the terminal, fragile in fish; a temporary file, out of reach
of a remote shell. Limits: readline does not expand the prompt again after a `bind -x`,
so bash keeps showing the directory left, in the block too, though the block records the
right one; zsh runs no directory hook (`cd -q`), so `direnv` does not load the
environment of that directory, while fish runs the handlers watching `PWD`. The SSH
package grew past 64 KiB of its test bound, now 96 KiB, still well under the 128 KiB
Linux allows one argument.

Limits: keys typed while the command runs come after the restored line; if the window is
closed while bash holds the line, it is asked back at the next prompt seen live.

### Commands of the assistant: checked, not trusted

A command such as `claude` can read files and run programs. Graphene only uses it when it can
take that away, and checks that it did:

- Claude Code runs with no tool, no MCP server, no setting and no slash command. Its first
  event lists its tools and servers: anything but two empty lists kills it, and so does an
  answer which comes without that event.
- A version older than the one checked is refused, since the guarantees depend on it.
- It works in an empty directory, removed after, and gets the conversation on its standard
  input: arguments are visible in the process list. Only the fixed system prompt is one.
- It runs in its own process group, killed on cancellation and at the end of the request.
- `--bare` is not used: it ignores the connected account and needs an API key.

It adds by itself the e-mail of the account, the working directory, the system, the shell,
the model and the date, which no option removes: `Provider::additions` lists them for the
preview.

Codex has no option which removes every tool, and no event listing them:

- Its tool features are turned off, and it gets a permission profile which only reads the
  basic system files. `-s read-only` is not enough: `apply_patch` then confirms a guessed
  line of any file.
- The first item which is not a message, a reasoning or a warning kills it.
- It takes no system prompt: ours leads the text. It adds its own, of several thousand
  tokens, which the preview tells.
- It is refused on macOS, where this was not checked.
- An ignored test replays tool calls against the installed `codex`, with a fake server and an
  empty home, so without an account: run it before each release.

### Images of the assistant: PNG in memory

An image is decoded then encoded again as PNG when attached, which drops its metadata, and
is only kept in the draft and in the messages of its pane. Its type has no `Debug`, and long
base64 runs a server echoes are hidden from error details, which are logged.

- Only PNG files are read: the `png` crate is already there, and screenshots are PNG. A
  clipboard image arrives as pixels.
- Limits: 4 per question; 16 and 20 MiB per request, the history included; 2576 pixels on the
  longest side (the largest a model reads without scaling it down itself); 5 MiB each.
- The HTTP APIs get them in the message, before its text. Claude Code gets one structured
  user message (`--input-format stream-json`) on its standard input, with the same
  restrictions. Codex only takes files (`--image`): they are written with mode 0600 in the
  private directory of the request and removed with it.
- Secrets cannot be masked in pixels: a question holding images never leaves by itself, the
  preview shows them and says so.
- A model without **Accepts images** gets none: the sending is refused until they are removed.
- winit gives no position of a drop: the keyboard focus, not the place, decides whether a
  file dropped on the window goes to the assistant or its path to the terminal.

### List of models: only on a click

`Api::models` asks `<base_url>/models` (`/v1/models?limit=1000` for Anthropic, whose pages
default to 20) with the headers and the key of a request, on the `assistant-models` thread. It
is never asked by itself, so that nothing leaves the computer without an action of the user, and
the model can always be typed: not every server has a list. A command has none, so its hint
only says which names it takes.

### Local or remote: ask Ollama

An API on a local host is local, except that Ollama also serves remote models from
`localhost`: those named `:cloud` or `-cloud`, and those `GET /api/tags` gives a
`remote_host`. Every doubt counts as remote (no answer, model not listed, no list on a server
that says it is Ollama), since the cost is only a preview. A local relay to an external
service cannot be detected: `preview = "always"` is there for it.

### The model is chosen beside the provider, not a provider per model

A provider is an access (address, key, headers); duplicating it for each model would copy
those and its keychain entries. It keeps one default `model` and may list others
(`[[ai.providers.<name>.models]]`), and the panel picks a `Choice` of provider and model.
What depends on the model is keyed by that choice: whether the content leaves the computer
(Ollama serves local and remote models) and the history shown before a sending, since the
new model never received it. Which model reads images is declared by the user: compatible
servers do not announce it reliably.

### Site of the user guide: Astro Starlight

The site is built by Astro Starlight in `site/`, an npm project the Rust build does not
depend on. Starlight gives the language selector, the light, dark and automatic themes, the
navigation and the search. A generator written in Rust (themes, translations and search to
write) and Zola were rejected. Its pages are copies generated from `docs/<lang>/` at each
build, never committed: the application embeds the same files, which keep no front matter
and links between files.

It is deployed to GitHub Pages by `pages.yml` from `main`, which holds the latest release
and its hotfixes, so that the site has its own updates, apart from the versions of the
application. The download page and the package repositories stay those of the latest
release. Deploying `develop` would document features nobody has yet; deploying the tag of
the latest release would make a fix of the site wait for a release.

### apt repository: indexes on Pages, packages on the releases

A Pages site is limited to 1 GB, so it only holds the indexes. A flat repository made of
release assets was rejected (the `latest` address changes at each version, and releases
have no subfolders), as was an absolute URL in `Filename:`, which apt appends to the
address of the repository. A mirror list (`mirror+https`) with a `type:index` and a
`type:deb` mirror does it, checked with apt 2.8: the redirections of GitHub are followed,
and a package which differs from the index is refused. The indexes are built in a job of
`pages.yml` apart from the site, which runs third-party npm packages.

### dnf repository: packages addressed by `xml:base`

The rpm metadata sits on Pages too, and `createrepo_c --baseurl` gives each package the
download address of the releases as its `xml:base`, which dnf follows. Both the packages
(`gpgcheck=1`) and the metadata (`repo_gpgcheck=1`) are checked with the repository key.
zypper ignores `xml:base`; a `mirrorlist=` pointing to both addresses could work around it,
but it has not been tried on openSUSE, which therefore keeps the manual `.rpm` download
rather than a documented repository that may not install.

### Homebrew: a cask in the project's tap

A cask installs the released `Graphene.app` from the `.dmg`, where a formula would build
from the source and give no application. It lives in `marmotz/homebrew-tap`, published by
the release workflow with a deploy key limited to that repository. The app is not
notarized and Homebrew keeps the quarantine flag: the caveats say how to allow it, rather
than removing the flag for the user.

## Mac shortcut symbols: a font embedded on macOS

egui's proportional fonts lack `⌃`, `⌥`, `⇧` and the arrows (`⌘` alone is in its emoji
font), and the system sans-serif face put in front of them is not sure to have them either:
the settings and the cheat sheet would draw boxes. JetBrains Mono Regular
(`assets/fonts/`, OFL, already the font of the tests), which has them all, is embedded in
macOS builds as the second proportional font, and its license shipped in the macOS package.
A system font (Menlo) was rejected: its coverage cannot be tested outside a Mac. The
renderer (palette, menus, tips, key help) keeps the system fonts, which cosmic-text falls
back through; a test of the macOS CI checks them.

## Moving tabs between windows: through the server

The server owns the PTYs, so a window that gives panes away asks it to (`MovePanes`, see
[multiplexing](architecture/multiplexing.md#moving-panes-between-windows)). The panes
first become a detached window: a failure after that leaves them recoverable, and a new
window takes them with `--attach` as any other. A direct dialogue between windows was
rejected (a second IPC channel), and so was an internal `graphene ctl` (subject to the
remote control settings).

## Tab icons: a closed list of glyphs of the icon font

The icon of a tab is one of a closed list (`TabIcon`), each with a stable name written in
sessions, chosen from the name of the foreground program. Its glyph comes from the Phosphor
subset already embedded for egui, so no new dependency or font. Free glyphs or images per
tab were rejected: they would need the whole icon font or files to load.

## Tab colors: the ANSI colors of the theme

The six named colors of a tab are the ANSI colors 1 to 6 of the window's theme, so every
theme, imported ones included, has them without a new key. A key per tab color in the themes
was rejected: every theme would have to be completed. The title keeps the theme's text color,
and the tint behind it is weakened until it stays readable, whatever the free color chosen.

## Tab group drag: the gap nearest to the dragged tab

With group labels, the elements of the bar no longer share one size. A dragged tab goes to
the gap between elements whose place is nearest to its own start, which with tabs only is
the slot under its center, as before. A collapsed label adds a place at its middle, which
joins the group. Testing the pointer against element rectangles was rejected: a label is
narrower than the dragged tab, which could then not reach the places around it.

## jq steps of the output filter: `jaq`, inside the process

- The `jaq-core`, `jaq-std` and `jaq-json` crates run the jq programs. Running the `jq` of
  the system was rejected: it is not always installed, and it would start a program at
  each keystroke.
- A stack overflow cannot be caught and would abort the terminal with all its panes, so
  definitions which call themselves are refused before the program runs (a definition
  only sees itself and the earlier ones, so this covers every user recursion), the nesting
  of the input is bounded and the `filter` thread has a large stack. Built-ins built on
  recursion, fed with huge values, remain able to overflow it.
- A program which writes nothing cannot be interrupted: it keeps the `filter` thread busy.
  A process which could be killed was not worth its cost and its packaging constraints.
- `jaq_core::unwrap_valr` is not used: it exits the process on `halt`.

## Watching files to rerun a block: `notify` and the `ignore` crate

- The `.gitignore` rules are read with `ignore::gitignore`, as `ripgrep` does, instead of
  rules of our own. Its directory walker was not used: the watch needs the answer for the
  path of each event too.
- On Linux each directory which is not ignored has its own non recursive watch: a
  recursive one would spend inotify watches on `target/` or `node_modules/`, up to the
  limit of the system. FSEvents on macOS is recursive at no cost, so the events are
  filtered there.
- The watched command runs in the shell, like a single rerun, rather than in a process of
  its own: its output is a block and it has the environment of the user.
- A single block is shown for the runs by removing the run before, its bytes included in
  the journal, rather than writing the new output into the old block: a finished block is
  frozen in a terminal of its own, and the journal could not replay such a rewrite.

## Comparing two blocks: the `similar` crate

- The line diff and the diff of the characters of a modified line come from `similar`,
  rather than from a Myers algorithm of our own. It also takes a deadline: past 2 seconds
  the comparison is approximate instead of blocking.
- Replaced lines are paired in order, without searching the closest one: a pair whose
  similarity is below 0.4 is shown as a removal and an addition.
- Noise (dates, durations, identifiers) is replaced by one character in the keys the diff
  compares, never in the lines: the characters are diffed on the keys too, then mapped back.
  The patterns are built in (`timeline/compare/noise.rs`), with no setting.

## Comparison tabs outside the workspace

- A comparison is a view of the window (`app::compare`), not a tab of the `Workspace`: a
  `Tab` is a tree of panes, and one without a PTY would have reached the saved session, the
  multiplexing server and tmux, for tabs which are not reopened. The bar draws them after
  the others and reports them apart (`TabBarHit::Comparison`).
- A comparison copies both blocks when it opens, so it does not depend on their pane.
