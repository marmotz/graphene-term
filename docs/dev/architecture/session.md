# Session and window

Part of the [architecture](../architecture.md).

## Session and panes

- `App` routes each window event by `WindowId` (`app::route`): the terminal window's
  events go to the session, those of an unknown window are dropped. The GPU context
  (`renderer::Gpu`: instance, adapter, device, queue) is created with the terminal
  window, whose surface picks the adapter (backends of `BACKEND_ATTEMPTS` in order),
  and is kept in `App` as an `Arc<Gpu>` for the other windows. Each `Renderer` keeps
  its own surface, configuration and layers, and recreates a lost surface on the
  shared instance.
- `Session` owns the window and what is shared by every pane: the renderer, the
  clipboard, the modifiers, the configured font size (each pane draws at its own
  `font_offset` from it), the banners, the mouse gesture in progress
  (`Drag`) and the open overlay. What the pointer is on, and the shape it takes, are
  grouped in `Session::hover` (`app::hover::Hover`). Its `Workspace<Pane>` holds the tabs; each tab is a
  binary split tree (`workspace::tree::Node`) whose leaves are `PaneId`s, with its
  active pane and zoom flag.
- `Pane` owns everything about one shell: its `Terminal`, its `GridLayout` (the pane's
  rectangle), its scroll anchor, selection, block selection, mouse reporting state and
  title. It never touches the window: it raises a redraw flag and hands the text for
  the primary selection back, which `Session::flush_panes` applies after each event.
- Every terminal event carries the `PaneId` of its pane
  (`UserEvent::Terminal(PaneId, Event)`, set by `EventProxy`), so the session routes it
  to its pane; events of a closed pane are dropped. A redraw is only requested for a
  pane shown by the active tab.
- Keys go to the active pane; mouse presses and the wheel go to the pane under the
  pointer (a press in an inactive pane focuses it first). A press goes to the first of:
  the overlay, the banner, the tab bar, a divider, a pane title bar, a search bar, a pane.
- History search: `Ctrl+Shift+F` (`open_search`) opens the search bar of the active
  pane (`Pane::search`, a `pane_search::SearchState`), or gives it the keyboard back with
  its text selected; it does nothing while a full-screen application shows, and an open
  bar closes once one does (in copy mode, what counts is what the frozen view shows, and
  the search covers that view alone: see [input](input.md)). While the bar has the keyboard, `key_press` hands it every
  key after the overlays (`pane_search::bar_key`): `Enter` / `Shift+Enter` go to the
  older / more recent match through `view::reveal_line`, `Escape` closes it (the view
  stays), the paste shortcut pastes into the field, the other shortcuts run as usual,
  and no key reaches the shell. A press in the pane content gives the keyboard back to
  the shell, the bar staying open; a press on the bar gives it to the bar. Each edit
  searches again (`SearchState::requery`) and shows the new current match; each frame,
  a pane whose revision changed is searched again without moving the view
  (`Pane::refresh_search`). The bar is drawn in the interface layer over the rows
  (`egui_layer::search_bar`, from `chrome::search_bar::SearchBarLayout`, its field the
  shared `egui_layer::text_field`, with the composition of the input method), under the
  interface layer. While the bar is open, the frame
  of the pane paints the background of the matches whose source is in the view after
  the capture (`Frame::highlight_matches`, `ui.search_current_background` for the
  current one, `ui.search_match_background` for the others, the text keeping its
  colors); `FrameKey` holds `SearchState::revision`, which changes with the matches and
  the current one, so a frame is captured again only then.
- New panes (split, new tab) start their shell in the active pane's directory
  (`Terminal::current_dir`, from `/proc/<pid>/cwd` on Linux, `proc_pidinfo` on macOS), else `$HOME`.
- Closed tabs and panes can be opened again (`reopen_closed`). `Session.closed`
  (`workspace::closed::ClosedStack`, 10 entries, in memory, cleared when the quick terminal
  starts over) is filled by the two user closing paths of `app/panes.rs`: `Session::close`
  records a whole tab once, `Session::close_pane` (gestures, ended shell, `graphene ctl
  close`) records one pane, or its tab when it was the only one. tmux tabs are never
  recorded, and code that drops panes for its own needs calls `Workspace::close_pane`, which
  records nothing. A tab comes back through `Workspace::append` then `move_tab`, a pane
  beside the smallest subtree holding what is left of its former sibling (`Node::insert_beside`,
  refused when the panes would not fit the window: it then gets a new tab), with a new shell
  from `layouts::restored_pane`. `Pane` keeps the last directory read, for a shell that ended.
