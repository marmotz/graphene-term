# User interface

Part of the [architecture](../architecture.md).

## Context menus

- A right press on a pane (content or title bar) opens the pane menu
  (`chrome::context_menu::pane_menu`): stop watching while a watch is on
  (`MenuContext::watching`), copy and paste, the pane actions, the copies of a finished
  block, the Block, Data and Assistant submenus (`block_sections`), then settings, the
  theme submenu and quit (the quick terminal adds `QuitQuickTerminal`). Every menu is
  assembled by `sections`, which drops the empty sections and puts a separator between
  the others. The menu of a header bar button (`block_menu`) is stop watching and
  `block_sections` alone. A right press on a tab
  opens the tab menu (`tab_menu`), whose close and rename entries keep the clicked index.
  Its sections are new and close, the move submenu, the group entries (`group_entries`:
  Add to group off a group, else Remove from the group and Move to group without the
  current one), rename, color and icon, then the application entries.
- The menu is the session overlay (`Overlay::Menu`): it takes the keys and presses
  while open (a press outside closes it), the wheel does nothing, and entries
  the context disables (`MenuContext`: last pane, only tab...) cannot be chosen. A
  chosen entry closes the menu, then runs (`Session::menu_outcome`): an action goes
  through `Session::run_action` like a shortcut, a block entry copies or folds that
  block, a theme entry writes `theme.name` to `config.toml`.
- `egui_layer::context_menu` draws it, without dimming the window: it only paints, on a
  layer over everything egui draws. The window keeps the keys and the pointer, which
  hits the `MenuLayout` (`ContextMenu::hit_at`) the view computes in points with egui's
  text widths and keeps in the model, so a press never depends on egui knowing where
  the pointer is in a layer just created.

## Command palette

- `Ctrl+Shift+P` (`Action::CommandPalette`) opens `chrome::command_palette::
  CommandPalette` as the session overlay (`Overlay::Palette { palette, snippets }`). Its
  entries are every `Action::ALL` (label from `i18n`, shortcut from
  `input::shortcut_label`), then the snippets, then each tab and, for a tab holding
  several panes, each of its panes.
- The full palette also lists the SSH hosts of `~/.ssh/config`
  (`config::ssh_config::hosts`, read at each opening): `Command::Host(name, place)`, and,
  for a query `ssh <destination>`, an entry of that destination listed first. `Enter` and
  a click give their modifiers to `CommandPalette::choose`, which sets the place (new
  tab, or a split when `HostSplits` allows it). `Session::open_host` opens the pane with
  the default profile without its command and types `ssh <host>` as its
  `Pane::startup_line`, as the panes of a layout do.
- The snippets are resolved when the palette opens (`Session::snippets_here`, from the
  current directory of the active pane, `snippets::discovery::discover`) and kept by
  the overlay: `Command::Snippet(i)` indexes them. Their entry shows the name as label,
  `global` or the shortened folder of the level where the shortcut goes, and
  `Entry.keywords` (description and tags), which the search matches after the label
  without highlighting them. They are not in the recent actions file. `Ctrl+Shift+S`
  (`Action::Snippets`, outside `Action::ALL` like the palette) opens a palette reduced
  to the snippets, with its own search hint. Choosing a snippet without parameter pastes
  it (`Session::insert_untyped`, so at the cursor of the prompt and to the broadcast).
- Choosing a snippet with parameters (`Snippet::insertion` gives `None`) replaces the
  palette by `Overlay::SnippetPopup(snippets::fill::SnippetFill)`. The model (pure) holds
  one `input::line_edit::LineEdit` per parameter (`Snippet::fields`: declaration
  order of first appearance), each starting with the default, the first one active and
  selected. `Tab` / `Shift+Tab` stop at the ends, `Enter` gives `FillOutcome::Insert(filled)`
  (`template::fill` of the values) unless a required value is empty, which becomes active,
  `Escape` or a click beside the box `Cancel`; a click on a value focuses it and places the caret
  (`grid::Placed::hit`; every one line field turns a click into an offset with
  `line_edit::offset_at`). Copy, cut, paste and select all go through `line_edit::classify`, as in the
  palette, and the popup highlights the selected cells only. `Session::snippet_popup_outcome` closes the overlay and pastes with
  `Session::insert_untyped`, as for a snippet without parameter. Nothing is written in the
  terminal before. The box is a modal of egui (`egui_layer::snippet_box`), near the top
  like the palette but `WIDTH` wide: title and description, the command on a grid of
  fixed-width columns (`snippet_box::grid::CommandGrid`: `SnippetFill::pieces` put cell by
  cell, wide characters on two columns, wrapped at the last column, at most `MAX_ROWS`
  lines scrolled to keep the caret shown) with a tag per value and line, then the active
  parameter, its position and help, and the keys. The command is written in the face of
  the terminal grid (`fonts::GRID`) with the colors of the terminal (`PopupColors`), the
  values with the interface colors (`palette_match` on `palette_selection_background`, the
  active one framed, the placeholder of an empty required value in `tab_inactive_text`).
  Only characters one column wide are drawn in runs: each of the others starts at its own
  cell, whatever the advance of the fallback font. The window keeps the keyboard and the
  input method, which types in the active value (`ImeTarget::Form`, the area given by the
  view as `Session::overlay_ime_area`), its composition spliced at the caret.
