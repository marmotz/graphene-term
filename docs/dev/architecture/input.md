# Input

Part of the [architecture](../architecture.md).

- `Keybindings::action` (`src/input/keybindings.rs`: the default table of the platform,
  then the `[keybindings]` entries) checks app shortcuts first (paste, scrollback, font
  size, tabs, panes, command palette). Letters are matched on the character typed, else
  on the physical key; digits with `Alt`, `Super` or `Ctrl+Shift` on the physical digit
  row. While an overlay is open, keys go to it only.
- `input::platform::Platform` (`Linux`, `Mac`) is a value, not a `cfg`, so both
  behaviours are tested on any system: `Keybindings` holds the one its defaults
  (`Ctrl` or `Cmd`) and labels follow (`for_platform`; `new` takes
  `Platform::current()`). On macOS the shortcuts are looked up with the key without
  modifiers while `Option` is held (`event_shortcut_key`), since it composes other
  characters. `label_on` is the file form (`Cmd+Shift+T`), `display_on` what the interface
  shows (`⇧⌘T` on macOS, split into caps by `help::shortcuts::key_caps`); only the file is
  ever written with the former, and the searches accept both.
- Otherwise `Session::key_press` builds a `KeyInput` from the winit event (logical
  key, key without modifiers, physical key, location, text, modifiers and locks, press
  or repeat) and `input::resolve_key` runs, per input target, the editor commands, the
  shortcuts, then `keyboard_protocol::encode` with that pane's `TermMode` and
  modifyOtherKeys level, so a broadcast types each pane in its own protocol. `encode`
  picks an active kitty flag of `TermMode` first
  (`CSI code[:shifted[:base]] ; mods[:event] [; text] u`, `CSI 1;mods X`,
  `CSI n;mods ~`, keypad, side modifiers and media keys in the 57344+ area), then the
  modifyOtherKeys level (`CSI 27 ; mods ; code ~`), then the legacy xterm encoding
  (`key_to_bytes`: modifier parameter `1 + shift + 2*alt + 4*ctrl`, application cursor
  mode (`SS3`), Alt as ESC prefix, Ctrl+char control codes).
- `Config::term_config` sets `kitty_keyboard: true`: `alacritty_terminal` keeps the
  kitty mode stack (one per screen), answers `CSI ? u` and resets it on `ESC c`; the
  keys are encoded by Graphene.
- Releases: a non-synthetic release goes to `Session::key_release`, never to the
  overlays, the pane drag or the shortcuts. Each `Pane` keeps a
  `keyboard_protocol::SentKeys`, the physical keys whose press `deliver_key` wrote to
  the program (`Delivery::written`, so never a key taken by a shortcut, the editor or a
  selection replacement). A release is encoded only for those panes, even when the
  focus moved since, and only in a kitty mode with `REPORT_EVENT_TYPES`; it does not
  clear the selection or scroll. The set is emptied when a key event finds the program
  out of that mode, and for every pane when the window loses the focus. Repeats are
  presses with `KeyEventKind::Repeat`.
- Hint mode: `Ctrl+Shift+Space` (`hints`) freezes the active pane and labels its targets
  (`Pane::hints`, a `terminal::hints::HintMode`; `app::hints`). `key_press` hands it
  every key after the overlays and before the search bar, so none reaches the program or
  a shortcut, and the input method composes nothing. A label opens the action menu
  (`Overlay::Menu` with accelerator keys, `HintState::menu` of the session keeping its pane and
  targets), where `Space` checks the target instead. The mode ends on `Escape`, on any
  press, when the pane is resized or closed (`Pane::resize`), when another pane, tab or
  the settings are shown (`Session::sync_hints`, at each draw) and when the window loses
  the focus. The wheel does nothing over the frozen pane. With words that may be paths
  on screen, the labels wait for the `PathsFound` of the entry (`BatchKey`) at most
  150 ms (`Session::hint_tick`, `ControlFlow::WaitUntil`), keys being kept and replayed;
  a late or stale answer is dropped.
