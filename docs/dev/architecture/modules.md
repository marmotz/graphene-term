# Modules

Part of the [architecture](../architecture.md).

The modules are grouped into families, one folder of `src/` each. The module named after
its family is its `mod.rs` (`terminal::Terminal` is in `src/terminal/mod.rs`).

| Family      | Role                                                                          |
|-------------|-------------------------------------------------------------------------------|
| `assistant` | Assistant: conversation of a pane, request context, prompts, providers                 |
| `config`    | Configuration files: parsing, text-preserving edits, hot reload               |
| `input`     | Keys, shortcuts, input method and mouse turned into actions or terminal bytes |
| `platform`  | System and desktop: files, CLI output, window identifier, clipboard, notifications, keychain |
| `renderer`  | Everything drawn: frame capture, interface (`chrome`), images, effects, GPU   |
| `search`    | History search and text selection                                             |
| `snippets`  | Snippet files: format, `{{name}}` parameters, discovery from a directory      |
| `state`     | State kept between two launches: saved session, window size, help, block history |
| `terminal`  | A shell and its pane: PTY, processes, progress, grid geometry, links, hints   |
| `theme`     | Theme files, palette, system appearance                                       |
| `timeline`  | Command blocks: block signals, shell integration, view rows, block actions, secret detection |

The other modules each stand for a whole part of the application: `app` (windows and
events), `workspace` (tabs and splits), `mux` (multiplexing server and its client),
`settings` (settings window), `help` (help panel and embedded user guide), `quick_terminal`,
`update`, `easter_eggs`, `i18n`, `perf` and `build_version`.

A new module joins one of these families, not the root of `src/`. Inside a family, a
submodule used outside of it is `pub mod`, the others are `mod`. A `pub mod` is named by its
full path (`crate::terminal::pty`), never re-exported at the root of its family.

The text of these pages shortens paths to the last modules, as the code does after a
`use`: `view::rows` is `crate::timeline::view::rows`.