- The characters the fonts of egui lack (CJK above all) are drawn with a font of the
  system: `egui_layer::system_fonts::SystemFonts`, an egui `FontProvider`, shapes them
  with cosmic-text the first time they are met, for every egui view.
- The query is matched with `nucleo-matcher` (fuzzy, smart case, Unicode
  normalization); the matches are sorted by score, then by rank in the recent actions,
  then in the default order, so an empty query lists the recent actions first. The
  matched characters are highlighted in the accent color.
- Each `Entry` has a `PaletteGroup`. The full palette is `CommandPalette::grouped`: with
  an empty query its matches are the recent group (`RECENT_SHOWN` actions at most, repeated
  in their own group) then every entry sorted by group, each `Match` carrying its
  `section`. The titles are not matches, so the selection, the scroll and `VISIBLE_ROWS`
  count entries only; the view draws a title where the section changes and above the first
  shown row. The derived lists and typed queries are flat (`section` is `None`). The icon
  of a row is that of its section, else of its group (`group_icon`, glyphs of
  `fonts::ICONS`).
- It is drawn by egui, in the common modal box (`app::redraw::overlay_view`): the window,
  the help panel included, is dimmed behind it. `renderer::egui_layer::command_palette`
  draws the model (search field, rows, foot) and only reports the clicks and the wheel.
  `Session::open_palette_box` opens it, for the palette and the lists sharing it
  (snippets, bookmarks, windows, what to open at launch).
- While it is open, keys go to it only: typed text edits the query, `Backspace`, `Up` /
  `Down` (wrapping), `Enter` runs the selected entry and `Escape` closes it. egui takes
  the mouse: a click beside the box closes it, a click on a row runs it, the wheel
  anywhere in the window scrolls the rows. At most 12 rows are shown.
- An action entry carries its description (`action-description`, selector on the action
  id with `-` for `_`) and its help (`HelpTopic::Action`). Only the selected row shows
  the description, on a line in the smaller `UiFont::Chrome` under its label: that row
  is one such line taller, and the rows under it, the mouse hits and the box follow.
  The foot, under a line across the box, shows the `F1` key in a cap and **Help**.
  `F1`, or a click on the foot's key or label, gives `Outcome::Help`: the palette closes
  and the help panel opens (`Session::open_help`) on the section of the action
  (`help::actions::section`, the English anchor; `guide::translated_anchor` takes the
  heading at the same place in the other languages, whose pages have the same
  headings), or for a tab, a pane or no match on the palette's own section.
- `Action::Changelog` (no default key, always available; label `whats-new-title`) calls
  `Session::show_changelog(event_loop, None)`: the help panel on the whole version log.
- Running an action goes through `Session::run_action`, so closing a pane still asks
  for confirmation. The action's id (`Action::id`, snake_case) is then written first in
  `$XDG_STATE_HOME/graphene/palette-recent` (default `~/.local/state/graphene/`), one id
  per line, at most 50; the file is read each time the palette opens, and a missing or
  unreadable file means no recent actions. Tab and pane entries are not stored.

## Pane title bars, search bar and tmux cards

- `PaneBarLayout`, `SearchBarLayout` and `TmuxCardLayout` (`renderer/chrome`, pure) stay
  the models: the window hits them with the pointer, and the height of a pane bar, which
  sizes the PTY, needs no egui.
- `egui_layer::pane_bar`, `search_bar` and `tmux_card` only paint them, like the tab bar
  (`egui_layer::canvas` holds the shared shapes): no egui widget, so no frame is asked
  for at rest.
- The field of the search bar is drawn by `text_field::field_shapes`, shared with the
  modal boxes. A click in it is placed with the widths egui gives its text
  (`Session::search_caret_at_mouse`), and the candidate window of the input method goes
  where the frame says (`Session::field_ime_area`).

## Tab bar

- `chrome::tab_bar::TabBarLayout` (pure, computed without egui, so its height still sizes
  the PTYs) stays the model of the bar: hit tests, dragged tab slots, the drop targets of
  a dragged pane (`workspace::drop`) and the bar published to the other windows.
- `egui_layer::tab_bar` paints it, in every frame and without animation: it only gives
  shapes, the window keeps the pointer, and the hover and the drag come with the layout
  (`Session::frame_tab_bar`). Its pixels are turned into points with the window's scale,
  so egui's zoom shortcuts are turned off.
- A tab's color is `Tab::color` (a `theme::tab_color::TabColor`), else the `tab_color` of
  the appearance of its active pane (profile and matching rules, `Appearances::tab_color`).
  It is resolved with the window's palette in `Session::tab_bar`, carried by `TabSlot::color`, and drawn as a tint of the
  tab's background, weakened until the title stays readable.
