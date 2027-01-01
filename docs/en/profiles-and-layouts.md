[Français](../fr/profiles-and-layouts.md) · [Español](../es/profiles-and-layouts.md) · [Deutsch](../de/profiles-and-layouts.md) · [Italiano](../it/profiles-and-layouts.md)

# Profiles and layouts

A **profile** is a named set of settings for a pane: the program it starts, its
directory, its environment and its colors.

A **layout** is a named arrangement of tabs and splits, with what each of its panes starts.

- [Profile files](#profile-files)
- [Keys of a profile](#keys-of-a-profile)
- [Colors of a pane](#colors-of-a-pane)
- [Font of a pane](#font-of-a-pane)
- [Tab color of a profile](#tab-color-of-a-profile)
- [Default profile](#default-profile)
- [Automatic switching](#automatic-switching)
- [Editing in the settings](#editing-in-the-settings)
- [Saved sessions](#saved-sessions)
- [Layout files](#layout-files)
- [Opening a layout](#opening-a-layout)
- [Opening at launch](#opening-at-launch)
- [Shortcuts, palette and menu](#shortcuts-palette-and-menu)
- [Saving the window as a layout](#saving-the-window-as-a-layout)
- [Editing layouts in the settings](#editing-layouts-in-the-settings)

## Profile files

Each profile is one file of the `profiles` folder, next to `config.toml`
(`~/.config/graphene/profiles/` on Linux). Its name is the name of the file without
`.toml`. Every key is optional:

```toml
# profiles/prod.toml
command = ["ssh", "prod"]
cwd = "~/work/api"
theme = "gruvbox-dark"

[env]
AWS_PROFILE = "prod"

[font]
family = "JetBrains Mono"
size = 14

[colors]
background = "#3b0000"
```

## Keys of a profile

| Key | What it does |
|-----|--------------|
| `command` | Program run instead of your shell, then its arguments. Without it, your shell starts with its integration. |
| `cwd` | Starting directory, `~` for your home folder. Without it, the directory of the active pane. A directory that no longer exists gives its nearest parent. |
| `[env]` | Variables added to the environment of the program. |
| `theme` | Theme of the pane, by name: see [colors of a pane](#colors-of-a-pane). |
| `tab_color` | Color of the tabs whose active pane has this profile: `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` or `#rrggbb`. See [tab color of a profile](#tab-color-of-a-profile). |
| `[font]` | `family`, `size` (points from 6 to 72, or `"+2"` / `"-1"` relative to `font.size`), `line_height`, `letter_spacing`, `fallback`, and the `bold_*`, `italic_*` and `bold_italic_*` family and style. See [font of a pane](#font-of-a-pane). |
| `[colors]`, `[ui]` | Colors replacing those of the theme, with the keys of a [theme file](themes.md). |

A file is read key by key: a mistake is described in the banner at the top of the
window, with the file, the line and the key, and the rest of the profile applies.
Saving a profile reads it again: its colors apply at once to the open panes, its command,
directory and variables to the panes opened afterwards.

## Colors of a pane

`theme` and `[colors]` / `[ui]` change the grid and the title bar of the panes of the
profile: a red background for production, for instance. The tab bar, the banner, the
menus, the dialogs and the settings keep the theme of the window.

- `theme` names a built-in theme or a [theme of your own](themes.md#custom-themes).
  Without it, the profile starts from the theme of the window.
- `[colors]` and `[ui]` replace some colors of that theme, the others stay.
- A theme that does not exist is reported in the banner, and the pane keeps the theme of
  the window.

Saving the profile, its theme file or the configuration recolors the open panes at once.

## Font of a pane

`[font]` changes the font of the grid of the panes of the profile. The title bars and the
rest of the interface keep their font.

- `family` names the font of the grid. Without it, the pane uses `font.family`.
- `size` is a number of points, from 6 to 72, or a signed string such as `"+2"` or `"-1"`
  added to `font.size`. Without it, the pane uses `font.size`.
- `line_height` (1.0 to 2.0) and `letter_spacing` (-2 to 10 logical pixels) set the space
  between lines and between characters. Without them, the pane uses those of
  [`[font]`](configuration.md#font).
- `fallback` lists the families tried for the characters the font lacks. It replaces
  `font.fallback`, it does not add to it; `[]` removes the list for the pane.
- `bold_family`, `bold_style`, `italic_family`, `italic_style`, `bold_italic_family` and
  `bold_italic_style` choose the fonts of bold and italic text. Each key replaces that of
  [`[font]`](configuration.md#font) on its own; a key left out or empty keeps it.
- The [zoom of the pane](keybindings.md#scrolling-and-font-size) applies on top, and
  resetting it comes back to the size of the profile.
- Ligatures and `font.features` are those of `config.toml` for every pane.

Saving the profile or the configuration changes the font of the open panes at once.

## Tab color of a profile

`tab_color` colors the tab while a pane of the profile is its active one: the tab of your
production shell turns red, and goes back to its plain look when you focus another pane.

- The named colors are those of the theme of the window, not of the profile.
- A [color given to the tab](tabs-and-panes.md#tab-colors) wins over the profile's.
- [Automatic switching](#automatic-switching) rules change it like the rest of the look.

## Default profile

`profiles.default` names the profile of the panes opened without one: the first pane,
new tabs and splits. Pick it in the **Profiles** section of the
[settings window](configuration.md#settings-window), or in `config.toml`:

```toml
[profiles]
default = "work"
```

With `graphene -e <program>`, the program runs in the first pane instead of the
command of the profile, in the directory you launched it from; the variables of the
profile still apply.

## Automatic switching

Rules change the look of a pane after what runs in it: a red background while you are
`root` or on a production host, a larger font in your slides folder. Write them in
`config.toml`, each with a `profile` and a condition `when`:

```toml
# config.toml
[[profiles.rules]]
profile = "danger"
when = 'user == "root" || host ~ "prod*"'

[[profiles.rules]]
profile = "big"
when = 'dir ~ "~/slides/**" && !(command == "vim")'
```

| Field | What it holds |
|-------|---------------|
| `user` | Who the program in the foreground runs as, `root` under `sudo`. In an ssh session, the user you connected as. |
| `host` | The host of an [ssh session](command-blocks.md), without the user: both its `HostName` and the name you typed for it, such as an alias of `~/.ssh/config`. Only set there. |
| `dir` | The current directory, on the host in an ssh session. `~` at the start stands for the home directory there. |
| `command` | The program in the foreground, your shell at its prompt. In an ssh session, only while a command runs. |

- `==` and `!=` compare the whole value. `~` and `!~` match a pattern: `*` is any text,
  `?` one character. In `dir`, `*` and `?` stay within one directory and `**` crosses
  them: `~/slides/**` is that directory and everything below.
- `&&`, `||`, `!` and parentheses combine tests; `&&` binds tighter than `||`. Strings go
  between double quotes, `\"` and `\\` standing for a quote and a backslash.
- A test on a value the pane does not have is false, `!=` and `!~` included:
  `host != "prod"` is false on your machine, `!(host == "prod")` is true.
- A `host` test with `==` or `~` is true when either of the two names matches: after
  `ssh prod`, with `HostName 10.0.0.1`, both `host ~ "prod*"` and `host ~ "10.*"` apply.
  `!=` and `!~` are the opposite, true when neither matches. The names are only known
  with the [shell integration](command-blocks.md#ssh-sessions) active on the host, so not
  in the `off` mode.
- Only the appearance of the profile applies: theme, colors, font and tab color. A program that
  already runs keeps its command, directory and variables.
- When several rules match, they add up in the order of the file: the first one setting a
  value keeps it, the next ones set what is left, and the profile of the pane comes last.
- When no rule matches any more, the pane takes its own look back.

A condition that does not parse is reported in the banner with its column, and that rule
is ignored. Panes are checked shortly after they show output, at most once a second. On
macOS, a pane that does not run through the background server gives your shell as
`command`.

## Editing in the settings

The **Profiles** section of the [settings window](configuration.md#settings-window) edits
everything above without opening a file:

- **Default profile**, at the top.
- **Profiles**: the list on the left, with **New profile**, **Duplicate**, **Rename** and
  **Delete**; the fields of the selected profile on the right. A command is typed as one
  line, with quotes around a word holding spaces; an empty field removes its key. Renaming
  a profile updates the default profile, the rules, the layouts and the shortcuts naming
  it.
- **Rules**: one row each, with its profile and its condition, checked as you type. The
  arrows change their priority. A new rule is added once its condition is valid.

Changes are written to the files at once, keeping your comments.

## Saved sessions

A pane remembers its profile: [session restore](configuration.md#window) starts its
command and variables again, in the directory the pane was in. A window taken back
with its programs keeps them as they are.

## Layout files

Each layout is one file of the `layouts` folder, next to `config.toml`
(`~/.config/graphene/layouts/` on Linux). Its name is the name of the file without
`.toml`. It lists the tabs as `[[tab]]` tables:

```toml
# layouts/dev.toml
[[tab]]
title = "api"
active = true

[tab.split]
direction = "right"
ratio = 0.6

[tab.split.first]
profile = "server"

[tab.split.second.split]
direction = "down"

[tab.split.second.split.first]
command = ["npm", "run", "dev"]
cwd = "~/work/api/front"

[tab.split.second.split.second]
profile = "prod"
focus = true

[[tab]]
title = "notes"
[tab.pane]
cwd = "~/notes"
```

A tab holds one pane, `[tab.pane]`, or a split, `[tab.split]`. A split has a `first`
and a `second` side, each being a pane or a `split` of its own.

| Key | What it does |
|-----|--------------|
| `title` | Title of the tab. Without it, the automatic title. |
| `active` | The tab shown once the layout is open, else the first one. |
| `direction` | `"right"` puts `first` on the left, `"down"` puts it on top. |
| `ratio` | Share of `first`, between 0 and 1, 0.5 by default. A pane is never smaller than 10 columns by 3 lines. |
| `profile` | [Profile](#profile-files) of the pane, else the default one. |
| `command`, `cwd`, `[env]` | What the pane starts, replacing what its profile says. `command` is typed into your shell, which stays open once it ends. Without `cwd` here nor in the profile, the directory of the active pane; a directory that no longer exists gives its nearest parent. |
| `focus` | The pane with the keyboard in its tab, else the first one. |
| `color` | [Color](tabs-and-panes.md#tab-colors) of the tab: `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` or `#rrggbb`. Without it, that of the profile. |
| `icon` | [Icon](tabs-and-panes.md#tab-icons) of the tab: `shell`, `editor`, `ssh`, `docker`, `kubernetes`, `git`, `python`, `rust`, `javascript`, `java`, `database`, `build`, `packages`, `files`, `pager`, `monitor`, `network`, `assistant` or `program`. Without it, the automatic icon. |
| `group` | `name` of the `[[group]]` of the tab. The tabs of a group are brought next to each other. |
| `name`, `color`, `collapsed` | Of a `[[group]]`: the [group](tabs-and-panes.md#tab-groups) name, unique in the file, its color (written as for a tab; one is picked without it) and whether it opens collapsed. The group of the tab shown opens expanded. |

Tabs can also have a color, an icon and a group. A group is a `[[group]]` table, which
its tabs name:

```toml
[[group]]
name = "api"
color = "green"
collapsed = false

[[tab]]
group = "api"
color = "#aa3355"
icon = "docker"
[tab.pane]
```

A mistake is described in the banner when the layout is opened, and the rest of the
file applies.

## Opening a layout

Its tabs are added after the last one of the window, which shows the active one.
Nothing is closed and no program stops. A pane that cannot start is left out.

## Opening at launch

`window.startup` says what a launch opens. Choose it in the **Window** section of the
[settings window](configuration.md#settings-window) (the default layout in its **Layouts**
section), or in `config.toml`:

```toml
[window]
startup = "layout"

[layouts]
default = "dev"
```

- `"fresh"` (the default): a window with one pane.
- `"session"`: the windows of the last session, see [session restore](configuration.md#window).
- `"layout"`: the layout named by `layouts.default`. When it is not set, or cannot be
  read, the window opens with one pane and the banner says why.
- `"picker"`: a list asks what to open: the last session when there is one, a layout or
  an empty window. It is searched like the command palette; `Escape` keeps the empty
  window. With neither a session nor a layout, nothing is asked.

`graphene --layout <name>` opens the layout `<name>`, whatever `window.startup` says. It
cannot be combined with `-e`, `-E`, `--quick` or `--restore-session`.

A layout opened at launch takes the place of the empty pane of the window. The
[quick terminal](quick-terminal.md), `-e`, `-E` and `--no-restore` open no layout and
ask nothing.

## Shortcuts, palette and menu

Once profiles and layouts exist, run them from:

- the chevron next to the `+` of the tab bar (under it when the bar is on a side): a new
  tab of each profile, the default one first and marked, each layout, and **Save as
  layout**;
- the [command palette](tabs-and-panes.md#command-palette): **Open layout**, **New tab**,
  **Split right** and **Split down** for each profile, and **Save as layout**;
- a script, with [`graphene ctl`](remote-control.md#open-windows-tabs-and-panes):
  `new-tab --profile prod` or `open-layout dev`;
- a shortcut of yours, set in the **Layouts and profiles** group of the **Keyboard**
  section of the [settings window](configuration.md#settings-window), or in
  [`keybindings.toml`](keybindings.md#action-names):

```toml
[keybindings]
"Ctrl+Alt+P" = "new_tab_profile:prod"
"Ctrl+Alt+D" = "open_layout:dev"
```

A shortcut naming a profile or a layout that has no file is kept: pressing it says so in
the banner.

## Saving the window as a layout

The window is saved as it is: tabs, splits and their sizes, titles, the colors and icons
you gave, the groups, the active tab and panes, the directory and the profile of each pane. The programs running in the
panes are not saved: a pane starts its shell again, or the command of its profile.
A name already taken asks before the file is replaced.

## Editing layouts in the settings

The **Layouts** section of the [settings window](configuration.md#settings-window) edits layouts
without opening a file:

- **Default layout**, at the top: the one opened at launch with `window.startup = "layout"`.
- The list on the left, with **New layout**, **Save window…**, **Rename** and **Delete**.
  Renaming a layout updates the default layout and the shortcuts opening it.
- On the right, the tabs of the layout: add, rename, move and remove them, and choose the
  one shown when it opens.
- Above the preview, the color, icon and group of the tab. Type a name to make a group,
  then rename it, color it, make it open collapsed or ungroup its tabs.
- Below, a scaled preview of the tab. Click a pane to edit its profile, command, directory,
  variables and whether it is the active one; split it to the right or down, or remove it;
  drag a border to resize.

Changes are written to the file at once, keeping your comments. A file with a mistake is
shown with its errors and left untouched until you fix it by hand.
