# Threads

Part of the [architecture](../architecture.md).

```
UI thread (winit)                         PTY thread (pty::PtyLoop)
-----------------                         -------------------------
keyboard / mouse  --pty::Sender(Msg)-->   writes to PTY (WriteQueue)
                                          reads PTY, graphics::sequence::Splitter
                                          cuts the image sequences out,
                                          signals::Scanner splits the VT bytes,
                                          pty::feed parses VT into Term,
                                          Timeline::apply handles each signal,
                                          pty::Keyboard the modifyOtherKeys requests
                                          and the XTVERSION query
request_redraw   <--UserEvent::Terminal-- EventProxy::send_event(Wakeup, Title, ...)
RedrawRequested, for each pane shown by the active tab:
  lock Term (FairMutex), then Timeline
  view::prepare + Frame::capture  (short critical section)
  unlock
Renderer::render(pane frames, interface rects)
```

- Under Wayland, the `wayland-drop` thread of a window (`platform::wayland_drop`) has its
  own event queue on the connection of winit, as the clipboard of `egui-winit` has. It
  receives the drags over the window, reads the list of the dropped files and sends
  `UserEvent::FilesDropped` with the surface, which `Session::drop_on_surface` compares to
  the one of the window. It is stopped and joined in `App::exiting`, before the event loop
  closes the connection.
- On macOS, the Quit entry of the application menu (`platform::app_menu`) sends
  `UserEvent::QuitRequested` from the UI thread itself, in place of `terminate:`: it runs
  `request_close(Target::Window)` as the close button of the window does.
- The `path-lookup` thread of a window (`terminal::path_lookup`) is the only one that
  touches the files shown in a pane, so a stalled network mount cannot freeze the window.
  It gets lookups, hint mode batches and clicks on a channel, handles every click, the
  last lookup and the last batch (neither replaces the other), and answers with
  `UserEvent::PathFound`, `UserEvent::PathsFound` and `UserEvent::OpenFile`.
- The `egui-pipeline` thread of a window (`renderer::egui_layer::precompile`) builds
  egui's wgpu renderer while the window starts, and ends: with a cold shader cache it
  takes about 45 ms. The UI thread joins it when it creates the egui layer.
- The `structured` thread of a window (`timeline::structured::worker`) detects the format
  of block outputs, off the UI thread and outside the locks. After `view::prepare`, the
  redraw queues the shown finished blocks still pending (`Timeline::queue_detection`,
  once per block) and sends it their text; the answer comes back as
  `UserEvent::Structured(PaneId, BlockId, Detection)`, ignored for an evicted block, and
  redraws the pane. The
  running command is analyzed as it prints: the redraw takes its complete lines
  (`Timeline::queue_live`, at most every 250 ms and one request at a time, a deferred
  redraw covering the last bytes), only line by line formats are looked for, and the answer
  is `UserEvent::StructuredLive`, ignored once the command ended. At its end the frozen
  output is analyzed anew; an open view closes if the format differs. The thread ends with
  the window.
- The `filter` thread of a window (`timeline::filter::worker`) applies the steps of the
  output filters, apart from the `structured` thread so that a slow filter never delays the
  detection of the formats. The redraw takes the requests (`Timeline::queue_filters`): the
  complete lines of a running command with an open filter, at most every 250 ms and one
  request at a time (`timeline::live_scan`), at once when its steps changed; the whole
  output of one which just ended; and that of a finished block whose chain holds a jq
  step, each time its steps change. jq programs run there, with a 32 MiB stack. A request carries the generation of the steps, and the
  answer, `UserEvent::Filtered(PaneId, BlockId, Answer)`, is ignored when they changed
  since, or when the filter was closed. The text steps of a finished block without a jq
  step apply on the UI thread. The thread ends with the window.
- Each computation of a comparison (`app::compare`), at its opening, when its sides are
  swapped and when the noise choice changes, has a `compare` thread, which diffs the two outputs and ends. The result comes
  back as `UserEvent::Compared(id, generation, Comparison)`, dropped when the tab was closed
  since or asked to compute anew.
