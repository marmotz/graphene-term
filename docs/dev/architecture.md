# Architecture

How the code is organized and how data flows through it. The reasons behind the
choices are in [decisions.md](decisions.md).

## Contents

- [Stack](#stack)
- [Modules](#modules)
- [Session and panes](#session-and-panes)
- [Context menus](#context-menus)
- [Command palette](#command-palette)
- [Settings tab](#settings-tab)
- [Threads](#threads)
- [Window startup](#window-startup)
- [Command blocks](#command-blocks)
- [Rendering pipeline](#rendering-pipeline)
  - [Banner](#banner)
  - [Images](#images)
  - [Glyphs](#glyphs)
- [Input](#input)
  - [Mouse selection](#mouse-selection)
  - [Links](#links)
- [Multiplexing protocol](#multiplexing-protocol)
  - [Pane journal](#pane-journal)
  - [Multiplexing server](#multiplexing-server)
  - [Remote panes](#remote-panes)
  - [Detached windows](#detached-windows)
  - [Remote control](#remote-control)

## Stack

| Concern                           | Crate                                                    | Version |
|-----------------------------------|----------------------------------------------------------|---------|
| Window, input events              | `winit`                                                  | 0.30    |
| GPU                               | `wgpu`                                                   | 30      |
| Font loading, fallback, raster    | `cosmic-text` (glyphs drawn by our own wgpu pipeline)    | 0.19    |
| PTY, VT parsing, grid, scrollback | `alacritty_terminal`                                     | 0.26    |
| Clipboard (text)                  | `arboard` (X11 + Wayland data control)                   | 3.7     |
| Clipboard with an image           | `wl-clipboard-rs` (Wayland) + `x11rb` (X11 selection owner) | 0.9, 0.13 |
| Config file                       | `toml` + `serde`                                         | 1       |
| Config file edits (comments kept) | `toml_edit`                                              | 0.25    |
| Update check (HTTP, JSON, tags)   | `ureq` (rustls) + `serde_json` + `semver`                | 3, 1, 1 |
| Command palette fuzzy search      | `nucleo-matcher`                                         | 0.3     |
| Kitty graphics: PNG, zlib, base64 | `png` + `flate2` + `base64`                              | 0.18, 1, 0.22 |
| Settings tab widgets              | `egui` + `egui-winit` + `egui-wgpu`                      | 0.37    |
| PTY thread polling                | `polling`                                                | 3       |
| Config directory watcher          | `notify`                                                 | 8       |
| Dropped files under Wayland       | `wayland-client` + `wayland-backend` (`wl_data_device`)  | 0.31, 0.3 |
| System appearance (XDG portal)    | `zbus`                                                   | 6       |
| UI language on macOS              | `sys-locale`                                             | 0.3     |
| System keychain                   | `secret-service` (Linux) + `security-framework` (macOS)  | 6, 3    |

## Modules

The modules are grouped into families, one folder of `src/` each. The module named after
its family is its `mod.rs` (`terminal::Terminal` is in `src/terminal/mod.rs`).

| Family      | Role                                                                          |
|-------------|-------------------------------------------------------------------------------|
| `assistant` | Assistant: conversation of a pane, request context, secret masking, prompts, providers   |
| `config`    | Configuration files: parsing, text-preserving edits, hot reload               |
| `input`     | Keys, shortcuts, input method and mouse turned into actions or terminal bytes |
| `platform`  | System and desktop: files, CLI output, window identifier, clipboard, notifications, keychain |
| `renderer`  | Everything drawn: frame capture, interface (`chrome`), images, effects, GPU   |
| `search`    | History search and text selection                                             |
| `snippets`  | Snippet files: format, `{{name}}` parameters, discovery from a directory      |
| `state`     | State kept between two launches: saved session, window size, help             |
| `terminal`  | A shell and its pane: PTY, processes, progress, grid geometry, links, hints   |
| `theme`     | Theme files, palette, system appearance                                       |
| `timeline`  | Command blocks: block signals, shell integration, view rows, block actions    |

The other modules each stand for a whole part of the application: `app` (windows and
events), `workspace` (tabs and splits), `mux` (multiplexing server and its client),
`settings` (settings tab), `help` (help panel and embedded user guide), `quick_terminal`,
`update`, `easter_eggs`, `i18n`, `perf` and `build_version`.

A new module joins one of these families, not the root of `src/`. Inside a family, a
submodule used outside of it is `pub mod`, the others are `mod`. A `pub mod` is named by its
full path (`crate::terminal::pty`), never re-exported at the root of its family.

The text of these pages shortens paths to the last modules, as the code does after a
`use`: `view::rows` is `crate::timeline::view::rows`.

```
src/
  main.rs          binary entry point: --help, --version, --prune-config, --quick-toggle,
                   --quick-quit, --quick [--hidden] [--restore-session <file>], --restart (controller
                   without a window, alone), ctl <action> (first argument),
                   -e <program>, internal --mux [--resume <fd>], --attach <window> (also with
                   --quick), --show (with --quick) and --control-token <id> [--control-start <json>],
                   logger setup, calls lib::run
  lib.rs           library root (modules, VERSION, run); `bench` re-exports for benches/
  build_version.rs  version string from the crate version and GRAPHENE_CHANNEL, shared with build.rs
  i18n.rs          UI language detection (LC_ALL, LC_MESSAGES, LANG, macOS preferred language;
                   `language` forces it) and label translations, read from the Fluent files of
                   `i18n/`, as `UiText` (the only type the display fields take); numbers and dates
                   in the format of the language (ICU4X)
  perf.rs          startup and redraw timing logs (`graphene::perf` target)
  app/
    mod.rs           Session: the window, its workspace and overlay
    application.rs   App: winit ApplicationHandler, window creation and event routing, configuration
                     reload
    attach.rs        a detached window taken back (layout rebuilt, panes attached), the others
                     reopened with --attach, the layout kept on the server
    clipboard_policy.rs  what a program's clipboard write (OSC 52) does, pure: written,
                     asked, or refused
    control.rs       remote control: the actions the server asks for `graphene ctl` (open, split,
                     close, focus, type, read), the window described with the ids of its tabs and panes,
                     its events told while `graphene ctl watch` runs
    copy_paste.rs    clipboard and primary selection, paste fan-out to the broadcast targets,
                     paste held for the user's answer
    effects.rs       Effects: what the cursor effect paints and when its next frame is due
    egui.rs          egui layer of the session: created for a view and dropped without any,
                     route of the window events between egui and the window (pure), events
                     handed to the shown egui views, area of the egui frame (pure)
    export/          export window (`Overlay::Export`): blocks captured at opening, preview of
                     each format, picture drawn when first selected, copy and save (mod.rs); drawing in
                     the egui layer (view.rs, pure)
    file_drop.rs     a file dropped on the window: ignored, attached to the assistant or its
                     quoted path pasted in the terminal (routing and quoting pure)
    geometry.rs      banner, tab bar, pane bars and what lies under the mouse
    hints.rs         entering the hint mode, its keys, its action menu and what the menu does
    assistant_panel.rs  assistant panel: opened and closed, keyboard focus, locality asked off
                     the UI thread, requests sent and their events, configuration applied
    help_panel.rs    help panel: placed right of the window below the banner, opened and
                     closed, egui layer created and dropped with it, keyboard focus and keys
                     (pure), links clicked, width and shade saved to help.json
    hotkey.rs        global hotkey of the quick terminal process, its hidden start and autostart
                     entry
    hover.rs         pointer shape, hovered links and tooltips
    keyboard.rs      key presses, the actions they run, key fan-out to the broadcast targets
    key_hints.rs     badge and list of the next keys of the sequence or mode: their content
    key_state.rs     sequence being typed or active mode: where each key goes
    layouts.rs       opening a layout in new tabs, saving the window as one
    notices.rs       desktop notifications of the panes, unseen counts, window badge
    overlays.rs      dialog, command palette and context menus
    rules.rs         automatic profile switching: reads the pane contexts, applies the rules
    pane_drag.rs     dragging a pane to another place of the workspace
    panes.rs         panes and tabs: focus, split, creation, closing
    pointer.rs       mouse buttons, moves and wheel
    quick.rs         window of the quick terminal: placement, shown and hidden on the commands of
                     its socket
    redraw.rs        drawing the window
    refresh.rs       configuration, font size, animations, cursor blink and title kept up to date
    restart.rs       restart on a newer version installed or on demand (palette action): what the
                     next process reopens, its arguments, same-server check of `follow_server`
    settings_tab.rs  settings tab: shown and left, egui layer created and dropped with it,
                     quit shortcuts while it has the keyboard
    terminal_events.rs  events sent by the terminals
    ssh.rs           answers the mode asked by the ssh wrapper: from `[ssh]`, or through
                     the mode dialog, its requests waiting their turn
    tips.rs          contextual tips of the session: triggers, bubble shown, laid out, clicked,
                     tips seen written to help.json
    toast.rs         toast of a paste with characters removed: shown 5 seconds, closed by a click
    tmux.rs          tmux control mode: events of the gateways, tabs of the tmux windows, card of the
                     control panes and its clicks
    tmux_actions.rs  what the user does to the tabs and panes of tmux, as commands for tmux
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
    secrets.rs       secret detection and masking, one number per value (pure)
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
    files.rs         loading and reloading of the files: creation, completion, migration
    layouts.rs       layout files of layouts/: reading, writing, conversion from and to the trees
                     of a saved session (pure but for load and save)
    paths.rs         configuration, state and runtime directory locations
    profiles.rs      profile files of profiles/ (pure parsing), resolution of the profile of a new
                     pane, errors of the folder
    reader.rs        reading of the tables, invalid and unknown keys reported
    rules.rs         [[profiles.rules]]: parser of `when`, globs, evaluation on a context (pure)
    ssh.rs           the [ssh] section: mode of a host, entry of [ssh.hosts] written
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
    art.rs           ASCII drawing of graphene and its box (pure)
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
    keybindings.rs   default shortcut table, [keybindings] overrides, key event lookup, labels, launches
                     (pure)
    keyboard_protocol.rs  key -> bytes encoding: kitty keyboard protocol, xterm modifyOtherKeys,
                          legacy xterm (pure)
    line_edit.rs     single-line editor of the fields drawn by Graphene (caret, selection, word
                     moves, copy and paste keys) and its horizontal scrolling (pure)
    mouse.rs         mouse, focus and alternate scroll encoding, mouse routing between app and
                     Graphene (pure)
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
    atomic_file.rs   files replaced atomically: written next to their target (symbolic links followed), then renamed over it
    cli_output.rs    output of the command-line options, the only module that prints
    clock.rs         local date (`LocalDate`) and time left until midnight, from `localtime_r`
    editor.rs        application opening a file (rule, desktop, VISUAL/EDITOR) and its command line,
                     syntax of the known editors
    keychain.rs      secrets kept by the system (`Secret`, `Keychain`, `SystemKeychain`): Secret
                     Service on Linux, Keychain on macOS, blocking calls run `in_background`
    opener.rs        opens a URI with xdg-open (open on macOS) from a detached thread
    wayland_drop.rs  files dropped under Wayland, which winit does not report: thread with its
                     own event queue on the connection of winit, `text/uri-list` parsing (pure)
    x11_window.rs    X11 _NET_WM_STATE (maximized, quick terminal) written on the hidden window
                     before it is mapped, cursor position (QueryPointer), keyboard focus of the
                     quick terminal dock window (SetInputFocus)
    clipboard/
      mod.rs           copy with an image: text or image choice, PNG of the shown part
      wayland.rs       Wayland offer (`wl-clipboard-rs`)
      x11.rs           X11 selection owner thread (`x11rb`, INCR)
    hotkey/
      mod.rs           Hotkey: quick_terminal.hotkey registration; Shortcut to X11 keysym / keycode
                       and macOS kVK code and modifiers (pure)
      macos.rs         Carbon RegisterEventHotKey and InstallEventHandler (FFI), on the main thread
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
                     and --quick-quit clients, `show` for graphene ctl, hidden start for the hotkey; --quick exit codes (3 Wayland, 4 disabled)
    macos.rs         macOS: cursor (NSEvent), visible screen area (NSScreen), Spaces behavior
                     (NSWindow)
  renderer/
    mod.rs           Gpu context (shared), per-window surface, frame orchestration, headless
                     renderer (benches)
    atlas.rs         shelf allocator of the mask and color atlas pages (pure, no GPU)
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
    frame_cache.rs   frame of each shown pane, drawn again while its key is unchanged
    glyphs.rs        font system, cell metrics, glyph cache (char, bold, italic, ui) -> atlas slot,
                     interface font shaping
    image.wgsl       shader for images
    export.rs        PNG of exported blocks, drawn off screen on the window's GPU
    images.rs        textured image quad pipeline, one texture per image frame
    offscreen.rs     offscreen target read back without waiting, pixel packing for X11
    pipeline.rs      shared pipeline building blocks; screen uniform and instance buffers that skip
                     the upload of unchanged contents
    progress_bar.rs  progress bar track and fill rects, shared by tabs, pane bars and cards (pure)
    rect.wgsl        shader for rectangles
    rects.rs         instanced solid rectangle pipeline
    scene.rs         Frame -> rects + glyph instances (pure, no GPU)
    ui_text.rs       interface text: truncation with an ellipsis, shaped line cache, glyph instances
    x11_presenter.rs  X11 ARGB presentation when the GPU backend offers only opaque surfaces
    egui_layer/
      mod.rs           EguiLayer: the egui context, winit state and wgpu renderer of a window,
                       one frame laid out in a given area, painted over the window's frame,
                       repaint deadline, pointer shape, links clicked taken from egui-winit
      fonts.rs         the palette's sans-serif font and sizes for egui, embedded icon font
      search_box.rs    search field shared by the help panel and the settings tab
      text.rs          UiText wrappers of egui's text widgets (`Texts`, `Style`), highlighted parts
      visuals.rs       egui Visuals from the active theme's colors (pure)
    chrome/
      mod.rs           declarations only
      badge.rs         counter badge of the unseen notifications (pure)
      command_palette.rs  palette entries and their descriptions, fuzzy matching, keys, layout
                          with the foot, recent actions file (pure)
      context_menu.rs  pane and tab context menus: entries, submenus, keys, layout (pure)
      dialog.rs        close confirmation (targeted panes, messages), ssh mode dialog and the
                       box of every dialog: preview, buttons, hit-testing, keys (pure)
      dialog/guard.rs  an action held until the user allows it: texts, preview, focus of
                       the buttons, keys (pure)
      pane_bar.rs      pane title bar: bar / content split, title and close button layout,
                       hit-testing, press routing (pure)
      key_hints.rs     layout of the mode badge and of the list of the next keys (pure)
      name_box.rs      box asking a name (tab, bookmark, layout): keys, layout centered like
                       the palette (pure)
      scene.rs         interface layer: pane title bars, tab bar, dividers, active pane border,
                       dialog or palette overlay (pure)
      search_bar.rs    pane search bar: layout at the top right of the content, narrow layouts
                       dropping the selectors then the toggles, hit-testing (pure)
      snippet_popup.rs snippet popup: the command filled in place on a grid of columns (wrapping,
                       scrolling, values as tags), active parameter, keys, layout centered like
                       the palette, hit-testing (pure)
      tab_bar.rs       tab bar layout, hit-testing, dragged tab slots (pure)
      tip.rs           bubble of a contextual tip: card in the bottom right corner of the panes,
                       label, title, wrapped text, rows of key caps, link, hit-testing (pure)
      toast.rs         toast: short notice in the bottom right corner of the panes (pure)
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
    search.rs        full-text search of a guide language: pages read into folded runs by
                     section, matches as bytes of the page for the view's highlight (pure)
    shortcuts.rs     cheat sheet of the shortcuts: rows by group from Keybindings::rows, the
                     fixed keys of the prompt and the palette, filter, folded groups, key caps
    tips.rs          Tip and Tips: the contextual tips, what triggers them, the one shown, one
                     at a time and each once (pure, time passed in)
    welcome.rs       WelcomeGate: whether a window opens the welcome page at its first
                     appearance (pure)
    whats_new.rs     the version log page: WhatsNewPage (mode, versions and fixes
                     unfolded), badges and their egui-shape icons (icon_shapes, pure)
  settings/
    mod.rs           SettingsTab: model and view of the tab, drawn in the window's egui layer
                     over the content area, edits written to the files
    model.rs         SettingsModel: field values from Config, errors by key, locked state, edits ->
                     changes to write (pure)
    search.rs        what the search field finds: Query, the sections holding a match and what
                     matches in each (pure)
    assistant.rs     assistant section: the provider being edited and its problems (pure), the
                     keychain writes, the test request and the list of models, each on its own thread
    model/modes.rs   the modes of the keyboard section: rows and changes of keybindings.toml (pure)
    trigger_editor.rs  the trigger being edited (pure but for the locks of PreviewSource):
                     validity, the TriggerOps saving it, the preview of its pattern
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
      assistant.rs     assistant section: the providers, the form of one, its key and its test
      ssh.rs           SSH section: the [ssh.hosts] exceptions, under the mode field
      profiles.rs      profiles section: list of profiles, their fields, the ordered rules
      layouts.rs       layouts section: default layout, list, tabs, scaled preview and pane fields
      snippets.rs      snippets section: switch, selector of the root, search, tree of categories
                       with their snippets (files are never shown), warnings, names, moves,
                       deletions and the snippet form
      text.rs          egui text methods taking only UiText (Texts)
      theme_editor.rs  theme section: color pickers, user themes
      trigger_editor.rs  trigger editor of the triggers section: fields, actions, preview
  state/
    mod.rs           declarations only
    session.rs       saved session (window.restore_session): WindowSnapshot format, per-instance
                     sessions/<pid>-<start ns>.json and its flock .lock, SessionSaver (periodic
                     save, heartbeat), start (pick and adopt the snapshot to reopen, GRACE)
    window_state.rs  window.json state file: last window size and maximized state
                     (window.startup_mode)
    export.rs        export.json state file: format of the last export
    assistant.rs     assistant.json state file: the provider used last
    help.rs          help.json state file: help panel width and shade, welcome page and tips seen,
                     merged with the file on each save (the quick terminal writes it too)
  terminal/
    mod.rs           Host (multiplexing server or this process), PTY spawn on it, live Term,
                     timeline and session token, event proxy to the UI thread
    layout.rs        pixels <-> grid geometry, card margins, rows in half-lines, hit-testing
    links.rs         OSC 8 and detected URL under a point, hover / click / open rules (pure)
    hints.rs         targets of the hint mode on the visible lines: OSC 8, URL, identifiers, numbers, user patterns (pure)
    paths.rs         file paths that may cover a cell, with their line and column, and
                     commands that open a remote session (pure)
    path_lookup.rs   what to look up under the pointer, and the path-lookup thread: files
                     found on disk, application chosen for a click
    appearance.rs    palette and font of a pane: the profiles of its matching rules and its own
                     over those of the window, cached
    context.rs       RuleContext: user, host, directory and command of a pane, for the rules
    pane.rs          Pane: one shell and its view state (layout, scroll, selection, blocks)
    process.rs       /proc lookups (proc_pidinfo, proc_name on macOS): foreground process group,
                     program name, current directory
    progress.rs      OSC 9;4 progress: parsing, state, transitions and expiry (pure, time passed in)
    pty.rs           PTY thread: poller, write queue, read; OutputReader: split (`process`) and
                     parse (`feed`) into Term, whatever the source of the bytes
    tmux/            tmux control mode (`tmux -CC`), see **tmux control mode**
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
    edit.rs          user theme files written by the theme editor of the settings tab
    palette.rs       Palette (terminal, selection and UI colors), 256-color table, color resolution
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
    block_actions.rs  target blocks, block navigation, copied block / command / output (pure)
    block_selection.rs  selected blocks of a pane: range anchor and last block targeted (pure)
    bookmarks.rs     bookmarks of the blocks: mark, unmark, name (pure)
    pane_text.rs     text of a pane read by a program: screen, history, one block, plain or with
                     its SGR sequences (pure)
    export/          exported blocks (pure)
      mod.rs         Document::capture: command, status, duration and styled lines of the
                     finished blocks; unstyled text
      markdown.rs    Markdown, a `console` code block per command
      html.rs        HTML with inline styles, colors of the active theme
      ansi.rs        text with SGR sequences, from the colors the program set
    fold_animation.rs  fold chevron animations, per pane (pure, time passed in)
    run.rs           command run for the user (**Execute** of the assistant): the typed line put
                     aside by the shell, the command and the restore written after its answers (pure)
    shell_integration.rs  zsh / bash / fish integration: scripts written at startup, injection env
    ssh.rs           remote sessions: levels pushed by the ssh signals, events for the UI thread (pure)
    structured/      structured output of a command (pure, apart from its detection thread)
      mod.rs         formats, parsed data, size above which the view warns
      live.rs        pace of the analysis of a running command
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
    signals.rs       incremental scanner of the private block signals, screen clears, OSC 9 / 777
                     notifications, OSC 9;4 progress, xterm modifyOtherKeys requests and
                     XTVERSION query (pure)
    view.rs          view rows over the timeline: source grid and line of each row, caps, block and
                     timeline scrolls, mouse point mapping (pure)
  update/
    mod.rs           GitHub release check, release selection, notice and scheduling decisions,
                     `whats_new_due` (pure) and `start_whats_new` (version seen, at startup)
    changelog.rs     `changelog.toml` embedded in the binary (`include_str!`), parsed once: versions,
                     entries in five languages, `between(seen, current)` (pure)
    checker.rs       update-check thread, pure tick (check or reuse the cache, next wake-up)
    installed.rs     path of the installed executable, remembered at startup, and detection of a newer
                     version installed at this path
    releases.fixture.json  GitHub API response used by the tests
    state.rs         update.json state file (last check, latest release, ignored tag, version seen)
  workspace/
    mod.rs           Workspace: tabs, panes by PaneId, active tab and pane, zoom, per-tab broadcast
                     set, title fallback, pane moves (pure)
    drop.rs          drop targets of a dragged pane: edge or center of a pane, tab, new tab,
                     highlight (pure)
    tmux.rs          tabs of the tmux windows: origin, rectangles from the cells of tmux, size of the
                     client, borders and the size that moves them, tabs opened, updated and
                     removed (pure)
    tree.rs          binary split tree: split, remove, layout, neighbours, resize, equalise (pure)
themes/            built-in themes, embedded with include_str!
shell-integration/ zsh, bash and fish scripts (block signals, editor key bindings) and the ssh
                   wrapper and bootstrap (ssh/), embedded with include_str!
benches/
  render.rs        criterion benchmarks: parse, frame, frame_panes, glyphs_cold/warm,
                   gpu_prepare, present (direct, x11, x11_async, x11_pack)
  fixtures/        recorded PTY output (btop, cat, vim) and the recorder script
```

Pure modules (`config/ai`, `config/mod`, `config/reader`, `config/values`, `i18n`, `input/ime`,
`input/hidden`, `input/input_editor`, `input/keybindings`, `input/line_edit`, `input/mod`, `input/mouse`, `renderer/atlas`,
`renderer/banner`, `renderer/chrome`, `renderer/cursor_blink`, `renderer/frame`,
`renderer/graphics/sequence`, `renderer/graphics/store`, `renderer/scene`, `search/mod`,
`search/pane_search`, `search/selection`, `settings/model`, `settings/search`, `renderer/egui_layer/visuals`,
`terminal/layout`, `terminal/links`, `terminal/tmux` but its gateway, `theme/mod`, `theme/palette`,
`timeline/block_actions`, `timeline/fold_animation`, `timeline/mod`, `timeline/pane_text`,
`timeline/signals`,
`timeline/view`, `timeline/export`, `timeline/structured`, `update`, `workspace`) hold the logic and are unit tested. GPU, window
and HTTP code (`update::fetch_latest`) stay thin.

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
  (`Drag`) and the open overlay. Its `Workspace<Pane>` holds the tabs; each tab is a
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
  bar closes once one does. While the bar has the keyboard, `key_press` hands it every
  key after the overlays (`pane_search::bar_key`): `Enter` / `Shift+Enter` go to the
  older / more recent match through `view::reveal_line`, `Escape` closes it (the view
  stays), the paste shortcut pastes into the field, the other shortcuts run as usual,
  and no key reaches the shell. A press in the pane content gives the keyboard back to
  the shell, the bar staying open; a press on the bar gives it to the bar. Each edit
  searches again (`SearchState::requery`) and shows the new current match; each frame,
  a pane whose revision changed is searched again without moving the view
  (`Pane::refresh_search`). The bar is drawn in the interface layer over the rows
  (`chrome::scene::search_bar`), under the overlay. While the bar is open, the frame
  of the pane paints the background of the matches whose source is in the view after
  the capture (`Frame::highlight_matches`, `ui.search_current_background` for the
  current one, `ui.search_match_background` for the others, the text keeping its
  colors); `FrameKey` holds `SearchState::revision`, which changes with the matches and
  the current one, so a frame is captured again only then.
- New panes (split, new tab) start their shell in the active pane's directory
  (`Terminal::current_dir`, from `/proc/<pid>/cwd` on Linux, `proc_pidinfo` on macOS), else `$HOME`.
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
- `Appearance.font` (`PaneFont`) holds the family and size of the profile.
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
  changed font lays the panes out again. Nothing is read while there is no rule.

## Context menus

- A right press on a pane (content or title bar) opens the pane menu
  (`chrome::context_menu::pane_menu`): the block entries when the press hit a block
  (copy command, copy output, fold or unfold), then copy, paste, splits, close, zoom,
  new and close tab, settings, the theme submenu and quit (the quick terminal
  adds `QuitQuickTerminal`). A right press on a tab
  opens the tab menu (`tab_menu`), whose close and rename entries keep the clicked index.
- The menu is the session overlay (`Overlay::Menu`): it takes the keys and presses
  while open (a press outside closes it), the wheel scrolls an open submenu, and entries
  the context disables (`MenuContext`: last pane, only tab...) cannot be chosen. A
  chosen entry closes the menu, then runs (`Session::menu_outcome`): an action goes
  through `Session::run_action` like a shortcut, a block entry copies or folds that
  block, a theme entry writes `theme.name` to `config.toml`.

## Command palette

- `Ctrl+Shift+P` (`Action::CommandPalette`) opens `chrome::command_palette::
  CommandPalette` as the session overlay (`Overlay::Palette { palette, snippets }`). Its
  entries are every `Action::ALL` (label from `i18n`, shortcut from
  `input::shortcut_label`), then the snippets, then each tab and, for a tab holding
  several panes, each of its panes.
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
  `Escape` or a press outside the box `Cancel`; a click on a value focuses it and places the caret
  (`PopupHit`; every one line field turns a click into an offset with
  `line_edit::offset_at`). Copy, cut, paste and select all go through `line_edit::classify`, as in the
  palette, and the popup highlights the selected cells only. `Session::snippet_popup_outcome` closes the overlay and pastes with
  `Session::insert_untyped`, as for a snippet without parameter. Nothing is written in the
  terminal before. `SnippetPopupLayout` is laid out like the palette (`TOP`, `PADDING`)
  but `WIDTH` wide: title and description, the command on a grid of fixed-width columns
  (`SnippetFill::pieces` put cell by cell, wide characters on two columns, wrapped at the
  last column, at most `MAX_ROWS` lines scrolled to keep the caret shown) with a tag per
  value and line, then the active parameter, its position and help, and the keys.
  `chrome::scene` draws the command with the colors of the terminal (`PopupColors`) and
  the values with the interface colors (`palette_match` on `palette_selection_background`,
  the active one framed, the placeholder of an empty required value in
  `tab_inactive_text`). The input method types in the active value (`ImeTarget::Form`,
  `SnippetPopupLayout::ime_area`), its composition spliced at the caret.
- The query is matched with `nucleo-matcher` (fuzzy, smart case, Unicode
  normalization); the matches are sorted by score, then by rank in the recent actions,
  then in the default order, so an empty query lists the recent actions first. The
  matched characters are highlighted in the accent color.
- While it is open, keys and mouse presses go to it only: typed text edits the query,
  `Backspace`, `Up` / `Down` (wrapping), `Enter` runs the selected entry, `Escape` or a
  press outside the box closes it; a click on a row runs it, the wheel scrolls the rows.
  At most 12 rows are shown.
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
  Pressed in the settings tab it reaches the window (`settings_tab::window_shortcut`).
- Running an action goes through `Session::run_action`, so closing a pane still asks
  for confirmation. The action's id (`Action::id`, snake_case) is then written first in
  `$XDG_STATE_HOME/graphene/palette-recent` (default `~/.local/state/graphene/`), one id
  per line, at most 50; the file is read each time the palette opens, and a missing or
  unreadable file means no recent actions. Tab and pane entries are not stored.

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
  does not shift it. `Enter` renames, `Escape` or a press outside the box cancels.
- The list of bookmarks (`Action::ListBookmarks`) is the command palette over other
  entries: `Timeline::bookmarked_blocks` gives the marked blocks of the active pane,
  `command_palette::bookmark_entries` turns them into `Command::Bookmark` entries, and
  `Pane::show_bookmark` selects the chosen block and scrolls to it.
- The same box names a bookmark (`NameBox::bookmark`, a pane and a block): from
  `Action::NameBookmark` (palette, no default key, the focused block of the selection or
  the last finished one), the context menu (`Command::BlockNameBookmark`, the clicked
  block) or a double click on the drawn name (`Session.bookmark_name_clicks`). Entering
  marks the block; a block evicted meanwhile is ignored.

## Settings tab

- The tab bar is always shown, even for a single tab: its first slot, a sliders icon
  (`TabBarLayout::settings`, `TabBarHit::Settings`), is the settings tab. It is never
  closed, takes no split, and the tab shortcuts (next, previous, tab N) only count the
  terminal tabs. A dragged tab or pane never lands on it.
- `Ctrl+,` (`Action::OpenSettings`, also in the palette and the context menu) and a
  click on the icon show it. Not `Ctrl+Shift+,`: Shift is dropped for a symbol
  (`Shortcut::character`), so it would never match. The action sets
  `Session.settings_requested`, read by `App` after each window and user event
  (`App::open_settings`): `App` holds the configuration the tab is opened with. Shown,
  it lives in `Session.settings` (`settings::SettingsTab`); the workspace keeps its
  active tab, the one shown again when the settings tab is left.
- Shortcuts while shown: `Session::settings_shortcut` reads them before egui.
  `settings_tab::window_shortcut` passes the tab shortcuts, the command palette,
  quitting and the help, none while a shortcut is captured; the tab shortcuts and the
  palette stay with a focused text field (`EguiLayer::text_edit_focused`) when the
  combination types or edits text (`settings_tab::edits_text`). They run through
  `Session::run_from_settings`, whose rule is `settings_tab::settings_effect`: close tab
  only leaves the settings, next and previous show the first and last terminal tab, the
  moves and a missing tab number do nothing. An action chosen in the palette opened over
  the tab goes through `run_from_settings` too; before a launch, mode, pane, snippet,
  bookmark or startup entry (`settings_tab::leaves_settings`), `palette_outcome` leaves
  the tab. `command_palette::Context::settings` offers next and previous tab from one
  terminal tab on and leaves the tab moves out.
- Left by `Escape` alone (unless egui uses it), a click on a terminal tab, a new tab
  (`Session::change_tab`, `Session::new_tab`): `Session::leave_settings` writes a color
  being picked, gives the terminal the theme's colors back and drops the tab, rebuilt
  when shown again. Closing the last terminal tab closes the window as before.
- Drawn in the terminal window's frame: `Session::shown_layout` has no pane while it is
  shown, and `Renderer::render_with` paints the egui frame (`EguiLayer::prepare`, which
  runs `SettingsTab::show` in the content area, then `EguiLayer::paint`) after the
  interface and the banner, before the overlay, in a
  pass of its own, on the GPU surface as on the X11 offscreen target. egui lays it out
  in the content area (`RawInput::screen_rect`); `egui_wgpu::Renderer` draws in the
  renderer's format and picks its shader for an sRGB one. It is drawn on demand: when
  egui says an event needs a repaint, or after the delay egui asks for
  (`repaint_delay`, folded into `about_to_wait`'s deadline).
- One egui layer per window (`renderer::egui_layer::EguiLayer`, `Session.egui`): created
  when the tab is shown, dropped when it is left unless the help panel is open, so no GPU
  resources are held for egui otherwise. The tab keeps its model and view and draws in the `Ui` the layer gives it.
- Events (`Session::egui_window_event`, `egui::egui_route`): the keyboard goes to egui
  when it has it (the settings tab is shown, or one of its widgets has the focus), to the
  window while an overlay is open; presses and the wheel over an area egui draws (the
  content area while the tab is shown) go to egui, the others (tab bar, banner, an
  overlay) to the window; moves, releases, focus, size and modifiers go to both.
  `egui_winit::State` applies the platform output (cursor, clipboard, IME).
- Why not a second window: under Cinnamon X11 a settings window stayed under the quick
  terminal, a dock window: the window manager raises docks when the pointer enters
  them, and forgets `WM_TRANSIENT_FOR` when the quick terminal is unmapped at each hide.
- Layout (`settings/view/mod.rs`): a sidebar with one entry per section, under the
  titles of `i18n::SidebarGroup` (`SidebarGroup::sections` gives the order, the same as
  `SettingsSection::ALL`), and the selected section's fields (label, widget, errors under it); labels
  in the configuration's resolved language (`Msg::Field(SettingsField)`), written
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
  `Action::OpenSearch`, read by `SettingsTab::window_event` with the shortcuts of the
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
  read back is parsed at once so the tab shows the result before the reload. The
  watcher sees the rename and `UserEvent::ConfigChanged` applies it to the terminal
  and refreshes the settings tab (`SettingsTab::apply`), as for a hand edit.
- Keyboard section: its fields, then the shortcuts list under its own title. The fields
  follow `config.toml` (`SettingsModel::locked`) and the list `keybindings.toml`
  (`shortcuts_locked`), so a broken file only disables its own block. The list has one row per action (`Action::ALL`, the palette, tabs 1 to
  9, then any other action the file binds), with its effective shortcuts
  (`Keybindings::shortcuts`: its defaults, then the configured ones; the ones added in
  the tab come last, in the order added). Labels, shortcut slots of equal width and
  the right-aligned "Add" button line up across rows; the row under the pointer, or
  being captured or in conflict, is highlighted. Removing a configured shortcut
  deletes its `[keybindings]` entries (every spelling that parses to it); removing a
  default one writes `"<keys>" = "none"`. "Add" captures the next key press: the winit
  `KeyEvent` is taken by `SettingsTab::window_event` before egui sees it and turned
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
  `SettingsTab::set_snippet_dirs` while the section is shown), then the added folders. The
  tree (`snippets::tree::scan`) is held by `SettingsModel` and read again after each write,
  each reload and when the section opens. The view only draws: folders, files, snippet
  rows, naming rows, deletion confirmations and the form (`Draft`) become `SnippetOp`s in
  `Edits`; `SettingsTab::write` runs them with `snippets::edit` (in order, up to the first
  failure, which is shown like any failed write) and reads the tree again. The deletion of
  a folder asks to confirm; the file watcher is not involved, the section reads the disk
  itself. Each file is a framed row (title, `.toml`, buttons on the right) holding its
  snippet rows; the form shows a short help (`Msg::SnippetHint`) under its fields. The
  `En savoir plus` links of the section set `Edits.guide` (page and English anchor), which
  `HelpRequest.section` carries to the app: it opens `HelpTopic::Section` on the
  `snippet-editor.md` page, the heading being found in the language of the guide.
- Profiles section (`settings/view/profiles.rs`): under the `profiles.default` field, the
  list of profiles beside the fields of the selected one, then the rules. `SettingsModel`
  holds the profiles (paths as written) and the rules read from `config.toml`, faulty ones
  included, so that their indices are those of the file (`Config.profiles.rules` drops
  some). The view only draws and fills `Edits.profile_ops` (`config::edit::profiles::
  ProfileOp`), which `SettingsTab::write` runs in order up to the first failure, then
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
  is not edited. Saving the window is asked to the app (`take_layout_capture`), which holds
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
  open; `SettingsTab::open` gives it a `PreviewSource` holding the `Term` and timeline
  of the active pane, searched with a `Searcher` in `Zone::Output` at each change of the
  query (lock order: `term`, then `timeline`). "Customize" writes the copy and turns the
  built-in trigger off only on save, so that cancelling changes nothing.

## Help panel

- `Ctrl+Shift+F1` (`Action::ToggleHelp`, also in the palette) opens or closes
  `Session.help` (`help::HelpPanel`), on the page seen last (the index the first time).
  Not `F1` alone: a shortcut comes before the program, and htop or Midnight Commander use
  it. It passes through the settings tab (`settings_tab::window_shortcut`) like quitting.
- Place: right of the window, below the banner. `Session::chrome_area` is the window
  below the banner minus the panel (`help::beside_panel`), so the tab bar, wherever it
  is, and the panes move left of it, and `Session::relayout` resizes the PTYs as for a
  window resize. The settings tab follows: its area derives from the same one.
- Width: `help::panel_width`, the points wanted (at least 280) in pixels, at most 60 %
  of the window and never over what leaves 20 columns (plus padding and a side tab
  bar) to the terminal. A 4-point grip on the left edge (egui drag, `ResizeColumn`
  pointer) changes it; the width shown is written to `help.json` (`state::help`) when
  the grip is released and read again at each opening.
- Drawn in the window's egui layer, created when the panel opens if the settings tab
  did not already, dropped when the last of the two closes. The egui frame covers both
  areas (`app::egui::egui_area`); the settings tab and the panel each draw in a child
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
  **Learn more** link. A click sets `Edits::help`; `SettingsTab::write_shown` gives the
  field back and `Session::show_help_topic` opens the panel beside the tab on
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
  sets `PanelRequests::edit_shortcuts`: the session asks for the settings tab and
  `App::open_requested_settings` shows its `KeyboardShortcuts` section
  (`SettingsTab::show_section`).
- Version log (`help::whats_new`): `HelpTopic::WhatsNew(Option<update::Range>)`, a page
  drawn by code like the cheat sheet (the page `whats_new`, in the menu of the pages after
  the cheat sheet, its footer link going to `CHANGELOG.<lang>.md`). `Some(range)` is the
  mode after an update (the versions of `]seen, current]` unfolded, a link to the whole
  history), `None` the whole history (the current version unfolded, the others folded
  to a line with their date and a small badge with the number of changes of each kind).
  `WhatsNewPage` holds the mode and what is unfolded; `show_topic` opens it. In a version
  the groups follow `ChangeType::ALL`; a group is a round badge in the color of its kind
  (`Theme::hues`, each at least 3:1 on the background, checked by a test) holding the
  shapes of `icon_shapes`, a title and its entries. The text of an entry is read once with
  `markdown::Document::parse` and drawn by `View::paragraph`, the same engine as the
  pages (links and code included); its `guide` link and the links of its text go through
  `HelpPanel::follow`, like the links of a page. Breaking changes sit on a banner tinted
  with their hue with a solid left edge; more than five fixes are folded to their count.
  The date is written by `i18n::format_date`.
- Welcome page (`help::welcome`): `docs/<lang>/welcome.md`, a page of the guide like the
  others. When a window first appears (`App::resumed` after creating the session; the
  quick terminal in `App::show_quick` only, so a hidden launch does not count),
  `Session::appear` asks its `WelcomeGate`: once per window, with `help.tips` on and
  `welcome_seen` false in `help.json` (read only then), the panel opens on it
  (`Session::show_welcome`, also `Action::ShowWelcome` from the palette) and
  `welcome_seen` is written, merged with what the other process wrote. The first window
  and the quick terminal share the file, so the page shows once for both.
- Tips (`help::tips`, `app::tips`, `renderer::chrome::tip`): `Session.tips` follows what
  the user does: a split (`Session::split`, which also cancels the tip on splits), a third
  tab (`Session::new_tab`), a command ended after `notifications.command_threshold` (the
  `CommandFinished` notices of `handle_terminal_event`), more than three pages scrolled
  up in a row (the wheel, whose `Pane::mouse_wheel` returns the rows scrolled, and
  `ScrollPageUp`), ten shortcuts without the palette (`key_press`; `open_palette`
  cancels it), and five minutes with a single pane in each tab, from the first
  appearance (`Tips::appear` in `Session::appear`, the deadline in `about_to_wait`).
  `Session::tips_tick` shows the first tip waiting unless an overlay, the settings tab,
  the welcome page or a hidden window is in the way; it reads `tips_seen` from
  `help.json` then (another process may have shown it) and writes it back merged. The
  bubble (`TipLayout`) is laid out at each redraw in `geometry().area`, so it follows the
  help panel, and drawn in the overlay layer (`chrome::scene::tip`) unless an overlay or
  the settings tab is shown; the last one drawn (`Session.tip_drawn`) answers the mouse:
  hover state, a press on × or **Learn more** (`Session::tip_press`), the card taking
  every other press.

## Threads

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
- The `path-lookup` thread of a window (`terminal::path_lookup`) is the only one that
  touches the files shown in a pane, so a stalled network mount cannot freeze the window.
  It gets lookups, hint mode batches and clicks on a channel, handles every click, the
  last lookup and the last batch (neither replaces the other), and answers with
  `UserEvent::PathFound`, `UserEvent::PathsFound` and `UserEvent::OpenFile`.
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
- In a window connected to the multiplexing server, the `mux reader` thread of
  `mux::client` takes the place of the PTY threads: it parses the output of every pane
  of the window with the same `pty::OutputReader`, and `Terminal::write` / `resize`
  send frames on the socket instead of `Msg` (see [Remote panes](#remote-panes)).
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
  changesets, never by hand) is embedded in the binary by `update::changelog`. At startup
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
  text holding hidden characters reaches no pane and `Session.refused_text` holds its
  `hidden::excerpt`, shown by `Shown::Refused` until closed or until another one is
  inserted. The clipboard is not checked.
- Text from outside (clipboard, primary selection, the hint insert) goes through
  `Session::paste_external`. It is held when `clipboard.confirm_paste` is on, the text has
  a line break (`\n` or `\r`) and a target pane is not in bracketed paste mode:
  `Overlay::Guard(GuardRequest)` (`chrome::dialog::guard`, laid out by
  `DialogLayout::guard`) keeps the text and the target panes, frozen at that moment, one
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
  overlay is open and closes with its pane. The toast (`app/toast.rs`, `ToastNotice`)
  tells of each write and refusal. `alacritty_terminal` stays at `Osc52::OnlyCopy`: the
  rule applies in the session, so a reload covers the panes already open.
- Links (a click, or the Open action of the hints) go through `Session::follow_links`
  (`app/hover.rs`), which sorts them with `links::follow`: opened, refused and logged, or
  gathered in the `OpenLinks` variant of the guard dialog, never opened over another
  overlay and closed with its pane. `DialogLayout::guard` folds the escaped addresses
  (`dialog::guard::fold_addresses`) to the width and height of the window.
- Banners stack in the order of `banner::Shown`. `Session.ssh_unsupported` holds the last
  `ssh` host without command blocks (`Shown::Ssh`, after the configuration errors), with
  the reason sent by the bootstrap script; only its "×" closes it.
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
- `Session.restart_banner` (`RestartBanner`) shows that version; `None` withdraws it. Its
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
- An `assistant-models` thread (`settings::assistant::load_models`) asks an API for its list
  of models, on a click, and replies by the same event as the test below.
- An `assistant-test` thread (`settings::assistant::test`) runs the test request of the
  settings. It and the `keychain` threads started there reply with
  `UserEvent::AssistantSettings`, dropped once the settings tab is closed; closing it or
  editing the provider cancels the test.
- The `appearance` thread (`src/theme/appearance.rs`) follows the system light/dark
  appearance: winit 0.30 does not report the theme on X11 or Wayland, so it reads
  `color-scheme` from `org.freedesktop.portal.Settings` (`ReadOne`, else `Read` on older
  portals) with zbus, then listens to `SettingChanged`. 2 is light; 1, 0 (no
  preference), or no portal at all, dark. Each value is sent as
  `UserEvent::Appearance`. `App::watch_appearance` starts it only once a configuration
  sets both `theme.light` and `theme.dark` (at startup or by hot reload); at startup,
  `app::run` waits up to 200 ms for the first value so the first window opens with the
  right theme. `ThemeConfig::active` picks the theme to load; a new appearance goes
  through `App::reload_config`, the hot reload path.

## Window startup

- `App::create_session` sizes the window with `initial_window` (pure): the configured
  `width`/`height` (`default`, and `maximized` which also maximizes it), or the size and
  maximized state of `window.json` (`remember`; nothing remembered falls back to
  `default`). `window.json` is only read in `remember` mode.
- The window is created hidden and shown once the renderer is ready, so it never shows
  empty. `Gpu::new` runs on its own thread (`gpu_alongside`, in sequence on macOS) while
  `spawn_workspace` loads the glyphs, connects to the multiplexing server (or starts it;
  an ordinary launch connects before the window, see
  [Detached windows](#detached-windows)) and spawns the shells there (see
  [Remote panes](#remote-panes)). winit asks for the maximized
  state with a client message that X11 window managers ignore before mapping, so
  `x11_window::preset_states` writes `_NET_WM_STATE` on the hidden window instead.
  The window manager still sends the maximized size just after mapping: `MaximizeHold`
  (`app/redraw.rs`) holds the first frame while the window keeps its creation size, for
  150 ms at most.
- On X11 the first working GPU backend is kept even when its surface is opaque
  (`first_transparent` with `opaque_enough`): `x11_presenter` covers transparency, and
  probing OpenGL as well costs tens of milliseconds.
- `Session.restore_size` is the last inner size seen while the window was not maximized,
  in logical pixels: winit 0.30 has no getter for the restore size, and the inner size
  of a maximized window is the screen. `ApplicationHandler::exiting` saves it with
  `window.is_maximized()` to `window.json` whatever the mode, so every exit path (window
  closed, last shell exited) is covered. The position is not saved.
- `window.startup` (read at launch) decides what the window opens. `opening` (pure,
  `app/layouts.rs`) picks a layout (`--layout`, else `layouts.default` with `layout`) or
  the picker, applied at the end of `create_session`: `Session::open_layout` replaces the
  unused single pane, `open_startup_picker` is a `CommandPalette` of `startup_entries`
  (`session::has_last`, `layouts::list`). The quick terminal, `-e`, `--no-restore` and a
  window reopened or taken back ask nothing. Its "last session" entry runs
  `session::reopen_last`, which works like `session::start` for a process already in the
  folder. Nothing is saved while the picker is open: closing it leaves the last session.
  `window.restore_session`, the old switch, is rewritten as `window.startup` at load
  (`migrate_restore_session`).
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

## Command blocks

- Each block is a terminal of its own. The session's `Term` is the live grid: it holds
  the current block (`timeline::Current`). On a `start` signal the live grid is
  detached (`timeline::detach`) into the current block's frozen header (prompt and
  typed command); on `end` it is detached into its output and the block joins the
  finished ones (`timeline::Block`, oldest first), with its command line and status.
  Each detach hands the session a fresh grid, so a command can never redraw an older
  block. A frozen grid lives in a `Term<VoidListener>` sized to its content rows, so
  selection, `bounds_to_string` and reflow work on it unchanged.
- The triggers that act once (`notify`, `bookmark`) are searched by `Timeline::scan_triggers` at the
  end of each `OutputReader::parse` (screen of the live grid down to the cursor, while a
  command runs, never on the alternate screen) and over the whole output on the `end`
  signal, before it is detached. `Current::fired` holds the triggers already used up by
  the command; a match queues `PaneNotice::Trigger` and/or bookmarks the current block
  (`bookmarks::name_bookmark`, unless already named). During a replay, matches only fill
  `fired`: the bookmarks come back from the layout.
- A finished block keeps how long its command ran (`Block::duration`). The shell sends
  `duration;<ms>` just before `end` (zsh and Bash 5 from `EPOCHREALTIME`, fish from
  `CMD_DURATION`); an invalid value is ignored. Without it, the time between `start` and
  `end` counts, except for a command whose `start` was replayed
  (`Timeline::set_replaying`, set by `mux::client` while it parses the journal): a replay
  runs in an instant, so the duration is then unknown. The `ssh` command ended by `enter`
  and the blocks that ran nothing have none. `CommandFinished` uses the same value.
- Signals received on the alternate screen wait until it is left. A screen clear on
  the main screen pins the current block at the top of the view (`pin_top`). Without
  signals (no hook, `ssh`), nothing is detached: the session is one block, drawn as one
  neutral card. Frozen blocks are reflowed for new columns only when the view shows
  them (`Timeline::reflow`, from `view::prepare`).
- A block can carry a bookmark (`Block::bookmark`, `Current::bookmark`, passed on by
  `Timeline::finish`): a finished block with a command line, or the running command.
  `Timeline::evict` drops whole blocks under two independent caps, both equal to the
  scrollback: the oldest unmarked blocks while the unmarked rows (current header
  included) exceed it, then the oldest marked ones while the marked rows exceed it,
  the newest always kept. Marking or unmarking evicts nothing. `Block::closed` is the
  offset where a block ends; `take_trim` gives the greatest one among the evicted
  blocks, after which the output is continuous. Blocks can thus go from the middle of
  the timeline, even below the view: `view::follow` then takes the block at the top of
  the view as its reference, instead of the block that was current.
- Remote sessions (`timeline/ssh.rs`): five more signals carry a session over `ssh`.
  `enter;<id>;<user@host>;<home>` ends the running block as a success,
  without a `CommandFinished` notice, pushes a level (`Timeline::levels`, read by
  `Timeline::remote`) and opens a block at the prompt. `leave;<id>;<status>` ends the
  current block (with the status of `ssh` when a command runs, as empty at the prompt)
  and pops the level of `id`, with the levels nested inside it; an `id` with no level is
  ignored. `cwd;<path>` (at most 4096 bytes) sets the directory of the innermost level
  and of the current block: `Block::directory` at the prompt, `Block::end_directory`
  while the command runs. Each block records
  the host of the level it was opened in (`Block::host`).
  `ssh-mode;<id>;<user@host>;<connection token>` and
  `unsupported;<user@host>;<reason>` (reason cut at 64 characters, without control or
  invisible characters) are queued as `SshEvent`s for the UI thread, which
  answers the former (see below) and shows a banner for the latter. A mode request carries
  `from`, the host of the connection which signed it (none from the local shell), that the
  dialog names under its title; announced hosts lose their control and invisible
  characters, and the dialog cuts the middle of a long one. A journal replay
  rebuilds the levels and drops the events. Text fields are base64, numbers decimal.
  An `ssh-mode` also marks the current block (`Block::remote_output`), where no path is
  detected: `ssh` started through an alias is not recognized from the command line, and a
  host may never send `enter`. A replayed announce marks its block again; a refused one
  does not, except for want of room in the registry.
  `path_lookup::blocks_link` applies the same notion of remote output to `file:` links:
  `Pane::link_at` drops them there, and `open_link` checks it again for the hint mode.
- Signal origins: a host never gets the session token. The wrapper draws a token of 32
  hex characters for each connection, announces it in `ssh-mode`, signed with the token
  of its own shell, and gives only that one to the host; `leave` keeps the token of the
  shell. `Scanner` reports each signal with its `Origin`: `Local` for the session token,
  `Connection(token)` for any other token of that form (none without a session token),
  and drops an `ssh-mode` announcing the session token. The registry is
  `Timeline::links`, not the scanner, which tmux panes recreate: id, token, parent,
  host and whether it ended. `Timeline::permits` applies this table before any signal; a
  token unknown or ended does nothing.

  | Signal | Session token | Token of the connection `c` |
  |---|---|---|
  | `start`, `duration`, `end`, `cancel`, `prompt`, `stashed`, `cwd` | always | current level is `c` or opened from it |
  | `ssh-mode` | always | same, recorded as a child of `c` |
  | `enter <id>` | always (shells opened before connection tokens) | `id` is `c`, not entered yet |
  | `leave <id>` | always | `id` was opened from `c` |
  | `unsupported` | always | always, with the host of `c` |
  | `env` | outside remote levels | never |

  `ssh-mode` is ignored when its id or token is already recorded, `leave` ends the
  connection and those opened from it, and a level takes the host of its connection,
  not the one `enter` carries. A pane records at most 64 connections (`MAX_LINKS`), of
  hosts cut at 512 characters: a new one then replaces the oldest ended one from which no
  other was opened, and is ignored when there is none.
- Connections across a reattach: the window layout keeps them (`PaneLayout::links`, with
  their tokens, `Timeline::saved_links`), since the journal replayed may start after
  their `ssh-mode` and `enter`. `PaneOutput::begin_replay` gives them back
  (`Timeline::restore_links`), all open. During that replay only, a signal of a
  connection which entered but has no level first rebuilds it and the levels around it
  (`Timeline::rebuild_for`, with the saved host and home; the directory comes with the
  next `cwd`), as does the local `leave` of one. At its end (`set_replaying`), the ended
  ones are closed again with their levels, and the levels of the last open one are
  rebuilt even if the replay holds no signal of it. `Link` hides its token from `Debug`.
- A remote block's card names its `user@host` (`Card::host`, `scene::host_labels`):
  small dim text at the right of its first row, cut at a quarter of the card and left out
  when the command reaches it. While a level is open and no program set a title, the pane
  is titled `user@host:<directory>` (`TitleSource::remote_title`); new panes still start
  in the local directory (`current_dir`).
- `ssh-mode` is answered in `app/ssh.rs` by writing on the PTY of the pane the mode of
  `[ssh]` for the host (`SshConfig::mode_for`). With `ask`, the request also joins a
  per-window line and `Overlay::SshMode` shows the first one once no other overlay is
  open: "Disable", "Leave no trace", "Keep cached" (`Enter`). The choice is written in
  `[ssh.hosts]` and sent; `Escape` sends `off` and writes nothing. A request leaves the
  line only when answered, so a dialog another overlay replaced comes back; the
  requests of closed panes are dropped, and those a choice settles are answered at once.
- Each hook script defines an `ssh` function, unless the user has one, which runs
  `shell-integration/ssh/graphene-ssh` (POSIX sh) with the token of the shell and the folder
  of the scripts (`GRAPHENE_INTEGRATION_DIR`, kept like the token); `command ssh`
  bypasses it. The hooks also send `cwd` before each `prompt` and
  before each `start`, so that a block keeps the directory its command ran in, and again
  before `end` when the command left the directory of the prompt (remembered in the
  prompt hook: under bash, `PS0` runs in a subshell). Before `start` they also send
  `env;<NAME>=<raw value>` for `PATH`, `VISUAL` and `EDITOR`, empty when unset and not
  sent with a control character. `Timeline::shell_env` keeps the last values of the local
  shell (those received inside a remote level are ignored). Both signals are part of the
  pane's output, so a journal replay restores them.
- `graphene-ssh` hands anything but an interactive shell to `ssh` untouched: no terminal,
  options such as `-N`, `-T` or `-W`, a remote command, or a `remotecommand` /
  `requesttty no` in `ssh -G`. Otherwise it resolves `user@hostname` with `ssh -G`, sends
  `ssh-mode` and reads `ESC ] 6973 ; <id> ; <mode> ST` on the terminal, with `mode` among
  `cache`, `ephemeral`, `off` and `ask` (a dialog is open, the real answer follows). It
  waits 3 seconds for the first answer, without limit after `ask`; no answer or `off`
  runs plain `ssh`, as does a connection token which cannot be drawn.
  It then runs `ssh -t` with the remote command and sends `leave` with the status of
  `ssh`.
- The remote command is one line, `exec sh -c '...'`, without `'`, `\` nor `!` so that
  sh, bash, zsh, fish and tcsh login shells read it alike. It carries the parameters,
  `ssh/bootstrap.sh` in base64 and the package: one `<path> <base64>` entry per embedded
  script, plus `version`, the FNV-1a fingerprint of the scripts written by `install`.
  Without `base64` on the host it signals `unsupported` and starts the plain shell.
- `bootstrap.sh` signals `unsupported` and starts the plain login shell when that shell
  is not zsh, bash or fish, or when the files cannot be written. It writes the package
  under `${XDG_CACHE_HOME:-~/.cache}/graphene/shell-integration/<fingerprint>` (`cache`:
  written once, atomically; folders unused for 30 days are removed) or in a temporary
  folder removed when the shell exits or the connection drops (`ephemeral`), injects the
  integration like a local login shell, sends `enter` and starts the shell. A `ssh` run
  there goes through the same chain.
- The integration scripts (`shell-integration/`, embedded in the binary) are written at
  startup to the `shell-integration/` folder of `config::runtime_dir` (see
  [Multiplexing server](#multiplexing-server)) and injected through each shell's
  startup mechanism, without touching the user's dotfiles: `ZDOTDIR` for zsh (its
  `.zshenv` restores `ZDOTDIR` and sources the user's), `--posix` + `ENV` for bash
  (`--rcfile` on macOS; the script turns POSIX mode off and sources the usual startup
  files), `XDG_DATA_DIRS` for fish (a `vendor_conf.d` script; fish's own OSC 133 marks
  are ignored). On macOS the shell starts as a login shell. Shells started by hand
  inside Graphene are left as they are (`shell_integration::prepare`).
- The session token (32 random hex characters, made by `Terminal::spawn`) is the one
  the scanner expects in the signals. `shell_integration::prepare` passes it to the
  shell in `GRAPHENE_BLOCK_TOKEN`; each script moves it into a non-exported shell
  variable and unsets the environment variable, so commands run from the shell never
  see it. The hooks (zsh `preexec` / `precmd`, bash `PS0` / first `PROMPT_COMMAND`
  entry, fish `fish_preexec` / `fish_postexec`) send `start` with the base64 command
  line and `end` with the status, then `prompt` before each prompt (fish
  `fish_prompt`), for the rich input editor; they never read, wrap or rebuild the
  prompt.
- `view::rows(timeline, live, lines)` lists the view rows: the source each one takes
  its cells from (`RowSource::{Header, Output, Live, Summary, Structured}`), the line in that
  source, its block, its offset from the view top in half-lines (`top`) and whether a
  gap is above it (`gap_before`). A block never shows more than `view::cap` rows: its
  header, then the last output rows that fit, shifted by its own scroll. The scroll
  positions are Graphene's: `Timeline::scroll` (half-lines from the bottom) and one per
  block; the live grid stays at `display_offset` 0. `view::follow` keeps the view still
  while output arrives when scrolled up (its `Anchor` lives in the session).
  `view::prepare` (reflow, follow, rows) is what `Frame::capture` and the mouse
  (`GridLayout::hit` / `point_at`, then `view::point`) go through. On the alternate
  screen the view is the live screen, with no card.
- An open structured view (`Block::structured.view`, or `Current::structured`) replaces the output as the body of
  its block (`RowSource::Structured`), so the cap, the scrolls, the selection and the
  search treat it like an output. `Timeline::reflow` draws it again when the pane width,
  the data or the language of its filter label changes. Its switch is a label
  (`frame::Badge`) on the last header row of a detected block, drawn and clicked at the
  place `frame::badge_column` gives.
- A click on a zone of a view (`StructuredView::rows`) folds a node, sorts a column or
  gives its filter the keyboard (`Pane::structured_focused`); keys then edit
  `ViewState::filter` instead of reaching the shell, as for the search bar.
  `Timeline::change_view` draws the view again and keeps its rows in place.
- A right click on a view adds copy entries for the zone under the pointer
  (`timeline::structured::copy`: `ViewMenu`, `Extract`). The chosen entry makes a
  self-contained `copy::Job`; over `WARN_SIZE` of output, the `structured` thread makes it
  and answers with `UserEvent::StructuredCopy(text)` for the clipboard.
- Folding shows a block's header and one summary row (`RowSource::Summary`, "N lines
  hidden") instead of its output. `Ctrl+Shift+Z` toggles the fold of the target block;
  `Ctrl+Shift+Alt+Z` folds every finished block when any is unfolded, otherwise unfolds
  them all. A click on the chevron (`Hit::Chevron`: the right card padding of the
  card's first row) toggles the fold, a click on the summary label unfolds. Nothing is folded automatically.
- The wheel (unless an application captures it) scrolls the output of the block under
  the pointer when it shows only part of it (`view::can_scroll`), revealing the whole
  block (`view::reveal`) so its header is never cut by the view top; past either end of
  its output, scrolling moves the timeline instead;
  elsewhere (short block, gap, margin, chevron, blank space below the cards) it scrolls
  the timeline (`mouse::wheel_target`). `Shift+PageUp/PageDown` scroll the selected
  block by a page when it can scroll, otherwise the timeline (`view::page_target`);
  `Shift+Home/End` go to the timeline's top / bottom. A key press or a paste brings the
  timeline and the current block back to the bottom.
- `view::reveal_line` brings one line of a grid into the view, for the history search:
  it unfolds the block when the line is in its hidden output, scrolls the block's output
  (or the current block's live grid) the least so the line is among the rows shown,
  reveals the block, then scrolls the timeline to the line if it is still out of view.
- A block that shows only part of its output has a scroll indicator: a thin bar in the
  dim color in the card's right padding, beside its output rows (`frame::ScrollBar`).
- The window holds, from the left: the padding, a margin of half a cell, half a cell of
  card padding, the grid, the right card padding (the bookmark icon then the chevron,
  each 0.6 of a cell height wide, with card paddings around them), then the padding,
  always reserved. The view rows of one block form a card
  (`frame::Card`, by `frame::marks` from the timeline): a rounded background (the
  background blended 6 % toward the foreground, 14 % when selected) behind the grid and
  its card padding, a status stripe in the margin (green, red, yellow, or
  `DimForeground` for `Success`, `Failure`, `Running`, `Unknown`; none for the neutral
  card of the current block at its prompt), and, on a finished block with output whose
  first row is shown, a fold chevron centered in the right card padding of its first
  row: a stroke in the status color bent into a slight V, pointing down unfolded and up
  folded. When the fold of a shown block changes, its chevron straightens into a line
  then bends the other way over 220 ms (`fold_animation::FoldAnimations`, kept per pane
  and applied to each frame's cards; `Session::fold_animate` requests redraws while one
  runs). A card whose
  block starts above the view (or is cut by its cap) keeps its top corners above the
  view. Left of the chevron, a card whose first row is shown has a bookmark icon
  (`Card::bookmark`, `Shape::Bookmark`): filled on a marked block, outlined on the card
  under the pointer when its block can be marked (`Session::hovered_card`, part of
  `FrameKey`, `frame::offer_bookmark`). A click on it (`Hit::Bookmark`) is always
  Graphene's. The context menu also opens on the running command, with the bookmark
  entry alone. A bookmark name is drawn in the grid font at the right of that first row
  (`BookmarkMark::Set`, `frame::name_label`): over the free cells and at least a third of
  the columns, cut with an ellipsis. The cells under it are emptied before drawing, so
  only the card shows behind, and a host label goes left of it. Half a line separates two cards. The summary row of a folded block shows a dim
  label (`i18n::Msg::LinesHidden`). `GridLayout::hit` tells a margin pixel, a chevron,
  a gap between cards and a grid cell apart; a margin click selects the block (the
  margin below the cards counts as the last row's), a gap click does nothing.
- Text selection spans blocks (`timeline_selection::TimelineSelection`, kept as
  `Session::selection`): two ends, each a view source, a point and a side. It is split
  into one alacritty `Selection` per grid it covers, top to bottom
  (`view::sources`: each block's header, its output when not empty, the live grid
  last), the grids in between whole, and each part is set on its grid's `Term`
  (`timeline_selection::apply`), which the frame highlights. An end on a summary row
  takes the whole hidden output; live ends count lines from the top of the live
  history so they stay on their text while output scrolls. The copied text joins the
  parts with a line break, then `clean_copied_text`. The `SelectionSnapshot` applies to
  the live grid only; a selection reaching the live grid is dropped when that grid is
  detached into a block.
- Block export (`timeline/export`, pure): `Document::capture` copies the `Success`,
  `Failure` and `Unknown` blocks, so output that goes on or an evicted block does not
  change an export in progress. The command is the one the shell sent, never the header
  row (it holds the prompt); rows cut by the width (`WRAPLINE`) are joined. Markdown and
  ANSI keep the colors the program set, HTML resolves them with `Palette::cell_colors`.
  Status and duration labels are `Msg` texts.
- Export window (`app/export`): an overlay drawn in the window's egui layer over the whole
  window. It takes the keyboard, the presses and the wheel before the terminal and the help
  panel (key releases still reach the window), `Escape` closes it. It works on copies taken
  when it opens (`Document`, colors, and the picture's `Frame` unless the lines alone
  cannot fit a picture), so what the terminal does next does not change it. Only the
  visible preview lines are laid out. A copy that succeeds closes it and writes
  `export.json`.
  Save opens `rfd`'s `AsyncFileDialog::save_file` from the main thread (a macOS
  requirement) with the window as parent; a `save-dialog` thread waits for it and sends
  `UserEvent::ExportPath`, which carries the id of the export window so a closed or
  reopened one ignores it. The file is written with `write_atomic`. A quick terminal does
  not hide on focus loss while the dialog is open.
- Block picture (`renderer/export`): `Frame::export` lays each block of the `Document` out
  as the command, the output rows of the block (reflowed to the pane's width), the status
  and a card, without cursor, selection, fold, scroll or host label, with the images of
  the output. It is captured with the `Document`. `Renderer::export_png` draws it on the
  window's device with layers of its own in `Rgba8UnormSrgb` (the window's follow its
  surface format) and fonts copied from the window's (`Glyphs::detached`), reads it back
  through `OffscreenTarget` and encodes it. A side over
  `max_texture_dimension_2d` is refused (`ExportError::TooLarge`) before any allocation.
- Block actions (`block_actions`): the selectable blocks are the finished ones, then
  the current one (`Timeline::contains`). The session keeps a `BlockSelection`
  (`block_selection`, pure): a set of ids, in terminal order since ids increase with
  time, the anchor of a range and the last block targeted. A margin click selects one
  block, `Shift` + click the range from the anchor, `Ctrl` + click adds or removes one.
  The targets (`block_actions::targets`) are the selected blocks still there, otherwise
  the last finished block. `Ctrl+Shift+PageUp/PageDown` selects, alone, the neighbour of
  the last block targeted (the current block coming after the last finished one; without
  a selection, `PageUp` gives the last finished block and `PageDown` the current one;
  scrolled into view by `view::reveal`), and `Shift+PageUp/PageDown` scrolls that block.
  Selected cards are `selected` (`card_selected` color), and the whole texts of the
  selection (`block_actions::blocks_text`: command line, then output, of each block) go
  to the primary selection and to `Ctrl+Shift+C`. `Ctrl+Shift+Alt+C` / `O` copy the
  commands (the signal's command line, or the last header row) / the outputs, one after
  the other; an empty part is skipped, and nothing to copy leaves the clipboard
  untouched. Folding folds every target when one is unfolded, otherwise unfolds them.
  A right click on a selected block applies the menu to the selection
  (`context_menu::BlockTarget`), elsewhere to the clicked block alone. The current block
  has a command once it runs (from `Current`), none at the prompt, and never an output
  (frozen only at `end`).
- Copy with images (`Pane::copy_content`, `platform/clipboard/`): copied text never holds the
  image placeholders (`clean_copied_text` strips `U+10EEEE` and its diacritics). When
  the text selection covers exactly one image placement
  (`timeline_selection::images`, over every grid), `Ctrl+Shift+C` offers the shown part
  (placement source rectangle) of the image's current frame as `image/png`, with the
  text when there is any; no image or several images copy the text only through
  `arboard`. On Wayland (`WAYLAND_DISPLAY` set) `wl-clipboard-rs` serves both MIME
  types from its own thread; without data control, or on X11, a new `x11rb` connection
  owns `CLIPBOARD` and a `clipboard-owner` thread answers `TARGETS`, `UTF8_STRING`,
  `text/plain;charset=utf-8` and `image/png` (data over 256 KiB, or the server's
  maximum request size, sent with `INCR`) until another client takes the selection. If
  both fail, the text is copied through `arboard`. The primary selection stays text
  only.

## Rendering pipeline

1. `Frame::capture` reads the rows given by `view::rows` from their source grid (frozen
   rows from their block's `Term`, live rows from the session's; colors overrides and
   cursor from the live `renderable_content()`, the selection of each grid) and
   produces one `FrameCell`
   per visible cell, plus one `RowDecoration` (hidden rows summary) per row and the
   block cards (`Frame::cards`, by `frame::marks`): character, final fg/bg (after DIM, INVERSE, HIDDEN, OSC overrides),
   bold/italic/underline/strikeout, wide-char spacer flag.
   The block cursor is baked into the cell colors; other shapes (beam, underline,
   hollow when unfocused) are returned separately. A placeholder cell (`U+10EEEE`, see
   "Images") becomes an image cell (`FrameCell::image`: image, placement, row, column)
   with no text and no background; `Frame::attach_images` then looks up each shown
   placement in the pane's `ImageStore` (`Frame::images`: box in cells, source rect,
   current frame pixels).
2. `scene::build` converts the frame into:
    - `under` rects: the card backgrounds (radius a quarter of a cell height) and
      status stripes (a sixth of a cell wide, at least 2 px, round ends), then the cell
      backgrounds, consecutive same-color cells merged, default background skipped (it
      is the clear color, so the card shows through); rows are placed at
      `GridLayout::row_top` of their view offset (`Frame::row_tops`, in half-lines);
    - image quads: one per run of image cells showing consecutive columns of one row of
      one placement; the image is scaled to fit its placement's box of cells, aspect
      ratio kept, centered, and each quad shows the part falling in its cells;
    - `over` rects: underline, strikeout, the fold chevrons (a bent stroke, SDF shape
      of the rect pipeline) and bookmark icons, non-block cursor;
    - glyph instances: one per drawn cell (spaces and wide-char spacers skipped),
      anchored at the cell origin, plus the fold summaries (one character per cell);
    - overlay rects and glyph instances at pixel positions (banner).
3. A pane in hint mode is not captured: its frame is the one taken on entry
   (`HintMode::base`) with `Frame::with_hints` over it, keyed by the mode's revision (the rest dimmed, the labels as `Frame::badges` drawn by the scene over the cells; the help strip is `chrome::scene::hint_bar`), so
   the screen stays still while the PTY goes on being read.
4. `Session::redraw` captures one frame per pane shown by the active tab, through its
   `FrameCache`: a pane's frame is captured again only when its `FrameKey` changed (the
   pane's `Workspace::revision`, raised by every `pane_mut`/`panes_mut`, by `touch` for
   changes behind a lock or a cell, and for a pane with a pending redraw; the view rows,
   palette, focus, cursor blink phase, dimming, language, banner and hovered link), and
   always while one of its fold chevrons animates. When the tab
   shows several panes, the inactive ones go through `Frame::dimmed(INACTIVE_PANE_DIM)`
   (every color mixed 30 % toward the background). `chrome::scene::build` gives the
   interface layer (`UiLayer`: rects, then text items): the title bar of every pane
   (`chrome::pane_bar::PaneBarLayout`, one interface text line high like a horizontal
   tab, titled by `Workspace::pane_title`; filled with `ui.palette_match` for the active
   pane, with `INACTIVE_PANE_BAR` of it mixed into `ui.tab_bar_background` otherwise; a pane
   of the broadcast set uses `ui.pane_broadcast` instead of `ui.palette_match` and its text starts with `»<count>`),
   then the dividers (`ui.pane_border`) and a 2 px border inside the active pane (`ui.palette_match`, the accent color) when
   the tab shows several panes, and the tab bar (`chrome::tab_bar::TabBarLayout`), always
   shown with the settings tab first, on the edge of `tabs.position` (`TabBarPosition`): side by
   side along the top or bottom edge, stacked in a bar `TAB_MAX_WIDTH` wide (at most a
   third of the window) on the left or right. The panes area is the window minus the
   bar (`TabBarPosition::content_area`); each grid is centred in its pane under its
   title bar (`pane_bar::split`), and `Geometry::title_bar` adds the bar to the minimum
   pane height. A press goes to the first of: overlay, banner, tab bar, divider, pane
   bar, pane content; a press on a pane bar (`pane_bar::hit_at`, routed by
   `pane_bar::press_action`) is never reported to the application: `×` closes the pane,
   a right click opens the pane menu, a click on the title focuses the pane and a double
   click (a `ClickTracker<PaneId>`) toggles the zoom. A left press on the title also arms
   a `Drag::Pane` gesture, started once the pointer moves `pane_bar::PANE_DRAG_THRESHOLD`
   (4 logical pixels) away: the tab is unzoomed (`was_zoomed` remembered), the panes are
   laid out again,
   the pointer is `Grabbing`. Each move looks the target up with
   `workspace::drop::target` (a move `Workspace::can_move_pane` refuses is no target, nor
   the pane's own tab), and `chrome::scene::drop_highlight` draws its
   `workspace::drop::highlight` as one `ui.palette_match` rect at `DROP_HIGHLIGHT`
   opacity, after the tab bar and before the overlay. Staying over another tab for
   `drop::TAB_HOVER_DELAY` shows it (`Session::pane_drag_tick`, a deadline of
   `about_to_wait`), the drag going on. The release runs `move_pane`, `swap_panes`,
   `move_pane_to_tab` or `move_pane_to_new_tab`; without target, a refused move,
   `Escape`, the window losing the focus or any pane closing cancels it: the pane gets
   the focus back in its tab, zoomed again when it was. While started, the drag takes
   every key (only `Escape` acts) and ignores the other buttons. The open dialog
   (`chrome::dialog::DialogLayout`, centered) or command palette
   (`chrome::command_palette::PaletteLayout`, at most 600 px wide, its top at 15 % of
   the window height) goes to the overlay rects and texts of the layer. The link
   tooltip (`chrome::tooltip::TooltipLayout`, added by `chrome::scene::tooltip`) comes
   last in the overlay.
5. `Renderer::render` builds the scene of each pane with its own `GridLayout`, resolves
   the glyph instances through the glyph cache (one group per pane, then the interface
   text, the banner, the overlay text), uploads the newly rasterized glyphs, then draws
   in one pass: clear; for each pane, clipped to its rect by a scissor, `under` rects,
   images, glyphs, `over` rects; then over the whole window the interface rects, the interface
   text, the banner rects and glyphs, and the overlay rects and text, so the dialog
   or the palette covers everything, and the link tooltip covers them in turn. Colors are linearized when the surface
   format is sRGB.
6. With `effects.cursor`, the cursor effect is drawn after the panes and before the
   interface, in the same pass, with a viewport and scissor of the active pane and
   premultiplied alpha blending. `app::effects::Effects` gives it its uniform at each
   redraw from `EffectClock` (cursor cell of the captured frame, previous cell, ages of
   the last movement and key), and nothing when no animation runs, the window has no
   focus or `reduced_motion` is set. While one runs, `Session::effects_tick` (a deadline
   of `about_to_wait`) asks for a frame every monitor refresh period, then one last to
   clear it; at rest there is no deadline. The effect is not part of the `FrameKey`: the
   pane frames are not captured again. Every effect is a fragment function appended to
   `effects/effect.wgsl` (`fn effect(uv: vec2<f32>) -> vec4<f32>`).
   `glide` and `fade` draw the cursor themselves: their uniform is given at every redraw
   (still without a deadline at rest) and `scene::build` is told to leave the cursor
   rect of that pane out (`CursorPaint::Effect`). `fade` also keeps a block cursor baked
   in the frame while the blink hides it, and the scene shows it at the blink opacity.
   The `block` of the uniform, for user shaders, is the card of
   the captured frame holding the cursor line (`scene::card_rect`), the pane without one.
7. With a window effect (`effects.window`, or else the effect of the shown theme,
   `easter_eggs::window_effect`), `Layers::draw` goes through two textures of the size of
   the window, which exist only then. Pass A draws the scene into the first one up to the
   point of `effects.window_scope`: after the panes and the cursor effect (`terminal`),
   after the banner (`interface`) or after the overlay (`window`). Pass E copies it into
   the second one, then runs the effect over its zones (each pane for `terminal`, else the
   window), replacing the pixels, alpha included. The rest of the frame is drawn over the
   second texture, and pass F copies it to the surface or the X11 target (which may lack
   `COPY_DST`, hence a pass). Without a window effect, the frame is drawn straight into
   the target. The window prefix adds the scene and `sample_scene` to `effect.wgsl`. Only
   a user window shader is told the clock and the cursor (`Effects::window_frame`) and
   may be animated; `crt` and the theme effect are still and never wake the window up.

The interface text (`renderer/ui_text.rs`) uses its own font: sans-serif, at a size
per `UiFont` (`Chrome`: `UI_FONT_SIZE`, 13 px, for the tab bar and the dialog;
`Palette`: `PALETTE_FONT_SIZE`, 16 px, for the command palette) times the window scale
factor, independent of the terminal font and its zoom. Each line is shaped once per
font, text and maximum width (truncated with `…`), and its characters go through the
same glyph cache and atlas as the grid, under keys marked with their `UiFont`.

### Banner

`Frame.banners` holds one `FrameBanner` per banner shown: its `BannerLayout` (from
`renderer/banner.rs`, stacked by `BannerLayout::stack`, each shifted down by the height of
the ones above) and its colors, picked by its `BannerTone`: `ui.banner_background` and
`ui.banner_text` for `Error`, `ui.palette_background` and `ui.palette_text` for `Info`
(every theme defines them, so no new theme key). They cover the top of the
window, over the grid (the grid does not move), in the frame of the active pane: their
rects go to the scene's overlay rects and their text to its overlay glyphs (one
character per cell width), drawn after every pane and the interface, unclipped, under
the dialog. A layout gives the pixel rect of each action, and `Session::banner_press`
hit-tests every banner before starting a selection. The panes, the tab bar and the help
panel start under all of them (`BannerLayout::stack_height`). A message too
long for the window is cut with `…`, so that the actions stay in it.

The configuration banner shows the first error of `config.toml`, the theme and the profile
files, with the count of the others when there are several (`Msg::MoreConfigErrors`, a
plural), in the interface language; every error is also logged, in English. It is of tone
`Error`, and any click hides it, unless every error is an unknown key listed by the
settings (not one of a layout file): it is then of tone `Info`, says that the key is
ignored (`Msg::ConfigKeyIgnored`) and only its actions take a click (`ConfigAction`, run
from `Banner::config_press`): **View** asks for the settings tab and hides it, "×" hides
it.

`Shown::all` returns the banners to stack, top to bottom: configuration errors, the one of a snippet or a hint
refused for its hidden characters (`Shown::Refused`), the one of an `ssh` host without
command blocks (`Shown::Ssh`), the one of a tmux too old (`Shown::Tmux`), then the one of a window whose
programs run in it rather than in the multiplexing server (`Shown::Local`, closed by
its "×"), then the one of a newer version installed (`Shown::Restart`), then the update
banner, which leaves out a release already installed (at most seven, one per kind; closing
one leaves the others). When `config::runtime_dir_refusal` tells that the
runtime folder is refused (`Session.runtime_refusal`), the `Shown::Local` one names the folder
and the reason (`Msg::LocalProgramsRefused`), the path last since the end is what a
narrow window cuts.

### Images

An image is anchored in the grid by placeholder cells, as kitty's Unicode placeholders:
`graphics::place` writes `U+10EEEE` at the cursor for each cell of the placement, the
image id in the foreground color (low 24 bits; its high byte in a third diacritic), the
placement id in the underline color, and the cell's row and column in the image as
combining diacritics (kitty's table, `renderer/graphics/diacritics.rs`). Rows go down from the
cursor line, scrolling at the bottom like text, and are clipped at the right edge. `Term`
then scrolls, erases, keeps in history and clears these cells like any other, and
`graphics::erase` blanks the cells of a deleted image or placement (screen and history).
A cell without a column diacritic continues its left neighbour (column + 1).

Kitty graphics (`renderer/graphics/kitty/`): a command is parsed from its control keys; a
chunked transfer (`m=1`) collects the base64 data of every chunk until `m=0` and runs the
first chunk's command (a later `q` applies to the reply). The data is base64 (padding
optional), or names a file (`t=f`, not under `/proc`, `/sys`, `/dev`), a temporary file
(`t=t`, only under the temp directory with `tty-graphics-protocol` in its path, deleted
after reading) or a POSIX shared memory object (`t=s`, unlinked after reading), with `S`
and `O` selecting a range. It is inflated when `o=z`, then decoded as PNG (`f=100`) or
raw RGB / RGBA (`f=24` / `f=32` with `s`, `v`). Every decoded or read size is capped at
the 256 MiB store budget.

The path of a file is resolved (symbolic links followed) and checked, then
`kitty::media::open_resolved` opens it one directory at a time with `openat` and
`O_NOFOLLOW`, and only a regular file. A temporary file is deleted with `unlinkat` from
the directory it was opened in. Whatever makes a file or shared memory object unusable,
its content included, is logged (`debug`) and replied as
`EBADF:Failed to read image file`
([why](decisions.md#kitty-graphics-one-error-for-every-unusable-source)).

- `a=t` stores the image; `a=T` also places it; `a=q` decodes without storing. A client
  id `i` replaces the image of that id and erases its direct placements; an image
  number `I` gets a terminal id from the top of the 32-bit range, and `a=p` / `d=n` with
  `I` address the newest image of that number.
- `a=p` places an image. A direct placement writes its cells at the cursor through
  `graphics::place` (cursor after the image, kept with `C=1`); without `p` it gets its own
  placement id counting down from `0xFFFFFF`, so several unnamed placements of one image
  coexist, and a reused `p` erases the old cells. A virtual placement (`U=1`) is only
  recorded. Its box is `c` x `r`, the missing one keeping the aspect ratio, or the cells
  the source rectangle (`x`, `y`, `w`, `h`) covers.
- `a=d` removes placements (lowercase) or also frees the images left without placement
  (uppercase): all on screen (`a`), by id (`i`, with `p`), by number (`n`), at the cursor
  (`c`), at a cell (`p`, `q` with `z`), in a column (`x`) or row (`y`), by `z`, by id
  range (`r`). Position deletes scan the placeholder cells of the screen; the cells of a
  virtual placement, printed by the client, stay.
- A command naming an image (`i` or `I`) gets `ESC _ G i=..,I=..,p=..;OK ESC \` or
  `CODE:message` (`EINVAL`, `ENOENT`, `ENODATA`, `EFBIG`, `EBADF`), in printable ASCII
  only; `q=1` mutes `OK`, `q=2` mutes errors too.

Kitty animations: an image holds its frames, each with a gap in milliseconds (0 is a
gapless frame, skipped when playing; the root frame starts gapless, new frames get 40
ms), and is redrawn when its shown frame changes (generation).

- `a=f` adds a frame as large as the root frame, or edits frame `r`. Its data covers the
  rectangle at `x`, `y` (`s` x `v`, the whole image by default), drawn over the base
  frame `c`, or over the `Y` background color (`0xRRGGBBAA`, transparent by default):
  alpha blended, or overwriting with `X=1`. `z` sets the gap, negative for gapless, 0
  keeping the default (or an edited frame's gap). It replies like `a=t`.
- `a=a` sets the gap of frame `r` (`z`), shows frame `c`, the loop count `v` (1 forever,
  `n` plays `n - 1` loops) and the state `s`: 1 stops (and resets the loop counter), 2
  plays and waits on the last frame for more frames, 3 plays and loops. Only errors are
  replied, as kitty does.
- `a=c` copies the `w` x `h` rectangle (the whole frame by default) of frame `r` at `X`,
  `Y` onto frame `c` at `x`, `y`, blended or overwriting with `C=1`; a rectangle out of
  the frame, or overlapping itself within one frame, is `EINVAL`.
- `d=f` / `d=F` removes frame `r` (clamped to the last frame, the first when 0). The only
  frame left stays; `d=F` then frees the image if it has no placement.

Playback (`ImageStore::advance`, `next_frame_deadline`) only runs for images that play
(not stopped, several frames, some frame with a gap) and have a placement. When a loop
count runs out, the animation stops on the first frame. After a long pause (hidden pane,
sleep) playback resumes from the current time instead of replaying the missed frames.

Sixel (`renderer/graphics/sixel.rs`): the DCS body `<p1>;<p2>;<p3>q<data>` is decoded to RGBA with
1024 color registers (the first 16 start with the VT340 palette), `#Pc;1;H;L;S` (HLS, DEC
hue: 0 blue, 120 red, 240 green) and `#Pc;2;R;G;B` (percent) definitions, `!Pn` repeats,
`$` (back to column 0) and `-` (next band of 6 rows). Pixels are square (the aspect
ratio of `p1` and `"` is ignored, like xterm and foot). The image is as wide as the
raster attributes (`"Pan;Pad;Ph;Pv`) or the columns reached, and as high as the raster
or the painted rows; with `p2 = 1` unset pixels are transparent, otherwise they take
color register 0 and a filled image without raster keeps whole bands. Sides are capped
at 8192 px. `StoreHandler` stores each sixel as a new image (terminal-assigned id,
placement 1), padded with transparent pixels to whole cells of the current cell size so
it keeps its pixel size at the top-left of its box, and places it with
`graphics::place`, cursor on the line below the image at its first column. An image no
cell shows any more stays in the store until the budget evicts it.

The pixels live in the pane's `ImageStore` as `Pixels` (immutable RGBA, a process-wide
uid). `ImageRenderer` (`renderer/images.rs`) keys one texture on each uid: uploaded the
first time a frame is drawn (sRGB format on an sRGB target), dropped once no store holds
those pixels. Quads of the same texture are drawn in one call. A frame larger than the
GPU texture limit is not drawn.

### Glyphs

A cell holds one character, so nothing is shaped per frame. `Glyphs` (`glyphs.rs`)
resolves each `(char, bold, italic)` once per `GridFont` (family and size), by shaping that single character with
`Shaping::Advanced` (font fallback included), rasterizes it once and places it in the
atlas (`atlas.rs`: an `R8Unorm` mask page and an RGBA color page for emoji).

`CellRenderer` (`cells.rs`) turns each glyph instance into one quad at the cell origin
plus the glyph placement, rounded to whole pixels, and copies the pixels of new glyphs
into the atlas textures. A glyph wider than its cell (fallback fonts, CJK, symbols)
overflows the cell instead of shifting the rest of the line. When the atlas is full it
is reset with the glyph cache, and the frame is resolved again.

## Input

- `Keybindings::action` (`src/input/keybindings.rs`: the default table, then the
  `[keybindings]` entries) checks app shortcuts first (paste, scrollback, font size,
  tabs, panes, command palette). Letters are matched on the character typed, else on
  the physical key; `Alt+1..9` on the physical digit row. While an overlay is open,
  keys go to it only.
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
  (`Overlay::Menu` with accelerator keys, `Session::hint_menu` keeping its pane and
  targets), where `Space` checks the target instead. The mode ends on `Escape`, on any
  press, when the pane is resized or closed (`Pane::resize`), when another pane, tab or
  the settings are shown (`Session::sync_hints`, at each draw) and when the window loses
  the focus. The wheel does nothing over the frozen pane. With words that may be paths
  on screen, the labels wait for the `PathsFound` of the entry (`BatchKey`) at most
  150 ms (`Session::hint_tick`, `ControlFlow::WaitUntil`), keys being kept and replayed;
  a late or stale answer is dropped.
- Any input scrolls the view back to the bottom.
- Rich input editor (`input_editor`): active while the current block is at an editing
  prompt (`timeline::Current::editing`, set by the `prompt` signal, cleared when the
  command starts), on the main screen and with the mouse not reserved for an
  application (`input_editor::rich_mode`, read with `Term` then `Timeline` locked). The
  keyboard branch checks `input_editor::prompt_command` before `action_for`, so the
  editor shortcuts win over the app shortcuts at the prompt only; a move clears the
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
- Composition in the command palette (target `ImeTarget::Palette`):
  `PaletteLayout::new` shows it after the query in the search field, the caret after
  it, and lays out the line drawn under it (`PaletteLayout::composition`, drawn by
  `chrome::scene`); only the query filters. `Session::place_ime_area` gives
  `PaletteLayout::ime_area`: the start of the composition, else the caret
  (`ime::CursorArea::of_rect`).
- Mouse wheel: block or timeline scrolling on the primary screen (see Command blocks),
  arrow keys on the alternate screen when the application enabled alternate scroll.
- Mouse reporting only covers the live grid's rows (`mouse::reports_at`: a
  `Hit::Cell` whose source is `RowSource::Live`), or the whole window on the alternate
  screen; the cell sent is the live grid's viewport cell. Frozen blocks, the margin,
  the chevrons, the gaps and the blank space below the cards (`Hit::Blank`) are always
  Graphene's: there the pointer is the I-beam and clicks select. A gesture the
  application owns keeps being reported until its release, wherever the pointer goes.

### Mouse selection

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
  margin selects the block of its row (`Shift` and `Ctrl` select several, see Command blocks), elsewhere it is ignored. A left press on a fold summary unfolds its block instead of selecting.

### Links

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
  once, keeps it in `path_hover`, and drops an answer whose key is no longer the hovered
  one. The priority is OSC 8, URL, then path.
- Hover: `Session::update_hover` looks the link up again when the cell under the mouse
  changes (`CursorMoved`, wheel, release) and always on a `Wakeup` of the hovered pane,
  and keeps `hovered_link`; none while an overlay is open or a gesture is in progress.
  The link is Graphene's (`Session::active_link`, `links::active`) except over rows
  where the application captures the mouse (`Pane::captures`), where `Ctrl` must be
  held. An active link turns the pointer into the hand and is underlined by
  `Frame::underline_link` after the capture.
- Click: a left press on a link records a `LinkPress` (cell, click rank, modifiers,
  whether the application captured the mouse); the selection logic runs unchanged, so
  drag, double and triple-click from a link select as before. Where the application
  captures the mouse, a `Ctrl` + press on a link is consumed by Graphene (never
  reported). The release opens the link when `links::click_opens` allows it (same
  cell, same link, simple click without `Shift`, or the consumed `Ctrl` + click) and
  `links::may_open` too. A press and its release read the link with
  `Session::link_under`, which takes the found path from `path_hover`. A URI goes to
  `opener::open`; a path, and a `file:` URI, go to the lookup thread, which reads the
  file (`platform::editor::plan`) and answers with the desktop, a program of its own or a
  pane (`Session::open_editor`). A `file:` URI naming a folder or nothing stays with the
  desktop.
- Tooltip: while the active link is an OSC 8 one (`explicit`), `Session::tooltip_layout`
  places its URI in a box (`chrome::tooltip::TooltipLayout`: below and right of the
  pointer, moved left to stay in the window, above the pointer near the bottom edge,
  at most the window width with the URI cut by an ellipsis) drawn last in the overlay.
  It goes away with the hovered link (mouse moved off it, `CursorLeft`, content
  changed on `Wakeup`) and on a wheel event (`tooltip_hidden`, cleared by the next
  mouse move).

## Multiplexing protocol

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

### Pane journal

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

### Multiplexing server

`graphene --mux` (hidden option, `lib::run_mux`) runs `mux::server`: no GPU, no winit.
The first window that finds no server starts it (see [Remote panes](#remote-panes)).

- **Runtime folder**: `config::runtime_dir` is the only computation of the folder that
  holds the sockets, the locks and the shell integration scripts:
  `$XDG_RUNTIME_DIR/graphene`, or `graphene-<uid>` in `$TMPDIR` (else `/tmp`) on macOS and
  when that variable is not an absolute path. A dev build (`update::Channel`) uses
  `graphene-dev` instead of `graphene` (see
  [decisions](decisions.md#runtime-folder-separate-for-dev-builds)). `create_private_dir` creates it with mode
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
- **State** (format 3): `GRPHMUXH`, the format (`u32` LE), the length (`u64` LE) of a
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

### Remote panes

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
  then run on a local `PtyLoop` as before, and `Session.local_banner` shows
  `Shown::Local` ("Programs in this window will stop when it closes", after the
  configuration error banner, before the update banner) until its "×" is clicked. A
  refused runtime folder is named in it (see [Banner](#banner)).
- `Backend::Remote` (`Connection::spawn`): the window computes what to start (`-e`, the
  shell with its integration, else the user's shell, see
  [decisions](decisions.md#environment-for-the-shell)) and sends `Spawn` with its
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

### tmux control mode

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
  detaches and shows a banner (`Shown::Tmux`): the card goes away with the control mode.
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
  layout drawn last (`Session.tmux_cards_drawn`) is the one the mouse hits; the rest of the
  pane takes no click. **Detach** sends `detach-client`. **Force exit**
  (`GatewayHandle::force_exit`) is for a tmux that no longer answers: nothing is sent, the
  detector leaves the control mode at the next read, and the stream is shown as is.

### Detached windows

- **Layout** (`mux::layout::Layout`): the `WindowSnapshot` of session restore (size,
  place, tabs, split trees and ratios, custom titles, active tab and panes, zoom, font
  offsets) and, per leaf (tab after tab, depth first), a `PaneLayout`: the
  `ServerPaneId`, the session token of the block signals (a pane taken back keeps its
  shell, so its hooks keep sending it) and the `opened` offsets of the folded blocks.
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

### Remote control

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