- A tab's icon is `Tab::icon` (a `chrome::tab_icon::TabIcon`), else, with `tabs.icons`, that
  of the program in the cached context of its active pane (`TabIcon::shown`). Nothing is
  read from the system while drawing: see the rules tick in [session](session.md). The
  glyph comes from the embedded icon font (`fonts::ICONS`).

- A group of tabs is a label before its tabs (`TabBarLayout::set_groups`, hidden ones left
  out of `TabBarLayout::tabs`), so the bar is a row of elements of different sizes: places
  are summed along it, and `TabSlot::index` is the tab's index in the workspace. A dragged
  tab takes the gap nearest to its start (`TabBarLayout::dragged` gives the index and the
  group, or the collapsed group to join), a dragged group only goes between groups and
  tabs of none. The bar published to the other windows on X11 is the list of those places.
- The tab bar is always shown, even for a single tab: its first slot, a sliders icon
  (`TabBarLayout::settings`, `TabBarHit::Settings`), is a button which opens the settings
  window. It is never active, takes no split, and the tab shortcuts (next, previous, tab N)
  only count the terminal tabs. A dragged tab or pane never lands on it.

## Settings window

- Every way of opening the settings (`Ctrl+,` or `Action::OpenSettings`, also in the palette
  and the context menu; the tab bar button; the cheat sheet's **Edit**; **View** of the
  banner of unknown keys; `Action::CreateTrigger`) sets `Session.settings_requested` to an
  `OpenRequest` (section, pattern of a new trigger), read by `App` after each window and user
  event (`App::open_requested_settings`, `app::settings_link`). Not `Ctrl+Shift+,`: Shift is
  dropped for a symbol (`Shortcut::character`), so it would never match.
- Under Wayland the terminal first asks the compositor for an activation token
  (`request_activation_token`), so that the settings may come to the front; the request
  is sent when `WindowEvent::ActivationTokenDone` delivers it.
- `settings::open_window` writes the request to `settings.sock`; with no process listening,
  it starts `graphene --settings <json>` as other windows are started (`spawn_window`).
- What goes back to the terminal goes through one interface, `settings::TerminalLink`
  (`settings/link/`): the colors of a picker still open or of an imported theme not saved, a theme picked, the layout to save,
  the help to show and the trigger preview. The settings process sends them over the link
  below; the first steps window, which lives in the terminal, collects them in
  `settings::Requests`, which `Session::apply_settings_requests` carries out.
- The settings run in a window of their own, in a process of their own
  (`graphene --settings [<json>]`, `settings/window/`). The JSON is an `OpenRequest`: section, pattern of a new trigger, activation
  token. A second process sends its request to the first through `settings.sock` and ends
  (`window::control`); the first comes to the front and shows what is asked. `Escape`
  (unless egui uses it), the close tab shortcut (unless a focused field uses those keys,
  `settings::keys`) and the close button close it;
  the other actions of the terminal do nothing there. Its size and place come back from
  `settings-window.json` (the place only when its screen is still there, and never under
  Wayland).
- The settings process is linked to every terminal (`settings/link/`): each listens on
  `<runtime>/windows/term-<pid>.sock` and holds `term-<pid>.lock`, the settings connect to
  all of them, those opened later included, and remove the files of those which died.
  Messages are one JSON line each, unknown messages and fields ignored. A terminal says
  whether it is visible (a hidden quick terminal is not, a minimized window is) and when it
  last had the focus; the settings send the color being picked and the picked theme to all.
  A terminal shows its theme again when the settings leave while their colors are shown.
  A theme imported in the theme editor is only held by `SettingsModel` until saved
  (`settings/model/draft.rs`): the settings run no file through the watcher, and send its
  colors as `held`, which a terminal shows again after each reload until it gets others.
  The rest goes to the terminal which had the focus last: the layout to save
  (`Session::save_layout`, its replacement confirmed in the terminal, answered with
  `LayoutsSaved`), the help to show (names checked by the terminal, the guide sections
  being those of `GUIDE_SECTIONS`), the trigger preview, searched in its active pane and
  answered with `TriggerPreview`, and the focus of the settings window, which suspends
  `hide_on_focus_loss` of the quick terminal. The preview and the focus follow that
  terminal when another one takes its place. While the settings are connected, a terminal
  also says the folders of its panes, which the snippet projects are found from.
  The settings close when no visible terminal remains, once they have seen one: opened with
  no terminal, or a hidden quick terminal only, they stay.
