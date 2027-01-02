[Français](../fr/configuration.md) · [Español](../es/configuration.md) · [Deutsch](../de/configuration.md) · [Italiano](../it/configuration.md)

# Configuration

Graphene works without any configuration. To change it, use the
[settings window](#settings-window) (`Ctrl+,`) or edit the configuration file by hand:
both write the same file, and every change applies to the open window at once.

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

- [File locations](#file-locations)
- [The configuration file](#the-configuration-file)
- [Live reload and errors](#live-reload-and-errors)
- [Settings window](#settings-window)
- [Removing unknown settings](#removing-unknown-settings)
- [Settings reference](#settings-reference)
- [Update check](#update-check)
- [Restart after an update](#restart-after-an-update)
- [Saved state](#saved-state)
- [Logs](#logs)

## File locations

| System | Configuration file                                         | Keyboard shortcuts file                                       |
|--------|------------------------------------------------------------|---------------------------------------------------------------|
| Linux  | `~/.config/graphene/config.toml`                           | `~/.config/graphene/keybindings.toml`                         |
| macOS  | `~/Library/Application Support/graphene/config.toml`       | `~/Library/Application Support/graphene/keybindings.toml`     |

When `XDG_CONFIG_HOME` is set, `$XDG_CONFIG_HOME/graphene/config.toml` and
`$XDG_CONFIG_HOME/graphene/keybindings.toml` are used instead, on both systems. Your
own [themes](themes.md#custom-themes) go in a `themes` folder next to `config.toml`.

`triggers.toml`, in the same folder, holds your [triggers](triggers.md); Graphene does not
create it.

## The configuration file

The file uses the [TOML](https://toml.io) format. Graphene creates it on the first
launch, with every setting commented out and set to its default value, each one with a
short explanation:

```toml
# [font]
## Size in points, from 6 to 72.
# size = 14.0
```

To change a setting, remove the `#` in front of it and of its section header, then
change the value:

```toml
[font]
size = 12.0
```

When a new version of Graphene adds settings, it adds them, commented out, to your
existing file at startup. Your values, your comments and the settings it does not know
are kept as they are.

## Live reload and errors

Saved changes to `config.toml`, `keybindings.toml`, `triggers.toml` and your theme files apply to the open windows
without restarting, with a few exceptions:

- a pane whose font was zoomed with `Ctrl+=` / `Ctrl+-` keeps its gap from the new
  `font.size`;
- `window.width`, `window.height` and `window.startup_mode` only affect windows opened
  afterwards.

These files can be symbolic links, to a dotfiles repository for instance: Graphene
writes to the target of the link, which stays a link, and reloads the file when the
target changes. The same goes for theme, shader, profile, layout and snippet files.

A mistake in the file does not stop Graphene. A banner at the top of the window
describes each problem (click it to hide it; see below when the only problems are unknown
settings):

- a setting with an invalid value keeps its default value, or its previous value when
  the file is reloaded;
- a number out of range is brought back into range;
- an unknown setting is ignored;
- a TOML syntax error ignores the whole file until it is fixed.

When the only problems are unknown settings, the banner takes the neutral colors of the
command palette instead: it says that the setting is ignored, and has **View**, which
opens the [settings window](#settings-window) where you can
[delete it](#removing-unknown-settings), and **×**, which hides the banner. A click
elsewhere on it does nothing. It comes back at each launch while the setting stays in its
file. An unknown setting in a layout file keeps the error banner.

The banner and the settings window write these errors in the interface language
(`language`). The detail of a TOML syntax error and the text of a system error (a file
that cannot be read or written) stay in English, after a translated prefix.

## Settings window

The settings have a window of their own, which you can move next to the terminal or to
another screen. Open it with `Ctrl+,`, the sliders icon at the start of the tab bar,
**Settings** in the [command palette](tabs-and-panes.md#command-palette) or in the
right-click menu. Each change is written at once to `config.toml`, or to
`keybindings.toml` for keyboard shortcuts, keeping the files' comments, then applied like
a hand edit: every terminal window shows it while the settings stay open.

There is one settings window for all the terminal windows: opening the settings again
brings it to the front. It comes back at its last size and position (under Wayland, only
the size). It closes with `Escape`, the shortcut closing a tab or its close button, and
with your last visible terminal window: a minimized window counts, a hidden
[quick terminal](quick-terminal.md) does not. Closing it forgets the section, the search
and what was unfolded: it opens on the **Theme** section again.

What needs a terminal goes to the one you used last: the layout saved from the settings
(it asks there before replacing one), the help panel opened by **Learn more**, the live
preview of a trigger and the project folders of the snippets. The colors being picked and
the chosen theme show in every terminal window.

The other shortcuts of the terminal do nothing in this window. While a text field has the
keyboard, the keys that type or edit its text stay with it, even when they are the
shortcut closing a tab: keys without `Ctrl`, `Alt` or `Super` other than the function
keys, `Ctrl` or `Super` with `A`, `C`, `X`, `V`, `Z` or `Y`, and `Ctrl`, `Alt` or `Super`
with the arrows, `Home`, `End`, `Backspace` or `Delete`. While a shortcut is being
captured, every key goes to the capture.

The sidebar lists the sections in groups:

| Group | Sections |
|---|---|
| Appearance | **Theme**, **Font**, **Cursor**, **Effects**, **Window**, **Tabs**, **Presentation** |
| Terminal | **Scrollback**, **Blocks**, **Block history**, **Selection**, **Links**, **Hints**, **Secrets**, **Notifications** |
| Keyboard and automation | **Keyboard**, **Snippets**, **Triggers**, **Quick terminal** |
| Sessions | **Profiles**, **Layouts**, **SSH** |
| Application | **Language**, **Updates**, **Help** |

The field above the sections searches the settings: type part of a section or group name, of
the title of a box, of the label or short line of a setting, or of its key in the file
(`font.size`), case and accents aside. The sidebar then only lists the sections holding it,
and the first one opens when the section shown is not among them. What is found is
highlighted in the page, which scrolls to the first match; the whole label is highlighted
when only the key of the setting holds the text. The other settings stay in place. The field
has the keyboard when the window opens, and `Ctrl+Shift+F` gives it back. The cross in the
field or `Escape` clears the search; once it is empty, `Escape` closes the window.

**Modified only**, under the search field, narrows the window to the settings whose value
differs from the default. The sidebar only lists the sections holding one, and a page only
shows those settings: no list, no theme editor and no shortcuts. With a search too, only the
modified settings it finds stay. A setting reset while the filter is on leaves the page.
When none is modified, the page says so.

The search also covers the **Keyboard** section: the names of the actions, of their groups
and of the [modes](keybindings.md#modes), the keys of the modes and what they run, but not
the shortcuts of the actions. When it finds actions, the shortcuts list only keeps them, as
if you had typed the text in its filter; the modes it finds unfold. Clearing the search
gives back the filter and the groups and modes unfolded before.

It finds as well the names of your profiles, layouts, snippets and triggers, but not what they
hold (commands, patterns), and the texts of the theme editor, with the name of each color, of
the built-in triggers, of the open rules, of the hint patterns, of the SSH hosts and of the
profile rules. Once you have a profile or a layout, the labels of its fields (**Command**,
**Environment variables**...) are found too. A snippet found shows in its location, its folders open;
clearing the search gives back the location and the folders closed before.

- The settings are shown in boxes. **Window**, **Cursor**, **Notifications** and **Quick
  terminal** have several, with titles, and so does **Selection**.
- The cursor effect is also in **Cursor**, the window effect and its area also in
  **Window**: they are the same settings as in **Effects**.
- Under each setting, a short line says what it does and gives its default. **Learn
  more** opens the [help panel](getting-started.md#the-help-panel) of the terminal
  used last, on the setting in the [reference](#settings-reference) below.
- **Keyboard**: the keyboard settings, then, under **Keyboard shortcuts**, every action
  with its shortcuts. Click **+** after an
  action's shortcuts and press the new one to add it (`Escape` cancels), or remove one.
- **Profiles**: the default profile, the list of profiles with their fields, and the
  rules switching them. See [Editing in the settings](profiles-and-layouts.md#editing-in-the-settings).
- **Layouts**: the default layout, the list of layouts and a preview where their tabs and
  panes are edited. See [Editing layouts in the settings](profiles-and-layouts.md#editing-layouts-in-the-settings).
- **Triggers**: the built-in [triggers](triggers.md#in-the-settings) to turn on, and your own
  ones, to add, edit with a live preview, turn on, off or delete.
- **Snippets**: the switch for the project folders, the folders you add, and an editor
  for the snippet files. See [Editing snippets](snippets.md#editing-snippets).
- A setting whose value differs from its default has a dot before its label and a
  **Reset to default** button after its control, whose tooltip names the default. The
  button removes the key from the file, keeping the comments around it, so that the setting
  follows the defaults of the next versions. A key written with the default value is not
  marked. **Follow the system appearance** removes both the light and the dark theme. A
  setting greyed out because it does not apply cannot be reset until it does. The lists
  (open rules, hint patterns, triggers, SSH hosts) have no mark, and the keyboard shortcuts
  keep their own **Restore** button.
- When a section holds modified settings, a **Reset section…** button on the right of its
  title resets them all, after a confirmation naming them. The settings hidden at the moment
  are reset too, and **Effects** also covers the effects shown in **Cursor** and **Window**.
  The lists, your theme files and the keyboard shortcuts are left as they are.
- Numbers are shown in the format of the interface language (`1,280` in English,
  `1 280` in French). Type them with its decimal separator or a point; group separators
  are ignored, and the file always keeps the point.
- Lists show their values by name in the interface language (**Beam** for `beam`,
  **Every 2 days** for `2d`); the file keeps the value. Languages are named in
  themselves (**Français (Canada)**), whatever the interface language.
- Problems in the file are shown under the setting concerned; unknown settings are
  listed at the top, each with its file, its line and a **Delete** button (see
  [Removing unknown settings](#removing-unknown-settings)).
- While a file has a syntax error, the window shows it and locks what depends on that
  file (the list of keyboard shortcuts for `keybindings.toml`, the other settings, those of
  the **Keyboard** section included, for `config.toml`) until you fix the file by hand.

## Removing unknown settings

Settings that Graphene does not know (a typo, or a setting from an older version) are
ignored and kept in the file until you remove them.

The [settings window](#settings-window) lists those of `config.toml`, `keybindings.toml`,
`triggers.toml`, the theme in use and your profiles. **Delete** removes one of them from
its file at once, keeping the comments and the layout of the rest.

The command line removes them all at once from `config.toml` and `keybindings.toml`:

```bash
graphene --prune-config
```

It lists the unknown settings of both files and asks for confirmation. Outside an interactive
terminal it changes nothing unless you add `--yes`:

```bash
graphene --prune-config --yes
```

Known settings are always kept, even with an invalid value, and a file with a TOML
syntax error is never changed. A missing `keybindings.toml` is created from its
template.

## Settings reference

This is the complete list. Values shown are the defaults.

### General

| Setting    | Default  | Values                                                                 |
|------------|----------|------------------------------------------------------------------------|
| `language` | `"auto"` | `"auto"`, `"en-US"`, `"en-GB"`, `"fr"`, `"fr-CA"`, `"es"`, `"de"`, `"it"`: language of the interface (menus, palette, settings, banners). `"en"` is still accepted for `"en-US"`, and case is ignored. `"auto"` follows the system language and region: `fr_CA` gives French (Canada), `fr_BE` French, `en_GB` English (United Kingdom), `es_*`, `de_*` and `it_*` Spanish, German and Italian whatever the region (`es_MX` gives Spanish), any other language English (United States). To fix a translation, see [Translating Graphene](../../i18n/CONTRIBUTING.md). A regional variant shows the text of its base language where it has none of its own. Numbers and durations follow the language too (`1,280` in English, `1 280` in French), as do the configuration errors. |

`language` is at the top of the file, before any section.

### `[font]`

| Setting  | Default | Values                                                                                     |
|----------|---------|--------------------------------------------------------------------------------------------|
| `family` | `""`    | Font family name. Empty uses the system monospace font. On Linux, `fc-list : family` lists installed fonts. |
| `size`   | `14.0`  | Size in points, from 6 to 72.                                                              |
| `line_height` | `1.3` | Height of a line, as a multiple of the size, from 1.0 to 2.0. |
| `letter_spacing` | `0.0` | Logical pixels added between characters, from -2 to 10; a negative value brings them closer. |
| `bold_family` | `""` | Font family of bold text. Empty uses `family`. |
| `bold_style` | `""` | Style of bold text: a weight (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), followed or not by `Italic` or `Oblique`. Empty is `Bold`. |
| `italic_family` | `""` | Font family of italic text. Empty uses `family`. |
| `italic_style` | `""` | Style of italic text: a weight (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), followed or not by `Italic` or `Oblique`. Empty is `Italic`. |
| `bold_italic_family` | `""` | Font family of bold italic text. Empty uses `family`. |
| `bold_italic_style` | `""` | Style of bold italic text: a weight (`Thin`, `ExtraLight`, `Light`, `Regular`, `Medium`, `SemiBold`, `Bold`, `ExtraBold`, `Black`), followed or not by `Italic` or `Oblique`. Empty is `Bold Italic`. |
| `fallback` | `[]` | Families tried, in this order, for the characters `family` lacks, such as `["Symbols Nerd Font", "Noto Color Emoji"]`. A character none of them has goes to the fonts of the system, as without a list. A family which is not installed is skipped. These characters are not part of ligatures. |
| `ligatures` | `true` | Shows the ligatures of the fonts that have some (Fira Code, JetBrains Mono...): `->`, `===` and the like are drawn as one symbol. |
| `features` | `""`   | OpenType features of the terminal text, separated by spaces or commas: `"ss01"` or `"+ss01"` enables a feature, `"-calt"` disables it, `"cv05=2"` sets a value. A tag is 4 characters; when a tag is repeated, the last one wins. Example: `"zero ss01"`. |

The box drawing characters and block elements (U+2500 to U+259F) and the Powerline
separators (U+E0B0 to U+E0B3) do not come from the font: Graphene draws them at the size
of the cell, so that frames and prompt separators stay joined at any size, line height and
letter spacing. Bold, italic and the font settings above do not change their shape. Braille,
sextants and the other mosaics still come from the font.

### `[window]`

| Setting              | Default     | Values                                                                                     |
|----------------------|-------------|--------------------------------------------------------------------------------------------|
| `startup_mode`       | `"default"` | `"default"`: open at `width` × `height`. `"maximized"`: open maximized. `"remember"`: open at the size and maximized state of the last window closed. |
| `width`              | `960`       | Width of a new window, in logical pixels (greater than zero).                              |
| `height`             | `600`       | Height of a new window, in logical pixels (greater than zero).                             |
| `padding`            | `8`         | Minimum space around the text, in logical pixels (zero or more).                           |
| `background_opacity` | `1.0`       | From `0.0` (transparent) to `1.0` (opaque). See [Themes](themes.md#translucent-background). |
| `progress`           | `true`      | Shows the progress reported by programs (OSC 9;4) in tabs, pane bars, blocks and the taskbar. `false` hides it everywhere. |
| `startup`            | `"fresh"`   | `"fresh"`: a window with one pane. `"session"`: the last session (below). `"layout"`: the layout `layouts.default`. `"picker"`: a list asks what to open. See [Opening at launch](profiles-and-layouts.md#opening-at-launch). Every value saves the windows, so that switching to `"session"` finds the last one again. With `"session"`, Graphene saves the open window while it runs (its tabs, their names, the layout of the panes, the directory of each shell and the font size of each pane) and reopens it at the next launch, at its size and, on the same screen, its place. Windows that closed together, within 15 seconds of the last one (logout, shutdown, crash), all come back, each in its own window; a window closed long before the others does not. A launch while another window is open opens a new window. Each pane starts a new shell, in its saved directory or, when it is gone, its nearest parent still there. Read at launch only. Windows started with `-e`, `--columns`, `--lines` or `--no-restore` are left out. The [quick terminal](quick-terminal.md#session-restore) is restored apart. Windows whose programs survived a crash or were kept in the background come back instead, with those programs (see [Closing](tabs-and-panes.md#closing-and-confirmation)). |
| `on_close`           | `"ask"`     | What closing a window does to the programs still running in it: `"ask"` shows a dialog, `"keep"` keeps them in the background for the next launch to take back, `"stop"` stops them. Checking **Don't ask again** in the dialog writes the answer here. When only shells are running, the window closes and they stop, whatever the value. A window that runs its programs itself (see the banner in [Closing](tabs-and-panes.md#closing-and-confirmation)) and the quick terminal cannot keep them: `"keep"` asks there. |
| `remote_control`     | `true`      | Whether `graphene ctl` can list the windows, tabs and panes from the command line or a script (see [Remote control](remote-control.md)). `false` refuses it, from the next command on. |

### `[scrollback]`

| Setting | Default | Values                                          |
|---------|---------|-------------------------------------------------|
| `lines` | `10000` | Number of history lines to keep, up to 100000. Marked blocks have a second limit of the same size (see [Bookmarks](command-blocks.md#bookmarks)). |
| `standard_marks` | `true` | `true` or `false`. Cut [command blocks](command-blocks.md#shells-without-the-integration) at the OSC 133 marks of a shell without the integration, such as nushell or a shell reached with `kubectl`. Also reads the [current directory](command-blocks.md#current-directory) they send with OSC 7. |
| `subshell_integration` | `true` | `true` or `false`. A `bash`, `zsh` or `fish` [typed in an integrated shell](command-blocks.md#shells-typed-in-an-integrated-shell), or a shell opened with [`sudo`](command-blocks.md#shells-opened-with-sudo), [`su`](command-blocks.md#shells-opened-with-su) or [`docker` and `podman`](command-blocks.md#shells-opened-in-a-container), is integrated too, with full command blocks. |

### `[blocks]`

| Setting          | Default | Values                                                           |
|------------------|---------|------------------------------------------------------------------|
| `show_duration`  | `true`  | `true` or `false`. Show how long a command ran, or has been running, from 1 s, in the [header line](command-blocks.md#header-line) of its block. |
| `show_exit_code` | `true`  | `true` or `false`. Show the exit code of a failed command there. |
| `show_start_time` | `true`  | `true` or `false`. Show when a command started there, with the date before today. |
| `rerun_button` | `true` | `true` or `false`. Show a button [running the command again](command-blocks.md#rerunning-a-command) in the header line of the block under the pointer. |
| `copy_command_button` | `true` | `true` or `false`. Show a button copying the command in the header line of the block under the pointer. |
| `copy_output_button` | `true` | `true` or `false`. Show a button copying the output there; not shown while the command runs. |
| `menu_button` | `true` | `true` or `false`. Show a button opening the menu of the block there. With all seven off, the blocks have no header line. |
| `failure_dashes` | `true` | `true` or `false`. Dash the status bar of a [failed command](command-blocks.md#blocks). |

### `[history]`

The [history of the finished blocks](command-blocks.md#block-history), off by default.

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `false` | Records the finished commands and their output in an encrypted database, its key in the system keychain. |
| `max_size_mb` | `500` | Size in MiB above which the oldest blocks are removed, at least 1. |
| `max_age_days` | `90` | Age in days above which a block is removed, at least 1. |
| `hosts` | `[]` | Remote hosts whose blocks are recorded too, each as `user@host`. |
| `exclude_commands` | `[]` | Command lines which are not recorded, `*` standing for any text. |
| `exclude_directories` | `[]` | Folders whose commands, subfolders included, are not recorded: full paths, or starting with `~`. |

### `[cursor]`

| Setting    | Default   | Values                                                                                  |
|------------|-----------|-----------------------------------------------------------------------------------------|
| `shape`    | `"block"` | `"block"`, `"beam"` or `"underline"`.                                                   |
| `blinking` | `false`   | `true` or `false`. Programs can still change the cursor shape and blinking themselves. |

### `[effects]`

| Setting          | Default      | Values |
|------------------|--------------|--------|
| `cursor`         | `"off"`      | `"off"`, `"glide"`, `"fade"`, or the path of a `.wgsl` shader: effect of the cursor. |
| `window`         | `"off"`      | `"off"`, `"crt"`, or the path of a `.wgsl` shader: effect of the window. |
| `window_scope`   | `"terminal"` | `"terminal"` (the terminal text), `"interface"` (also the panels and bars, not the dialogs) or `"window"` (everything): area of the window effect. |
| `animated`       | `false`      | `true` or `false`. Redraw continuously for your own shaders. Ignored by the built-in effects. |
| `reduced_motion` | `false`      | `true` or `false`. Turn every animation off. |

A shader path is relative to the configuration folder, and `~` stands for your home folder. A
name that is neither a listed value nor a path ending in `.wgsl` is reported: the effect keeps its previous value.

See [Visual effects](effects.md).

### `[keyboard]`

| Setting | Default | Values                                                                                                                  |
|---------|---------|-------------------------------------------------------------------------------------------------------------------------|
| `ime`   | `true`  | `true` or `false`. Types text through the system input method (IME) in the terminal window: CJK text, emoji, composed characters. |
| `sequence_timeout_ms` | `5000` | `0` to `60000`. Time to type the next key of a shortcut sequence, in milliseconds; `0` waits forever. |
| `key_hints_delay_ms` | `500` | `0` to `10000`. Delay before the next keys of a sequence or a mode are listed, in milliseconds; `0` lists them at once. |

On macOS, `ime = false` also stops dead keys from combining (`^` then `e` no longer
gives `ê`).

### `[selection]`

| Setting           | Default     | Values                                            |
|-------------------|-------------|---------------------------------------------------|
| `word_separators` | (see below) | Characters that end a word when you double-click. |

The default is:

```toml
word_separators = ",│`|\"' ()[]{}<>\t"
```

`:` is not in the list, so a URL or `host:port` is selected whole by a double-click.

### `[clipboard]`

| Setting | Default | Values |
|---|---|---|
| `program_write` | `"allow"` | `"allow"`, `"ask"` or `"deny"`: allow, ask about or refuse a program copying text. See [Programs which copy text](selection-and-clipboard.md#programs-which-copy-text). |
| `confirm_paste` | `true` | `true` or `false`: ask before pasting several lines into a program which would run each one at once. See [Pasting several lines](selection-and-clipboard.md#pasting-several-lines). |

### `[tabs]`

| Setting    | Default | Values                                                                     |
|------------|---------|----------------------------------------------------------------------------|
| `position` | `"top"` | Edge of the tab bar: `"top"`, `"bottom"`, `"left"` or `"right"`. See [Tabs and panes](tabs-and-panes.md#tabs). |
| `icons`    | `true`  | Shows on each tab the icon of the program of its active pane. See [Tab icons](tabs-and-panes.md#tab-icons). |

### `[presentation]`

| Setting              | Default | Values                                                                                                                                              |
|----------------------|---------|-----------------------------------------------------------------------------------------------------------------------------------------------------|
| `text_size`          | `150`   | Percentage from 100 to 300: size of the text of the panes in [presentation mode](tabs-and-panes.md#presentation-mode). `100` keeps the size.        |
| `show_keys`          | `true`  | `true` or `false`. Shows the shortcuts and special keys pressed, never the typed text, in [presentation mode](tabs-and-panes.md#presentation-mode). |
| `mute_notifications` | `true`  | `true` or `false`. No desktop notification nor badge in [presentation mode](tabs-and-panes.md#presentation-mode).                                   |
| `mask_secrets`       | `true`  | `true` or `false`. Draws the recognized secrets as bullets in [presentation mode](tabs-and-panes.md#presentation-mode); detection does not find every one. |

### `[theme]`

| Setting | Default            | Values                                                                        |
|---------|--------------------|-------------------------------------------------------------------------------|
| `name`  | `"graphene-night"` | Theme name: a built-in theme or one of your theme files.                      |
| `light` | not set            | Theme used when the system is in light mode. Needs `dark` too.                |
| `dark`  | not set            | Theme used when the system is in dark mode. Needs `light` too.                |
| `minimum_contrast` | `"off"` | Contrast a text too faint to read is corrected to on screen: `"off"`, `"readable"` (4.5:1) or `"strong"` (7:1). See [Themes](themes.md#minimum-contrast). |

With both `light` and `dark` set, Graphene follows the system appearance and `name` is
not used. When the system asks for more contrast, the built-in high contrast themes
replace them. See [Themes](themes.md#following-the-system-lightdark-mode).

### `[layouts]`

| Setting | Default | Values |
|---|---|---|
| `default` | not set | Layout opened when `window.startup` is `"layout"`: the name of a file of the `layouts` folder without `.toml`. See [Opening at launch](profiles-and-layouts.md#opening-at-launch). |

### `[profiles]`

| Setting | Default | Values |
|---|---|---|
| `default` | not set | Profile of the panes opened without one: the name of a file of the `profiles` folder without `.toml`. See [Profiles and layouts](profiles-and-layouts.md#default-profile). |
| `rules` | none | `[[profiles.rules]]` tables changing the look of a pane after what runs in it. See [Automatic switching](profiles-and-layouts.md#automatic-switching). |

### Keyboard shortcuts

Shortcuts are not set in `config.toml`: they live in their own file, `keybindings.toml`
(a `[keybindings]` section, same format). See the
[Keyboard shortcuts](keybindings.md#changing-shortcuts) page for the syntax, the action
names and the default shortcuts. A `[keybindings]` section found in `config.toml` is
moved to `keybindings.toml` at startup.

### `[updates]`

| Setting    | Default  | Values                                                                                          |
|------------|----------|-------------------------------------------------------------------------------------------------|
| `check`    | `true`   | `true` or `false`. Check GitHub for a newer release; `false` makes no network call at all.      |
| `interval` | `"auto"` | `"auto"`, `"6h"`, `"12h"`, `"24h"`, `"2d"`, `"3d"` or `"1w"`. `"auto"` is 24 hours for a release, 6 hours for a development build. |
| `whats_new` | `true`   | `true` or `false`. Open the [version log](getting-started.md#the-version-log) on the changes the first time a newer version starts. Makes no network request, so it works with `check = false`. |

The **Version log** button under these settings opens the version log, the whole history.

### `[notifications]`

| Setting             | Default | Values                                                                                     |
|---------------------|---------|--------------------------------------------------------------------------------------------|
| `program`           | `true`  | `true` or `false`. Show the notifications requested by programs (OSC 9, OSC 777).          |
| `command_finished`  | `true`  | `true` or `false`. Notify when a command that ran at least `command_threshold` seconds finishes. |
| `command_threshold` | `10`    | Whole number of seconds, at least 1. A value below 1 is rejected and the previous one kept. |
| `bell`              | `false` | `true` or `false`. Turn the terminal bell into a notification.                             |

A change applies to the next notification.

The notifications of [triggers](triggers.md#notifications) are asked for in
`triggers.toml`: these settings do not turn them off.

#### `[notifications.rate_limit]`

Keeps a program that loops from flooding the desktop: a few notifications in a row all
show, then they are spaced out.

| Setting       | Default | Values                                                                                     |
|---------------|---------|--------------------------------------------------------------------------------------------|
| `burst_count` | `5`     | Whole number, at least 1. Notifications a pane can send at once before being limited.      |
| `per_second`  | `1.0`   | Number, zero or greater. Notifications per second once the burst is used up: `0.2` is one every 5 seconds. `0` turns the limit off. |

Both are also in the **Notifications** section of the [settings window](#settings-window). An
invalid value is rejected and the previous one kept. For example, to allow 3
notifications in a row, then one every 5 seconds:

```toml
[notifications.rate_limit]
burst_count = 3
per_second = 0.2
```

- Each pane has its own limit, shared by its programs, its commands and its bell.
- Past the limit, only the latest notification of the pane is kept. It shows as soon as
  the limit allows it, unless you look at the pane or close it first.
- The counters on the tabs and pane bars count every notification at once, shown or not.
- The unseen count on the window's icon and the window's requests for attention (the
  bell) follow the same settings, each on its own. The count catches up with the exact
  total, and goes down at once; the extra requests are ignored.

#### Desktop support

On Linux, notifications go to the desktop's notification server over D-Bus: each pane
shows at most one, clicking it brings back the pane, and the window's unseen count is
shown on the taskbar icon by docks that support it (KDE Plasma, the Ubuntu dock, Dash to
Dock). Without a notification server, only the counters on the tabs and pane bars are
shown. On Wayland, whether clicking a notification raises the window depends on the
compositor.

On macOS, notifications go to the Notification Center, which asks for permission at the
first one: each pane shows at most one, clicking it brings back the pane, and the
window's unseen count is shown on the Dock icon. Notifications need Graphene to run from
`Graphene.app`; run another way, only the Dock badge and the counters on the tabs and
pane bars are shown.

### `[quick_terminal]`

A terminal that slides from a screen edge and stays resident between two uses. Available
on macOS and on Linux, under X11 and, through XWayland, under Wayland; without XWayland it
does not start and its settings section is disabled. See [Quick terminal](quick-terminal.md) for the command that shows
it.

| Setting              | Default    | Values                                                                                     |
|----------------------|------------|--------------------------------------------------------------------------------------------|
| `enabled`            | `false`    | `true` or `false`. Allow Graphene to start the quick terminal. While `false`, it is never launched and `graphene --quick-toggle` fails. Applies the next time Graphene starts. |
| `hotkey`             | `""`       | Native global shortcut showing or hiding the quick terminal, written like a [keyboard shortcut](#keyboard-shortcuts) (`"Ctrl+F12"`). Empty: none. Under Wayland, the desktop asks to confirm it and may use another key: see [Global shortcut](quick-terminal.md#global-shortcut). |
| `edge`               | `"top"`    | Screen edge it slides from: `"top"`, `"bottom"`, `"left"` or `"right"`.                    |
| `size`               | `40`       | Percentage of the screen, from 10 to 100: the height for `top` and `bottom`, the width for `left` and `right`. The other dimension takes the whole screen. |
| `screen`             | `"active"` | `"active"` (the screen under the mouse cursor), `"primary"`, or the name of a screen. A name that matches no screen falls back to `"active"`. |
| `animation_ms`       | `150`      | Duration of the slide in milliseconds, `0` for none, at most 1000.                         |
| `hide_on_focus_loss` | `true`     | `true` or `false`. Hide the quick terminal when it loses the focus.                        |
| `autostart`          | `false`    | `true` or `false`. Start the quick terminal hidden when you log in. See [Start with the session](quick-terminal.md#start-with-the-session). |

`edge`, `size`, `screen` and `animation_ms` apply the next time the quick terminal is
shown.

### `[help]`

| Setting | Default | Values                                                                                          |
|---------|---------|-------------------------------------------------------------------------------------------------|
| `tips`  | `true`  | `true` or `false`. Show each [tip](getting-started.md#tips) once, when its feature becomes useful, and the [explanations of failed commands](command-blocks.md#failed-commands). `false` turns both off. The [first steps window](getting-started.md#the-first-steps-window) opens once either way. |

### `[snippets]`

| Setting   | Default | Values |
|-----------|---------|--------|
| `project` | `true`  | `true` or `false`. Load the `.graphene/snippets/` folder of the current directory and of each of its parent folders. |
| `folders` | `[]`    | List of paths. Extra folders of snippets, or of projects, whose snippets are available when the current directory is inside them. `~` stands for your home folder. Written by the settings. |

The global snippets are the `*.toml` files of the `snippets` folder of the configuration directory.

### `[ssh]`

| Setting       | Default   | Values |
|---------------|-----------|--------|
| `integration` | `"cache"` | `"cache"`, `"ephemeral"`, `"ask"` or `"off"`: shell integration of the hosts reached with `ssh`. `"cache"` copies the scripts once on the host, `"ephemeral"` sends them at each connection and leaves no file, `"ask"` asks at the first connection, `"off"` is a plain `ssh`. |

`[ssh.hosts]` holds the exceptions: one `"user@hostname"` or `"hostname"` key per host, with one of the same values. `user@hostname` is looked up first, then `hostname`, then `integration`. An unknown value is reported: `integration` keeps its previous value, a host entry is ignored. See [SSH sessions](command-blocks.md#ssh-sessions).

```toml
[ssh]
integration = "cache"

[ssh.hosts]
"deploy@prod.example.com" = "ephemeral"
"backup.example.com" = "off" # every user of this host
```

### `[links]`

| Setting      | Default | Values |
|--------------|---------|--------|
| `file_paths` | `true`  | `true` or `false`: [file paths](images-and-links.md#file-paths) shown in the output are clickable. `file:` links are not affected. |
| `open`       | `[]`    | Rules choosing how files open by extension. The first matching rule wins. |

A rule has `extensions` (a list, without the dot, case ignored), `command` and an optional
`mode`: `"auto"` (default: a pane for terminal editors, else on its own), `"pane"` or
`"external"`. In `command`, `{file}`, `{line}` and `{column}` are replaced (line and column
are 1 when unknown). The command is not run by a shell. Without `{file}`, the file is added
at the end, with the line for the editors Graphene knows. An invalid rule is reported and
ignored.

Both keys can also be edited in the **Links** section of the settings: the switch, then a table with one row per rule. A row is written once it has an extension and a command. Editing the table rewrites the list: comments inside it and rules ignored as invalid are removed.

```toml
[links]
open = [
  { extensions = ["png", "jpg"], command = "gimp {file}", mode = "external" },
  { extensions = ["md"], command = "nvim +{line} {file}" },
]
```

### `[hints]`

| Setting    | Default | Values |
|------------|---------|--------|
| `patterns` | `[]` | Your own hint targets, as tables with a `name` and a `regex`. |

`regex` uses the syntax of the regex search. A pattern with an empty name, an invalid regex or a regex that matches an empty text is reported and ignored; the others are kept. Changes apply the next time hint labels are shown.

```toml
[hints]
patterns = [
  { name = "ticket", regex = "[A-Z]+-[0-9]+" },
]
```

The patterns can also be edited in the **Hints** section of the settings, in a table with one row per pattern. A row is written once it has a name and a valid regex. Editing the table rewrites the list: comments inside it and patterns ignored as invalid are removed.

### `[secrets]`

`rules` changes and completes the rules recognizing secrets, used by the [export window](command-blocks.md#hiding-secrets), the [block history](command-blocks.md#block-history) and the [assistant](assistant.md#what-is-sent). The built-in rules ship with Graphene, so an update brings the new ones: your file only holds your changes.

| Key | Values |
|---|---|
| `name` | Required. The name of a built-in rule changes it; another name adds a rule. |
| `regex` | The expression, required for your own rules. The secret is the group named `v`, `d`, `s`, `od` or `os`, else the whole match. |
| `ignore` | An expression: a secret it finds is left in clear. `""` ignores none. The built-in rules ignore the references and placeholders such as `$NAME`, `<name>` or `***`. |
| `enabled` | `false` turns the rule off. |

```toml
[secrets]
rules = [
  { name = "jwt", enabled = false },
  { name = "my-token", regex = "MYT-[0-9a-f]{32}" },
]
```

The built-in rules are `private-key`, `github-token`, `github-fine-grained-token`, `gitlab-token`, `aws-access-key`, `slack-token`, `stripe-key`, `openai-anthropic-key`, `google-api-key`, `npm-token`, `hugging-face-token`, `jwt`, `authorization-header`, `url-password`, `assignment`, `pass-assignment`, `secret-option` and `curl-user`. The **Secrets** section of the settings lists them all, on the left, each with a box to turn it off; the selected one shows on the right, with its whole expression and the values it ignores, and a button to reset a changed one. **Add rule** adds yours. An invalid rule is reported and ignored.

### `[ai]`

| Setting | Default | Values |
|---|---|---|
| `enabled` | `false` | `true` or `false`: the AI assistant. |
| `provider` | `""` | Default provider: the name of an `[ai.providers.<name>]` table. Empty for the first one in alphabetical order. `"@last-used"` for the one the last request was sent to. With `"@last-used"`, the chosen model is remembered too. |

Each `[ai.providers.<name>]` table describes a provider. Its name only has unaccented letters, digits, `-` and `_`.

| Key | Types | Values |
|---|---|---|
| `type` | all | `"claude-code"` or `"codex"` for the command of that name and its own account, `"openai"` or `"anthropic"` for an API in that format. Required. |
| `model` | all | Name of the model. Required for an API; a command has its own default. |
| `models` | all | Models offered in the panel besides `model`: one `[[ai.providers.<name>.models]]` table each, with `name` and `images` (`true` when the model reads images, `false` by default). No name twice. |
| `base_url` | API | Address of the API, in `https`. `http` is only accepted for this computer (`localhost`, `127.0.0.0/8`, `::1`). Without it, the public API of OpenAI or Anthropic. |
| `api_key_env` | API | Name of the environment variable holding the API key. Without it, the key comes from the system keychain. |
| `auth` | API | Header carrying the key: `"bearer"` (`Authorization: Bearer`) or `"x-api-key"`. Without it, `bearer` for `openai` and `x-api-key` for `anthropic`. |
| `headers` | API | Table of extra HTTP headers, sent in clear with each request. One of the same name as a header of Graphene replaces it. `{session_id}` in a value is replaced by an identifier of the conversation. `content-type`, `content-length`, `host`, `connection` and `transfer-encoding` are refused, and so are `authorization`, `x-api-key`, `api-key` and `cookie`, whose value is secret and goes in `secret_headers`. |
| `secret_headers` | API | Names of the HTTP headers whose value is secret, such as `["authorization"]`. The values are in the system keychain, typed in the settings, never in this file. A request stops when one is missing. With `authorization`, `x-api-key` or `api-key`, the API key is optional. |
| `command` | command | Path of the command, when it is not in the `PATH` of Graphene. |
| `preview` | all | `"auto"` (default) shows the content before it is sent to a remote provider, `"always"` to a local one too. |

An API key never goes in this file: an `api_key` key is reported and ignored. A provider with an invalid value or without a required key is ignored as a whole, or stays as it was when the file is reloaded.

These keys also have their controls in the **Assistant** section of the settings, which saves an API key to the system keychain and tests a provider.

For an API, the settings can also load the list of the models of the server (`GET <base_url>/models`, or `<base_url>/v1/models` for `anthropic`), with the key and the headers of a request.

```toml
[ai]
enabled = true
provider = "claude"

[ai.providers.claude]
type = "claude-code"

[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "<model>"

[ai.providers.work]
type = "anthropic"
model = "<model>"
api_key_env = "ANTHROPIC_API_KEY"

[[ai.providers.work.models]]
name = "<model>"
images = true

[ai.providers.work.headers]
x-session = "{session_id}"
```

## Update check

While `updates.check` is `true`, Graphene asks GitHub in the background whether a newer
release exists, at most once per `updates.interval`. It is the only network request
Graphene makes. When a newer release exists, a banner at the top of the window offers:

- **Open release**: opens the release page in your browser;
- **Ignore this version**: hides the banner for good, until an even newer release;
- **×**: hides it until the next launch.

A last check dated in the future, which a wrong system clock leaves behind, no longer
postpones the next check: Graphene treats it as if no check had happened and checks again
at the next launch.

## Restart after an update

When a newer version of Graphene is installed while a window or the
[quick terminal](quick-terminal.md) runs, a banner at its top says so within a minute, or
as soon as you come back to it: *Graphene 0.6.0 is installed*. It offers:

- **Restart**: reopens this window on the new version, with its size, tabs and panes; the
  other windows and the quick terminal follow;
- **×**: hides the banner until an even newer version is installed.

Several banners can show at once, stacked from the top of the window: the configuration errors, then the programs that stop with the window, then this one, then the update check above, which leaves out a release that is already installed. Closing one leaves the others.

The programs keep running through the restart, since they run in the
[background process](tabs-and-panes.md#closing-and-confirmation). In a window that says
*Programs in this window will stop when it closes* (the banner shows once you closed that
one), they stop instead, and the window only restarts from its own banner: a confirmation is asked when one still runs, as when you close the
window ([`window.on_close`](#window) set to `"stop"` skips it), then the tabs reopen with
new shells in their directories, whatever `window.startup` says.

You can also restart on demand, without waiting for a newer version: run `graphene --restart` from any terminal, or the **Restart Graphene** action of the command palette (no default shortcut; give one to the action `restart` in the keybindings). The background process is handed over to the current executable, and every window attached to it reopens with its tabs, panes and programs still running; windows kept in the background stay as they are. `graphene --restart` opens no window and takes no other option, apart from `--help`: with another one it prints an error and exits with code 2. Without a background process it opens a window, like `graphene` alone; if the handover fails it prints the reason and exits with code 1. From the palette, a window whose handover fails reopens alone on the existing process and the others stay open. A window whose programs run in its own process restarts itself, with the confirmation described above, and `graphene --restart` does not touch it.

This makes no network request and does not depend on `updates.check`. Graphene looks at the
executable it was started from: an AppImage downloaded under another name is not noticed,
and neither is an older version put back.

## Saved state

Graphene keeps a few files between launches: the last window size (for
`startup_mode = "remember"`), the result of the last update check, the actions
recently run from the command palette, the width of the
[help panel](getting-started.md#the-help-panel) and whether the first steps window was shown. The
`sessions/` subfolder holds one file per open window, rewritten while it runs and kept
after it closes for the next launch.

| System | State folder                                |
|--------|---------------------------------------------|
| Linux  | `~/.local/state/graphene/`                  |
| macOS  | `~/Library/Application Support/graphene/`   |

When `XDG_STATE_HOME` is set, `$XDG_STATE_HOME/graphene/` is used instead. Deleting the
folder is harmless.

## Logs

Graphene writes warnings and errors to its standard error. The `RUST_LOG` environment
variable sets the level (default `warn`), for example:

```bash
RUST_LOG=info graphene
```

Start Graphene from another terminal to see them.
