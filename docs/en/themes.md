[Français](../fr/themes.md) · [Español](../es/themes.md) · [Deutsch](../de/themes.md) · [Italiano](../it/themes.md)

# Themes

A theme sets the colors of the terminal (text, background, cursor, selection, the 16
ANSI colors) and of Graphene's interface (tab bar, pane borders, command palette,
banners).

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

- [Choosing a theme](#choosing-a-theme)
- [Built-in themes](#built-in-themes)
- [Following the system light/dark mode](#following-the-system-lightdark-mode)
- [Minimum contrast](#minimum-contrast)
- [Custom themes](#custom-themes)
- [Importing a theme](#importing-a-theme)
- [Theme editor](#theme-editor)
- [Theme file format](#theme-file-format)
- [Translucent background](#translucent-background)

## Choosing a theme

Any of these switches the theme at once:

- right click in the window, then **Themes**: pointing at a theme (or reaching it with
  the arrow keys) previews it in the terminal, and closing the menu without choosing one
  brings the colors back. When the themes do not all fit in the window height, the last
  row, **More...**, opens the next ones;
- the **Theme** section of the settings window (`Ctrl+,`);
- `name` in the `[theme]` section of the [configuration file](configuration.md):

  ```toml
  [theme]
  name = "gruvbox-dark"
  ```

The menu and the settings window write the same setting to the configuration file.

A [profile](profiles-and-layouts.md#colors-of-a-pane) can give some panes a theme of
their own.

## Built-in themes

| Name                      | Kind                 |
|---------------------------|----------------------|
| `graphene-night`          | dark (the default)   |
| `graphene-day`            | light                |
| `graphene-contrast-dark`  | dark, high contrast  |
| `graphene-contrast-light` | light, high contrast |
| `solarized-dark`          | dark                 |
| `solarized-light`         | light                |
| `gruvbox-dark`            | dark                 |
| `gruvbox-light`           | light                |
| `catppuccin-mocha`        | dark                 |
| `catppuccin-latte`        | light                |
| `dracula`                 | dark                 |
| `nord`                    | dark                 |
| `tokyo-night`             | dark                 |
| `one-dark`                | dark                 |
| `rose-pine`               | dark                 |
| `rose-pine-dawn`          | light                |
| `everforest-dark`         | dark                 |
| `kanagawa`                | dark                 |
| `ayu-dark`                | dark                 |
| `nightfox`                | dark                 |

In the two high contrast themes, the text and the ANSI colors reach at least 7:1 on the
background, except black in the dark one and white in the light one, which programs
mostly draw as backgrounds.

Their files are in the [themes/](../../themes/) folder of the repository, a good
starting point for your own.

## Following the system light/dark mode

Set both `light` and `dark` in the `[theme]` section:

```toml
[theme]
light = "graphene-day"
dark = "graphene-night"
```

Graphene then uses the `light` theme while your system is in light mode and the `dark`
theme otherwise, and switches as soon as the system mode changes. `name` is not used
while both are set; with only one of them set, `name` is used.

Graphene reads the system mode from the desktop settings portal
(`xdg-desktop-portal`), which most Linux desktops provide. Where it is not available,
the `dark` theme is used.

When your system also asks for more contrast, Graphene uses `graphene-contrast-light` or
`graphene-contrast-dark` instead of your two themes, and goes back to them once the
system no longer does. A theme you pick in the **Themes** menu or in the settings window for
the current mode wins over the high contrast theme until the next change of the system
appearance (light or dark, or contrast). This choice is not saved: after a restart, the
high contrast theme is back.

## Minimum contrast

A program can print text in colors that are hard to read on the background of your
theme. `minimum_contrast` in the `[theme]` section, or **Minimum contrast** in the
**Theme** section of the settings window, corrects such a text on screen:

```toml
[theme]
minimum_contrast = "readable"
```

| Value        | Minimum contrast                                        |
|--------------|---------------------------------------------------------|
| `"off"`      | none (the default): colors are drawn as they are        |
| `"readable"` | 4.5:1                                                   |
| `"strong"`   | 7:1                                                     |

The text color is moved toward white on a dark background, or toward black on a light
one, until it reaches the ratio; the background never changes. When no color reaches the
ratio, white or black is used. A text already contrasted enough keeps its color.

Some colors are left alone: a text written in the color of its background (hidden by the
program), box drawing, block and Powerline separator characters, and images. Inactive
panes stay dimmed. The interface (tabs, command palette, settings) and the
[exports](command-blocks.md#exporting-blocks) keep the colors of the theme. On a
[translucent background](#translucent-background), the ratio is measured against the
background color of the theme.

## Custom themes

A theme is a `.toml` file in the `themes` folder next to your configuration file:

| System | Themes folder                                         |
|--------|-------------------------------------------------------|
| Linux  | `~/.config/graphene/themes/`                          |
| macOS  | `~/Library/Application Support/graphene/themes/`      |

The file name, without `.toml`, is the theme name: `themes/my-theme.toml` is used with
`name = "my-theme"`, and it shows in the theme menu and the settings window.

- A theme file with the name of a built-in theme replaces it.
- A theme file only needs the colors it changes: every missing color comes from
  `graphene-night`.
- Saving the theme file in use applies it at once.
- An invalid color or an unknown key is reported in the banner and ignored; a
  name that matches no theme falls back to `graphene-night`.

To create or change a theme without editing its file by hand, use the
[theme editor](#theme-editor).

## Importing a theme

Graphene reads the theme files of iTerm2, Kitty, Alacritty and Ghostty, and saves their
colors as a [theme of yours](#custom-themes), from the [theme editor](#theme-editor) or
from the command line.

In the **Theme import** section, above the theme editor, **Import a theme…** opens a file dialog. The imported theme is shown
in the editor and the terminals take its colors, but nothing is written yet:

- Change any color, and the **Theme name** (first that of the file).
- **Save** writes the theme and adds it to the list, without selecting it: the terminals
  go back to the theme in use. **Cancel**, or closing the settings window, drops it.
- When a theme of yours has this name, **Replace** overwrites it, or type another name.
  The name of a built-in theme cannot be used.
- What the import left out is listed under the name.

On the command line:

```sh
graphene --import-theme ~/Downloads/Dracula.itermcolors
graphene --import-theme colors.toml --name my-theme
```

- An `.itermcolors` file is read as iTerm2, a `.toml` file as Alacritty, any other one as
  Kitty or Ghostty, according to its lines.
- The theme is named after the file, without its extension nor leading dots; `--name`
  gives it another name on the command line.
- It is not selected: [choose it](#choosing-a-theme) as any other theme.
- Only colors are read, not fonts nor shortcuts. The colors the file leaves out, and
  those of Graphene's interface, are derived from the others; change them in the
  [theme editor](#theme-editor).
- Only hexadecimal colors are read. The others (color names, OKLCH) are reported and
  replaced by derived ones, and included files (`include` of Kitty, `import` of
  Alacritty) are not read.
- On the command line, a theme of yours with the same name is only overwritten with
  `--replace`. The name of a built-in theme is refused: use `--name`.
- The file must set a background or a text color, and be 1 MiB at most.

The command prints the file it wrote. When nothing is imported, it prints why and exits
with code 1.

## Theme editor

The **Theme editor** sits at the bottom of the **Theme** section of the settings window
(`Ctrl+,`). **Theme to edit** picks the theme to change; it opens on the theme in use,
but any theme can be edited without switching to it.

- **Colors** are grouped as **Terminal colors**, **Normal ANSI colors**, **Bright ANSI
  colors** and **Interface colors**. Click a swatch to open a color picker; the color is
  written to the theme file when the picker closes. While you pick a color of the theme
  in use, the terminal shows it at once; for another theme, only the swatch changes.
- Next to each swatch, its **`#rrggbb` code** can be selected, copied, or replaced by
  typing or pasting a code (the `#` is optional). The color is written when the field
  loses focus (`Enter` or a click elsewhere); `Escape` drops the typed code.
- **Selected text** has a **Keep the text color** box: checked, selected text keeps its
  own color (`selection_foreground = ""`).
- **Built-in themes cannot be changed**: their swatches, **Rename** and **Delete** are
  disabled. Use **Duplicate** first; the copy becomes the theme in use and the edited
  theme.
- **Duplicate** and **Rename** ask for a **New name** (**Confirm** or `Enter`,
  **Cancel** or `Escape`). Renaming updates `name`, `light` and `dark` in the `[theme]`
  section wherever they named the old theme.
- **Delete** asks for confirmation, then removes the theme file; `name`, `light` and
  `dark` that named it go back to `graphene-night`.
- A name must not be empty, contain `/` or `\`, start with a dot, or be the name of an
  existing theme (built-in or yours).
- **Import a theme…** reads a theme of another terminal: see
  [importing a theme](#importing-a-theme).
- **Open the themes folder** opens the `themes/` folder of your configuration in the
  file manager, creating it when missing.

The editor only changes the keys you touch: comments and the rest of a hand-written
theme file are kept.

## Theme file format

Colors are written `"#rrggbb"`. A complete theme has these keys:

```toml
[colors]
foreground = "#d7dae0"
background = "#14161b"
cursor = "#82aaff"
cursor_text = "#14161b"          # text under a block cursor
selection_background = "#33508a"
selection_foreground = ""        # empty: selected text keeps its own color

[colors.normal]                  # ANSI colors 0 to 7
black = "#1c1f26"
red = "#f0717b"
green = "#9ed072"
yellow = "#e7c664"
blue = "#6cb6ff"
magenta = "#c792ea"
cyan = "#5fd7d7"
white = "#c8ccd4"

[colors.bright]                  # ANSI colors 8 to 15
black = "#5c6370"
red = "#ff8b92"
green = "#b5e890"
yellow = "#ffd982"
blue = "#8ecaff"
magenta = "#dcb0ff"
cyan = "#82eaea"
white = "#f2f4f8"

[ui]
tab_bar_background = "#0f1115"
tab_active_background = "#2a2e38"
tab_active_text = "#d7dae0"
tab_inactive_text = "#7f8590"
pane_border = "#2a2e37"
pane_broadcast = "#5fd7d7"       # title bars of the broadcast panes
palette_background = "#1c1f26"
palette_text = "#d7dae0"
palette_match = "#82aaff"        # matched letters in the command palette
palette_selection_background = "#2e3440"
banner_background = "#5c2a30"
banner_text = "#f2f4f8"
search_match_background = "#4a3f1c"    # search matches: scrollback, settings
search_current_background = "#7a5400"  # current scrollback search match
hint_label_foreground = "#101010"      # hint labels, then their targets
hint_label_background = "#ffc82e"
hint_target_background = "#3e361e"
hint_checked_background = "#33508a"    # checked hint targets
```

These are the values of `graphene-night`. The two `search_*` keys color the background of the
[history search](command-blocks.md#searching-the-history) matches and of the current
match; the text keeps its own color.

The four `hint_*` keys color the labels of the hint mode, their targets and the checked
targets. A theme that leaves them out gets dark labels on amber, targets tinted with
that amber over its `background`, and checked targets in its `selection_background`.

A theme that only changes the background:

```toml
[colors]
background = "#000000"
```

## Translucent background

`background_opacity` in the `[window]` section makes the background see-through, from
`0.0` (transparent) to `1.0` (opaque, the default):

```toml
[window]
background_opacity = 0.9
```

Only the default background becomes translucent: colored backgrounds drawn by
programs, the selection and the cursor stay opaque; block cards are tinted translucently, so the desktop shows through them. On Linux, it needs a compositor
(built into most desktops).