- The tab bar and the views of a terminal window are painted by the same egui frame:
  `Renderer::render_with` paints it (`EguiLayer::prepare`) in two parts, each in a pass of
  its own, on the GPU surface as on the X11 offscreen target: the tab bar after the panes
  and under the rest of the interface (`EguiLayer::paint_chrome`), the views after the
  interface and the bubbles (`EguiLayer::paint_bubbles`, `EguiLayer::paint`). egui lays it
  out in the window (`RawInput::screen_rect`); `egui_wgpu::Renderer` draws in the
  renderer's format and picks its shader for an sRGB one. It is drawn on demand: when egui
  says an event needs a repaint, or after the delay egui asks for (`repaint_delay`, folded
  into `about_to_wait`'s deadline).
- One egui layer per window (`renderer::egui_layer::EguiLayer`, `Session.egui`): created
  with the window, for the chrome (tab bar, pane title bars, search bars, tmux cards),
  and dropped when it exits (its clipboard uses the
  display connection). Its fonts come from the database the glyphs scanned
  (`Renderer::font_system`), installed again when the font configuration changes. Each view
  keeps its model and view and draws in the `Ui` the layer gives it.
- A view is shown while the help panel, the assistant panel or an
  overlay is open (`Session::egui_view_shown`). Without one, egui asks for no frame of
  its own, leaves the pointer shape and the input method to the window, and the window's
  events only keep its pointer, modifiers and focus up to date (`EguiLayer::observe`), so
  a view just opened reacts to the first press. When the last view closes,
  `Session::release_egui_views` drops the focus of its widgets and gives the input method
  back to the window.
- Events while a view is shown (`Session::egui_window_event`, `egui::egui_route`): the keyboard goes to egui
  when it has it (a box it drives, or one of its widgets has the focus), to the
  window while an overlay is open (a modal box of egui takes every press and wheel turn,
  see below); presses and the wheel over an area egui draws go to
  egui, the others (tab bar, banner, an
  overlay) to the window; moves, releases, focus, size and modifiers go to both.
  `egui_winit::State` applies the platform output (cursor, clipboard, IME).
- Modal boxes: every overlay is drawn by egui, over the whole window; all but the context
  menu are modal (`Overlay::is_modal`: the command palette, the name box, the snippet box, the dialogs, the
  ASCII drawing and the export window). Each is shown by `app::redraw::overlay_view`, called by `show_widgets`, in the box of
  `renderer::egui_layer::modal` (dimmed window, frame, centered or near the top, clicks
  beside it reported), laid out over the whole window. The palette and the name box leave the keyboard
  and the input method to the window: their field is drawn by
  `renderer::egui_layer::text_field` from the `LineEdit` of the model, it is never an egui
  widget with the focus, and `EguiLayer::leave_ime_to_window` keeps egui-winit from
  turning the input method off. The frame gives back what the mouse asked and where the
  candidate window goes. The export window keeps the keyboard in egui.
  The dialogs (`egui_layer::dialog_box`) are drawn from a
  `DialogContent` (`chrome::dialog`, pure), sized to their texts; a click beside one does
  nothing, while any press closes the ASCII drawing (`egui_layer::art_box`).
- Why not a second window: under Cinnamon X11 a settings window stayed under the quick
  terminal, a dock window: the window manager raises docks when the pointer enters
  them, and forgets `WM_TRANSIENT_FOR` when the quick terminal is unmapped at each hide.
- Layout (`settings/view/mod.rs`): a sidebar with one entry per section, under the
  titles of `i18n::SidebarGroup` (`SidebarGroup::sections` gives the order, the same as
  `SettingsSection::ALL`), and the selected section's fields (label, widget, errors under it); labels
  in the configuration's resolved language (`SettingsMsg::Field(SettingsField)`), written
  through the `UiText` wrappers of `renderer/egui_layer/text.rs` (egui's own text methods are
  disallowed by `clippy.toml`). Text uses the
  command palette's font (`renderer/egui_layer/fonts.rs`: the sans-serif face of cosmic-text's font
  database, in front of egui's fonts) at the palette's size. The sections list, on the
  theme's tab bar color, draws an icon before each name from an embedded subset of
  Phosphor (`fonts::ICONS`, `assets/fonts/`, rebuilt by `scripts/subset-icon-font.py`). In an open combo box,
  typing the start of a choice highlights it and scrolls to it, `Enter` picks it; the
  typed text starts over after a one-second pause.
- Search (`settings/search.rs`): `matches(model, lang, query)` lists the sections holding the
  text of `View.search`, with what matches in each (`Target`): section and group names,
  box titles (`SettingsModel::box_titles`) and the fixed texts of the boxes that have their own
  drawing (`box_texts`: only those drawn, so no column of an empty table, and the labels of a profile or a
  layout only when there is one), names of the user's
  profiles, layouts, snippets and triggers (`entry_names`, never their values), labels, hints and keys of the visible fields, names of
  the actions, of their groups and of the modes with their keys (`found_modes`), compared once folded (`fold`: case, accents,
  no-break spaces). It runs at each frame of a search, without a cache. The sidebar hides the
  other sections; when the text changes and the section shown is not found, the first one
  found opens. The text is kept in `ViewMemory`. The field is the help panel's
  (`renderer/egui_layer/search_box.rs`); it takes the focus when the tab opens and on the shortcut of
  `Action::OpenSearch`, read by `SettingsWindow::window_event` with the shortcuts of the
  model. `Escape` clears it, and leaves the tab from the empty field.
- What a search changes in a section, to show what it finds, is done by `View::adapt`, before
  the page is drawn and only when the search changes. In the keyboard section
  (`adapt_shortcuts`), the actions it finds become the `ShortcutFilter::Text` of the list, and the
  modes it finds unfold. The filter and the modes of the user wait in
  `filter_before_search` and `modes_before_search`; a filter the user changes during the
  search is theirs again and stays. In the snippets section (`SnippetsUi::adapt`), the location
  holding a snippet found is selected, its folders open and the search of the section is
  emptied; `before_search` keeps what the user had, and takes what they change meanwhile.
  Nothing moves while a name or a form is being typed.
- Highlight (`settings/view/marks.rs`): `Marks`, rebuilt at each frame from the search, turns
  the texts of the page into a `Shown` with the ranges of `Query::ranges` highlighted, on the
  theme's `search_match_background` (`visuals::match_background`, kept in the egui context: `Visuals` has
  no such color). A field found by its key only has its whole label highlighted. `Marks` also
  notes where the first match is drawn: the page scrolls to it once per section and search
  (`View.scrolled_to`), not when the tab is restored, and until the folders of the page have
  finished unfolding (`Marks::folding`).