- Each closure also keeps, per pane, the history fingerprints of its blocks (`Closed.blocks`).
  `Timeline::record` adds the fingerprint of every block it sends to the block history, the
  1000 newest of a pane, and `ProfileSource::fingerprints` reads them when the pane closes.
  `ClosedStack::reopen` returns them under the new pane ids. Kept in memory only, rather than
  as a pane column in the database: each new shell has a new token, and the stack is never
  written to disk. A fingerprint may match no row (excluded, erased or purged block).
- Reopening reads those blocks back (`Session::restore_output`). `Timeline::reopen` keeps the
  fingerprints for the next closure and leaves free ids before the blocks of the new shell,
  which already runs. `History::fetch` asks the writer thread (`Message::Fetch`), which
  answers after what was sent to it before, the interrupted block included, then sends
  `Event::Restored`; it never unlocks the keychain. `Timeline::restore` replays the newest
  records the scrollback has room for (`replay::screen`, at the width of the pane) and puts
  them first, with a separator. They are `BlockKind::Restored`, without a position in the
  output of the pane: left out of saved folds and bookmarks and of the kept journal ranges.
  The separator, and the hint shown with the history off, are `BlockKind::Note`.
- The journal of a reopened pane does not hold those blocks, so the window layout keeps their
  fingerprints (`PaneLayout.restored`, from `Timeline::saved_restored`: the list given to
  `reopen`, without the blocks of the pane's own shell, which the replay gives back). A window
  taking the pane back (`--attach`, restart, moved tab) passes it to `reopen` before the
  replay, then asks the history again (`Session::fetch_restored`).
- The command running in a pane about to close is recorded first: `panes.rs` calls
  `Pane::interrupt_command` on the panes of `Workspace::reopenable_panes` (none when the
  window ends with the closure, never a pane of tmux) before their fingerprints are read.
  `Timeline::interrupt` leaves the alternate screen, makes a block of the running command
  and records it through `Timeline::record` with `interrupted` set (column of `history.db`).
  It does nothing once the pane's program ended (`Timeline::program_ended`: an `exit` is not
  an interrupted command) or during a replay.
- `graphene -e <program> [args]` stores the program in `App.first_program`; the first
  pane takes it (`Option::take`) and `Terminal::spawn` starts it instead of the shell,
  without shell integration (`terminal::launch`). Every later pane starts the shell.
- Every process starts from a `terminal::SpawnSpec` (directory, program, variables).
  `panes::launch_spec` resolves it: the requested profile, else `profiles.default`
  (`config::profiles::resolve`), over the directory the pane would start in; `-e` then
  replaces the program and keeps the launch directory (`panes::with_program`). A pane
  keeps the name of its profile (`Pane.profile`), saved in `NodeSnapshot::Pane`, and is
  restored with its command and variables in its saved directory.

## Layouts

- `config::layouts::LayoutFile` is a list of tabs, each a tree shaped like
  `NodeSnapshot` whose leaves also carry `command` and `env` (`LeafSpec`).
- `Session::open_layout` reads it and `append_layout` turns it into `TabSnapshot`s plus one
  `LeafSpec` per leaf, depth first, and appends them with `Workspace::append`, the path of session restore. Each leaf
  starts from its profile (else the default one) under its own command, directory and
  variables. Layouts are read when opened, nothing is cached.
- `Session::save_layout` captures `Workspace::snapshot` into a `LayoutFile` and writes it
  with `toml_edit`, after a dialog when the name is taken. The name is typed in the name
  box (`chrome::name_box`).

## Appearance per pane

- `Session.palette` is the palette of the window: tab bar, banner, overlays, settings.
- `terminal::appearance::Appearances` (`Session.appearances`) gives the palette of the
  grid and title bar of a pane from the name of its profile: the theme of the profile,
  else that of the window, under its `[colors]`. A pane that changes nothing shares the
  `Arc` of the window. Profiles and themes are read once; a reload of the configuration
  or a theme preview calls `reset`.
- `Appearance.font` (`PaneFont`) holds the family, size, line height, letter spacing, fallback list and bold and
  italic faces of the profile.
  `Session::pane_font` turns them into the `GridFont` of the pane (`font.size`, then the
  profile, then the zoom of the pane, at the window scale), used by `relayout` for the
  cell and by `redraw` for the glyphs.
- `Session::redraw` captures each frame with the palette of its pane (`FrameKey` holds
  it, so a change captures again); the title bar takes `PaneBarLayout.colors`, and OSC
  color queries are answered from the same palette.
- The window is cleared with its own background (`UiLayer.background`); a pane of
  another color first fills its rectangle with a pipeline that replaces the pixels, so
  `window.background_opacity` applies to it too.