- Copy mode: `Ctrl+Shift+Y` (`copy_mode`) enters the built-in key mode `copy`, whose keys
  are ordinary actions (`copy_*`, `terminal::copy_mode::CopyMotion`) run by
  `Session::run_action`. `Session::sync_copy_mode` (`app::copy_mode`, after each key press
  and at each draw) makes the pane with the keyboard follow the active mode: on entry
  `Pane::enter_copy_mode` clears the selections, freezes the view
  (`Timeline::freeze_view`) and puts the cursor (`CopyMode`, a `RowSource` and a grid
  point kept in one block, moved by alacritty's `ViModeCursor::motion`); leaving unfreezes
  it and scrolls to the bottom. Another pane or tab, a resize, a press of the mouse, a
  menu, a dialog or the loss of the focus end both the mode and the pane state. The wheel
  scrolls without leaving and is not reported to the program. The cursor is baked in the
  captured frame (`Frame::with_copy_cursor`). The selection is an anchor in `CopyMode`;
  after each change it becomes a `TimelineSelection` set on the grids the frozen view
  shows, its copies included (`timeline_selection::apply_shown`), which the frame draws
  and `Y` / `Enter` (`copy, exit`) read (`timeline_selection::shown_text`). The mode also
  binds `previous_block`, `next_block` and `toggle_fold`: while the pane is in it,
  `Pane::navigate_block` and `Pane::toggle_fold` act on the block of the cursor
  (`CopyMode::jump`, `CopyMode::toggle_fold`) instead of the block selection. It binds
  `open_search` too (`/`, `Ctrl+Shift+F`, plus `Cmd+F` on macOS): while that bar has the
  keyboard, `key_press` skips the mode (`Session::copy_search_focused`), so `Escape` only
  closes the bar. `Searcher::search` reads what the frozen view shows
  (`Timeline::shown_current`, the blocks before it), the bar being searched again on entry
  and on leaving, and each current match moves the cursor (`CopyMode::go_to`), its
  highlights being drawn over the frozen rows.
- Any input scrolls the view back to the bottom.
- Rich input editor (`input_editor`): active while the current block is at an editing
  prompt (`timeline::Current::editing`, set by the `prompt` signal, cleared when the
  command starts), on the main screen and with the mouse not reserved for an
  application (`input_editor::rich_mode`, read with `Term` then `Timeline` locked). The
  keyboard branch checks `input_editor::prompt_command` before `action_for`, so the
  editor shortcuts win over the app shortcuts at the prompt only. Which keys they are
  depends on the `Platform` (`editor_command`): `Ctrl` on Linux, `Option` and `Cmd` on
  macOS, where `Cmd+Shift+Up/Down` stay the block navigation. The one line fields
  (`line_edit::LineEdit::key` and `classify`) take the same parameter. A move clears the
  selection, and each command writes its private sequence (`CSI <code> u`, bound by the
  integration scripts). A simple click on the live grid writes
  `input_editor::click_moves` (`CharLeft` / `CharRight` over the buffer distance from
  the cursor, the click bounded by `Current::prompt_start`) on release. `Extend` and
  `SelectAll` set the selection (`input_editor::extend_selection`) and
  an `input_editor::PendingExtend`; the next `Wakeup` where the cursor moved updates the
  selection end there, recaptures the `SelectionSnapshot` and writes the primary
  selection. `SelectAll` first writes `BufferStart` and keeps an
  `input_editor::SelectAllWait`: once the cursor moved (or 100 ms passed, checked by
  `Session::select_all_tick`), `Pane::advance_select_all` anchors the selection there and
  writes `BufferEnd`. A key typing text, `Backspace` / `Delete` (`input_editor::replacing_text`)
  or a `DeleteWord` / `InsertNewline` command (`command_replacing_text`) over a
  selection in the input (`input_editor::input_selection`, from
  `TimelineSelection::live_ends`) writes `input_editor::replacement_bytes` instead, then
  clears the selection. The `prompt;indented` signal of fish sets
  `Current::prompt_indented`: `timeline_selection::text` then drops the blanks fish draws
  before the lines after the first one from a selection made in the input.
- Input method (`ime`): the terminal window allows it (`set_ime_allowed`, from
  `[keyboard] ime`, set again on reload; `ImePurpose::Terminal`); the settings tab turns
  it off while shown, egui allowing it in its text fields, and the window takes it back
  when the tab is left. `WindowEvent::Ime` goes to `Session::ime_event`: a `Preedit`
  sets the `ime::Composition` (an empty one clears it), tagged with what has the
  keyboard (`keyboard::ImeTarget`: a pane, its search bar, the palette, something else);
  a `Commit` clears it and `Session::commit_text` delivers the text: to the open
  command palette (`CommandPalette::insert`, which filters), to the focused
  search field, or to every `input_targets()` pane through `ime::commit_to_panes`
  (rich mode: `replace_selection` first, else `type_bytes` with the UTF-8 bytes), never
  through `resolve_key` nor the shortcuts; the other overlays take none. `Disabled`, the loss
  of focus and `[keyboard] ime` turned off clear it; after each window event,
  `follow_ime_target` clears it once its target lost the keyboard. `key_press` ignores
  a key during a composition.
- Composition display: in `Session::draw`, the composition of the active pane (target
  `ImeTarget::Pane`) goes into its `FrameKey` with `Pane::rich_mode` (read before the
  `Term` lock), and `Frame::with_preedit` draws it from `Frame::anchor`, the cell of the
  terminal cursor set by `Frame::capture`: underlined cells in that cell's colors, wide
  characters on two cells (`unicode-width`), the cells right of it shifted in rich mode
  and drawn over otherwise, cut at the right edge; the cursor (a baked block cursor is
  taken back and baked again) follows the cursor of the composition, or is hidden. The
  grid of the terminal is never written. After each redraw, `Session::place_ime_area`
  gives `set_ime_cursor_area` the anchor cell in physical pixels
  (`ime::CursorArea::of_cursor`, from `GridLayout::cell_x` / `row_top`), only when it
  changed since it was given last (`Session::ime_area`, forgotten when the input method
  is allowed again).
- Composition in a modal box of egui (targets `ImeTarget::Palette` and `ImeTarget::Name`):
  `egui_layer::text_field` shows it at the caret of the field, over its selection, with a
  line under it; only the committed text filters the palette. The frame gives where the
  candidate window goes (the start of the composition, else the caret), kept in
  `Session::overlay_ime_area` for `Session::place_ime_area`
  (`ime::CursorArea::of_rect`).
- Composition in the search bar (`ImeTarget::Search`): the same field drawing shows it in
  the focused bar (`egui_layer::search_bar`) and gives the area of the candidate window.
- Mouse wheel: block or timeline scrolling on the primary screen (see [Command blocks](command-blocks.md)),
  arrow keys on the alternate screen when the application enabled alternate scroll.
- Mouse reporting only covers the live grid's rows (`mouse::reports_at`: a
  `Hit::Cell` whose source is `RowSource::Live`), or the whole window on the alternate
  screen; the cell sent is the live grid's viewport cell. Frozen blocks, the margin,
  the chevrons, the gaps and the blank space below the cards (`Hit::Blank`) are always
  Graphene's: there the pointer is the I-beam and clicks select. A gesture the
  application owns keeps being reported until its release, wherever the pointer goes.