- Boxes: `model::section_groups` splits the fields of a section into the boxes the view
  draws with `view::group` (also used by the theme editor), one grid per box. The label
  column of every grid of a section is as wide as its longest label, so the controls line
  up from one box to the next. `EffectsCursor` is also listed in Cursor, `EffectsWindow`
  and `EffectsWindowScope` in Window: same field, same view state, in two sections.
- Fields (`settings/model.rs`): one per setting except the shortcuts, read from the
  applied `Config`. Choices and ranges come from `config` (`Language::VALUES`,
  `StartupMode::VALUES`, `CursorShape::VALUES`, `TabPosition::VALUES`,
  `UpdateInterval::VALUES`, `MIN_FONT_SIZE`...). Font families: "System monospace"
  (empty) then the monospaced families of the system font database, loaded when the
  tab opens. Themes: the `themes/*.toml` stems, then the `theme::BUILT_IN` names they
  do not shadow. The "Follow the system appearance" toggle shows `name`, or `light` and
  `dark`; turning it on sets both (to the current theme when unset), off removes both.
- Writes: combo and toggle on change, text and number on `Enter` or focus loss (a
  number out of range is shown under its field, not written), slider when the drag ends
  and on each click or keyboard step. Each edit is one `config::edit::write`; the file
  read back is parsed at once so the settings show the result before the reload. The
  watchers of the settings process and of each terminal see the rename and apply it, as
  for a hand edit (`SettingsWindow::apply`).
- Keyboard section: its fields, then the shortcuts list under its own title. The fields
  follow `config.toml` (`SettingsModel::locked`) and the list `keybindings.toml`
  (`shortcuts_locked`), so a broken file only disables its own block. The list has one row per action (`Action::ALL`, the palette, tabs 1 to
  9, then any other action the file binds), with its effective shortcuts
  (`Keybindings::shortcuts`: its defaults, then the configured ones; the ones added in
  the settings come last, in the order added). Labels, shortcut slots of equal width and
  the right-aligned "Add" button line up across rows; the row under the pointer, or
  being captured or in conflict, is highlighted. Removing a configured shortcut
  deletes its `[keybindings]` entries (every spelling that parses to it); removing a
  default one writes `"<keys>" = "none"`. "Add" captures the next key press: the winit
  `KeyEvent` is taken by `SettingsWindow::window_event` before egui sees it and turned
  into a shortcut by `Shortcut::from_event`, the inverse of `Keybindings::action`; its
  label is the key written (`"<label>" = "<action id>"`, or the `none` entry removed
  when it restores a default). `Escape` alone cancels, a modifier alone keeps waiting. A
  shortcut bound to another action shows "Already used by <action>" with "Replace"
  (writes the new binding over it) and "Cancel".
- Snippets section (`SettingsSection::Snippets`, `settings/snippets.rs`,
  `settings/view/snippets.rs`): the `snippets.project` switch (`Field::SnippetsProject`)
  above a field adding a folder to `snippets.folders` (a `Change`, the text kept as typed),
  then one box per root of the tree (`snippets::roots`): the global folder
  (`<config dir>/snippets`), the projects found from the current directory of the panes
  (`Terminal::title_dir`, given each frame by `Session::redraw` through
  `SettingsWindow::set_snippet_dirs` while the section is shown), then the added folders. The
  tree (`snippets::tree::scan`) is held by `SettingsModel` and read again after each write,
  each reload and when the section opens. The view only draws: folders, files, snippet
  rows, naming rows, deletion confirmations and the form (`Draft`) become `SnippetOp`s in
  `Edits`; `SettingsWindow::write` runs them with `snippets::edit` (in order, up to the first
  failure, which is shown like any failed write) and reads the tree again. The deletion of
  a folder asks to confirm; the file watcher is not involved, the section reads the disk
  itself. Each file is a framed row (title, `.toml`, buttons on the right) holding its
  snippet rows; the form shows a short help (`SettingsMsg::SnippetHint`) under its fields. The
  `En savoir plus` links of the section set `Edits.guide` (page and English anchor), which
  `HelpRequest.section` carries to the app: it opens `HelpTopic::Section` on the
  `snippet-editor.md` page, the heading being found in the language of the guide.
