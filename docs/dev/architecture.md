# Architecture

How the code is organized and how data flows through it. The reasons behind the
choices are in [decisions.md](decisions.md).

## Contents

- [Stack](#stack)
- [Modules](architecture/modules.md#modules)
- [Session and panes](architecture/session.md#session-and-panes)
- [Layouts](architecture/session.md#layouts)
- [Appearance per pane](architecture/session.md#appearance-per-pane)
- [Tab rename](architecture/session.md#tab-rename)
- [Window startup](architecture/session.md#window-startup)
- [Context menus](architecture/ui.md#context-menus)
- [Command palette](architecture/ui.md#command-palette)
- [Settings tab](architecture/ui.md#settings-tab)
- [Help panel](architecture/ui.md#help-panel)
- [Threads](architecture/threads.md#threads)
- [Command blocks](architecture/command-blocks.md#command-blocks)
- [Rendering pipeline](architecture/rendering.md#rendering-pipeline)
  - [Banner](architecture/rendering.md#banner)
  - [Images](architecture/rendering.md#images)
  - [Glyphs](architecture/rendering.md#glyphs)
- [Input](architecture/input.md#input)
  - [Mouse selection](architecture/input.md#mouse-selection)
  - [Links](architecture/input.md#links)
- [Multiplexing protocol](architecture/multiplexing.md#multiplexing-protocol)
  - [Pane journal](architecture/multiplexing.md#pane-journal)
  - [Multiplexing server](architecture/multiplexing.md#multiplexing-server)
  - [Remote panes](architecture/multiplexing.md#remote-panes)
  - [tmux control mode](architecture/multiplexing.md#tmux-control-mode)
  - [Detached windows](architecture/multiplexing.md#detached-windows)
  - [Remote control](architecture/multiplexing.md#remote-control)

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
| Fuzzing of the output parsers     | `libfuzzer-sys` through `cargo fuzz` (`fuzz/`, nightly)  | 0.4     |
| Settings tab widgets              | `egui` + `egui-winit` + `egui-wgpu`                      | 0.37    |
| PTY thread polling                | `polling`                                                | 3       |
| Config directory watcher          | `notify`                                                 | 8       |
| Dropped files under Wayland       | `wayland-client` + `wayland-backend` (`wl_data_device`)  | 0.31, 0.3 |
| System appearance (XDG portal)    | `zbus`                                                   | 6       |
| UI language on macOS              | `sys-locale`                                             | 0.3     |
| System keychain                   | `secret-service` (Linux) + `security-framework` (macOS)  | 6, 3    |