```
src/
  main.rs          binary entry point: --help, --version, --prune-config,
                   --import-theme <file> [--name <name>] [--replace], --quick-toggle,
                   --quick-quit, --quick [--hidden] [--restore-session <file>], --restart (controller
                   without a window, alone), ctl <action> (first argument),
                   -e <program>, internal --mux [--resume <fd>], --attach <window> (also with
                   --quick), --show (with --quick) and --control-token <id> [--control-start <json>],
                   internal --settings [<json>] (first argument),
                   logger setup, calls lib::run
  lib.rs           library root (modules, VERSION, run); `bench` re-exports for benches/
  fuzzing.rs       only in `cargo fuzz` and test builds: one entry point per fuzz target of
                   `fuzz/`, with the properties it checks
  build_version.rs  version string from the crate version and GRAPHENE_CHANNEL, shared with build.rs
  i18n.rs          UI language detection (LC_ALL, LC_MESSAGES, LANG, macOS preferred language;
                   `language` forces it) and label translations, read from the Fluent files of
                   `i18n/`, as `UiText` (the only type the display fields take)
  i18n/
    macros.rs        `messages!`: the enum of a domain, each variant with its fields and Fluent
                     identifier
    actions.rs       `ActionMsg`, held by `Msg::Action`: the names of the actions, and the
                     entries of the menus and of the command palette
    assistant.rs     `AssistantMsg`, held by `Msg::Assistant`
    errors.rs        `ErrorMsg`, held by `Msg::Error`, and `ConfigMsg` with the reasons of a
                     configuration error
    format.rs        numbers and dates in the format of the language (ICU4X), and
                     `DurationMsg`, held by `Msg::Duration`
    settings.rs      `SettingsMsg`, held by `Msg::Settings`, and the sections, fields and choices it
                     names
    terminal.rs      `TerminalMsg`, held by `Msg::Terminal`: banners, panels, dialogs, blocks,
                     notifications and tmux, with `CloseTarget` and `Exit`
  perf.rs          startup and redraw timing logs (`graphene::perf` target)
  app/
    mod.rs           Session: the window, its workspace and overlay
    application.rs   App: winit ApplicationHandler, window creation and event routing, configuration
                     reload
    attach.rs        a detached window taken back (layout rebuilt, panes attached), the others
                     reopened with --attach, the layout kept on the server
    banners.rs       the banners at the top of the window (`Banners`): which show, their layout
                     and their clicks
    clipboard_policy.rs  what a program's clipboard write (OSC 52) does, pure: written,
                     asked, or refused
    control.rs       remote control: the actions the server asks for `graphene ctl` (open, split,
                     close, focus, type, read), the window described with the ids of its tabs and panes,
                     its events told while `graphene ctl watch` runs
    copy_mode.rs     the copy mode of the pane with the keyboard, following the active key mode
    compare/         comparison tabs, shown over the panes and outside the workspace
      mod.rs         the tabs, one per pair of blocks, and the copy each side holds; swap and
                     moves between differences (pure)
      recorded.rs    the sides which come from the block history: copy of a record, search
                     of a previous run, secrets of the other side masked
      session.rs     opening, showing and closing them, their keys, the `compare` thread
      view.rs        egui drawing: the two sides, the bar (counter, moves, layout, swap), the
                     unified or side by side difference
    copy_paste.rs    clipboard and primary selection, paste fan-out to the broadcast targets,
                     paste held for the user's answer
    effects.rs       Effects: what the cursor effect paints and when its next frame is due
    egui.rs          egui layer of the session: created with the window, released by its
                     views, route of the window events between egui and the window (pure), events
                     handed to the shown egui views, area of the egui frame (pure)
    export/          export window (`Overlay::Export`): blocks captured at opening, preview of
                     each format, picture drawn when first selected, copy and save (mod.rs); drawing in
                     the egui layer (view.rs, pure); the text preview, its marks and its own
                     selection (view/text.rs, pure)
    file_drop.rs     a file dropped on the window: ignored, attached to the assistant or its
                     quoted path pasted in the terminal (routing and quoting pure)
    geometry.rs      tab bar, pane bars and what lies under the mouse
    hints.rs         the hint mode (`HintState`): entering it, its keys, its action menu and what
                     the menu does
    assistant_panel.rs  assistant panel: opened and closed, keyboard focus, locality asked off
                     the UI thread, requests sent and their events, configuration applied
    history/         history window (`Overlay::History`): search, filters, selection, copy,
                     reinsertion, erasure, export and the way out of the states which record
                     nothing (mod.rs, filled by the reader thread);
                     drawing in the egui layer (view.rs, pure)
    help_panel.rs    help panel: placed right of the window below the banner, opened and
                     closed, keyboard focus and keys (pure), links clicked, width and shade saved to help.json
    hotkey.rs        global hotkey of the quick terminal process, its hidden start and autostart
                     entry
    hover.rs         what the pointer is on (`Hover`): pointer shape, hovered links and tooltips
    keyboard.rs      key presses, the actions they run, key fan-out to the broadcast targets
    key_hints.rs     badge and list of the next keys of the sequence or mode: their content
    key_state.rs     sequence being typed or active mode: where each key goes
    layouts.rs       opening a layout in new tabs, saving the window as one
    onboarding/      first steps window (`Overlay::Onboarding`): its steps, opening and requests
                     (mod.rs); drawing in the egui layer (view.rs, pure). The theme, font and
                     assistant steps show the settings of a SettingsWindow of its own, given by
                     `App` after the opening
    moves.rs         a tab moved to another window: whether it can, what the source lets go of
                     and how the target takes it
    tab_drag.rs      a dragged window on X11: the tab bars published, the tab dropped on one
    tab_groups.rs    groups of tabs in the window: what the bar shows, the pointer on their
                     labels, their menu and the commands changing them
    notices.rs       desktop notifications of the panes, unseen counts, window badge
    overlays.rs      dialog, command palette and context menus
    rules.rs         automatic profile switching: reads the pane contexts, applies the rules
    pane_drag.rs     dragging a pane to another place of the workspace
    private.rs       private panes and tabs: toggles, inherited by a split
    presentation.rs  presentation mode of the window: its state, a layer over the session which
                     changes none of its values, the enlargement of the pane text, the keys
                     recorded and their card, the redactor masking the secrets shown
    panes.rs         panes and tabs: focus, split, creation, closing
    pointer.rs       mouse buttons, moves and wheel
    quick.rs         window of the quick terminal: placement, shown and hidden on the commands of
                     its socket
    redraw.rs        drawing the window, its steps in redraw/: boxes collected, panes captured,
                     interface built, egui panels run, frame sent to the GPU; overlay_view.rs is
                     the egui view of an overlay
    refresh.rs       configuration, font size, animations, cursor blink and title kept up to date
    restart.rs       restart on a newer version installed or on demand (palette action): what the
                     next process reopens, its arguments, same-server check of `follow_server`
    settings_link.rs terminal side of the settings process: listens for it, tells it whether the
                     window stands and where its panes are, applies what it
                     sends (colors, picked theme, trigger preview, layout, help, focus), and asks it
                     to open on what the window was asked
    terminal_events.rs  events sent by the terminals
    ssh.rs           answers the mode asked by the ssh wrapper: from `[ssh]`, or through
                     the mode dialog, its requests waiting their turn
    tips.rs          contextual tips of the session: triggers, bubble shown, laid out, clicked,
                     tips seen written to help.json
    toast.rs         stack of toasts: levels, 3 at most, information closed after 5 seconds, errors
                     kept until clicked
    tmux.rs          tmux control mode: events of the gateways, tabs of the tmux windows, card of the
                     control panes and its clicks
    tmux_actions.rs  what the user does to the tabs and panes of tmux, as commands for tmux
    watch.rs         blocks run on each file change: the box opened, the signals of the watches,
                     the runs and the toasts of their ends
  assistant/
    mod.rs           Conversation of a pane: messages, draft, preview, state of the request (pure,
                     kept in memory only)
    answer.rs        Markdown of an answer, the commands it proposes, the conditions to
                     insert one at a prompt (pure)
    chat.rs          assistant of a pane: its conversation, the provider and model picked
                     (`Choice`), the running request, cancelled when the pane is dropped
    image.rs         an image attached to a question: PNG kept in memory, its limits and its
                     scaling down (pure but for the dropped file read)
    panel/           side panel (egui)
      mod.rs         header, conversation, draft doubling as preview, question field
      rich.rs        an answer drawn from its Markdown, the buttons of its commands
      thumbnails.rs  textures of the images shown, freed once no longer drawn
      layout.rs      terminal, assistant and help side by side, or one area with tabs (pure)
    context.rs       which block or selection an action is about, context of a block, a
                     selection or a description, long texts cut (pure)
    prompt.rs        system prompt and text of each action (pure)
    provider/        what answers a request
      mod.rs         `Provider`, `Request`, `Event`, `Failure`, `Locality`; `Api`: the HTTP call,
                     its key, its timeouts, and whether a local server serves a remote model
      openai.rs      chat completions format: request body, stream events (pure)
      anthropic.rs   Messages API format: request body, stream events (pure)
      sse.rs         server-sent events cut at any byte (pure)
      cli.rs         what the command providers share: search, version, empty directory,
                     standard input, process group
      claude_code.rs the `claude` command: arguments, `stream-json` events, restriction check
      codex.rs       the `codex` command: options, JSON events, stopped at its first tool
    worker.rs        thread of a request, texts grouped, `UserEvent::Assistant`
  config/
    mod.rs           Config: the model of config.toml, key-by-key parsing and validation
    ai.rs            the [ai] section: assistant and [ai.providers.<name>] tables, their checks (pure)
    error.rs         errors found in the files, with their place and key path
    faces.rs         family and style of the bold, italic and bold italic text (FaceChoices, pure)
    files.rs         loading and reloading of the files: creation, completion, migration
    options.rs       the table of the simple options: key, control, value and reading, shared by the
                     reader and the settings (pure)
    layouts.rs       layout files of layouts/: reading, writing, conversion from and to the trees
                     of a saved session (pure but for load and save)
    paths.rs         configuration, state and runtime directory locations
    profiles.rs      profile files of profiles/ (pure parsing), resolution of the profile of a new
                     pane, errors of the folder
    reader.rs        reading of the tables, invalid and unknown keys reported
    rules.rs         [[profiles.rules]]: parser of `when`, globs, evaluation on a context (pure)
    secrets.rs       the secret rules: the ones of secrets.default.toml, shipped with the
                     application, changed and completed by [[secrets.rules]] (pure)
    ssh.rs           the [ssh] section: mode of a host, entry of [ssh.hosts] written
    ssh_config.rs    host names of ~/.ssh/config, `Include` followed, read only
    triggers.rs      triggers.toml: its [[trigger]] entries read one by one (TriggerConfig)
    values.rs        values of the options that are not plain numbers or strings
    watcher.rs       config-watcher thread: notify on the config directory, themes/, shaders/, profiles/ and layouts/, debounced
    edit/
      mod.rs           text-preserving config.toml edits (toml_edit): ConfigEdit set / remove of one
                       key and atomic write
      ai.rs            writes of the [ai.providers.<name>] tables (AiOp)
      completion.rs    missing options added, commented, with their documentation
      migration.rs     shortcuts moved from config.toml to their own file
      layouts.rs       tree operations of the layout editor (pure), writes of the layout files (LayoutOp)
      profiles.rs      writes of the profiles section: profile files, [[profiles.rules]] (ProfileOp)
      prune.rs         removal of the unknown keys, after confirmation
      unknown.rs       removal of one unknown key from any configuration, theme or profile file
  easter_eggs/
    mod.rs           hidden features
    art.rs           ASCII drawing of graphene (pure)
    honeycomb.rs     honeycomb shown over the active pane by the Konami code
    konami.rs        detection of the Konami code
    secrets.rs       secret entries of the command palette
    special_days.rs  special days that decorate the window title
  input/
    mod.rs           per-pane key resolution (editor command, shortcut, input), actions and their
                     ids, paste filtering and wrapping
    hidden.rs        bidirectional and invisible characters: found, revealed (pure)
    ime.rs           input method: composition state and the target it belongs to, delivery of the
                     committed text to the input targets (pure)
    input_editor.rs  rich input editor: rich mode, prompt shortcuts, private key sequences, buffer
                     distance, click moves, keyboard selection, selection replacement (pure)
    keybindings.rs   default shortcut tables (Linux, macOS), [keybindings] overrides, key event
                     lookup, labels, launches (pure)
    keyboard_protocol.rs  key -> bytes encoding: kitty keyboard protocol, xterm modifyOtherKeys,
                          legacy xterm (pure)
    line_edit.rs     single-line editor of the fields drawn by Graphene (caret, selection, word
                     moves, copy and paste keys) and its horizontal scrolling (pure)
    mouse.rs         mouse, focus and alternate scroll encoding, mouse routing between app and
                     Graphene (pure)
    physical_keys.rs letter named by a physical key, whatever the layout types with it (pure)
    platform.rs      `Platform` (Linux, macOS): whose keyboard conventions apply, passed as a value
    shown_keys.rs    keys shown in presentation mode: which ones (never typed text), repeats
                     counted, the last 4, each gone 2 s after its last press (pure)
  mux/
    mod.rs           multiplexing: programs kept alive by a per-user server
    client.rs        window connection to the server: connect or start it (double fork + setsid),
                     Hello, CreateWindow / ListDetached / Attach, reader thread parsing each pane's
                     output and replaying the journals (ReplayGate), Trim, requests and answers;
                     `ServerIdentity` (socket file), `restart_server` (two-connection controller),
                     `open_running` (`graphene ctl`, starts a server only to open a window)
    control/
      mod.rs           remote control: requests, replies, targets, errors and the Snapshot of the
                       windows that `--json` prints (pure)
      cli.rs           `graphene ctl`: actions, arguments, help, readable tree and JSON (pure)
      client.rs        one request to the server and its answer, or the events of `watch`; failures
                       and exit codes
      events.rs        the events of `watch`, drawn by comparing two states of a window (pure)
      headless.rs      a detached pane replayed from a copy of its journal, to read it or to
                       encode keys for the mode of its program
      named.rs         profile or layout asked by name: read and checked before anything opens
      target.rs        what a target (ids, filters, current pane) designates in a Snapshot (pure)
      text.rs          what `get-text` answers, from a Term and its Timeline (pure)
      typing.rs        what `send-text` and `send-key` write to a pane (pure)
    journal.rs       per-pane journal of the server: raw output ring in absolute offsets, trim, 64
                     MiB cap cut at a newline, patch, protected ranges kept as segments (pure)
    layout.rs        layout blob of a window kept by the server: saved window and, per pane, its
                     server pane, block token, folds, editor and `ssh` connections (pure)
    protocol.rs      window <-> `graphene --mux` server protocol: frames, JSON control messages, raw
                     pane streams, incremental FrameDecoder (pure)
    server/
      mod.rs           `graphene --mux` server: lock, socket, peer uid check, poll loop over
                       clients, PTY masters and the wake-up pipe; lifetime; handover to a new binary
                       (Upgrade, --resume)
      control.rs       connections of `graphene ctl`, targets resolved and actions relayed to the
                       windows, detached windows described from their layout
      moves.rs         panes moved between windows: the other windows able to take them,
                       MovePanes and Merge, windows of moved panes kept off the icon for a while
      replays.rs       actions on detached panes: queue, replay thread, one at a time
      watchers.rs      the `graphene ctl watch` connected: windows compared at each turn, events of
                       the windows and of the server told, slow readers given up
      handoff.rs       state handed over to the new binary through exec: header and pane bytes, one
                       reader per format (pure)
      pty.rs           PanePty: openpty + fork/setsid/TIOCSCTTY/exec, resize, foreground
                       (tcgetpgrp), SIGHUP
      registry.rs      server windows: panes, layout blob, attached client, detach rules (pure)
      wake.rs          wake-up pipe written on SIGCHLD, by the session bus watcher thread and by the
                       icon
      tray/
        mod.rs           icon of the detached windows: menu (Reopen, Stop all), Presenter (icon or
                         notification, pure), Tray handle of the loop, actions sent back
        linux.rs         StatusNotifierItem + com.canonical.dbusmenu over zbus, notification
                         fallback without host (threads mux-tray, mux-tray-signals)
        macos.rs         NSStatusItem and its NSMenu on the main thread, the server loop in
                         mux-server
  platform/
    mod.rs           declarations only
    app_id.rs        identifier of the windows (Wayland `app_id`, X11 class): `graphene`,
                     `graphene-dev` in debug builds
    app_menu.rs      macOS: Quit entry of the application menu of winit, pointed to
                     `UserEvent::QuitRequested` (locating the entry is pure)
    atomic_file.rs   files replaced atomically: written next to their target (symbolic links followed), then renamed over it
    cli_output.rs    output of the command-line options, the only module that prints
    clock.rs         local date (`LocalDate`) and time left until midnight, from `localtime_r`
    editor.rs        application opening a file (rule, desktop, VISUAL/EDITOR) and its command line,
                     syntax of the known editors
    file_lock.rs     exclusive `flock` on a file, held until it is closed
    keychain.rs      secrets kept by the system (`Secret`, `Keychain`, `SystemKeychain`): Secret
                     Service on Linux, Keychain on macOS, blocking calls run `in_background`
    opener.rs        opens a URI with xdg-open (open on macOS) from a detached thread
    wayland_activation.rs  brings an open window to the front under Wayland with an activation
                     token (xdg_activation_v1)
    wayland_drop.rs  files dropped under Wayland, which winit does not report: thread with its
                     own event queue on the connection of winit, `text/uri-list` parsing (pure)
    x11_window.rs    X11 _NET_WM_STATE (maximized, quick terminal) written on the hidden window
                     before it is mapped, cursor position (QueryPointer), keyboard focus of the
                     quick terminal dock window (SetInputFocus), activation of the settings window
                     (_NET_ACTIVE_WINDOW)
    clipboard/
      mod.rs           copy with an image: text or image choice, PNG of the shown part
      wayland.rs       Wayland offer (`wl-clipboard-rs`)
      x11.rs           X11 selection owner thread (`x11rb`, INCR)
    hotkey/
      mod.rs           Hotkey: quick_terminal.hotkey registration; Shortcut to X11 keysym / keycode,
                       portal trigger and macOS kVK code and modifiers (pure)
      macos.rs         Carbon RegisterEventHotKey and InstallEventHandler (FFI), on the main thread
      portal.rs        XDG GlobalShortcuts portal under Wayland (zbus), one session and
                       thread per hotkey
      x11.rs           GrabKey on the root window (with and without Lock, Mod2), own x11rb
                       connection read by a thread; BadAccess = taken
    notifications/
      mod.rs           which notices raise a desktop notification and what it says, Badge (unseen
                       count of the window's icon, increases limited) (pure)
      backend.rs       Command (show, close, badge) and the Notifier handing it to the system
      limit.rs         rate limit: Bucket (burst, then a steady rate), Outbox of a pane (the latest
                       notification waits) (pure, time passed in)
      linux.rs         notification thread: org.freedesktop.Notifications, badge by
                       com.canonical.Unity.LauncherEntry (zbus)
      macos.rs         User Notifications framework and Dock badge, on the main thread
    taskbar/
      mod.rs           Taskbar: progress of the active tab on the window icon, deduplicated, per
                       platform
      dock.rs          macOS: bar drawn over the application icon on the NSDockTile (layout tested
                       everywhere)
      linux.rs         taskbar thread: com.canonical.Unity.LauncherEntry progress signal (zbus)
      xapp.rs          X11: _NET_WM_XAPP_PROGRESS(_PULSE) window hints, read by Cinnamon (x11rb)
  quick_terminal/
    mod.rs           QuickCommand, placement of the quick terminal: pick_monitor, frame, slide
                     (hidden_origin, slide_position, Slide) (pure)
    autostart.rs     session autostart entry following quick_terminal.autostart
    control.rs       quick.lock single instance (flock), quick.sock command thread, --quick-toggle
                     and --quick-quit clients, `show` for graphene ctl, hidden start for the hotkey; --quick exit codes (3 Wayland without XWayland, 4 disabled)
    macos.rs         macOS: cursor (NSEvent), visible screen area (NSScreen), Spaces behavior
                     (NSWindow)
  renderer/
    mod.rs           Gpu context (shared), per-window surface, frame orchestration, headless
                     renderer (benches)
    atlas.rs         shelf allocator of the mask and color atlas pages (pure, no GPU)
    egui_surface.rs  GPU surface of a window drawn by egui alone (the settings window)
    banner.rs        top banner: content, priority, update banner actions, pixel layout, hit-testing
    cell.wgsl        shader for glyphs (mask tinted with the cell color, or color glyph)
    cells.rs         instanced glyph pipeline: atlas textures, uploads, one quad per glyph
    cursor_blink.rs  blink phase of the text cursor (pure, time passed in)
    effects/
      mod.rs           shader effects drawn over the frame, built in or from a user file
      state.rs         EffectClock: cursor movements, keys, running animations (pure)
      shader.rs        WGSL common prefix (effect.wgsl, scene.wgsl for the window) and
                       built-in effects (builtin/)
      pass.rs          pipeline of a cursor effect, its uniform, blended over the active pane
      window.rs        window effect: the two textures of the scene, the effect over its
                       zones and the copy to the window (copy.wgsl)
    frame.rs         snapshot of the visible grid with resolved colors and block marks
    frame/export.rs  frame of exported blocks: their rows captured, then drawn as they are
                     or masked (pure)
    frame/redact.rs  secrets of a frame and of the texts around it drawn as bullets of the same
                     width, read from the logical lines of the grids (pure)
    frame_cache.rs   frame of each shown pane, drawn again while its key is unchanged
    glyphs.rs        font system, cell metrics, glyph cache (char, bold, italic, ui) -> atlas slot,
                     interface font shaping
      builtin.rs     masks of the box drawing, block and Powerline characters (pure)
    image.wgsl       shader for images
    export.rs        PNG of exported blocks, drawn off screen on the window's GPU
    images.rs        textured image quad pipeline, one texture per image frame
    offscreen.rs     offscreen target read back without waiting, pixel packing for X11
    pipeline.rs      shared pipeline building blocks; screen uniform and instance buffers that skip
                     the upload of unchanged contents
    progress_bar.rs  progress bar track and fill rects of the cards (pure), the fill cut by `terminal/progress.rs`
    rect.wgsl        shader for rectangles
    rects.rs         instanced solid rectangle pipeline
    scene.rs         Frame -> rects + glyph instances (pure, no GPU)
    ui_text.rs       interface text cut to its width with an ellipsis
    x11_presenter.rs  X11 ARGB presentation when the GPU backend offers only opaque surfaces
    egui_layer/
      mod.rs           EguiLayer: the egui context, winit state and wgpu renderer of a window,
                       one frame holding the chrome and the shown views, painted in the
                       window's frame,
                       repaint deadline, pointer shape, links clicked taken from egui-winit
      art_box.rs       egui drawing of the ASCII drawing of graphene
      canvas.rs        shapes shared by the parts egui only paints, from layouts in pixels
      command_palette.rs  egui drawing of the command palette: field, rows, foot, clicks and
                          wheel
      context_menu.rs  egui painting of the context menu and its submenus
      dialog_box.rs    egui drawing of a dialog: texts, preview, box to check, buttons
      fonts.rs         the palette's sans-serif font and sizes for egui, embedded icon font
                       (and on macOS the JetBrains Mono of the shortcut symbols)
      modal.rs         modal box shared by the egui views: dimmed window, frame, placement,
                       click beside it
      pane_bar.rs      egui painting of the pane title bars from their layouts
      precompile.rs    egui's wgpu renderer built on a thread while the window starts
      search_bar.rs    egui painting of the search bars from their layouts
      selection_bar.rs  egui painting of the selection bars from their layouts
      search_box.rs    search field shared by the help panel and the settings
      snippet_box.rs   egui drawing of the box filling a snippet: texts, command in the
                       terminal colors, clicks on its values; snippet_box/grid.rs puts the
                       command on a grid of columns (wrapping, scrolling, values as tags,
                       hit-testing, pure)
      banner.rs        egui painting of the banners and of the help of the hint mode
      bubbles.rs       egui painting of the tip, the toasts, the key hints and the tooltip
      key_symbols.rs   the symbols of the keys of the presentation mode, as strokes
      system_fonts.rs  fonts of the system for the characters egui's fonts lack, picked by
                       cosmic-text (an egui `FontProvider`)
      tab_bar.rs       egui painting of the tab bar from its layout
      text.rs          UiText wrappers of egui's text widgets (`Texts`, `Style`), highlighted parts
      tmux_card.rs     egui painting of the tmux control cards from their layouts
      text_field.rs    egui drawing of a `LineEdit` edited by the window: caret, selection,
                       composition of the input method
      visuals.rs       egui Visuals from the active theme's colors (pure)
    chrome/
      mod.rs           declarations only
      badge.rs         counter badge of the unseen notifications (pure)
      command_palette.rs  palette entries and their descriptions, fuzzy matching, keys,
                          recent actions file (pure)
      context_menu.rs  pane and tab context menus: entries, submenus, keys, layout in
                       points (pure)
      dialog.rs        close confirmation (targeted panes, messages), ssh mode dialog and
                       what every dialog says, keys (pure)
      dialog/guard.rs  an action held until the user allows it: texts, preview, focus of
                       the buttons, keys (pure)
      pane_bar.rs      pane title bar: bar / content split, title and close button layout,
                       hit-testing, press routing (pure)
      key_hints.rs     layout of the mode badge and of the list of the next keys (pure)
      watch_box.rs     box asking what to watch: directory and ignored patterns, keys (pure)
      name_box.rs      box asking a name (tab, bookmark, layout): field, heading, keys
                       (pure)
      scene.rs         interface layer: dividers, active pane border, drop highlight,
                       colors of the pane bars (pure)
      search_bar.rs    pane search bar: layout at the top right of the content, narrow layouts
                       dropping the selectors then the toggles, hit-testing (pure)
      selection_bar.rs  bar of the selected blocks: layout at the bottom of the pane content,
                       narrow layouts shortening the count, hit-testing (pure)
      shown_keys.rs    card of the keys of the presentation mode, bottom centre of the panes, one
                       key cap per key (pure)
      tab_bar.rs       tab bar layout, hit-testing (pure)
      tab_bar/
        groups.rs      group labels of the bar, where a dragged tab or group lands (pure)
      tab_icon.rs      icons of the tabs: the closed list, the program to icon table and the
                       icon a tab shows (pure)
      tip.rs           bubble of a contextual tip: card in the bottom right corner of the panes,
                       label, title, wrapped text, rows of key caps, link, hit-testing (pure)
      toast.rs         toasts: cards of short notices stacked in the bottom right corner of the
                       panes, by level (pure)
      tmux_card.rs     card of a tmux control pane: session, host, windows, buttons, details left out
                       of a small pane, hit-testing (pure)
      tooltip.rs       link tooltip layout: box near the mouse, inside the window, URI truncated
                       (pure)
    graphics/
      mod.rs           Image (kitty / sixel sequence), Handler hook called by the PTY thread,
                       StoreHandler (runs kitty commands, keeps their PTY replies, places the sixel
                       images, clears the image store on a full reset)
      diacritics.rs    kitty's row / column diacritics table
      placeholder.rs   Unicode placeholder cells: place an image at the cursor, erase it, decode a
                       row of cells into image cells (pure, on a Term)
      sequence.rs      incremental splitter of the kitty and sixel sequences in the PTY stream
                       (pure)
      sixel.rs         sixel decoder to RGBA: color registers (RGB / HLS), repeat, `$`, `-`, raster
                       attributes, background from p2 (pure)
      store.rs         ImageStore: images (RGBA frames and gaps, generation, animation playback),
                       placements, 256 MiB budget with oldest-first eviction, terminal-assigned ids
                       (pure, time passed in)
      kitty/
        mod.rs           kitty graphics protocol: chunked transfer, transmit / put / query / delete,
                         animation frames / control / composition, replies
        command.rs       control keys of a command, errors it replies
        decode.rs        raw, PNG and zlib data decoded to RGBA
        media.rs         transmission media: direct, file, temp file, shared memory
  search/
    mod.rs           history search: query, regex, matches per grid (zone and status filters, whole
                     word, 10 000 cap, frozen grid cache), current match navigation (pure)
    pane_search.rs   search bar state of a pane: field, toggles, matches, current match, focus,
                     search again on a new pane revision, key routing of a focused bar (pure)
    selection.rs     click counting, mouse capture rule, selection updates, copied text cleanup
                     (image placeholders stripped), image placements inside a selection
    timeline_selection.rs  text selection across blocks, split into one Selection per grid
  help/
    mod.rs           HelpPanel: page shown, history, width wanted, shade chosen, header
                     with drawn icons, search field and sections found, body, grip;
                     HelpTopic; panel_width and beside_panel (pure)
    actions.rs       the page and the English anchor of the section on each action, the
                     help F1 opens from the command palette (pure)
    markdown.rs      a guide page read by pulldown-cmark into blocks of styled spans, each
                     character placed at its byte in the page (pure)
    theme.rs         the panel's light and dark palettes (with the hues of the kinds of
                     change), text sizes, spacing, bold and italic faces, egui visuals
                     of a shade
    view.rs          draws a parsed page: paragraphs, headings, lists, code blocks with a
                     copy button, quotes, tables fitted to the width, search highlights
    guide.rs         the guide pages embedded with include_str! (docs/en, fr, es, de,
                     it), guide language of each interface language, heading anchors, link targets (pure)
    onboarding.rs    OnboardingGate: when a window opens the first steps window by itself (pure)
    search.rs        full-text search of a guide language: pages read into folded runs by
                     section, matches as bytes of the page for the view's highlight (pure)
    shortcuts.rs     cheat sheet of the shortcuts: rows by group from Keybindings::rows, the
                     fixed keys of the prompt and the palette, filter, folded groups, key caps
    tips.rs          Tip and Tips: the contextual tips, what triggers them, the one shown, one
                     at a time and each once (pure, time passed in)
    whats_new.rs     the version log page: WhatsNewPage (mode, versions and fixes
                     unfolded), badges and their egui-shape icons (icon_shapes, pure)
  settings/
    mod.rs           SettingsWindow: model and view of the settings, drawn in the egui layer of
                     the window hosting it (the settings window or the first steps window), edits
                     written to the files;
                     `show_fields` draws a few fields alone and `show_providers` the tips switch
                     and the assistant, for the first steps window
    link/            what goes back to the terminal: the TerminalLink interface, HelpRequest,
                     the Requests a host in the terminal collects
    link/open.rs     OpenRequest: what another process asks the settings window to show, one
                     JSON line (pure)
    link/protocol.rs the messages between the settings process and the terminals, one JSON line
                     each, the files of a terminal in <runtime>/windows/
    link/listener.rs terminal side: term-<pid>.sock and its lock, state sent to each connection
    link/terminals.rs settings side: finds and connects to the terminals, picks the last focused
                     one, tells when the last visible one is gone
    keys.rs          which keys a focused text field edits its text with, and whether a key
                     press closes the settings (pure)
    window/          the settings process (`graphene --settings`):
      mod.rs           asking it from another process (`open`); its event loop, window, configuration and appearance watchers, fonts,
                       block history and egui layer
      control.rs       settings.lock single instance (flock) and settings.sock, where the
                       requests of other processes arrive
      geometry.rs      size and place of the window, in settings-window.json
    testing.rs       those fields without a window, for the tests of the views showing them
    model.rs         SettingsModel: field values from Config, errors by key, locked state, modified
                     fields and their reset, edits -> changes to
                     write (pure)
    model/draft.rs   the imported theme not saved yet, previewed and adjusted in memory
    search.rs        what the search field finds: Query, the sections holding a match and what
                     matches in each; the settings the "Modified only" filter keeps (pure)
    assistant.rs     assistant section: the provider being edited and its problems (pure), the
                     keychain writes, the test request and the list of models, each on its own thread
    model/modes.rs   the modes of the keyboard section: rows and changes of keybindings.toml (pure)
    trigger_editor.rs  the trigger being edited (pure but for the locks of TriggerQuery::search):
                     validity, the TriggerOps saving it, the preview of its pattern, asked
                     of the terminal (TriggerQuery) and answered (Preview), both serializable
    snippets.rs      model of the snippets section (pure): roots of the tree (global folder, projects
                     found from the panes, `snippets.folders`) and their labels, the changes of
                     `snippets.folders`, the categories (the folders of a root) and the destinations
                     of a moved one, the search filter (`Tree -> Tree`), name checks (a snippet name
                     is unique in its whole root), `SnippetOp` (the writes of `snippets::edit`) and
                     the `Draft` of the snippet form (source file, category)
    view/
      mod.rs           egui drawing: sections sidebar, file problems, section fields (thin)
      shortcuts.rs     shortcuts section: capture of a key press, conflicts, list of bindings
      modes.rs         modes list under it: the keys of each mode, new, renamed, deleted and
                       restored modes
      marks.rs         what a search highlights in the page: marked texts, place of the first one
      assistant.rs     assistant section: the providers and the frame of the form of one
      assistant/
        identity.rs         name, type, command or address, and the preview
        key.rs              key and its variable, authentication, headers
        models.rs           model used, models offered, and the list asked from the server
        connection_test.rs  save, test and delete, and where the test stands
      ssh.rs           SSH section: the [ssh.hosts] exceptions, under the mode field
      font_list.rs     ordered list of the fallback fonts, in the font section and the profile
                       editor
      history.rs       history section: where the block history stands, its size, "Erase all"
      history/lists.rs its lists: recorded SSH hosts, excluded commands and folders
      naming.rs        naming row and remembered text field shared by the profiles and layouts
                       sections
      profiles.rs      profiles section: list of profiles, their fields, the ordered rules
      layouts.rs       layouts section: default layout, list, tabs, scaled preview and pane fields
      snippets.rs      snippets section: switch, selector of the root, search, tree of categories
                       with their snippets (files are never shown), warnings, names, moves,
                       deletions and the snippet form
      text.rs          egui text methods taking only UiText (Texts)
      theme_editor.rs  theme section: color pickers, user themes
      theme_import.rs  theme import of the theme editor: file button, name, warnings,
                       replacement of a user theme
      trigger_editor.rs  trigger editor of the triggers section: fields, actions, preview
  state/
    mod.rs           declarations only
    session.rs       saved session (window.restore_session): WindowSnapshot format, per-instance
                     sessions/<pid>-<start ns>.json and its flock .lock, SessionSaver (periodic
                     save, heartbeat), start (pick and adopt the snapshot to reopen, GRACE)
    window_state.rs  window.json state file: last window size and maximized state
                     (window.startup_mode)
    compare.rs       compare.json state file: choices of the comparisons (unified or side by side, noise ignored)
    export.rs        export.json state file: format of the last export
    assistant.rs     assistant.json state file: the provider used last
    help.rs          help.json state file: help panel width and shade, first steps window and tips seen,
                     merged with the file on each save (the quick terminal writes it too)
    history/
      mod.rs           history of the finished blocks: `Record`, `Fingerprint`, the block as
                       the timeline hands it over (`Finished`), its folder
                       `<state_dir>/history/`
      policy.rs        which blocks are recorded: by their status in the timeline, then by the
                       listed hosts, the exclusions and, for a replayed one, its date on the
                       writer thread (pure)
      mask.rs          secrets of the command, header and output replaced before they are
                       written (`timeline::secrets::Masker`, one per block), and the same for
                       the live side of a comparison with the history (pure)
      reader.rs        the `history-reader` thread: listings and previews of the history window,
                       previous run of a command for a comparison
      replay.rs        the stored SGR text replayed into a terminal, for the previews and the
                       exported picture (pure)
      writer.rs        the `history` thread: state, activation, insertion, purge, erasure;
                       `History` drives it, a `Sink` feeds it
      key.rs           key of the database: read from the keychain, else created under a
                       file lock; `KeyError` (no keychain, locked, key missing)
      store.rs         encrypted database `history.db`: schema, insertion ignoring a known
                       fingerprint, listing and search (`Filter`), erasure keeping the
                       fingerprint, purge by age then size, deletion
  terminal/
    mod.rs           Host (multiplexing server or this process), PTY spawn on it, live Term,
                     timeline and session token, event proxy to the UI thread
    layout.rs        pixels <-> grid geometry, card margins, rows in half-lines, hit-testing
    links.rs         OSC 8 and detected URL under a point, hover / click / open rules (pure)
    copy_mode.rs     cursor and selection of the copy mode over the frozen view: starting row,
                     movements in its block, block jumps and folding (pure)
    hints.rs         targets of the hint mode on the visible lines: OSC 8, URL, identifiers, numbers, user patterns (pure)
    paths.rs         file paths that may cover a cell, with their line and column, and
                     commands that open a remote session (pure)
    path_lookup.rs   what to look up under the pointer, and the path-lookup thread: files
                     found on disk, application chosen for a click
    appearance.rs    palette and font of a pane: the profiles of its matching rules and its own
                     over those of the window, cached
    context.rs       RuleContext: user, host, directory and command of a pane, for the rules
    pane.rs          Pane: one shell and its view state (layout, scroll, selection, blocks)
    watch.rs         state of a block run on each file change: when a run is due, the block of
                     the latest one, what ends it (pure)
    watch/files.rs   the watch-files thread: directory watched with notify, `.gitignore` rules
                     and added patterns, debounce
    process.rs       /proc lookups (proc_pidinfo, proc_name on macOS): foreground process group,
                     program name, current directory
    progress.rs      OSC 9;4 progress: parsing, state, transitions and expiry (pure, time passed in)
    pty.rs           PTY thread: poller, write queue, read; OutputReader: split (`process`) and
                     parse (`feed`) into Term, whatever the source of the bytes
    tmux/            tmux control mode (`tmux -CC`), see multiplexing.md
      mod.rs           Gateway (reader thread): replies matched with the commands, output of the
                       tmux panes routed to their sinks; GatewayHandle shared with the UI thread
      command.rs       commands sent to tmux: quoting, `send-keys -H` cut at 512 bytes,
                       `refresh-client`, `capture-pane`, the windows and panes opened, closed,
                       moved, sized and named, version (3.2 at least) (pure)
      detect.rs        start (`ESC P1000p`) and end (`%exit`, `ESC \`) of the control mode in the
                       PTY stream, cut between two reads or not (pure)
      layout.rs        layout string of a tmux window: checksum, cells, binary split tree (pure)
      pane.rs          PaneOutput: the sink of a tmux pane, its capture and output into a Term, held
                       while the UI thread has not given it its new size
      protocol.rs      lines of the protocol: notifications, replies to the commands, octal escapes
                       of `%output` (pure)
      session.rs       ControlSession: what the window knows of a session, the commands its events
                       ask for (pure)
  snippets/
    mod.rs           Snippet, Param, Origin: a command with its metadata and parameters (pure)
    file.rs          one file, root form or [[snippets]]: snippets, errors and warnings (pure)
    template.rs      {{name}} parameters: names in order of first appearance, filling (pure)
    fill.rs          a snippet filled in place: one value per parameter (text, caret, selection), keys,
                     filled command and pieces to draw, `{{name}}` placeholder of an empty required value
                     (pure)
    discovery.rs     levels to load for a directory (project ancestry, snippets.folders, global),
                     recursive walk with symbolic links, deepest level wins by name
    edit.rs          writes of the editor: folders, files, snippets of a file, with `toml_edit`
                     (comments and layout kept), `write_atomic` and `updated` set to the local date
    tree.rs          one root as the editor shows it: folders (empty ones too), files, snippets and
                     the notices of each file (read problems, duplicates, unused parameters)
  theme/
    mod.rs           theme files: key-by-key parsing, built-in themes, name resolution
    appearance.rs    appearance thread: system light/dark from the XDG desktop portal (zbus)
    contrast.rs      WCAG luminance and contrast ratio, and the correction of a faint text,
                     shared by the pane bars and `theme.minimum_contrast` (pure)
    edit.rs          user theme files written by the theme editor of the settings, and
                     created from an imported palette (conflicts with a taken name)
    import/          theme files of other terminals (pure but for the file read)
      mod.rs         import(path): format detection, size limit, colors as written, warnings;
                     install(): `--import-theme`, saves the result as a user theme
      iterm.rs       .itermcolors property list
      kitty.rs       `key value` lines
      alacritty.rs   [colors] tables of a TOML file
      ghostty.rs     `key = value` lines
      derive.rs      missing terminal colors and interface colors
    palette.rs       Palette (terminal, selection and UI colors), 256-color table, color resolution
    tab_color.rs     color of a tab (named from the theme's ANSI colors or `#rrggbb`) and the
                     readable tint of its background (pure)
  timeline/
    mod.rs           command blocks: finished blocks frozen in their own Term, current block (pure)
    triggers.rs      compiled triggers (pure): the enabled entries with their regex, a generation
    triggers/
      scan.rs        the output of the running command searched after each read, and at its
                     end, for the notifications and bookmarks of the triggers
      highlights.rs  the cells the highlighting triggers color in the rows shown, computed at
                     each new frame (the output grids and the running live grid only)
      presets.rs     the built-in triggers: patterns and default actions (recorded outputs in
                     fixtures/)
    diagnosis.rs     why a command failed (command not found, permission denied, missing file,
                     port in use, disk full), from its exit code and last lines, and the command
                     suggested, computed when the block finishes (pure but for the package
                     manager looked up in the PATH; recorded outputs in diagnosis/fixtures/).
                     Names, paths and ports of an output are validated and quoted
    explanation.rs   what the view shows under the last failed block: its text wrapped for
                     the columns, the suggested command and its Insert button (pure but
                     for the lookups of diagnosis.rs); view.rs gives it rows at the bottom
                     of the card, which no selection, copy nor `graphene ctl` reads
    rerun.rs         whether the command of a block can run again, and where (pure)
    block_actions.rs  target blocks, block navigation, copied block / command / output (pure)
    block_selection.rs  selected blocks of a pane: range anchor and last block targeted (pure)
    bookmarks.rs     bookmarks of the blocks: mark, unmark, name (pure)
    restore.rs       previous output of a reopened pane: the blocks read back from the block
                     history, the separator line or the hint (pure)
    private.rs       private mode of a pane: the stretches of its output kept out of the block
                     history (pure)
    pane_text.rs     text of a pane read by a program: screen, history, one block, plain or with
                     its SGR sequences (pure)
    compare/         comparison of the outputs of two blocks (pure)
      mod.rs         whether two blocks compare, the previous run of a command; line diff (`similar` crate, 2 s at most): rows, replaced lines paired and
                     their changed characters, differences and folded identical stretches, unified and
                     side by side lines
      noise.rs       dates, durations and identifiers of a line, left out of its comparison key
      unified.rs     a comparison written as a unified diff, with the original lines
    export/          exported blocks (pure)
      mod.rs         Document::capture: command and styled lines of the
                     finished blocks; unstyled text
      markdown.rs    Markdown, a `console` code block per command
      lines.rs       lines of a text rendering traced back to the document: where the marks
                     show, and the values a selection of them covers
      html.rs        HTML with inline styles, colors of the active theme
      ansi.rs        text with SGR sequences, from the colors the program set
      redact.rs      secrets and identity of the user masked, and the values masked or
                     restored by hand, with the marks of each line
    fold_animation.rs  fold chevron animations, per pane (pure, time passed in)
    frozen_view.rs   history view held still while output arrives: copy of the current block,
                     later blocks ignored by view.rs (pure)
    run.rs           command run for the user (**Execute** of the assistant, rerun): the typed line put
                     aside by the shell, the command and the restore written after its answers (pure)
    secrets.rs       secret detection and masking, one number per value, shared by the
                     assistant, the block history and the export (pure)
    shell_integration.rs  zsh / bash / fish integration: scripts written at startup, injection env
    ssh.rs           remote sessions: levels pushed by the ssh signals, events for the UI thread (pure)
    stopwatch.rs     live duration of the running command: the second shown and when the next
                     one is due (pure, time passed in)
    live_scan.rs     pace of the analysis of a running command: at most every 250 ms, one request
                     at a time (pure, time passed in)
    filter/          filter of the output of a command (pure, apart from its thread)
      mod.rs         text and jq steps, field with the keyboard, result shown, what is copied
                     from it, JSON result given to the structured view
      apply.rs       the steps applied to the logical lines of an output, like `grep`
      jq.rs          jq programs compiled and run with `jaq`, within limits
      command.rs     the equivalent shell command, quoted and grouped for POSIX shells or fish
      render.rs      controls and result drawn into a grid, with the clickable zones
      worker.rs      `filter` thread: running commands and jq steps, away from the UI thread
    structured/      structured output of a command (pure, apart from its detection thread)
      mod.rs         formats, parsed data, size above which the view warns
      detect.rs      format of a text: JSON, JSON Lines, TSV, CSV, TOML, YAML, aligned table, the
                     first rule that succeeds wins
      tree.rs        ordered tree of JSON, JSON Lines, YAML and TOML documents, written back by serde
      table.rs       table of CSV / TSV records, byte range of each one, column types
      aligned.rs     column aligned tables (`ps`, `docker ps`, `kubectl get`) cut on common gutters
      export.rs      conversions of parsed data to JSON, YAML, TOML, CSV and Markdown
      copy.rs        what the menu of a view copies, what shows or everything; `jq` paths
      state.rs       state of an open view: unfolded nodes, sort, filter
      render.rs      view drawn into a grid like a frozen output, with the meaning and the
                     clickable zones of each line
    marks.rs         blocks cut at the standard OSC 133 marks, in a shell without the integration,
                     also one run by a command of an integrated shell (pure)
    signals.rs       incremental scanner of the private block signals, standard command marks,
                     directory marks of OSC 7,
                     screen clears, OSC 9 / 777 notifications, OSC 9;4 progress, xterm modifyOtherKeys requests and
                     XTVERSION query (pure)
    view.rs          view rows over the timeline: source grid and line of each row, caps, block and
                     timeline scrolls, mouse point mapping (pure)
  update/
    mod.rs           GitHub release check, release selection, notice and scheduling decisions,
                     `whats_new_due` (pure) and `start_whats_new` (version seen, at startup)
    changelog.rs     `changelog.toml` embedded in the binary (`include_str!`), parsed once: versions,
                     summaries in five languages, `between(seen, current)` (pure)
    checker.rs       update-check thread, pure tick (check or reuse the cache, next wake-up)
    installed.rs     path of the installed executable, remembered at startup, and detection of a newer
                     version installed at this path
    releases.fixture.json  GitHub API response used by the tests
    state.rs         update.json state file (last check, latest release, ignored tag, version seen)
  workspace/
    mod.rs           Workspace: tabs, panes by PaneId, active tab and pane, zoom, per-tab broadcast
                     set, title fallback, pane moves (pure)
    closed.rs        closed tabs and panes of a window (`ClosedStack`, 10 entries, never on disk):
                     what a closure records (history fingerprints included)
                     and where it comes back (pure)
    drop.rs          drop targets of a dragged pane: edge or center of a pane, tab, new tab,
                     highlight (pure)
    groups.rs        named tab groups (`TabGroup`) and their invariants (tabs of a group next to each
                     other, no empty group, unique names, shown tab never hidden), moves in and out,
                     collapse (pure)
    tmux.rs          tabs of the tmux windows: origin, rectangles from the cells of tmux, size of the
                     client, borders and the size that moves them, tabs opened, updated and
                     removed (pure)
    tree.rs          binary split tree: split, remove, layout, neighbours, resize, equalise (pure)