- Profiles section (`settings/view/profiles.rs`): under the `profiles.default` field, the
  list of profiles beside the fields of the selected one, then the rules. `SettingsModel`
  holds the profiles (paths as written) and the rules read from `config.toml`, faulty ones
  included, so that their indices are those of the file (`Config.profiles.rules` drops
  some). The view only draws and fills `Edits.profile_ops` (`config::edit::profiles::
  ProfileOp`), which `SettingsWindow::write` runs in order up to the first failure, then
  reloads the configuration and reads the profiles again. A condition is parsed on each
  frame with `config::rules::Expr::parse`; the rule being added is written only once it
  parses. Command lines are split and joined by the view (quotes, no shell).
- Layouts section (`settings/view/layouts.rs`): under the `layouts.default` field, the
  list of layouts beside the editor of the selected one. The view edits a `LayoutDraft`
  (`config::edit::layouts`) cloned from the model each frame, and asks for a write when it
  differs. The preview lays the `LayoutNode` out as a `workspace::tree::Node` (same split
  limits and divider rounding as the terminal). Clicks apply after the fields are read,
  which belong to the pane selected before them. `LayoutOp::Write` regenerates the file
  with `toml_edit` and carries the comments over, each tab remembering which one it comes
  from; renaming also follows `layouts.default` and `keybindings.toml`. A file with errors
  is not edited. Saving the window is asked to the app (`TerminalLink::save_layout`), which holds
  the workspace.
- Links section (`settings/view/open_rules.rs`): under the `links.file_paths` switch, a
  table of the rules of `links.open`. The view keeps the typed rows: a row is written once
  `parse_open_rule` accepts it, and keeps its last valid rule in the file until then. Its
  own write leaves the rows as typed; an outside change rebuilds them, keeping the rows
  never written. The whole list is written as inline tables (`Value::Rules`), so rules
  ignored as invalid are dropped.
- Hints section (`settings/view/hint_patterns.rs`): a
  table with one row per pattern (`Value::HintPatterns`, written as inline tables). It shares
  with the open rules the row state of `settings/view/rows.rs`: a row being typed is kept
  until it can be written.
- Errors (`App.load_errors`: the configuration's and the theme's, kept apart): a value
  error under its field (by `ConfigError.key`), a key of a section with no field
  (`font = 3`, a keybinding) at the top of its section, theme errors in the Theme
  section, unknown keys and a failed write at the top of the tab. The unknown keys of
  the configuration, theme and profile errors are listed there only, each with a
  **Delete** button (`Edits.key_removals`, `config::edit::unknown`). A syntax or read
  error shows the error, the file path and a "fix it by hand" note, and disables every
  field until a reload reads the file again.
- Look: egui's bundled fonts; `egui_layer::visuals` maps the active palette to egui
  `Visuals` (dark or light base from the background's luma, panels from the background,
  text from the foreground, accent from `ui.palette_match`, borders from
  `ui.pane_border`, controls from the tab bar colors). Rebuilt by `App::reload_config`,
  so on `UserEvent::ConfigChanged` and on a system appearance change.
- The **Triggers** section (`view/triggers.rs`) edits `triggers.toml`, not
  `config.toml`: its `TriggerOp`s (`config::edit::triggers`) address an entry by its
  place among the `[[trigger]]` ones, keep the comments and write atomically, then the
  configuration is read again. A syntax error of that file locks this section only
  (`SettingsModel::triggers_locked`), and those of the other files do not lock it.
  Its editor (`trigger_editor.rs`, `view/trigger_editor.rs`) replaces the lists while
  open; at each change of the query it asks for a preview (`TriggerQuery`, through
  `TerminalLink::preview_triggers`), which the terminal computes on the active pane
  (`TriggerQuery::search`, `Zone::Output`, lock order: `term`, then `timeline`) and gives
  back to `SettingsWindow::show_trigger_preview`. "Customize" writes the copy and turns the
  built-in trigger off only on save, so that cancelling changes nothing.

## Help panel

- `Ctrl+Shift+F1` (`Action::ToggleHelp`, also in the palette) opens or closes
  `Session.help` (`help::HelpPanel`), on the page seen last (the index the first time).
  Not `F1` alone: a shortcut comes before the program, and htop or Midnight Commander use
  it.
