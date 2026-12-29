# Multiplexing protocol

Part of the [architecture](../architecture.md).

`mux::protocol` is the wire format between a window and the `graphene --mux` server
(design: `backlog/features/multiplexing/technical.md`). The server (see
[Multiplexing server](#multiplexing-server)) and the windows (see
[Remote panes](#remote-panes)) use it.

- Frame: `[u32 length][u8 type][payload]`, little-endian, the length counting the
  payload only, at most `MAX_PAYLOAD_LEN` (80 MiB, room for the replay of a 64 MiB
  journal). `FrameDecoder` cuts frames out of a stream read in pieces of any size;
  `read_frame` / `write_frame` work on blocking streams.
- `FrameDecoder` moves a cursor over its buffer instead of removing each frame, so a
  batch is decoded in linear time. Once no complete frame is left, it drops the bytes
  already returned in one go, and gives back the memory a big frame took (it keeps at
  most 256 KiB, unless the incomplete frame is larger).
- `ClientMessage` (window, or `graphene ctl`, to server) and `ServerMessage` (the other
  way) each have their own type bytes. Control messages are JSON, one struct per message with
  `#[serde(default)]`: unknown fields are ignored, missing ones take their default.
- `Input`, `Output`, `Replay` and `Patch` are raw: little-endian `u64` header fields
  (pane, offsets, `truncated`) then the bytes, so the pane stream is never encoded.
- Requests that need an answer carry a `request` number echoed back: `Spawn` ->
  `Spawned` (the new `ServerPaneId` or the error), `QueryForeground` -> `Foreground`,
  `QueryCwd` -> `Cwd`, `Control` -> `ControlReply`, and from the server to a window,
  `Command` -> `CommandDone` (see [Remote control](#remote-control)). `Watching` (server to
  window), `Event` (window to server) and `ControlEvent` (server to `graphene ctl`) have no
  answer. `CreateWindow` is
  answered by `WindowCreated`, `ListDetached` by `Windows`.
- Frozen for life: `Hello` (type `0x01` both ways, `{"version","handoff_format"}`) and
  `Upgrade` (type `0xFF`, `{"exe"}`). Their exact bytes are fixed by tests, so any
  window can ask any older server to hand over to a newer binary. Everything else may
  change between versions.
- `ServerPaneId` and `WindowId` are the server's ids; windows keep their own `PaneId`
  and map it to the `ServerPaneId`.
- UUIDs (v7) are the ids meant for the user, never used to address a message. The server
  draws the one of a window at `CreateWindow` and the one of a pane at `Spawn`, and gives
  them in `WindowCreated`, `Spawned` and `Attached` (nil from a server older than them).
  They last as long as the window or the pane, through detach, attach and handover. The
  window draws the one of a tab (`workspace::Tab::id`), which follows its `TabSnapshot`
  in the layout blob and the saved session; a snapshot without id gets a new one.

## Pane journal

`mux::journal::Journal` keeps the raw output of one pane on the server, what `Replay`
sends to a window that attaches. Offsets are absolute since the creation of the pane
(`start()` is the oldest byte kept, `end()` the offset of the next one).

- `trim(offset)` (from `Trim`) forgets the bytes before `offset`, the start of the
  oldest block the window keeps. A stale offset does nothing.
- Hard cap `JOURNAL_CAP` (64 MiB), attached or not: past it, the journal forgets the
  excess and up to the first `\n` after it (the excess alone when no `\n` follows),
  and is marked `truncated`, so the replay resets the terminal first. A later trim
  clears the mark, since the window trims at a clean block start.
- `patch(start, end, bytes)` (from `Patch`) replaces a range of the journal; the
  bytes after it move by the change in length, and the window shifts its own byte
  count by the same amount. A range already forgotten, in whole or in part, still moves
  the bytes after it (what is left of it is forgotten too), so both sides keep naming
  the same bytes; a range past the end is refused.
- `keep(ranges)` (from `Keep`, the whole list each time) names the ranges to hold on to,
  those of the bookmarked blocks. When `trim` or the cap forgets one, it is copied to a
  kept `Segment` first, and a cut in the middle of one is pushed back to its end. So the
  journal is its segments, with holes between them, then the continuous range. Segments
  take at most half the cap (the oldest goes first) and count in it: the total never
  passes `JOURNAL_CAP`. A range already cut, or larger than that half, is forgotten
  like the rest. `patch` does not touch the segments: it works on the latest output.
- `read_from(offset)` / `replay()` return a `JournalSlice` (`from_offset`, `truncated`,
  bytes) for `Replay`.

## Multiplexing server

`graphene --mux` (hidden option, `lib::run_mux`) runs `mux::server`: no GPU, no winit.
The first window that finds no server starts it (see [Remote panes](#remote-panes)).

- **Runtime folder**: `config::runtime_dir` is the only computation of the folder that
  holds the sockets, the locks and the shell integration scripts:
  `$XDG_RUNTIME_DIR/graphene`, or `graphene-<uid>` in `$TMPDIR` (else `/tmp`) on macOS and
  when that variable is not an absolute path. A dev build (`update::Channel`) uses
  `graphene-dev` instead of `graphene` (see
  [decisions](../decisions.md#runtime-folder-separate-for-dev-builds)). `create_private_dir` creates it with mode
  `0700` and brings an existing folder of the user back to that mode. It refuses a
  symbolic link, another kind of file and a folder of another user: the `io::Error` then
  carries a `NotPrivateDir` (folder and reason), the shell starts without integration and
  the server is unavailable.
- **Files**: `mux.sock` and `mux.lock` in the runtime folder. The server holds a `flock` on
  `mux.lock` for its whole life; a second server waits up to 2 s for it (an exiting
  server), then returns without error. The lock holder replaces a stale socket file and
  removes it when it stops. Each connection is checked against the server's uid
  (`SO_PEERCRED` on Linux, `getpeereid` on macOS).
- **One thread**, a `poll` loop over the listener, the clients, the PTY masters and a
  wake-up pipe (`wake.rs`). Everything is non-blocking: frames for a client wait in its
  output queue, and input for a pane in its input queue. A turn reads at most 64 KiB from
  each client and each pane, so that none starves the others; `poll` reports the rest on
  the next one. A write that fails because the window left only ends the output of its
  client: what the window sent before leaving, such as `CloseWindow`, is still read, and
  the end of the socket is what drops the client. When a client has more than
  4 MiB queued, the PTYs of its window are no longer read until it catches up, which
  holds their programs back as a slow terminal does; detached panes are always read
  (their journal is capped).
- **PTYs** (`pty.rs`): `openpty`, then `std::process::Command` with a `pre_exec` that calls
  `setsid` and `TIOCSCTTY`, the slave as stdio. The master is non-blocking, `FD_CLOEXEC`
  and `IUTF8` (as alacritty's PTYs); the server owns it as a raw descriptor, which the handover passes on.
  `Spawn.env` is set on top of the server's environment, then `GRAPHENE_PANE_ID` (the UUID
  of the pane) on top of both (a pane of `Host::Local` gets it empty);
  a `cwd` that is not a folder is ignored. The foreground program is `tcgetpgrp(master)` when it is not the pane's own
  process, named with `process::program_name` (`/proc` on Linux, `proc_name` on macOS);
  the current folder comes from `process::current_dir`.
- **Windows** (`registry.rs`): `CreateWindow` creates a window attached to the client,
  after detaching the one it had. A client has one window at most, a window one client at
  most: `Attach` takes a detached window only (else `Attached` carries why), answered by
  `Attached` with its panes, each with the size its PTY holds (`PtySize`, default when
  unknown), then the server queues, per pane, a
  `ReplayKept` of each segment (only for a window whose `Hello` reads
  `KEEP_HANDOFF_FORMAT`, which is also what a window needs from a server before it sends
  `Keep`) and a `Replay` of the journal, the next `Output` following it in the same queue, so nothing is lost or
  repeated. `Detach`, or the connection ending (a crash), detaches the window; a window
  without panes is dropped instead. `Spawn` only starts a pane in the client's own
  window, and pane messages (`Input`, `Resize`, `Trim`, `Patch`, `Keep`, `ClosePane`, queries)
  only act on its panes. The first message of a client must be `Hello`; the server sends
  its own `Hello` (with `HANDOFF_FORMAT`, the newest handover format it writes) on accept.
- **Ends of panes**: `SIGCHLD` writes to the wake-up pipe; the loop reaps with
  `waitpid(-1, WNOHANG)`, reads what is left in the PTY, sends `PaneExited` (exit code,
  `None` after a signal) to the attached client and forgets the pane. A PTY that reports
  its end (`EIO`) is no longer polled until its process is reaped. `ClosePane` and
  `CloseWindow` send `SIGHUP` to the pane's process group and close the master; their
  processes are reaped later and ignored.
- **Lifetime**: the server stops when it has neither pane nor client, once a client has
  connected (or 10 s after its start, for a window that never came). On Linux a
  `mux-session` thread watches the D-Bus session bus (`zbus::MessageStream` ends when the
  connection closes): when the user's session ends, every pane gets `SIGHUP` and the
  server stops. Without a session bus, nothing is watched.
- **Icon** (`tray/`): while a window is detached, the server shows an icon whose menu
  has **Reopen** (runs the server's binary, or `graphene` from the `PATH` once an update
  replaced it, in the home folder, stdio to `/dev/null`, in a process group of its own,
  reaped with the panes' processes) and **Stop all** (`Registry::close_detached`, then
  `SIGHUP` to each pane, attached windows untouched). The loop sends
  `Registry::detached_count` to `tray::Tray` at the start of each turn; the tray sends
  the count on only when it changes. A choice comes back through a channel and wakes
  the loop with a byte of the wake-up pipe. `tray::Presenter` turns the counts into
  changes (show, update or hide the icon, notify, close the notification), the same on
  every system and tested without a desktop. The labels follow the `language` of the
  configuration, read again each time the icon shows.
- **Icon on Linux** (`tray/linux.rs`, threads `mux-tray` and `mux-tray-signals`, both
  under `catch_unwind`, so an error leaves the icon hidden and never stops the server):
  a `org.kde.StatusNotifierItem` at `/StatusNotifierItem` and its
  `com.canonical.dbusmenu` menu at `/MenuBar`, served with `zbus` (no GTK) on a
  connection of their own, registered with `org.kde.StatusNotifierWatcher`; hiding the
  icon drops that connection, and the watcher forgets the item. `Activate` (a click)
  reopens. The icon is `IconName` `graphene` plus a 64-pixel `IconPixmap` decoded from
  `packaging/graphene.png`, for an icon theme without it. A host is found with
  `IsStatusNotifierHostRegistered`; without one (GNOME without extension), or when the
  registration fails, each newly detached window raises an
  `org.freedesktop.Notifications` notification (replacing the previous one, closed once
  no window is detached) whose default action and **Reopen** button reopen, through
  `ActionInvoked`. No state of the icon goes through the handover: the new binary
  shows it again from the registry.
- **Icon on macOS** (`tray/macos.rs`): an `NSStatusItem` of the system status bar, made
  when the icon shows and removed when it hides, with the application icon at 18 points
  (its title, `Graphene`, without bundle icon), the summary as the tooltip of its button
  and an `NSMenu` whose items target `GrapheneMuxTray`, a class of the main thread. The
  server takes `NSApplicationActivationPolicyAccessory` (no Dock icon). AppKit wants the
  main thread: `tray::run_server` runs the server loop in a `mux-server` thread, which
  exits the process when it returns (the handover runs `exec` from it), and the main
  thread runs `NSApplication::run`; a 0.5 s `NSTimer` takes the counts the loop
  sent. The menu bar always shows items, so `Presenter` always sees a host and never
  notifies.
- **Handover** (`handoff.rs`): `Upgrade { exe }` replaces the server's binary in the same
  process, so the programs stay its children (`waitpid` goes on) and nothing waits on a
  socket. Refused, with the connection closed, when the window's `Hello` reads an older
  format than `HANDOFF_FORMAT`. Otherwise the loop stops reading (unread output waits in
  the PTYs), writes the state to a `memfd` (Linux) or a `0600` file of the runtime
  folder removed at once (macOS), clears `FD_CLOEXEC` on it, the listener, the lock and
  every PTY master, and runs `exe --mux --resume <fd>` with `Command::exec`. The
  connections of the windows are closed by `exec` (their windows are detached, the one
  that asked connects again, the others restart when a newer version is installed, see
  `Session::follow_server`); the listener stays open, so a window that connects during
  the handover waits in its backlog. If `exec` fails, the flags are set back, the
  connection of the window is closed and the server goes on.
- **State** (format 4, written as format 3: the number also tells that panes can be
  moved): `GRPHMUXH`, the format (`u32` LE), the length (`u64` LE) of a
  JSON header (descriptors of the listener and the lock, last pane and window ids, the
  windows with their panes and blob, each pane's master, pid, journal start, length and
  `truncated`, pending input length, `eof`, and since format 2 the protected ranges and
  the start and length of each segment, and since format 3 the UUID of each window and
  pane, drawn again when an older state is read), then each pane's journal, segments and pending
  input.
  `handoff::read` reads every format up to `FORMAT`; a change of what is written needs a
  new format and a reader that converts the older ones (`tests/fixtures/handoff/` keeps
  a frozen state of each format, read back by the tests, and the current format must
  still write its fixture byte for byte).
- **Resume** (`server::resume`, `--resume <fd>`): reads the state, takes back the
  descriptors (marked `FD_CLOEXEC` again), the journals (`Journal::restore`,
  `restore_kept`) and the
  windows (all detached, the attached ones at the time of the handover), reaps the
  programs that ended meanwhile, marks every other descriptor `FD_CLOEXEC` (the runtime of
  an AppImage, which runs the binary in the same process, leaves some open, and its mount
  process lives as long as one of them), then serves as a server just started (10 s for a first
  window when no pane is left). A pane whose descriptor is not open is dropped. A state
  that cannot be read stops the server, which closes every descriptor and hangs up the
  programs.

### Moving panes between windows

The programs belong to the server, so moving a tab only changes which server window owns
its panes, then replays their journals to the window that takes them. No program stops.

- **Capability**: `MOVE_HANDOFF_FORMAT` (4) in the `handoff_format` of the `Hello`, both
  ways. A window never sends `MovePanes`, `Merge` or `ListWindows` to an older server
  (which would drop the connection), and the server offers nothing to an older window.
- **`ListWindows`** -> `OtherWindows`: the other attached windows able to take panes,
  without the quick terminal, each with its number of tabs and a label (title of the
  active tab, else folder of its active pane, else shell), read from the layout blob. A
  window that wrote no layout yet is not listed; the label may be a second old.
- **`MovePanes { panes, layout, to }`** -> `Moved`: `Registry::split_off` puts the panes,
  which the window must hold, in a new detached window with `layout`. With `to`, that
  window gets `Offered { window }` (id, layout, panes). A refused move changes nothing.
- The source then releases its terminals (`Terminal::release`, `Connection::release`):
  no `ClosePane`, which dropping them would send.
- **New window**: without `to`, the source starts `--attach <window>`.
- **Existing window**: the target adopts the panes (`Connection::adopt`), then sends
  `Merge { window }`. `Registry::merge` adds them to its window, which stays attached,
  and forgets the detached one; `Merged` answers with the panes, then their replays
  follow. Registering the panes before asking means no output arrives without a
  recipient. `Connection::merge` only forgets the offered panes when it fails, where
  `Connection::attach` forgets every pane.
- **Failures** after `Moved` leave a detached window, reopened like any other. The icon
  and its notification ignore it for 10 s (`server::moves`), the time of a normal move.
- **In the window** (`app::moves`): the targets are asked when the tab menu or the command
  palette opens (`ListWindows`), and hidden for a tmux tab, the quick terminal, panes running
  in the window, or a server too old. The source takes the tab out of its workspace without
  recording it in the closed stack, and ends when it was its only one. The target, told by
  `UserEvent::Offered`, lays the new panes out before `Merge`, then sends their sizes again:
  the server ignores those of panes the window does not own yet. A tab dragged out of the
  window surface goes to a new window (`app::pointer`). On Wayland and macOS this happens on
  release. On X11 it happens as soon as the tab leaves, and the window manager drags the
  window, so it sizes, places and snaps it: the only tab of a window drags that window; else
  the source releases its pointer grab (a `_NET_WM_MOVERESIZE` started then cancelled, the
  only way winit offers) and the new process, started with `--follow-pointer <size>`, asks
  for the move once shown (`platform::x11_window`). Each window
  publishes its tab bar in an X11 property (`_GRAPHENE_TAB_BAR`); the process whose window is
  dragged polls the pointer until the button is released (`app::tab_drag`) and, over one of
  those bars, moves its tab to that window, the one it left included.

## Remote panes

`Terminal` keeps its API (`term`, `timeline`, `images`, `write`, `resize`,
`current_dir`, `foreground_program`); its backend is chosen by the `terminal::Host` of
the window, once, in `spawn_workspace` (alongside the GPU setup), and kept in
`Session.host` for every later pane:

- `Host::connect` reaches the server of `config::runtime_dir` (`mux::client::connect`):
  a first try, else `<executable> --mux` (`update::installed::executable`) started detached (`Launcher::launch`: a
  `pre_exec` forks again and the intermediate exits, so the server is reparented to
  `init`; `setsid`; every descriptor from 3 on marked `FD_CLOEXEC`, so the server never
  keeps one of the window's; stdio to `/dev/null`, folder `/`, without the variables of
  a desktop launch), then a try every 5 ms for up to 1 s (`CONNECT_WAIT`). Then `Hello` both ways
  and `CreateWindow`, answered by `WindowCreated`, with a 1 s timeout. A server of an
  older version whose handover format this binary reads (`1..=HANDOFF_FORMAT`) is first
  handed over: the window sends its `Hello` then `Upgrade { exe: Launcher.program }`,
  waits up to 5 s for the connection to close, then connects again (5 s for the new
  `Hello`, which comes once the journals are read back). `--attach` waits up to 5 s for the
  first `Hello` (`Connection::reopen`): the server may be handing over. A server that cannot hand over,
  or is still older afterwards, is used as is. `perf::mark`
  logs "multiplexing server connected".
- **Fallback** (`Host::Local`): no runtime folder, no path to the binary, the server
  unreachable after 1 s, an unexpected answer, or a server of a newer version
  (`semver` against `update::current_version`). The panes
  then run on a local `PtyLoop` as before, and `Session.banners.local` shows
  `Shown::Local` ("Programs in this window will stop when it closes", after the
  configuration error banner, before the update banner) until its "×" is clicked. A
  refused runtime folder is named in it (see [Banner](rendering.md#banner)).
- `Backend::Remote` (`Connection::spawn`): the window computes what to start (`-e`, the
  shell with its integration, else the user's shell, see
  [decisions](../decisions.md#environment-for-the-shell)) and sends `Spawn` with its
  environment and the PTY size; the `PaneOutput` (the pane's `Term`, `Timeline`, an
  `OutputReader` and its `EventProxy`) waits in the request until the reader thread
  sees `Spawned`, then is registered under the `ServerPaneId`, before any of its
  output. `write` sends `Input`, `resize` sends `Resize` (and updates the cell size of
  the kitty placements). Dropping the `Terminal` sends `ClosePane`, except while
  unwinding from a panic: a crash never stops the programs.
- **Reader thread** (`mux reader`): reads the socket into a `FrameDecoder`, with a read
  timeout set to the earliest synchronized update deadline of its panes, which it then
  flushes. `Output` is parsed in slices of 64 KiB under the `Term` lock, the kitty
  replies are sent back as `Input`, and a `Wakeup` follows unless a synchronized update
  holds every byte. `PaneExited` sends `ChildExit` (with the exit code) then `Exit`, as
  the local PTY thread does. When the socket closes, every pane gets `Exit`.
- **Queries**: `foreground_program` and `current_dir` send `QueryForeground` /
  `QueryCwd` and wait 500 ms at most for the answer. Titles read `title_dir` instead:
  the last answer, cached for 250 ms, asked again in the background, the pane woken up
  when it changes.
- **Window end**: `App::exiting` sends `Detach` when the window was closed keeping its
  programs (`Session::keep_programs`, `Host::detach`), `CloseWindow` otherwise; the
  `ClosePane` of the panes dropped afterwards are ignored by the server, the window no
  longer being the client's. A crash closes the socket and the server detaches the
  window, whatever `on_close`.
- **Offsets and trim**: `OutputReader::parse` parses its bytes in pieces that each end
  with a string terminator (`BEL`, or the `\` of `ESC \`, the `ESC` possibly ending the
  previous read), and tells the timeline the offset of the end of each piece
  (`Timeline::set_offset`) before parsing it: a signal ends with its piece, so the block
  it opens records that offset (`Current::opened`, then `Block::opened`; a signal held by
  the alternate screen keeps its own). When `Timeline::evict` drops blocks, the offset
  of the oldest block left waits in `take_trim`; the reader thread sends it as `Trim`
  after the `Output` that caused it. Replaying the journal from there gives back exactly
  the blocks kept.
- **Images sent by file** (`t=t` temporary file, `t=s` shared memory, what `icat` uses
  on a local terminal): their source is deleted once read, so the journal would replay
  a sequence that names nothing. The `OutputReader` of a remote pane
  (`set_inline_images`) has `kitty::Kitty` keep the data such a transmission (`a=t`,
  `a=T`, `a=f`) read, once decoded, and build its in-line form (`t=d`, the control keys
  without `t`, `S`, `O`, the data in base64); `StoreHandler::take_inline` hands that form
  over with the length of the payload replaced. A kitty sequence ends its piece, so its range is
  `received - (len + 5)..received`: the reader records an `OutputPatch` and moves its
  count to the end of the in-line sequence. The reader thread sends the patches as
  `Patch`, after the replies and before the `Trim`, whose offset counts them. Data over
  `MAX_INLINE` (16 MiB of base64) is shown but not kept. A replay rewrites the same way
  an image sent while no window was attached, when its source is still there.

## tmux control mode

`tmux -CC` writes a text protocol instead of drawing its screen. The pane it runs in, local
or on the multiplexing server, is its **control pane**. Each tmux window is a tab
(`TabOrigin::Tmux`), after the one of the control pane.

- **Detection**: `tmux::detect::Detector`, in the `OutputReader`, cuts each piece of the
  output before the image splitter: the bytes before `ESC P1000p` go to the `Term` as usual,
  the lines of the protocol are kept aside, and the bytes after `ESC \` go to the `Term`
  again. The count of the reader (`received`) includes the protocol the journal still holds
  (**Journal** below). `OutputReader::shows` leaves it out: it asks for no redraw.
- **Gateway** (reader thread): once the `Term` of the control pane is released, the caller of
  `parse` runs `OutputReader::dispatch_tmux`, which hands the lines to `tmux::Gateway`. It
  matches each reply with the oldest command waiting (`Request`; a reply nobody waits for,
  and the block of the command tmux was started with, are ignored), sends the output of each
  tmux pane to its `PaneSink` (dropped without one: the pane is captured once registered), gives
  the sinks the parts of their capture and their new size, and passes the rest as `UserEvent::Tmux(PaneId, TmuxEvent)`.
- **GatewayHandle** (`Terminal::tmux`): shared with the UI thread. `send` queues the request
  then writes the command, both under one lock (`turn`), so that the two orders are the
  same; the reader thread never takes that lock, and so never waits for a write. After a
  `detach-client`, nothing more is sent: it would reach the shell. While the control mode is
  on, `Terminal::write` drops what is typed, which tmux would run as commands.
- **Locks**: routes, then the sink of a pane, then its `Term`. The `Term` of the control pane
  is never locked meanwhile.
- **Replay**: the protocol of a journal is only read to know whether it is over
  (`replay_tmux`); when it is not, `end_tmux_replay` starts the control mode.
- **UI thread** (`app::tmux`): `Pane::tmux` holds the `ControlSession`. At `Started`, it asks
  for the version (`tmux::command::VERSION`), then for the session, its host and its number of
  windows, again at each window added or closed. Under 3.2, or with an unreadable version, it
  detaches and shows an error toast (`ToastNotice::TmuxTooOld`): the card goes away with the
  control mode.
- **Journal** (pane of the multiplexing server): once a read is dispatched,
  `OutputReader::forget_tmux` records an empty `OutputPatch` over the whole messages read, and
  moves its count back. The journal keeps `ESC P1000p` and the message in progress
  (`Parser::unfinished`: a line without its end, or a reply from its `%begin`). At the end of
  the mode, the patch is recorded inside `parse`, before the blocks that follow get their
  offsets. A forced exit also takes `ESC P1000p` out. A window that crashed may leave whole
  messages: the next one reads them, does nothing of them, and forgets them.
- **Cut journal**: without a window, the protocol piles up and the cap may cut `ESC P1000p`.
  `PaneLayout::tmux_control` tells that the pane was in control mode; since tmux may have left
  meanwhile, `detect::starts_inside` also wants a line of the protocol before any
  `ESC P1000p`. The replay then starts in the mode, and its first patch puts the marker back.
- **Detach**: `tmux::leave` sends `detach-client` to control panes and waits for the end of
  their mode, 500 ms for all of them (`LEAVE_TIMEOUT`), before their programs are stopped:
  `Session::close_pane`, the quick terminal starting over, and `App::exiting` when
  `stops_programs` (`CloseWindow` comes after). The reader threads need nothing from the UI
  thread meanwhile. Nothing is sent for a window kept in the background, left to the process
  that replaces it, or that crashes. `Terminal::drop` sends no command.
- **Reattach**: the end of the replay gives `Started`, and everything is asked again as for a
  first attach. Replies to the window before may still come: `GatewayHandle::greet` asks for
  the version after a marker drawn at each `Started`, and every reply before the one that
  starts with it is ignored. `PaneLayout::tmux_font_offset` gives the font offset back.
- **Flow control**: `refresh-client -f pause-after=10`. At `%pause`, `Terminal::resume_tmux`
  writes the `continue` of the pane, then its capture, in one write. In that order, nothing is
  lost between the two: what comes before the capture is in it, and is replaced or dropped. The
  first capture of a pane does the same, a window that crashed may have left it paused.
- **Attach**: a supported version is answered with the size of the client, the subscriptions to
  the command and directory of the panes, and `list-windows`. `show_windows` then gives each
  window its tab; `%window-add` lists them again, `%layout-change`, `%window-close`,
  `%window-renamed` and `%window-pane-changed` change one. `ControlSession` keeps the pane of
  the workspace that shows each pane of tmux, and the active pane of each window: `select-pane`
  is only sent when it differs.
- **Panes** (`Backend::Tmux`): `write` is `send-keys -H`, `resize` only resizes the grid, and
  dropping the `Terminal` only unregisters its sink. The answers of its `Term` to the program
  are dropped (`EventProxy::of_tmux`): tmux gave them.
- **Capture** (`command::capture`, `PaneOutput`): the state of the pane, its history, the normal
  screen saved behind an alternate one, then the screen shown, asked in one write. The output
  is dropped until the last reply. After a `%layout-change`, it is held until the UI thread
  resizes the grid (1 MiB at most). The timeouts of the synchronized updates are those of the
  loop that reads the control pane.
- **Layout** (`workspace::tmux::Placement`): the rectangles are the cells of tmux, the title bar
  of a pane being the line above it (`Layout::title_bar`), a border or the line kept at the top
  of the tab. `GridLayout::exact` has no padding. The client is `refresh-client -C`, one line
  less than the area, told 100 ms after the last change (`ClientSize`).
- **Actions** (`app::tmux_actions`): the workspace never changes a tmux tab by itself. A
  `TmuxAction` gives the commands (`Session::act_on_tmux`), and the notifications of tmux then
  change the tabs. `swap-pane` and `join-pane` are followed by `list-windows`: tmux 3.2 does not
  tell the layouts of two panes exchanged. The window of `new-window` and `break-pane`
  (`Request::NewWindow`) is kept in `ControlSession::awaited` until it has its tab, then shown.
- **Ending programs**: only `TmuxAction::Close` builds `kill-pane` and `kill-window`, from
  `Session::close` on a pane or a tab of tmux, once the user has confirmed. Dropping a `Terminal`
  never does: a pane also goes away on a detach, `%exit`, **Force exit**, the closing of the
  window or of the control pane (`close_tmux_tabs`), or because tmux moved or closed it.
- **Texts in commands**: tmux expands the name of `rename-window` and the directory of `-c` as
  formats, where `#(...)` runs a command. `command::literal` doubles each `#` before quoting.
- **Borders** (`workspace::tmux::Border`): `resize-pane` sizes the nearest part of the window that
  has neighbours along the axis; a border knows which pane to resize for it to move, and does not
  move when there is none. A drag asks once for each cell.
- **Font**: one offset for a session (`ControlSession::font_offset`), whose cell
  (`Session::tab_geometry`) lays its tabs out and gives the size of the client.
- **Left out**: the snapshot of a window (saved session, layout blob) and `graphene ctl` leave the
  tmux tabs out, and `graphene ctl` types nothing in a control pane
  (`ControlError::TmuxControl`; in a detached one, `Server::controls_tmux` reads the journal). A
  tab opened with a profile, a layout or `graphene ctl` is a local one.
- **Nested**: `tmux -CC` in a pane of tmux gets an empty line, which detaches it, and the pane a
  message (`TmuxEvent::Nested`).
- **Card** (`chrome::tmux_card`): centered over the frozen screen of the pane, faded. The
  layout drawn last (`Session.tmux.cards_drawn`) is the one the mouse hits; the rest of the
  pane takes no click. **Detach** sends `detach-client`. **Force exit**
  (`GatewayHandle::force_exit`) is for a tmux that no longer answers: nothing is sent, the
  detector leaves the control mode at the next read, and the stream is shown as is.

## Detached windows

- **Layout** (`mux::layout::Layout`): the `WindowSnapshot` of session restore (size,
  place, tabs, split trees and ratios, custom titles, active tab and panes, zoom, font
  offsets) and, per leaf (tab after tab, depth first), a `PaneLayout`: the
  `ServerPaneId`, the session token of the block signals (a pane taken back keeps its
  shell, so its hooks keep sending it), the `opened` offsets of the folded blocks and the
  private stretches of the output (`timeline::private`), given back to the timeline before
  the replay so that it records no private command. A layout just changed by a toggle of the
  private mode is sent at once.
  `Session::sync_layout` (in `about_to_wait`) builds it every second at most and sends
  `SetLayout` when it changed.
- **Launch** (`run_app`, before the session): an ordinary window without `-e` nor
  `--restore-session` calls `Host::connect_attaching`: `Hello`, then `ListDetached`
  (`pick_detached`): the most recently detached window is taken back, and
  `graphene --attach <window>` is started (`spawn_window`, `setsid`) for each other one,
  which takes back only its own. Without detached window, `CreateWindow` as before. The
  windows whose layout is of `WindowKind::Quick` are left out while a quick terminal
  listens on its socket (`control::listens`, asked before the server hands over, which
  restarts the quick terminal): it takes its own back. The quick terminal
  only takes back the window given to it (`--quick --attach <window>`), and reopens a
  saved one with `--quick --restore-session <file>`. A
  launch that takes a window back takes part in the session without restoring one
  (`Instance::claim` alone, the saved windows left alone), and opens with the layout's
  `WindowSnapshot` as its `restored` window (size, place). A blob that is empty or of
  another version gives a tab per pane (`Layout::fallback`), without blocks.
- **Rebuild** (`App::attach_workspace`, in `spawn_workspace`): `Workspace::restore` over
  the saved tabs; each leaf still running gets `Terminal::attach`, a fresh `Term`,
  `Timeline` and `ImageStore` whose `PaneOutput` is registered with `Connection::adopt`
  (no `Spawn`); a leaf whose pane ended is left out. Once the window is laid out (so
  the terminals have their final size), `Session::finish_attach` sends `Attach`: the
  server answers `Attached` with the panes still running and the size each one's PTY
  holds (the size its journal was recorded at), then queues a `Replay` for
  each. The reader thread keeps that size in the `PaneOutput` (`recorded`); the replay
  resizes the `Term` to it, parses the journal, then resizes once to the real size of
  the pane, so what programs redraw in place stays faithful whatever the shape of the
  window at that moment (an old server sends no size: the replay runs in the grid of
  the pane, as before). A pane that ended meanwhile leaves the tree; a refused attach, or no pane left,
  opens a fresh shell in a new server window.
- **Given window gone** (`--attach`): when the window is not in `ListDetached`, when its
  attach is refused (another process took it back in between: the server attaches one
  client only) or when none of its panes is left, the process ends with `0` and opens no
  window (`WindowGone`). The window is therefore shown only once attached. When the
  server cannot be reached, it opens with local programs as any launch.
- **Bookmarks**: the layout keeps, for each pane, `PaneLayout::bookmarks` (the offset
  the block opened at, and the name). They must be known before the first byte, or the
  replay would evict their blocks: `PaneOutput::begin_replay` gives them to the timeline
  (`Timeline::restore_bookmarks`), which marks each block as it opens (`finish`,
  `start_at`). The window tells the server the output to keep with `Keep`: the ranges
  `opened..closed` of every finished block that is marked or older than the continuous
  end of the timeline (`Timeline::take_keep`, only when the list may have changed, never
  during a replay, whose list is partial). Both the UI thread (`Connection::sync_keep`,
  after a mark or a new scrollback cap) and the reader thread (`send_parsed`: replies,
  `Patch`, `Keep`, `Trim`) send it, under one mutex of the connection held from reading
  the list to writing it, taken before the timeline lock. A server whose `Hello` has a
  `handoff_format` below 2 is sent nothing: bookmarks work in the window, but blocks
  from before the trim do not come back.
- **Kept ranges** (`PaneOutput::replay_kept`, one per `ReplayKept`, oldest first): the
  replay opens at the first one and ends with `Replay`, under one `ReplayGate`. Each
  range is parsed at its own offset (`Timeline::start_at`, which starts the current
  block and the remote levels afresh after a gap), with inline images off. At its end,
  an open synchronized update is flushed, the alternate screen left, the remote levels
  dropped (`Timeline::end_kept_range`), and a block still
  open closed as `Cancelled` (`Timeline::close_unfinished`: a line abandoned with Ctrl+C
  whose `prompt` came before the range, so that its `cancel` is ignored). No full reset
  then: the terminal is fresh, and a reset could drop the images of the ranges.
- **Replay** (reader thread, `PaneOutput::replay`): `ReplayGate::begin`, a full reset
  (`ESC c`) first when the journal is `truncated` and no range was kept,
  `OutputReader::seek` and
  `Timeline::start_at` to `from_offset`, the bytes parsed in 64 KiB slices, the kitty
  replies and the notices dropped, the saved folds applied (`Timeline::fold_opened`),
  then `ReplayGate::end`: the `EventProxy` of the pane asks the gate for each event
  (`mux::client::replayed`): `CursorBlinkingChange` goes on, only the last `Title` /
  `ResetTitle` goes on at the end, every other one is dropped (`PtyWrite`,
  `ClipboardStore`, `ClipboardLoad`, `Bell`, `ColorRequest`, `TextAreaSizeRequest`, the
  `Wakeup`s, replaced by one at the end). The `Resize` that follows has the server send
  `SIGWINCH` to the foreground group even when the size is unchanged
  (`PanePty::resize`), so full-screen programs draw their screen again.
  The journal is replayed at the pane's current size: what was written at another
  width (before a split, a resize) wraps differently, so prompts that rely on the width
  (zsh's `PROMPT_SP` mark, erased suggestions) can leave marks in old blocks.
- **Cost** (`benches/render.rs`, `replay`, release build): a 64 MiB journal without
  shell integration (`plain_64mib`, the case the cap is for) replays in about 0.96 s;
  64 MiB of commands with blocks (`blocks_64mib`) in about 5 s, bound by the block
  timeline (`parse/timeline` runs at about 20 MiB/s), a case the trim keeps rare since
  a pane with blocks keeps about its scrollback.
- **Cost** (release build, Linux, `RemoteShell` of the tests): about 7 ms for the first
  window (server start, connection, first shell), about 0.6 ms for a window or a pane
  once the server runs. At launch it runs alongside the GPU setup, which stays the
  longest step: "multiplexing server connected" 7 ms after "window created", "shell
  spawned" 2 ms after "glyphs ready", the first frame unchanged.

## Remote control

`graphene ctl <action>` (`Command::Ctl`, `lib::ctl`) is one more client of the server; the
user documentation is `docs/en/remote-control.md`. The messages are internal, only the
command line and its JSON are for the users.

- **Command** (`mux::control::client`): `open_running` connects to `mux.sock`, starting a
  server only for `new-window` and for a `new-tab` or an `open-layout` without target, hands
  an older one over to the installed binary as a window does, then sends its `Hello` and one `Control(Request { request, action, target })`, answered by
  `ControlReply` with a `Reply` or a `ControlError`. `Failure::exit_code` gives the exit
  code. A server whose `handoff_format` is below `CONTROL_HANDOFF_FORMAT` (3) does not know
  these messages: nothing is sent to it.
- **Role**: the first `Control` makes a connection the one of a `graphene ctl`
  (`Role::Control`), with `window.remote_control` read from the configuration at that time;
  it may then only send `Control`. A client that has a window is dropped if it sends one.
- **`list`** (`mux::server::control`): the server sends `Command { action: Describe }` to
  each attached window whose `Hello` reads `CONTROL_HANDOFF_FORMAT`, and keeps the request
  in `Relays`. At the end of each turn, `Server::settle_controls` answers the requests whose
  windows all answered or left, or whose 2 s (`RELAY_TIMEOUT`) are over; the `poll` timeout
  is the nearest deadline. Then `target::narrow` keeps what the target designates.
- **Actions** (`new-tab`, `open-layout`, `split`, `close`, `focus`, `send-text`,
  `send-key`, `get-text`): the windows
  describe themselves first, only the one concerned when the target gives a window or a pane
  (the server knows the window of each pane), so that a stuck window does not hold back the
  others. `target::resolve` then finds the single target at the level of the action
  (`level_of`: a window, a pane, or what the target designates for `close` and `focus`), and
  a second `Command` carries the action with the id found. It has 2 s of its own
  (`PendingAction`). The number of a command is never used again: the late answer to one
  given up is ignored. A window that leaves instead of answering did a `close`, and nothing
  else (`WindowGone`). The server adds the id of the window to `Reply::Created`.
- **New window** (`new-window`, and `new-tab` or `open-layout` without target when no
  attached window can be controlled): the server draws a token, keeps the request (`PendingWindow`) and answers
  `Reply::Open { token }`. The command then starts `graphene --control-token <id>
  --control-start <json>` (`Launcher::open_window`, `setsid`; the JSON is a `WindowStart`:
  title, directory, program, profile, layout), and waits for the final answer on the same connection. The
  window neither restores the session, nor takes a detached window back, nor saves itself, as
  with `-e`; it gives the token in `CreateWindow { token }`. Its first `Spawned` is followed
  by a `Describe`, whose answer gives the ids of the tab and the pane: the handler of the
  window is set before it spawns, and the event waits for the session. The server gives up
  after 10 s (`OPEN_TIMEOUT`, `NotOpened`), at once when the window leaves (`WindowGone`) or
  its program does not start (`SpawnFailed`), and forgets the request when the command
  leaves. A window that ends before `CreateWindow` is only seen by the command, which waits
  for its process: it gives up 1 s after its end (`EXIT_GRACE`), the time for the server to
  tell more. With the remote control turned off, `Disabled` comes instead of `Open`, so no
  window is started.
- **Profiles and layouts** (`mux::control::named`): the names are the ones of the files, as in
  the interface. The command checks them between `Reply::Open` and the start of the window, so
  that a wrong name leaves no window behind and `Disabled` still comes first; an attached
  window checks them before it changes anything. `UnknownProfile`, `UnknownLayout` and
  `InvalidLayout` (a file that gives no tab) are the errors; a smaller mistake only shows the
  banner. A window started with a layout opens it as `--layout` does
  (`Restore::requested_layout`), and closes itself when none of its panes starts.
  `Reply::Created` then lists every tab with its panes in `tabs`; `window`, `tab` and `pane`
  are the ones shown.
- **In the window**: an action takes the path of the shortcuts (`new_tab_with`,
  `split_with`, `append_layout`, `close`), `PaneStart` carrying the profile, and the directory
  and program that win over its own. `close`
  never opens the dialog, and `on_close = "ask"` stops the programs. `send-key` parses a
  `Shortcut` and encodes its `press` for the mode of the pane, like a key of the keyboard;
  what is typed goes to the target pane only, never to the broadcast ones.
- **Reading** (`get-text`): `mux::control::text::read` only takes a `Term` and its
  `Timeline`, so that a pane replayed without a window answers the same. `pane_text` lines up
  the header and the output of each block, then the live grid, whatever the view folds or
  scrolls. The screen is the last rows of that, from the block pinned by the last clear on:
  the live grid alone only holds the current block. On the alternate screen, it is the live
  grid, and the history leaves out what the current command printed before, which
  `alacritty_terminal` keeps private. Plain text is what copying gives (`bounds_to_string`,
  `block_actions::text`), styled text what the ANSI export draws (`export::styled_lines`,
  `export::ansi`). A text over `MAX_TEXT`, 1 MiB under the largest frame, is refused
  (`TextTooLong`): the peer would close the connection.
- **Detached windows** (`mux::server::replays`): `target::resolve` finds the target as for
  the others, and `Destination::Detached` has the server do the action itself. `close` takes
  the panes out of the registry and hangs them up, whatever `on_close` says; `send-text`
  writes to the input queue of the pane, unless it controls tmux (`TmuxControl`); `new-tab`, `open-layout`, `split` and `focus` are refused
  (`ControlError::Detached`), for only a window changes its layout. `get-text` and `send-key`
  need the terminal, which nobody keeps up to date: `mux::control::headless::run` replays the
  journal, and the segments kept for the bookmarks, with the `PaneOutput` of the windows, at
  the size of the PTY and with the block token of the layout. It then answers with
  `text::read`, or encodes the keys for the mode found. What a window would send back
  (`Trim`, image patches) is dropped, and the image files that reading deletes are left for
  the window that takes the pane back (`OutputReader::keep_image_sources`).
- **Replay thread**: `mux-control-replay` works on a copy of the journal, made when its turn
  comes, sends its outcome on a channel and wakes the loop through the pipe of `wake.rs`,
  even when it panics (`ReplayFailed`). One runs at a time, the others wait in order. Each
  action has 10 s (`REPLAY_TIMEOUT`, `ReplayTimeout`), its wait included; a thread cannot be
  stopped, so one given up keeps its place until it ends. A `send-text` waits behind the keys
  of the same pane, to keep the order, and only then. If the window is taken back meanwhile,
  what is left to do is relayed to it; if the pane ended, a text already read is still
  answered. A handover closes the connection of the command, like those of the windows.
- **`show`**: the server never starts a window, whose display and environment are those of
  the command: it answers `Reply::Attach { window, kind }`, and the command starts `graphene
  --attach <id>` (with `--quick` for the quick terminal) as it does for `new-window`. The
  final answer comes once a window attached it, under the same 10 s. A normal window already
  attached is answered at once.
- **Quick terminal** (`show`, `hide`): it describes itself with its kind and `hidden`, and
  takes both actions by the relay: `App::user_event` turns them into the `QuickCommand` of
  its socket (`app::control::quick_command`, `focus` too) before `Session::control` answers.
  `QuickStep::of` makes them safe to repeat. `kind:quick` alone designates the one that runs,
  whatever another left detached (`resolve_quick`). When the server knows none, `show` is
  answered by `Reply::StartQuick`, and the command does the rest without the server
  (`quick_terminal::control::show`): it sends `show` on `quick.sock`, else starts `--quick
  --show`, which passes `show`, never `toggle`, to the process that holds the lock. So
  several `show` at once, a quick terminal still starting or one in `Host::Local` all end up
  shown. Without explicit target, a hidden window comes after those on the screen, and
  `new-tab` and `open-layout` open a window rather than tabs nobody sees (`Destination::NewWindow`).
- **Events** (`watch`, `mux::server::watchers`): `Action::Watch` is answered by
  `Reply::Done`, then by one `ControlEvent` for each event of the types asked, until the
  connection closes or a `ControlReply` gives an error. The server finds the windows opened,
  detached and closed by comparing the registry at the end of each turn (`settle_events`), so
  no path is missed nor told twice; it tells `pane-exited` when it reaps a program, and
  compares the description of a detached window around what closes a part of it
  (`change_window`). The windows tell the rest: `Watching { on }` reaches those that read
  `CONTROL_HANDOFF_FORMAT` with the first watcher, after the last one, and when a window
  opens meanwhile (`opened`: the focus it has is then news). Nothing is compared nor sent
  otherwise. The server fills in the id of the window and only takes the types that are for
  a window to tell.
- **Events of a window** (`app::control`): `Session::tell_changes` compares, once the events
  of a turn are handled, the ids of the tabs, panes and focused pane (`events::Shape`) with
  the ones of the last time (`events::changes`), whatever changed them; `command-finished`
  comes from `PaneNotice::CommandFinished`. A window that closes tells nothing:
  `window-closed` stands for its tabs and panes.
- **Slow or gone readers**: a watcher with more than 1 MiB of events waiting (`BACKLOG`) gets
  `EventsLost` and is no longer told anything, so neither the memory of the server nor the
  windows depend on it. The command polls its standard output along with the socket, to end
  as soon as its reader is gone and not at the next event. `window.remote_control` is read
  again with the events, once per second at most. A server that closes the connection
  (stop, handover) ends the command with the code 3: it does not connect again, since the
  events in between would be lost without a word.
- **Who knows what**: the window gives its tabs, titles, focus and the command line of the
  running block; the server adds the UUID of the window, and the directory and foreground
  program of each pane, read from its PTYs, so that the UI thread never waits for them.
- **Special windows**: a detached window is described from its layout blob
  (`describe_detached`); a blob whose tabs have no id yet is written back with those just
  drawn, so that they stay the same. A silent window is listed with `responding: false`, an
  older one with `controllable: false`, both without tabs.
- **Window** (`app::control`): the `mux reader` thread passes `Command` to the handler set
  by `Connection::on_command`, which sends `UserEvent::Control` to the UI thread;
  `Session::control` answers with `CommandDone`. Before the handler is set, the reader
  thread refuses at once. `Connection` keeps the UUID of each `ServerPaneId`.
- A window in `Host::Local` has no connection: it is neither listed nor controlled.