themes/            built-in themes, embedded with include_str!
shell-integration/ zsh, bash and fish scripts (block signals, editor key bindings), the ssh
                   wrapper and bootstrap (ssh/) and the sub-shell wrappers (sub/), embedded
                   with include_str!
benches/
  render.rs        criterion benchmarks: parse, frame, frame_panes, glyphs_cold/warm,
                   gpu_prepare, present (direct, x11, x11_async, x11_pack)
  fixtures/        recorded PTY output (btop, cat, vim) and the recorder script
fuzz/              `cargo fuzz` crate, its own workspace: the targets `images`, `sixel`,
                   `kitty`, `signals` and `tmux` (fuzz_targets/), and their seeds (seeds/),
                   replayed by `src/tests.rs`; run weekly by `.github/workflows/fuzz.yml`,
                   which emails a failure with `scripts/send-fuzz-report.sh`
```

Pure modules (`config/ai`, `config/mod`, `config/reader`, `config/values`, `i18n`, `input/ime`,
`input/hidden`, `input/input_editor`, `input/keybindings`, `input/line_edit`, `input/mod`, `input/mouse`, `input/physical_keys`,
`renderer/atlas`,
`renderer/banner`, `renderer/chrome`, `renderer/cursor_blink`, `renderer/frame`,
`renderer/graphics/sequence`, `renderer/graphics/store`, `renderer/scene`, `search/mod`,
`search/pane_search`, `search/selection`, `settings/model`, `settings/search`, `renderer/egui_layer/visuals`,
`terminal/layout`, `terminal/links`, `terminal/tmux` but its gateway, `theme/mod`, `theme/palette`,
`timeline/block_actions`, `timeline/compare`, `timeline/fold_animation`, `timeline/mod`, `timeline/pane_text`,
`timeline/private`,
`timeline/signals`,
`timeline/view`, `timeline/export`, `timeline/filter`, `timeline/structured`, `update`, `workspace`) hold the logic and are unit tested. GPU, window
and HTTP code (`update::fetch_latest`) stay thin.