- Place: right of the window, below the banner. `Session::chrome_area` is the window
  below the banner minus the panel (`help::beside_panel`), so the tab bar, wherever it
  is, and the panes move left of it, and `Session::relayout` resizes the PTYs as for a
  window resize.
- Width: `help::panel_width`, the points wanted (at least 280) in pixels, at most 60 %
  of the window and never over what leaves 20 columns (plus padding and a side tab
  bar) to the terminal. A 4-point grip on the left edge (egui drag, `ResizeColumn`
  pointer) changes it; the width shown is written to `help.json` (`state::help`) when
  the grip is released and read again at each opening.
- Drawn in the window's egui layer, which the tab bar already uses. The egui frame covers both
  areas (`app::egui::egui_area`); each panel draws in a child
  `Ui` of their own rectangle. Header (back and forward, then menu of the page titles,
  shade switch and close, icons drawn rather than written since the interface font may
  lack the symbols; then the search field), body (the page in a vertical `ScrollArea`,
  its text column centered and at most 680 points wide), footer (the page on GitHub).
- Look (`help::theme`): the panel has a palette of its own, `LIGHT` or `DARK`
  (`Shade`), applied to its `Ui` only (`theme::visuals`), so the terminal keeps its
  colors. It follows the terminal's appearance (`Visuals::dark_mode`) until the sun or
  moon button of the header picks one, written to `help.json` (`panel_shade`) and read
  again at each opening. A test checks that every pair of text and background reaches
  WCAG AA (AAA for the body text). The text sizes and spacings (body 15 points on 24,
  headings 26 / 20 / 17, code 13.5) live there too, and the bold and italic faces
  (`Faces`), families of their own installed by `renderer::egui_layer::fonts` with the
  faces of the system font that really are bold and italic, the regular one otherwise.
- Rendering (`help::markdown`, `help::view`): `markdown::Document::parse` reads a page
  with `pulldown-cmark` into blocks (headings with their anchor, paragraphs, lists,
  code, quotes, tables, rules) of styled spans, each character keeping its byte in the
  page. `view::View` draws them: one `LayoutJob` per paragraph or cell (inline code in
  rounded boxes painted behind its glyphs, links underlined under the mouse), code
  blocks in a frame that scrolls sideways with a copy button, tables whose columns
  share the width by what each needs (no word cut, a code word broken after its
  punctuation, sideways scrolling when even that does not fit). The text is selectable
  (`LabelSelectionState`). The language line at the top of each page is not drawn: the
  panel already shows the guide of the interface language.
- Pages (`help::guide`): `docs/en`, `docs/fr`, `docs/es`, `docs/de` and `docs/it`
  embedded with `include_str!`, in the order of their index; each interface language
  reads the guide of its language (`fr-CA` the French one, `en-GB` the English one). A
  test checks that every language has the files of the English guide and, per file, the
  same sequence of heading levels and the same number of tables. Each page gets ` {#slug}` after each heading when first parsed
  (`guide::with_anchors`, headings found by `pulldown-cmark`, slugs as GitHub writes
  them), so `page.md#anchor` links reach their heading: the view gives the place of
  each heading drawn, and the body scrolls to the one asked.