- Automatic switching: output in a pane sets a deadline (`Pane::expect_context_change`,
  200 ms later and at most once per `TITLE_REFRESH`) that `Session::rules_tick` serves from
  `about_to_wait`. It reads a `RuleContext` (`Terminal::context`): from `/proc` for a local
  pane, from the multiplexing server for a remote one (cached, never waited for, the pane
  is woken when it changes), from the timeline in an ssh session. Only a changed context is
  matched against the rules; `Pane.rule_profiles` then holds the profiles that match, and
  `Appearances::of_layers` merges them over the profile of the pane, first setting wins. A
  changed font lays the panes out again. The same context gives the automatic icon of a
  tab, so it is read while there is a rule or `tabs.icons` is on
  (`Session::reads_context`); a program of another icon redraws the window.

## Tab rename

- `Tab.custom_title` (`Workspace::rename_tab`, trimmed, empty gives `None`) wins over
  the active pane's title in `Workspace::tab_title`, so the tab bar, the palette and
  the window title (`Session::refresh_title`) show it; the pane bars keep
  `pane_title`. It moves with its tab, a pane moved into the tab keeps it, and a tab
  made by detaching a pane has none.
- `Action::RenameTab` (palette, no default key, on the active tab), the tab menu entry
  (`Command::RenameTab(index)`) and a double click on a tab (`tab_bar::opens_rename`
  over `Session.tab_bar_clicks`, the drag is not started) open
  `chrome::name_box::NameBox` as the session overlay, prefilled with the shown
  title, all selected. It knows the tab by its active pane, so a tab closing meanwhile
  does not shift it. `Enter` renames, `Escape` or a click beside the box cancels. The box
  is an egui modal (`app::redraw::overlay_view`); its keys and input method stay with the
  window (see [ui.md](ui.md)).
- The list of bookmarks (`Action::ListBookmarks`) is the command palette over other
  entries: `Timeline::bookmarked_blocks` gives the marked blocks of the active pane,
  `command_palette::bookmark_entries` turns them into `Command::Bookmark` entries, and
  `Pane::show_bookmark` selects the chosen block and scrolls to it.
- The same box names a bookmark (`NameBox::bookmark`, a pane and a block): from
  `Action::NameBookmark` (palette, no default key, the focused block of the selection or
  the last finished one), the context menu (`Command::BlockNameBookmark`, the clicked
  block) or a double click on the drawn name (`Session.bookmark_name_clicks`). Entering
  marks the block; a block evicted meanwhile is ignored.

## Window startup

- `App::create_session` sizes the window with `initial_window` (pure): the configured
  `width`/`height` (`default`, and `maximized` which also maximizes it), or the size and
  maximized state of `window.json` (`remember`; nothing remembered falls back to
  `default`). `window.json` is only read in `remember` mode.
  It only chains named steps: `window_frame`, `window_attributes`, `open_window`,
  `spawn_workspace` beside the GPU setup, `load_effects`, `build_session`, then
  `run_opening`. `run_app` does the same for the process: `load_launch_config`,
  `connect_to_detached`, `join_session`, `watch_config`, `build_app`, the event loop.
