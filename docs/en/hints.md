[Français](../fr/hints.md) · [Español](../es/hints.md) · [Deutsch](../de/hints.md) · [Italiano](../it/hints.md)

# Hints

The hint mode labels the URLs, file paths, identifiers and numbers shown on screen, so that you can
copy, open or insert one without the mouse.

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

## Entering the mode

Press `Ctrl+Shift+Space`, or choose **Label the targets on screen** in the
[command palette](tabs-and-panes.md#command-palette). The screen of the active pane is
frozen while the mode is on: programs go on running, and their output shows when you
leave. No key reaches the program or triggers a shortcut in the meantime.

`Escape` leaves the mode. A click, a change of pane or tab, a resize or a loss of focus of
the window leaves it too. Nothing happens when there is nothing to label, or in the
settings window.

## Choosing a target

Labels are small tags drawn over the screen, which does not move: each one sits in the free
space before its target, or in the margin, and covers the first characters only when text
is glued to it. The rest of the screen is dimmed. The first time, a tip explains the mode.

Type the letters of a label. The labels that no longer match disappear, and `Backspace`
erases a letter. Once a label is
typed in full, the action menu opens under its target.

Labels follow the alphabet from top to bottom (`a`, `b`, `c`...), with two letters for the last
ones when there are more than 26 targets. A line over the tab bar recalls the keys.

The colors of the mode are set by the
[theme](themes.md).

## The action menu

| Key      | Entry  | What it does                                                              |
|----------|--------|---------------------------------------------------------------------------|
| `c`      | Copy   | Copies the text to the clipboard and the primary selection                |
| `o`      | Open   | Opens links, URLs and files; shown only when every target can be opened   |
| `i`      | Insert | Pastes the text into the active pane only, even while input is broadcast  |

`Enter` copies. The arrows move in the menu, and `Escape` goes back to the labels.

**Insert** pastes nothing when the text holds [hidden characters](snippets.md#hidden-characters),
which a program may have printed to make it read differently: a note in the corner of the
panes says so and shows the part concerned, and a click closes it. **Copy** is not concerned.
A text of several lines may be [confirmed first](selection-and-clipboard.md#pasting-several-lines).

## Selecting several targets

A typed target turns green at once, and its menu opens under it. Type a label, then `Space` in the menu (or its **Check** entry): the menu closes, the target
and its label get a ✓ and the line over the tab bar counts the checked ones. Type the next
label and `Space` again. `Space` after a checked label unchecks it. Press `Enter` to open the
menu for every checked target; a label typed in full also adds its target to them. The texts
are copied or inserted separated by a space. Once a target is checked, the next ones typed get the ✓ at once.

## What is detected

Nothing is labelled on a prompt: of a command already run, only what you typed; of the
prompt being edited, nothing. This needs the [shell integration](command-blocks.md).

| Target    | Examples                                                         |
|-----------|------------------------------------------------------------------|
| Links     | Hyperlinks set by a program (OSC 8), and URLs in the text        |
| Paths     | Existing files, with or without `:line:column`                   |
| UUIDs     | `123e4567-e89b-12d3-a456-426614174000`                           |
| Addresses | IPv4, with or without a port, and IPv6                           |
| Git hashes | 7 to 40 hexadecimal digits with at least one letter             |
| Numbers   | 4 digits or more                                                 |
| Yours     | The `patterns` of [`[hints]`](configuration.md#hints)            |

Only the lines on screen are searched, folded output excluded.

Paths are detected like the [clickable file paths](images-and-links.md#file-paths): only
files that exist are labelled, none in a remote session or on the command being typed,
and **Open** opens them as a click does, at their line. Links which
[ask before opening](images-and-links.md#clickable-links) are gathered in a single box. The labels wait for the disk at
most 150 ms: past that, they are shown without the paths not checked yet.