- Search (`help::search`): at the first search in a language, `GuideIndex` reads each
  page with its anchors as the view parses it (same `pulldown-cmark` options): the runs
  of text of each block (a style, a link, a line break do not end a run), each
  character folded (lowercase, accents dropped by canonical decomposition) and placed
  at its bytes in the page, by section (heading text and anchor). A search folds the
  query the same way and gives a `Hit` per section found. The list replaces the body;
  a click shows the section (`show_topic` with its anchor) and gives the matches of its
  page to the view (`View::found`, the section's first match active), which highlights
  them and scrolls to the active one; a new search removes them.
- Links: every link clicked, `#anchor` included (so it joins the history), becomes
  `OutputCommand::OpenUrl`, taken out of the platform output by `EguiLayer::prepare`
  before egui-winit sees it and given back to the session (`Session::open_links`):
  `guide::resolve` shows a page of the same guide in the panel, and opens any other file
  of the repository on GitHub (`blob/develop`) and any address with
  `platform::opener::open`.
- Keyboard: the panel takes it once a press falls in it (`HelpPanel::focused`), and
  gives it back on a press elsewhere. Focused, `Escape` alone closes it (unless egui
  uses it for a menu) and a Graphene shortcut runs its action
  (`help_panel::help_key`); the other keys go to egui. Presses and the wheel over the
  panel go to egui (`EguiState::over_egui`), and so does the pointer shape.
- Help of a setting: the settings grid gives each field a second row, its hint
  (`settings-field-hint`, the default of a number field from `Config::default`) and a
  **Learn more** link. A click sets `Edits::help`; `SettingsWindow::write_shown` keeps
  the field, sent by `TerminalLink::open_help`, and `Session::show_help_topic` opens the panel beside the tab on
  `HelpTopic::Setting`. Its heading is found in the configuration page of each language
  (`guide::setting_anchor`): the heading of its table (`` `[font]` ``, the same
  everywhere), or for a key outside any table (`language`) the heading above its first
  row, which is translated.
- Cheat sheet (`help::shortcuts`): `Ctrl+Shift+?` (`Action::ShowShortcuts`, written
  `Ctrl+?` since Shift is dropped for a symbol) opens the panel on `HelpTopic::Shortcuts`,
  or closes it when it shows it. The page is generated, not a file of the guide: its
  place is the page `shortcuts`, first in the menu of the pages, drawn by
  `ShortcutSheet` in the column of a page. Its rows come from `Keybindings::rows`, the
  order the settings' shortcuts section reads too, grouped by `Action::group`, then the
  keys of the input editor and of the palette (a test checks the prompt's list against
  `editor_command`). Each shortcut is drawn in key caps, on the line of its name when
  both fit, else under it, each line ending on the right. The groups open folded; the
  filter (name or shortcut, folded like the search) unfolds those it finds. **Edit**
  sets `PanelRequests::edit_shortcuts`: the session asks the settings window for its
  `Keyboard` section.
- Version log (`help::whats_new`): `HelpTopic::WhatsNew(Option<update::Range>)`, a page
  drawn by code like the cheat sheet (the page `whats_new`, in the menu of the pages after
  the cheat sheet, its footer link going to `CHANGELOG.md`, `guide::changelog_online`).
  `Some(range)` is the
  mode after an update (the versions of `]seen, current]` unfolded, a link to the whole
  history), `None` the whole history (the current version unfolded, the others folded
  to a line with their date and a small badge with the number of changes of each kind).
  `WhatsNewPage` holds the mode and what is unfolded; `show_topic` opens it. In a version
  the groups follow `ChangeType::ALL` and hold the points of its summary
  (`Version::summary`), followed by a link to its release, `releases/tag/v<version>`;
  a group is a round badge in the color of its kind
  (`Theme::hues`, each at least 3:1 on the background, checked by a test) holding the
  shapes of `icon_shapes`, a title and its entries. The text of an entry is read once with
  `markdown::Document::parse` and drawn by `View::paragraph`, the same engine as the
  pages (links and code included); its `guide` link and the links of its text go through
  `HelpPanel::follow`, like the links of a page. Breaking changes sit on a banner tinted
  with their hue with a solid left edge; more than five fixes are folded to their count.
  The date is written by `i18n::format_date`.
- Welcome page: `docs/<lang>/welcome.md`, a page of the guide like the others, opened
  from the first steps window, the help panel or `Action::ShowWelcome`
  (`Session::show_welcome`).
- First steps window (`help::onboarding`, `app::onboarding`): when a window first appears
  (`App::resumed` after creating the session; the quick terminal in `App::show_quick`
  only, so a hidden launch does not count), `Session::appear` tells its `OnboardingGate`,
  whatever the configuration. `Session::offer_onboarding`, called there and in
  `about_to_wait`, opens the window once no other overlay covers it, when
  `onboarding_seen` is false in `help.json` (read only then). Opening it
  (`Session::open_onboarding`, also `Action::ShowOnboarding` from the palette) writes
  `onboarding_seen` at once, merged with what the other process wrote. The window is
  `Overlay::Onboarding`: like the export window, egui takes its keyboard
  (`Overlay::takes_keyboard`) and `Escape` closes it. `Onboarding` holds the steps
  (`Step::ALL`) and the keys of the shortcuts step as they were at opening; its view
  returns a `Request`, carried out by `Session::onboarding_request`. The theme, font and
  assistant steps draw settings through the window's own `SettingsWindow` (`show_fields`,
  `show_providers`), which writes them after each frame and takes the config reloads and
  the assistant replies. A click beside the box does nothing.
- Tips (`help::tips`, `app::tips`, `renderer::chrome::tip`): `Session.tips` follows what
  the user does: a split (`Session::split`, which also cancels the tip on splits), a third
  tab (`Session::new_tab`), a command ended after `notifications.command_threshold` (the
  `CommandFinished` notices of `handle_terminal_event`), more than three pages scrolled
  up in a row (the wheel, whose `Pane::mouse_wheel` returns the rows scrolled, and
  `ScrollPageUp`), ten shortcuts without the palette (`key_press`; `open_palette`
  cancels it), and five minutes with a single pane in each tab, from the first
  appearance (`Tips::appear` in `Session::appear`, the deadline in `about_to_wait`).
  `Session::tips_tick` shows the first tip waiting unless an overlay,
  the welcome page or a hidden window is in the way; it reads `tips_seen` from
  `help.json` then (another process may have shown it) and writes it back merged. The
  bubble (`TipLayout`) is laid out at each redraw in `geometry().area`, so it follows the
  help panel, and painted by egui (`egui_layer::bubbles`) unless an overlay is shown; the last one drawn (`Session.tip_drawn`) answers the mouse:
  hover state, a press on × or **Learn more** (`Session::tip_press`), the card taking
  every other press.