- The window is created hidden and shown once the renderer is ready, so it never shows
  empty. `Gpu::new` runs on its own thread (`gpu_alongside`, in sequence on macOS) while
  `spawn_workspace` loads the glyphs, connects to the multiplexing server (or starts it;
  an ordinary launch connects before the window, see
  [Detached windows](multiplexing.md#detached-windows)) and spawns the shells there (see
  [Remote panes](multiplexing.md#remote-panes)). winit asks for the maximized
  state with a client message that X11 window managers ignore before mapping, so
  `x11_window::preset_states` writes `_NET_WM_STATE` on the hidden window instead.
  The window manager still sends the maximized size just after mapping: `MaximizeHold`
  (`app/redraw.rs`) holds the first frame while the window keeps its creation size, for
  150 ms at most.
- On X11 the first working GPU backend is kept even when its surface is opaque
  (`first_transparent` with `opaque_enough`): `x11_presenter` covers transparency, and
  probing OpenGL as well costs tens of milliseconds.
- `Session.restore` (a `WindowState`) follows the `Resized` events: the last inner size
  seen while the window was neither maximized nor in full screen, in logical pixels, and
  whether it was maximized outside full screen. winit 0.30 has no getter for the restore
  size, and the inner size of a maximized window is the screen. `ApplicationHandler::exiting`
  saves it to `window.json` whatever the mode, so every exit path (window closed, last shell
  exited) is covered. The position is not saved there.
- Full screen (`toggle_fullscreen`) is `Fullscreen::Borderless(None)` and is never saved.
  The quick terminal keeps it while hidden: `app/quick.rs` then neither places nor slides
  the window, and on X11 writes `_NET_WM_STATE_FULLSCREEN` again before showing it, as the
  window manager forgets the states of an unmapped window and winit does not set it again.
- `window.startup` (read at launch) decides what the window opens. `opening` (pure,
  `app/layouts.rs`) picks a layout (`--layout`, else `layouts.default` with `layout`) or
  the picker, applied at the end of `create_session`: `Session::open_layout` replaces the
  unused single pane, `open_startup_picker` is a `CommandPalette` of `startup_entries`
  (`session::has_last`, `layouts::list`). The quick terminal, `-e`, `--no-restore` and a
  window reopened or taken back ask nothing, nor does a new window asked from another
  one (`--new-window`). Its "last session" entry runs
  `session::reopen_last`, which works like `session::start` for a process already in the
  folder. Nothing is saved while the picker is open: closing it leaves the last session.
  `window.restore_session`, the old switch, is rewritten as `window.startup` at load
  (`migrate_restore_session`).
- The `new_window` action (`Session::new_window`) starts `graphene --new-window --cwd
  <folder>` (internal options) through `spawn_window`, the folder being the one a new
  split would use (`new_pane_start`); `--cwd` wins over the folder of the default
  profile. Such a launch takes back no detached window and reopens no saved one, but is
  saved in the session.
- Every launch of an ordinary window or of the quick terminal claims an `Instance` in
  `<state_dir>/sessions/`: a `flock(LOCK_EX | LOCK_NB)` on `<pid>-<start ns>.lock` held
  for the life of the process, so an instance is alive while its lock cannot be taken
  (`session::is_alive`). `about_to_wait` hands `Session::window_snapshot` to
  `SessionSaver::tick`: checked every `SESSION_SAVE_INTERVAL` (2 s; `cd` sends no event),
  rewritten only when its JSON changed, else its modification date is touched every
  `HEARTBEAT` (10 s) to date a crash. `exiting` writes the final snapshot with
  `closed_at`; a window whose last shell exited saves no tab. The quick terminal and
  launches with `-e`, `--columns`/`--lines` or `--no-restore` take no part
  (`session::participates`): no file, no lock; a restart still reopens the window of
  such a launch and removes its file (`session::take`). When `startup` is not `session`,
  `session::start_unrestored` claims the instance without restoring, removing the
  snapshots the next restoration would drop so that they do not pile up.
- Restoration (`session::start`, from `run_app`): under the blocking
  `sessions/.restore.lock`, an alive instance of the same `WindowKind` (read from its
  JSON, `Normal` when missing or unreadable) means a fresh window. Else the dead
  snapshots of that kind are dated by `closed_at`, else their modification date (a
  crash), and `select` keeps those ended within `GRACE` (15 s) of the latest: the
  latest is renamed to the new instance's file and handed to `App.restored`, older ones
  are removed, `pending-*` files are skipped. Each other kept one is renamed to a free
  `pending-<n>.json` (`park`) and reopened by `graphene --restore-session <file>`
  (`spawn_restored_window`: own session, null stdio, a thread reaps it); a file whose
  process cannot start is removed. That child skips the live-instance test and `GRACE`
  (`session::adopt`): under the same lock it claims its instance and renames the file
  to it, a missing, unreadable or non-`pending-*` file meaning a fresh window. The
  global lock is released once the instance is claimed and the windows handed over, so
  the next launch sees it alive.
  `create_session` then takes the saved size whatever `startup_mode` (`launch_window`),
  the saved position only when its screen is in `available_monitors()`
  (`session::restored_position`), and `spawn_workspace` rebuilds the tabs with
  `Workspace::restore` inside the `gpu_alongside` closure, each shell in
  `session::nearest_existing_dir` of its saved directory. A shell that fails is left
  out, and an empty tab with it; no pane at all (a snapshot with no tab included) falls
  back to the fresh single pane. The restored panes are laid out once the session is
  built (`Session::relayout`).
- The window is always created transparent (`with_transparent(true)`: winit only
  honours it at creation on X11). `Renderer::new` picks the `PreMultiplied` surface
  alpha mode, else `Inherit`, else the first one with a warning (the opacity is then
  ignored). Only the clear color carries `window.background_opacity`, premultiplied
  (`scene::premultiplied`): cells on the default background show it, every rect
  (explicit backgrounds, selection, cursor, banner, interface) stays opaque.
- When no surface can be transparent (Vulkan on X11), `x11_presenter` draws into an
  offscreen target read back and sent to the window with `PutImage`. An opaque window
  (`background_opacity` 1.0) is presented by the GPU surface instead
  (`Renderer::choose_x11_presentation`, also on a reload that changes the opacity): the
  surface is dropped before going back to X11, which draws into the window itself. The
  readback does not wait for the GPU: `render_x11` starts it, `about_to_wait` calls
  `Renderer::finish_presentation` (polled every `READBACK_POLL`) and the next frame
  finishes the previous one first. Pixels are packed as a byte shuffle (a copy from a
  BGRA target to the usual ARGB visual) when every channel is 8 bits. These frames are
  not paced by the monitor, so `Renderer::frame_due` puts a redraw off until one refresh
  period after the last one (`Session::deferred_redraw`).