## Mouse selection

- `layout::point_at` converts the cursor pixel to a viewport cell and side (the margin
  clamps to the first column), then `view::point` to a grid point through the view
  rows (the view may be scrolled).
- Left press: `ClickTracker` counts clicks (400 ms, same cell) and `selection::
  selection_type` picks a `Simple` (or `Block` with `Ctrl`), `Semantic` or `Lines`
  `TimelineSelection`, or `Shift` extends the existing one, across blocks too.
- `CursorMoved` while pressed updates the selection. Left release clears an empty
  selection (simple click), otherwise writes the cleaned text to the primary selection.
- Auto-scroll: in `about_to_wait`, while dragging with the cursor above or below the
  grid (`layout::vertical_overflow`), the timeline scrolls by `selection::
  auto_scroll_delta` lines (1 plus 1 per cell height of overflow, capped at 10) every
  50 ms (`ControlFlow::WaitUntil`) and the selection end follows the edge row. Disabled
  on the alternate screen, which has no history.
- Animations: `about_to_wait` also calls `Session::animate`, which advances the due
  frames of the image stores of the shown panes (redraw requested when a frame changed)
  and returns the next frame deadline. The event loop waits until the earliest of it and
  the auto-scroll deadline; with neither, it waits for events only, so no timer runs
  while no shown pane plays an animation.
- Notifications: `about_to_wait` also calls `Session::notices_tick`, which sends the
  notifications waiting in the `Outbox` of a pane and the late badge once
  `[notifications.rate_limit]` allows them, and returns the next deadline, `None` when
  nothing waits.
- Middle press pastes the primary selection through `input::paste_bytes` and, like
  every paste, clears the selection.
