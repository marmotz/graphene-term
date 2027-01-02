[Français](../fr/tabs-and-panes.md) · [Español](../es/tabs-and-panes.md) · [Deutsch](../de/tabs-and-panes.md) · [Italiano](../it/tabs-and-panes.md)

# Tabs and panes

A window holds tabs, and each tab can be split into panes, each running its own shell.

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

- [Tabs](#tabs)
- [Windows](#windows)
- [Panes](#panes)
- [Pane title bar](#pane-title-bar)
- [Moving panes with the mouse](#moving-panes-with-the-mouse)
- [Zoom](#zoom)
- [Command palette](#command-palette)
- [Closing and confirmation](#closing-and-confirmation)
- [Reopening closed tabs and panes](#reopening-closed-tabs-and-panes)

All shortcuts below are the defaults; see [Keyboard shortcuts](keybindings.md) to change
them.

## Tabs

| Do this                                | With                                             |
|----------------------------------------|--------------------------------------------------|
| Open a tab                             | `Ctrl+Shift+T`, or click `+` in the tab bar      |
| Open a tab of a profile, or a layout   | Click the chevron next to `+` ([profiles and layouts](profiles-and-layouts.md#shortcuts-palette-and-menu)) |
| Close the tab                          | `Ctrl+Alt+W`, middle click on the tab, or its `×` |
| Next / previous tab                    | `Ctrl+PageDown` / `Ctrl+PageUp` |
| Go to tab 1 to 9                       | `Alt+1` ... `Alt+9`                              |
| Show a tab                             | Click it                                         |
| Reorder the tabs                       | Drag a tab along the bar                         |
| Move the tab to a new window           | Drag the tab out of the window                   |
| Rename the tab                         | Double click on the tab, **Rename the tab** in its menu or in the command palette |
| Move the tab to another window         | **Move to window** in its menu, or the command palette ([windows](#windows)) |
| Tab menu (new tab, close, move, group, rename, color, icon, settings, themes, quit) | Right click on a tab |

The tab bar is always shown. Its first slot, a sliders icon, is not a tab: it opens the
[settings window](configuration.md#settings-window).
The tab bar's edge is set by `position` in the
`[tabs]` section of the [configuration](configuration.md#tabs): `"top"` (default),
`"bottom"`, `"left"` or `"right"`. On the left or right, the tabs are stacked.

[Comparison tabs](command-blocks.md#comparing-blocks) come after the other tabs. They are
clicked, closed and reached with the tab shortcuts as the others, but cannot be moved,
renamed or grouped, and have no tab menu. While one is shown, the panes are hidden and the
shortcuts acting on them do nothing.

A tab shows the title of its focused pane. Renaming it opens a box holding that title,
all selected: type the new one and press `Enter`, or `Escape` to leave it unchanged.
The name stays with the tab when it is moved, and the window title follows it. An
empty name goes back to the automatic title. The pane title bars keep their own
titles, and a pane moved to a new tab starts with the automatic title. The box is edited
with the [keys of a text field](keybindings.md#text-fields).

### Tab colors

Give a tab a color to find it among the others: right click the tab, then **Color**.

- **Red**, **Green**, **Yellow**, **Blue**, **Magenta** and **Cyan** are those of the
  [theme](themes.md): the tab follows a change of theme.
- **Other...** asks for a free color, written `#rrggbb`. An empty field removes the color.
- **Default** removes the color you gave: the tab takes that of the
  [profile of its active pane](profiles-and-layouts.md#tab-color-of-a-profile), if any.

The color tints the background of the tab, more strongly on the tab shown, and leaves the
title as it is: the tint is weakened when the title would get hard to read on it. A color
stays with its tab when the tab is moved, to another window too, and it is restored with
the session. [Layouts](profiles-and-layouts.md#layout-files) keep it too.

The [command palette](#command-palette) colors the active tab, and each of these actions
can be given a [shortcut](keybindings.md): none has one by default.

### Tab icons

Each tab shows, before its title, an icon of the program its active pane runs: a shell at
its prompt, an editor, `ssh`, containers (`docker`, `podman`), Kubernetes, `git`,
Python, Rust, JavaScript, Java, databases, build tools, package managers, file managers,
pagers, system monitors, network tools, AI assistants, or a gear for any other program.
The icon follows the focus from pane to pane. An `ssh` session at its prompt shows the
`ssh` icon when the pane has [command blocks](command-blocks.md) on the host.

To give a tab an icon of its own, right click it, then **Icon**. It stays whatever runs in
the tab, moves with it to another window and is restored with the session.
[Layouts](profiles-and-layouts.md#layout-files) keep it too. **Automatic** goes back to the icon of
the program. The [command palette](#command-palette) does the same on the active tab, and
each of these actions can be given a [shortcut](keybindings.md): none has one by default.

`icons = false` in the `[tabs]` section of the
[configuration](configuration.md#tabs), or **Program icons** in the settings window, turns
the automatic icons off: only the icons you picked are shown.

Elsewhere than on Linux, a pane running without the
[background process](#closing-and-confirmation) does not know the program it runs: its tab
keeps the shell icon. A [tmux](tmux.md) tab keeps its own mark, and only shows a second
icon when you picked one.

### Tab groups

Put tabs that belong together in a group, with a name and a color: right click a tab,
then **Add to group**, **New tab group**, and type the name. The same submenu adds the
tab to a group there is already. On a tab in a group, **Move to group** moves it to another
one, new or not, and **Remove from the group** takes it out.

The tabs of a group follow its label and have its color along their bottom edge in a bar at
the top or bottom of the window, along their outer edge in a side bar. Each tab keeps its own color
and icon.

| Do this                        | With                                                  |
|--------------------------------|-------------------------------------------------------|
| Collapse or expand the group   | Click its label                                       |
| Move the whole group           | Drag its label along the bar                          |
| Add a tab to the group         | Drag it between two of its tabs, or on its label      |
| Take a tab out of the group    | Drag it away from the other tabs of the group         |
| Rename the group               | Double click on its label                             |
| Group menu (rename, color, collapse, ungroup) | Right click on its label               |

A collapsed group only shows its label, with the number of its tabs, the
[notifications](configuration.md#notifications) you have not seen in them and the bar of a
[progress](#progress) in error. Going to one of its tabs, from the command palette or with
`Alt+1` ... `Alt+9`, expands the group: hidden tabs keep their numbers. Collapsing the
group of the tab shown goes to the nearest tab left; the last group with all the tabs
cannot be collapsed.

**Ungroup the tabs** removes the group and leaves its tabs where they are. A group goes
away with its last tab. Groups are restored with the session, and a tab moved to another
window takes its group along. [Layouts](profiles-and-layouts.md#layout-files) keep them too;
the session does not for [tmux](tmux.md) tabs.

The [command palette](#command-palette) acts on the group of the active tab: new group,
rename, color, collapse, ungroup and remove the tab from it. Each of these actions can be
given a [shortcut](keybindings.md): none has one by default.

## Windows

`Ctrl+Shift+N`, or **New window** in the [command palette](#command-palette), opens another
window whose shell starts in the folder of the active pane. From the
[quick terminal](quick-terminal.md), it opens an ordinary window.

The new window holds a single pane: [`window.startup`](configuration.md#window) is not
applied, windows kept in the background stay there and no saved session is reopened. It is
saved with the session like any other window.

`F11`, or **Toggle full screen** in the command palette, makes the window fill its screen,
without borders, and gives it back its size the second time. Full screen is not remembered:
the next launch opens the window as it was before. On macOS the shortcut is `Ctrl+Cmd+F`.

A tab can move to another window while its programs keep running. Right click the tab and
open **Move to window**, then choose **New window** or one of the other windows, named after their
active tab with their number of tabs. In the command palette, **Move tab to a new window**
and **Move tab to window…**, which lists the windows, act on the active tab. Neither has a
default shortcut.

You can also drag a tab out of the window. On X11, it becomes a window as soon as it leaves: your
desktop moves it with the pointer and places it where you drop it, snapping to the screen edges
included, and dragging the only tab of a window moves the window. Drop it on the tab bar of a
Graphene window to move the tab there, between the tabs where you drop it: the one it left to cancel, or another one. The dragged window
turns translucent over such a bar. A mark on the bar shows where it will go. On Wayland and macOS, the tab gets a window of its own when you
release it outside the window (the title bar counts as outside), and cannot be dropped onto another
one: use **Move to window**.

The tab keeps its splits, scrollback, command blocks, folds and bookmarks, and the window
that takes it shows it and comes to the front, where the system allows it. Moving the only
tab of a window to another one closes the window it leaves, without asking. The
conversation of the [assistant](assistant.md), the broadcast, unseen notifications and a
pending `-E` key press stay behind.

Some tabs cannot move, and are then offered nothing: tmux tabs and the tab controlling a
tmux session, those of the [quick terminal](quick-terminal.md), and those of a window
whose programs do not run in the background. **New window** is left out for a tab alone in
its window. A window of an older version of Graphene is not listed. If a tab cannot reach
its destination once it has left, it is kept in a
[background window](#closing-and-confirmation).
Releasing such a tab outside its window moves nothing.

## Presentation mode

**Toggle presentation mode**, in the [command palette](#command-palette) or the right-click
menu of a pane or a tab, makes the window easier to follow in a video or a shared screen,
and the same entry puts it back. It has no default shortcut: you can give
`toggle_presentation_mode` [your own](keybindings.md).

While it is on, the text of the panes is drawn at 150 % of its size, up to 72 points. Set
the percentage with [`presentation.text_size`](configuration.md#presentation), from 100,
which keeps the size, to 300. The zoom of a pane and the fonts of the
[profiles](profiles-and-layouts.md) stay in proportion, while the tab bar, the panels and
the menus keep their size. As when you zoom, the programs get fewer columns and lines.

The shortcuts and special keys you press are shown in a card at the bottom centre of the
panes, over anything else of the window: `Ctrl`, `Alt` (not on macOS) and `Super` (`Cmd`)
combinations, keys such as `Enter`, `Escape`, `Tab`, `Backspace`, the arrows or `F1`, and
the keys a shortcut, a key sequence or a [mode](keybindings.md#modes) takes. The card holds
the last four, draws each one as a keyboard key, with its symbol rather than its name where
keyboards print one (arrows, `Enter`, `Tab`, `Page Up`, the macOS modifiers), counts a repeated key (`×3`) and removes each one two seconds after its
last press. **What you type is never shown**, so a password cannot appear: neither letters,
digits, punctuation or `Space`, nor the characters composed with `AltGr`, `Ctrl+Alt`,
`Option` on macOS or a dead key. Set
[`presentation.show_keys`](configuration.md#presentation) to `false` to show no key.

The window also sends no [desktop notification](configuration.md#notifications), and the
badge of its icon does not go up. The tabs and panes still count what you have not seen,
the notifications held back by the
[rate limit](configuration.md#notificationsrate_limit) are dropped when the mode starts,
and none is sent afterwards: leaving the mode only brings the badge up to date. The other
windows keep notifying. Set
[`presentation.mute_notifications`](configuration.md#presentation) to `false` to keep the
notifications.

The secrets Graphene recognizes, such as keys, tokens and passwords, are drawn as bullets
(`•`) of the same width: in the panes (scrollback, running output and the line you type),
in the titles of the tabs, panes and window, in the command palette, the menus, the link
tooltips, the messages and the comparisons. A value recognized once is hidden wherever it
shows again in the window until you leave the mode. The [rules](configuration.md#secrets)
are the same as elsewhere, yours included. Only the display changes: **copying a masked
passage gives the real text**. Set
[`presentation.mask_secrets`](configuration.md#presentation) to `false` to mask nothing.

**Detection does not find every secret.** In particular:

- A secret is hidden only once it is recognized: the first characters of a token such as
  `ghp_…` show while you type it. From six characters on, such a beginning is remembered
  and stays hidden everywhere until you leave the mode.
- Only what is on screen and the 100 lines above it are read (up to 100 more to complete a
  wrapped line): what starts higher, or sits in a folded or hidden output, is not.
- A token cut short by a column of a structured view may not be recognized, and the
  explanation of a failed command is read line by line.
- Not masked: images, your user name, machine name and home folder, the dialogs (such as
  the preview of a paste or of a copy asked by a program) and the text fields (search,
  palette query, renaming), the [assistant](assistant.md) and the export window, which
  have their own masking.

The mode only concerns the window where you turn it on, and a short toast says it is on,
reminding you that detection has limits when secrets are masked.
It changes no setting and no zoom, so leaving it restores everything, and it is not
remembered at the next launch.

## Panes

| Do this                                | With                                             |
|----------------------------------------|--------------------------------------------------|
| Split, new pane on the right           | `Ctrl+Shift+E`                                   |
| Split, new pane below                  | `Ctrl+Shift+O`                                   |
| Close the pane                         | `Ctrl+Shift+W`, or `×` on its title bar          |
| Focus a pane                           | Click in it, or `Ctrl+Shift+Arrow`               |
| Next / previous pane                   | `Ctrl+Tab` / `Ctrl+Shift+Tab`                  |
| Resize the pane                        | Drag the divider between two panes, or `Ctrl+Shift+Alt+Arrow` |
| Give all panes the same size           | **Equalise panes** in the command palette        |
| Move the pane to a new tab             | **Move pane to a new tab** in the command palette, or drag it (see below) |

- A new pane starts in the current directory of the focused pane.
- A pane needs at least 10 columns and 3 rows: a split that would make it smaller does
  nothing.
- The panes that do not have the focus are slightly dimmed.
- At the shell prompt, `Ctrl+Shift+Left` / `Right` select words in the command line
  (see [Input editor](input-editor.md)); with several panes in the tab, they move the
  focus instead.

To move, split or resize several times in a row, or to manage tabs, bind a shortcut to the `panes`, `resize` or `tabs` [mode](keybindings.md#modes).

The windows of a tmux session can be tabs too: see [tmux sessions](tmux.md).

## Pane title bar

Every pane has a title bar at the top showing its title (set by the shell or the
running program, otherwise the current directory) and a `×` button. The bar is thin, a shade
lighter than the terminal (darker with a light theme). With several panes, the focused one has a frame in the accent color and a title
with more contrast than the others; a pane alone needs no mark. In a
[tmux window](tmux.md) there is no frame: the title, and the dimming of the other panes,
show the focused one. Clicks on the bar are handled by Graphene and never reach the
program in the pane.
In an [SSH session](command-blocks.md#ssh-sessions), the directory shown is the host's,
as `user@host:directory`.

| On the title bar   | Does                                  |
|--------------------|---------------------------------------|
| Click              | Focus the pane                        |
| Double click       | Zoom the pane, or back                |
| `×`                | Close the pane                        |
| Right click        | Pane menu                             |
| Drag               | Move the pane (see below)             |

The pane menu, also opened by a right click inside the pane, offers copy and paste, then
split, zoom and close, then settings, themes and quit (and, in the
[quick terminal](quick-terminal.md#quit-the-quick-terminal), quitting it). New tab and close
tab are in the menu of the tab. While a command is
[rerun on each change](command-blocks.md#rerunning-on-each-change), **Stop watching** comes
first. Right-clicked on a finished [command block](command-blocks.md), the menu also offers to
copy its command or output, and holds the other actions of the block in the **Block**,
**Data** and **Assistant** submenus; they act on the whole block selection when the clicked
block is part of it. Off a block, a selection still offers **Assistant**, and selected blocks
**Deselect all**. Where a program uses the mouse (see
[Selection and clipboard](selection-and-clipboard.md#when-a-program-uses-the-mouse)),
hold `Shift` while right-clicking inside the pane.

A padlock on a title bar marks a [private pane](command-blocks.md#private-panes-and-tabs), whose commands are not
recorded in the block history.

## Moving panes with the mouse

Drag a pane by its title bar and drop it:

- near an edge of another pane: it is placed on that side of it;
- in the middle of another pane: the two panes swap places;
- on a tab: it moves to that tab (hold it over a tab for a second to show that tab and
  drop it precisely);
- on `+` or the empty part of the tab bar: it moves to a new tab.

A translucent highlight shows where the pane will land. `Escape` cancels the drag.

## Zoom

`Ctrl+Shift+X`, or a double click on the title bar, makes the pane fill the whole tab;
the same again restores the layout. The other panes keep running meanwhile.

## Broadcast

`Ctrl+Shift+B` sends what you type and paste to every pane of the tab at once; the same
shortcut again stops it. Each pane handles the keys in its own state (prompt, running
program). Graphene shortcuts are never broadcast: they only act on the active pane.
Broadcast continues while a pane is zoomed.

`Ctrl`+click (`Cmd` on macOS) on a pane (or on its title bar) adds it to the broadcast set or removes it,
without focusing it. The first `Ctrl`+click also adds the active pane, so the broadcast
starts between the two panes; on a link, `Ctrl`+click still opens the link. `Ctrl`+drag (`Option` on macOS) still
makes a rectangular selection, except where the application captures the mouse.
In a tab with a single pane, there is nothing to broadcast to: `Ctrl`+click acts as anywhere else.

The title bar of a pane in the set is drawn in the theme color `ui.pane_broadcast` and
starts with `»` and the number of panes in the set.

## Progress

Programs that report their progress with the `OSC 9;4` sequence (as `winget`,
`systemd`, some build tools and package managers do, or any script printing
`\e]9;4;1;50\a`) get a thin progress bar on the bottom edge of the pane title bar and
of their tab (the tab follows its active pane). The bar is
drawn in the accent color, red after an error, yellow while paused; an unknown progress
shows a segment sliding along the bar. It disappears when the program clears it, when
the command ends, or after 15 seconds without news. `[window] progress = false` (see
[Configuration](configuration.md)) hides every progress bar.

An error and a pause can also be told apart without colors: after an error the filled
part is dashed, and while paused two notches cut it near its end (a very short one stays
full).

On Linux, the progress of the active tab also shows on the Graphene icon of the taskbar
or dock, where the desktop supports it (KDE Plasma, Ubuntu Dock, Dash to Dock, Plank,
and Cinnamon on X11). An error or a pause shows its value there; an unknown progress
shows no bar.

On macOS, it shows as a bar over the Graphene icon in the Dock, in the same colors as in
the window; an unknown progress fills the whole bar, dimmed. The counter of unseen
notifications stays visible above it.

## Command palette

`Ctrl+Shift+P` opens the command palette: every action with its shortcut, **Insert a snippet**,
your [snippets](snippets.md), the open tabs and panes, to jump to one,
the [SSH hosts](command-blocks.md#hosts-in-the-command-palette), to connect to one,
the [layouts and profiles](profiles-and-layouts.md#shortcuts-palette-and-menu), and
**Enter … mode** for each [mode](keybindings.md#modes), with the first shortcut bound to it.

- Type to filter. The search is fuzzy (`spr` finds "Split right") and ignores case,
  unless you type an uppercase letter.
- `Up` / `Down` to choose, `Enter` to run, `Escape` to close.
- The window behind the palette, the help panel included, is dimmed; a click there closes
  it.
- The typed text is corrected where the mistake is: move the caret, select, copy and
  paste with the usual [keys of a text field](keybindings.md#text-fields).
- The selected action shows what it does under its name. `F1`, or a click on `F1` at
  the bottom of the palette, opens its section of this guide in the
  [help panel](getting-started.md#the-help-panel); on a tab or a pane, this section.
- In the full palette, while the field is empty, the entries are listed in titled groups: **Recent**, the last
  five actions you ran at most, then **Tabs** (with the open tabs and panes), **Panes**,
  **Clipboard**, **Blocks**, **Scrolling and search**, **Font**, **Application**,
  **Snippets**, **Layouts and profiles**, **SSH hosts** and **Modes**. A recent action stays in its group
  too, and a group with nothing to show is left out.
- While you type, the list is flat, best match first, and recent actions win a tie.
  Recent actions are remembered between launches.
- The icon left of each entry gives its group.
- `Ctrl+Shift+S` opens the palette on the [snippets](snippets.md) only, like the
  **Insert a snippet** entry.

Actions without a default shortcut, such as **Equalise panes** and
**Move pane to a new tab**, are run from here (or given a shortcut, see
[Keyboard shortcuts](keybindings.md#changing-shortcuts)).

## Closing and confirmation

Closing a pane, a tab or the window while a program other than the shell is running in
it (an editor, the one [opened from a path](images-and-links.md#file-paths) included, `ssh`, a build...) asks for confirmation and names the program. When
only the shell is running, it closes at once. On macOS, closing asks only in a window
without the banner below; in a window with it, closing never asks.

On macOS, **Quit** in the application menu does the same as closing the window. Quitting
from the Dock, or by logging out, does not ask.

When the shell of a pane exits (`exit`, `Ctrl+D`), the pane closes; when the last pane
of the window closes, Graphene quits.

The programs of the panes run in a background Graphene process, started with the first
window, rather than in the window itself. Closing the window while one of them runs
asks what to do with them:

- **Keep in background** (the default, `Enter`): the window closes, its programs go on.
- **Stop all**: the window closes and its programs stop.
- **Cancel** (`Escape`): the window stays open.

Check **Don't ask again** (or press `Space`) to make the answer the
[`window.on_close`](configuration.md#window) setting: the next windows then do it
without asking. Set it back to `"ask"` in the settings window to get the dialog again.
When only shells are running, the window closes and they stop, whatever the setting.
Closing a pane or a tab always stops its programs. The quick terminal always stops
them too, since it starts over or quits.

If the window crashes, or was closed keeping its programs, they keep running. The next
launch of Graphene opens it again as it was: its size, tabs, panes, tab names folded blocks and bookmarks with their names, and in each pane
its screen, scrollback and command blocks, with its program still running. Full-screen
programs (an editor, `htop`) draw their screen again. Images come back too, those shown
from a temporary file or shared memory (`icat`) included; one printed while no window
was open comes back only if its file is still there. Each window that crashed opens in
a window of its own, and a pane whose program ended meanwhile is left out. Kept programs
live as long as your desktop session. The saved
session (`window.startup = "session"`) is then not restored. A launch with `-e` always opens
a new window.

Updating Graphene keeps them as well: the first window of the new version moves the
background process to the new version without stopping its programs, and takes back the
windows kept in the background. Windows of the previous version still open at that time
close and open again on the new version, with their panes and their programs still running;
the window you just launched can be one of them. To move them without launching another
window, click **Restart** in the [banner](configuration.md#restart-after-an-update) that each
shows once the new version is installed: the others follow. A window started from another
file than the one updated (an AppImage downloaded under another name) closes instead, and
comes back at the next launch. While the [quick terminal](quick-terminal.md) runs, ordinary windows leave its
tabs to it; if it crashed, the next window takes them back.

To restart Graphene on demand, keeping your programs, run `graphene --restart` or **Restart Graphene** in the command palette: every window attached to the background process reopens with its panes and programs still running, and the windows kept in the background stay as they are (see [Restart after an update](configuration.md#restart-after-an-update)).

While a window is kept in the background, an icon in the notification area (the menu
bar on macOS) says so.
Click it, or choose **Reopen** in its menu, to open Graphene, which takes those windows
back; **Stop all** stops their programs. The icon goes away with the last of them. On
macOS, click it to open its menu. On Linux it needs a panel that shows status icons (KDE, Cinnamon, Xfce, or GNOME with the
AppIndicator extension); without one, each window kept in the background raises a
notification with a **Reopen** button instead.

When
that process cannot be started, the window runs its programs itself and a banner at the
top says so: *Programs in this window will stop when it closes*. Click **×** to hide it.

When the cause is the folder Graphene shares with that process, the banner names it and
says why it is refused: *Programs will stop with this window, symbolic link refused:
/run/user/1000/graphene*. This folder must be a real folder that belongs to you:

- **symbolic link refused** or **not a folder**: delete the link or the file at that path;
- **folder of another user refused**: ask that user or an administrator to delete it, or
  start Graphene with `TMPDIR` set to a folder of yours when the path is in the temporary
  folder.

Then close every Graphene window and open it again: it creates the folder itself.

## Reopening closed tabs and panes

`Ctrl+Alt+U`, or **Reopen closed tab or pane** in the [command palette](#command-palette),
brings back what was closed last. On macOS the shortcut is `Cmd+Shift+T`. It works however
the tab or pane went away: a close button or shortcut, `exit`, `Ctrl+D` or
`graphene ctl close`.

It comes back with its layout, directories, profiles, font sizes and name, running new
shells: closing stopped its programs.

With the [block history](command-blocks.md#block-history) on, what each pane showed comes back
above its new shell, as real blocks that can be copied, folded and exported: the finished
commands, then the one that was running at the closing, followed by a separator line. It is
what the history holds: the commands of a private pane, excluded ones and those of an unlisted
SSH host do not come back, secrets stay masked, and the newest blocks up to the
[scrollback](configuration.md#scrollback) are shown. Folds and bookmarks are not restored.
Nothing is shown, and nothing asked, while the keychain is locked.

The restored output stays with a pane whose program keeps running: after its window was
[detached](#closing-and-confirmation) and taken back, its tab moved to another window or Graphene
[restarted](configuration.md#restart-after-an-update). It is then read from the history again, under
the same conditions: what was erased or purged meanwhile does not come back.

With the history off, as by default, the pane starts empty, with a line saying that turning it
on would keep the output.

- A tab returns to its place in the tab bar.
- A pane returns to its place in its tab. It opens in a new tab when that tab or all of its
  neighbours are gone, or when the window is now too small for it.
- A shell that had ended starts again in the last directory Graphene saw it in.

The last 10 closings of each window are kept, and forgotten when the window closes, so
closing the last tab loses them. The tabs and panes of [tmux sessions](tmux.md) are not
kept.