- A pane watching files (`terminal::watch::files`) has a `watch-files` thread, started with
  the watch and stopped when its `FileWatcher` is dropped. It watches with `notify` one
  directory at a time on Linux, so that ignored trees take no inotify watch, and the whole
  tree on macOS, filtering the events with the `.gitignore` rules (`ignore` crate). It
  debounces them (200 ms) and sends `UserEvent::Watch(PaneId, watch, Signal)`, ignored
  when the watch it names was stopped since.
- In a window connected to the multiplexing server, the `mux reader` thread of
  `mux::client` takes the place of the PTY threads: it parses the output of every pane
  of the window with the same `pty::OutputReader`, and `Terminal::write` / `resize`
  send frames on the socket instead of `Msg` (see [Remote panes](multiplexing.md#remote-panes)).
- `Term` is shared as `Arc<FairMutex<Term<EventProxy>>>`. The UI thread only holds the
  lock to read the mode, scroll, resize or capture a frame.
- The `Timeline` (`src/timeline/mod.rs`) is shared as `Arc<Mutex<Timeline>>` in `Terminal`,
  and so is the `graphics::ImageStore` (`Arc<Mutex<ImageStore>>`, written by the PTY
  thread, read when a frame is captured). Lock order, everywhere: `Term`, then
  `Timeline`, then `ImageStore`.
- Terminal events (`Wakeup`, `Title`, `PtyWrite`, clipboard and color queries,
  `ChildExit`...) are forwarded to winit through an `EventLoopProxy<UserEvent>`.
- `QuickCommand::Quit` (`--quick-quit`) and `Action::QuitQuickTerminal` request the close
  of `Target::QuickTerminal`, which leaves the event loop, where `Target::Window` hides
  the quick terminal and starts it over (`Session::end_window`). `App::quit_quick` shows
  the window when the dialog opens.
- When the shell of a pane exits, the pane closes, without confirmation; the last pane
  closes its tab, the last tab closes the window.
- Closing a pane (`ClosePane`), a tab (close button, middle click) or the window
  (`CloseRequested`) goes through `Session::request_close`, which asks
  `chrome::dialog::CloseRequest::new` what to do from the foreground program of each
  targeted pane (`Terminal::foreground_program`), `window.on_close` (`Session::on_close`)
  and whether the window's programs can go on in the background (a remote host, not the
  quick terminal). Without a program running it closes at once and stops everything. A
  pane or a tab, or a window that cannot keep its programs, opens the Cancel / Close
  `ConfirmClose` (unless `on_close = "stop"` for the window). A window that can keep them
  follows `on_close`: `keep` and `stop` act at once, `ask` opens the dialog with
  Cancel / Stop all / Keep in background and the "Don't ask again" box
  (`ConfirmClose::background`). While it is open it takes every key (`Enter` gives the
  default answer, `Keep` when offered, `Escape` cancels, `Space` toggles the box) and
  every mouse press (its buttons and its box); the wheel is ignored. A checked box writes
  the answer as `window.on_close` with `config::edit` (`overlays::write_on_close`).
  `Answer::Keep` sets `Session::keep_programs` then ends the window.
- Editor panes: `Session::open_editor` starts an `editor::Launch` as the program of a
  pane, in its directory and with its `PATH`, next to a given pane.
  `Workspace::open_beside` splits that pane to the right when it is wider than tall, else
  below; a split refused for lack of room is tried along the other axis, then the editor
  gets a new tab (a program that fails to start is only logged). The editor is the pane's
  own process, which the foreground program ignores, so the `Terminal` keeps its name
  and `foreground_program` returns it when nothing else runs: closing asks as for any
  program. `PaneLayout::editor` keeps the name when a window takes the pane back. A
  restored session opens a shell there instead.
- The PTY thread (`src/terminal/pty.rs`) is Graphene's own, with the structure of alacritty's
  `EventLoop`: one `polling::Poller` for the PTY, the child exit and the channel;
  `Msg::{Input, Resize, Shutdown}` sent through `pty::Sender` (mpsc + `poller.notify()`);
  a `WriteQueue` resumed on partial writes; `EIO` on read ignored until the child exit
  event, where what is left in the PTY is read before the loop stops; synchronized updates flushed with `stop_sync` on their timeout. Each read goes
  through `pty::OutputReader::parse` (which counts the bytes it parses, the absolute
  offset of the pane stream) and so `pty::handle_output`: `graphics::sequence::Splitter` first cuts the kitty
  graphics commands (`ESC _ G ... ESC \`) and sixel images (DCS with final `q`) out of
  the raw bytes, keeping its state across reads and passing every other APC / DCS
  through; for each image sequence, and after each full reset (`ESC c`), a synchronized
  update holding bytes is flushed and the `graphics::Handler` runs with the `Term` lock
  held: `graphics::StoreHandler` runs the kitty commands (`graphics::kitty::Kitty`)
  against the grid and the pane's `ImageStore`, places the sixel images, and clears the
  store on a full reset. The kitty replies it keeps are pushed to
  the `WriteQueue` after each parsed read. The cell pixel size given at spawn and on each
  `Msg::Resize` sizes the kitty placements without `c` / `r` and the sixel images. The VT bytes go through `pty::process`: `signals::Scanner` (built with the session token) splits it
  into byte chunks, block signals and screen clears; each byte chunk is parsed by
  `pty::feed` (the single parse step), and each signal or clear is applied by
  `Timeline::apply` right after the bytes of its sequence, so the live grid holds
  everything the shell wrote before it (a synchronized update holding bytes is flushed
  first, and its timeout flush also releases the signals held on the alternate screen).
  The modifyOtherKeys requests (`CSI > 4 ; n m`, `CSI ? 4 m`), which `Term` does not
  implement, go to `pty::Keyboard` instead: the level is stored in a
  `keyboard_protocol::ModifyOtherKeys` (an `Arc<AtomicU8>` shared with `Terminal`, read
  through `Pane::modify_other_keys` without locking `Term`), the query reply
  `CSI > 4 ; n m` is pushed to the `WriteQueue` after the read, and a full reset
  (`ESC c`) sets the level back to 0. The XTVERSION query (`CSI > q`) takes the same
  path, its reply `DCS > | graphene(<version>) ST` pushed to the `WriteQueue` too. The `Term` lock is leased before reading and held for at most 64 KiB of parsing.
- The `update-check` thread (started in `App::resumed` when `updates.check` is true)
  wakes up when a check is due, reloads `update.json`, calls GitHub only when the last
  check is one interval old or dated in the future (a wrong system clock: caught up at
  once as never checked, its cached release dropped; otherwise reuses the cached
  release), saves the state and
  sends `UserEvent::Update(Option<Release>)` when the release to show changes. The
  session stores it and requests a redraw. `Checker::apply` forwards new `[updates]`
  settings through an `mpsc` channel (`recv_timeout` is the sleep); `check = false` ends
  the thread, `true` again restarts it. A failed check is retried after one hour.
- What's new: `changelog.toml` (written by `scripts/changeset.mjs release` from the
  changesets, never by hand) is embedded in the binary by `update::changelog`, which reads
  the summaries of the versions, not their detailed entries. At startup
  `run_app` calls `update::start_whats_new`, which reads `update.json`, decides with the
  pure `whats_new_due` (no `seen`: record only; older `seen`: record, and open the changes
  in `]seen, current]` when `updates.whats_new` is on; same or newer: nothing; compared on
  `major.minor.patch`, so a dev build counts as its release) and writes `seen` before
  anything opens. It makes no network request and does not depend on `updates.check`.
  The changes to show (`Option<update::Range>`) are kept in `App.whats_new`; the first
  window that appears (`App::resumed`, or `App::show_quick` for a quick terminal started
  hidden) takes them (`App::show_pending_whats_new`) and opens the help panel on the
  version log (`Session::show_changelog`).
- Snippets (`app/overlays.rs`, `Session::insert_untyped`) and the Insert action of the
  hints (`app/hints.rs`) go through `Session::accept_untyped` (`app/copy_paste.rs`): a
  text holding hidden characters reaches no pane and an error toast
  (`ToastNotice::HiddenCharactersRefused`) shows its `hidden::excerpt` until closed or until
  another one is inserted. The clipboard is not checked.
- The other failures of an action show an error toast too, next to their log line. Code
  without access to the session sends it an event: a shell which does not start is
  `UserEvent::ShellNotStarted` (`EventProxy::shell_not_started`). `window.json` is written
  as the window closes, when no toast can show: its failure is only logged.
- Text from outside (clipboard, primary selection, the hint insert) goes through
  `Session::paste_external`. It is held when `clipboard.confirm_paste` is on, the text has
  a line break (`\n` or `\r`) and a target pane is not in bracketed paste mode:
  `Overlay::Guard(GuardRequest)` (`chrome::dialog::guard`, described by
  `DialogContent::guard`) keeps the text and the target panes, frozen at that moment, one
  dialog for the whole broadcast. It is never opened over another overlay (the paste is
  dropped), and it closes once none of its targets is left. "Cancel" has the focus when it
  opens (`GuardRequest.focus`): `Enter` gives the focused button, `Tab` and the arrows move
  it, `Escape` cancels, `Space` toggles "Don't ask again", which writes
  `clipboard.confirm_paste = false` only when the paste is allowed. Snippets, dropped
  paths (`Session::paste_text`) and the commands of the assistant are sent at once. The
  check is made in the session rather than in `Pane::send_paste`, which has no overlay and
  would ask once per pane of a broadcast.
- A program's clipboard write (`TermEvent::ClipboardStore`, OSC 52) goes through
  `Session::program_copies`, which follows `app/clipboard_policy.rs`: with
  `clipboard.program_write` at `deny` nothing happens; a pane which is not the active one
  of a focused window is refused; otherwise the text is written (`allow`) or held in the
  `ClipboardWrite` variant of the guard dialog (`ask`), which is refused while another
  overlay is open and closes with its pane. A toast (`app/toast.rs`, `ToastNotice`)
  tells of each write and refusal; `ToastStack` holds three at most, the deadline of the
  next information toast waking the event loop. `alacritty_terminal` stays at `Osc52::OnlyCopy`: the
  rule applies in the session, so a reload covers the panes already open.
- Links (a click, or the Open action of the hints) go through `Session::follow_links`
  (`app/hover.rs`), which sorts them with `links::follow`: opened, refused and logged, or
  gathered in the `OpenLinks` variant of the guard dialog, never opened over another
  overlay and closed with its pane. `egui_layer::dialog_box` folds the escaped addresses
  (`dialog::guard::fold_addresses`) to the width and height of the window.
- Banners stack in the order of `banner::Shown`. An `ssh` host without command blocks
  (`SshEvent::Unsupported`, with the reason sent by the bootstrap script) and a tmux too old
  (`Step::TooOld`) are error toasts (`ToastNotice`), not banners: the panes do not move.
- The update banner shows once the configuration error banner is gone. Its click
  targets are hit-tested in `left_press` before any selection: "Open release" runs
  `opener::open`, "×" hides the banner until a newer release, "Ignore this version"
  hides it and sends `Command::Ignore` to the thread, which writes `ignored` in
  `update.json` (written directly when the thread is not running).
- `update::installed` remembers the path of the executable when `app::run` or
  `app::run_quick` starts (the `.AppImage` file when the process runs from its mount
  point, else `current_exe()`), and every process Graphene starts from a window uses it:
  on Linux, `current_exe()` names a deleted file once an update replaced the executable.
- `installed::Monitor` compares the file at this path (device, inode, size, modification
  time) with the one the process started from: every 60 s (a deadline of
  `about_to_wait`), when the window gets the focus and when the quick terminal shows. It
  does not depend on `updates.check`. For another file, an `installed-version` thread
  runs `<executable> --version` and sends `UserEvent::Installed(Option<Version>)`: the
  version when it is strictly newer than the process, else `None`. A version that cannot
  be read (a file being written) is read again at the next check; one that was read is
  not, until the file changes again.
- `Session.banners.restart` (`RestartBanner`) shows that version; `None` withdraws it. Its
  "Restart" calls `Session::restart`, which sets what the next process reopens
  (`Session.restart`, a `restart::Reopen`) and leaves the event loop:
  - on the multiplexing server, `Reopen::Attach` with the server window
    (`Connection::window`). `exiting` sends the last layout and detaches
    (`Connection::leave`), the programs going on. The new process hands the server over to
    its binary as any launch does;
  - with local programs, `request_close(Target::Restart)` asks when one runs, then
    `session::hand_over` writes the snapshot to a `pending-<n>.json` (`Reopen::Restore`).
    The window stays open when it cannot.

  `exiting` then removes the session file (`SessionSaver::discard`), which would reopen the
  window twice, and keeps it when the server could not be told. `App.restart` (`Plan`) is
  launched once `run_app` returned, so with the window and its connection closed, and for
  the quick terminal once its lock is released: `[--quick [--hidden]]` with
  `--attach <window>` or `--restore-session <file>`. When it cannot start, the programs stay
  on the server for the next launch, and the file becomes the one of a window that ended
  (`session::give_back`).
- The other windows follow without a message between processes: the handover closes their
  connections, and each pane reports its end. Before `Session` handles the first one,
  `Session::follow_server` restarts the window, as above, when the connection closed while
  programs ran (`Connection::interrupted`), the server still listens (it did not crash) and
  a newer version is installed (`Monitor::newer_now`, which waits up to 1 s for
  `--version` when the file was replaced since the last check). A banner closed with "×"
  does not matter. The ends of the panes are then ignored; in any other case they close, and
  the answer holds for all of them (`Session.server_lost`).

- The `config-watcher` thread (`src/config/watcher.rs`, started in `app::run` when the config
  directory exists) watches that directory, its `themes/`, `shaders/`, `profiles/` and `layouts/` with `notify`,
  non-recursively: the directory, not the file, since editors save through a rename
  that replaces the watched inode. Creations, changes and removals of `config.toml`,
  `keybindings.toml`, `triggers.toml` or of a `themes/*.toml`, `profiles/*.toml` or `layouts/*.toml` are debounced (100 ms after the last one) and sent as
  `UserEvent::ConfigChanged`; reads are ignored, so the reload does not trigger itself.
  A watched file that is a symbolic link has its target watched too (the target's folder,
  the file itself on macOS where the watcher polls), and the links are read again before
  each reload.
  `App::reload_config` parses `config.toml` with the applied configuration as
  `previous` (an invalid value keeps its previous value, a syntax error the whole
  previous configuration) and reads `keybindings.toml` and `triggers.toml` again
  (`triggers.toml` is never created by Graphene), loads its theme, replaces the banner, then
  `Session::apply_config` updates every pane (`Term::set_options`, the timeline
  scrollback), the font (`Renderer::set_font` when the family changed; each pane
  keeps its `Pane::font_offset` from the new `font.size`), the triggers (`Session.triggers`,
  given to the timeline of each pane by `Session::sync_triggers`, also run by
  `about_to_wait` for the panes opened since; `Pane::trigger_generation` says which have
  them), the padding, the background
  opacity, the palette and the keybindings, then lays the panes out again. `width`,
  `height` and `startup_mode` only affect windows created afterwards.
- A request of the assistant runs on two threads (`assistant::worker`). `assistant-read` runs
  the provider: the key, the HTTP call and the blocking reads of the stream. `assistant`
  takes its events from a channel, groups the texts received within 30 ms and sends
  `UserEvent::Assistant(pane, request, event)` to the UI thread, which ignores a request
  that is no longer the current one. `Cancel` is an atomic flag: the UI does not wait for the
  threads, which send nothing more and end at the next read, at the latest when the read
  times out (120 s). Where the content of a local API goes (`Provider::locality`) asks its
  server, so it is never read on the UI thread either.
- A command provider (`assistant::provider::cli`) also starts `assistant-stdin`,
  `assistant-stdout` and `assistant-stderr`, which move the pipes of the command, so that
  `assistant-read` sees a cancellation within 50 ms and kills the process group.
- An `assistant-locality` thread asks an API provider where its content goes, then sends
  `UserEvent::AssistantLocality(name, generation, locality)`. The generation drops the answer
  of a provider changed meanwhile.
- A `keychain` thread (`platform::keychain::in_background`) runs one access to the system
  keychain, then ends: the call blocks for as long as the system asks the user to unlock the
  keychain, so it never runs on the UI thread. The job hands its result over itself. Code
  already on a thread of its own calls the `Keychain` directly.
- The settings process (`graphene --settings`, `settings::window`) has a UI thread of its
  own, with no PTY: the `settings-socket` thread reads the requests of other processes, and
  `config-watcher`, `appearance`, `history`, `keychain` and `assistant-*` threads work as
  in a window process, each posting to its event loop. The system fonts are scanned on a
  thread while the GPU starts (in turn on macOS). Closing waits up to five seconds for the
  history, so that an erase asked just before is not lost. Its `settings-terminals` thread
  looks every half second for the sockets of new terminals, and a `settings-terminal`
  thread per terminal reads what it says.
- In a window process, the `settings-link` thread accepts the connections of the settings
  process and a `settings-link-read` thread per connection reads them; both post
  `UserEvent::SettingsLink`. The UI thread writes the state of the window to them.
- The `history` thread (`state::history::writer`), one per window or settings process, is the only one
  to write the database of the block history. It gets the finished blocks
  from the timelines through a `Sink` (a channel, silent while the history is off), drops
  those of unlisted hosts and excluded commands or directories and the replayed ones which
  are not new, turns
  the others into records, their secrets masked, inserts and purges them. It shares a `Status` with the settings
  and sends `UserEvent::History` when it changes, or when the history can be turned on. It
  also erases what the history window or the settings ask (one block, those a filter keeps,
  everything), and says whether it could, so that the window lists again.
  While the keychain is locked it keeps at most 100 blocks, and reads the key again once
  that needs no prompt, or on demand. `App::exiting` waits half a second for it.
- A `history-reader` thread (`state::history::reader`) per open history window reads the key
  and the database for it: listings (the latest request only, so that typing does not queue
  searches) and previews, the stored text replayed there. It replies on a channel and sends
  `UserEvent::HistoryRead`, and ends when the window closes. It never creates the database.
  The window does not ask it while the history is paused, which would prompt the user to
  unlock the keychain; its **Unlock** button does.
- **Compare with previous run** starts a `history-reader` thread too when the pane has no
  previous run, only while the history is active: it answers one search
  (`Request::Previous`), sends `UserEvent::History(Event::Found)` and ends.
- An `assistant-models` thread (`settings::assistant::load_models`) asks an API for its list
  of models, on a click, and replies by the same event as the test below.
- An `assistant-test` thread (`settings::assistant::test`) runs the test request of the
  settings. It and the `keychain` threads started there reply with
  `UserEvent::AssistantSettings`, dropped once the settings asking are closed; closing it or
  editing the provider cancels the test.
- The `quick-terminal-hotkey` thread of the quick terminal process
  (`platform::hotkey`) watches the global hotkey. On X11 it reads the events of the key
  grab. Under Wayland (`WAYLAND_DISPLAY` set) it holds a D-Bus connection and a session of
  the XDG `GlobalShortcuts` portal (`portal.rs`), and each new hotkey replaces it: dropping
  the previous session closes its connection. Both send `UserEvent::Quick(Toggle)` at a
  press. The portal answers after the registration returned, so a failure comes back as
  `UserEvent::HotkeyFailed` with the number of the session, which drops the stale ones.
- The `appearance` thread (`src/theme/appearance.rs`) follows the system light/dark
  appearance and contrast: winit 0.30 does not report the theme on X11 or Wayland, so it
  reads `color-scheme` and `contrast` from `org.freedesktop.portal.Settings` (`ReadOne`,
  else `Read` on older portals) with zbus, then listens to `SettingChanged`.
  `color-scheme` 2 is light; 1, 0 (no preference), or no portal at all, dark. `contrast`
  1 is high; anything else, or no such key, normal. Both are sent together as
  `UserEvent::Appearance`. `App::watch_appearance` starts it only once a configuration
  sets both `theme.light` and `theme.dark` (at startup or by hot reload); at startup,
  `app::run` waits up to 200 ms for the first value so the first window opens with the
  right theme. `ThemeConfig::active` picks the theme to load; a new appearance goes
  through `App::reload_config`, the hot reload path. `AppearanceState` drops the request
  for high contrast once a theme is picked: the menu and the settings note the pick,
  and `App::take_theme_pick` takes it before the event loop waits.
