[Français](../fr/hints.md) · [Español](../es/hints.md) · [Deutsch](../de/hints.md) · [Italiano](../it/hints.md)

# Hints

The hint mode labels the URLs, file paths, identifiers and numbers shown on screen, so that you can
copy, open or insert one without the mouse.

## Entering the mode

Press `Ctrl+Shift+Space`, or choose **Label the targets on screen** in the
[command palette](tabs-and-panes.md#command-palette). The screen of the active pane is
frozen while the mode is on: programs go on running, and their output shows when you
leave. No key reaches the program or triggers a shortcut in the meantime.

`Escape` leaves the mode. A click, a change of pane or tab, a resize or a loss of focus of
the window leaves it too. Nothing happens when there is nothing to label, or in the
settings tab.

## Choosing a target

Each label is written in front of its target, never over it: the end of the line moves
to the right while the mode is on. The rest of the screen is dimmed, and a line at the
bottom of the pane (at the top when targets are down there) recalls the keys.

Type the letters of a label. The labels that no longer match disappear, and `Backspace`
erases a letter. The targets lowest on screen get the shortest labels. Once a label is
typed in full, the action menu opens under its target.

The letters of the labels are set by `alphabet` in the
[`[hints]` section](configuration.md#hints), and their colors by the
[theme](themes.md).

## The action menu

| Key      | Entry  | What it does                                                              |
|----------|--------|---------------------------------------------------------------------------|
| `c`      | Copy   | Copies the text to the clipboard and the primary selection                |
| `o`      | Open   | Opens links, URLs and files; shown only when every target can be opened   |
| `i`      | Insert | Pastes the text into the active pane only, even while input is broadcast  |

`Enter` copies. The arrows move in the menu, and `Escape` goes back to the labels.

## Selecting several targets

Type a label, then `Space` in the menu: the menu closes and the target stays checked.
`Space` after its label again unchecks it. Press `Enter` to open the menu for every
checked target; a label typed in full also adds its target to them. The texts are copied
or inserted separated by a space.

## What is detected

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
and **Open** opens them as a click does, at their line. The labels wait for the disk at
most 150 ms: past that, they are shown without the paths not checked yet.