- Text change: the release stores a `selection::SelectionSnapshot` in the `Session`.
  On each `TermEvent::Wakeup`, `SelectionSnapshot::validate` restores the selection if
  `Term` erased it, then clears the whole selection (and drops the snapshot) when its live text
  differs from the snapshot. Every place that clears the selection drops the snapshot.
- Left and middle clicks over the live rows are ignored when the application enabled
  mouse reporting, unless `Shift` is held (`selection::mouse_reserved`).
- A left press in the margin (`layout::hit` gives `Hit::Margin`, the status stripe) or
  on a chevron or a bookmark icon (`Hit::Chevron`, `Hit::Bookmark`) is checked first and is always Graphene's, even
  under mouse reporting: the chevron toggles the fold of a card that has one, the
  margin selects the block of its row (`Shift` and `Ctrl` select several, see [Command blocks](command-blocks.md)), elsewhere it is ignored. A left press on a fold summary unfolds its block instead of selecting.

## Links

- `links::link_at(term, point)` on the grid of the cell under the pointer (the live
  grid, or the frozen header or output of a block, `Pane::link_at`): the OSC 8
  hyperlink of the cell (`Cell::hyperlink`), extended over the adjacent cells with the
  same id and URI across wrapped lines; otherwise a URL found by a `RegexSearch` over
  the logical line (`line_search_left` / `line_search_right`) for `http`, `https`,
  `file` and `mailto`, trailing punctuation and unbalanced `)` / `]` trimmed. A `Link`
  carries its cell range, its `Target` (a URI, or a file path with its line and column)
  and `explicit` (OSC 8).
- File paths, when the cell has no URI and `links.file_paths` is on:
  `path_lookup::request` gives the `paths::candidates_at` of the cell and the directories
  to resolve them in (the block's start and end directories, else `Terminal::title_dir`),
  or nothing on a header, a fold summary, the prompt being edited, a remote block or a
  command running `ssh` and the like. `Session` sends that `PathKey` to the lookup thread
  once, keeps it in `Hover::path`, and drops an answer whose key is no longer the hovered
  one. The priority is OSC 8, URL, then path.
- Hover: `Session::update_hover` looks the link up again when the cell under the mouse
  changes (`CursorMoved`, wheel, release) and always on a `Wakeup` of the hovered pane,
  and keeps `Hover::link`; none while an overlay is open or a gesture is in progress.
  The link is Graphene's (`Session::active_link`, `links::active`) except over rows
  where the application captures the mouse (`Pane::captures`), where `Ctrl` must be
  held.
- Mouse modifiers come from the `Platform`: `mouse_command` (`Ctrl`, `Cmd` on macOS) for
  links, the wheel zoom, the broadcast click and the block toggle of the margin, and
  `block_select` (`Ctrl`, `Option`) for the rectangle. On macOS a press that starts a
  rectangle never places the shell cursor (`selection::click_places_cursor`). The `Ctrl`
  clicks named below are `Cmd` clicks there; the codes sent to programs
  (`input::mouse`) do not depend on the platform. An active link turns the pointer into the hand and is underlined by
  `Frame::underline_link` after the capture.
- Click: a left press on a link records a `LinkPress` (cell, click rank, modifiers,
  whether the application captured the mouse); the selection logic runs unchanged, so
  drag, double and triple-click from a link select as before. Where the application
  captures the mouse, a `Ctrl` + press on a link is consumed by Graphene (never
  reported). The release opens the link when `links::click_opens` allows it (same
  cell, same link, simple click without `Shift`, or the consumed `Ctrl` + click) and
  `links::may_open` too. A press and its release read the link with
  `Session::link_under`, which takes the found path from `Hover::path`. A URI goes to
  `opener::open`; a path, and a `file:` URI, go to the lookup thread, which reads the
  file (`platform::editor::plan`) and answers with the desktop, a program of its own or a
  pane (`Session::open_editor`). A `file:` URI naming a folder or nothing stays with the
  desktop.
- Tooltip: while the active link is an OSC 8 one (`explicit`), `Session::tooltip_layout`
  places its URI in a box (`chrome::tooltip::TooltipLayout`: below and right of the
  pointer, moved left to stay in the window, above the pointer near the bottom edge,
  at most the window width with the URI cut by an ellipsis) drawn last in the overlay.
  It goes away with the hovered link (mouse moved off it, `CursorLeft`, content
  changed on `Wakeup`) and on a wheel event (`Hover::tooltip_hidden`, cleared by the next
  mouse move).
