[Français](../fr/selection-and-clipboard.md) · [Español](../es/selection-and-clipboard.md) · [Deutsch](../de/selection-and-clipboard.md) · [Italiano](../it/selection-and-clipboard.md)

# Selection and clipboard

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

- [Selecting with the mouse](#selecting-with-the-mouse)
- [Copying](#copying)
- [What gets copied](#what-gets-copied)
- [Copy mode](#copy-mode)
- [Pasting](#pasting)
- [Dropping files](#dropping-files)
- [When a program uses the mouse](#when-a-program-uses-the-mouse)

## Selecting with the mouse

| Do this                      | With                                   |
|------------------------------|----------------------------------------|
| Select text                  | Left drag                              |
| Select a word                | Double click                           |
| Select a whole line          | Triple click                           |
| Select a rectangle (columns) | `Ctrl` + left drag (`Option` on macOS) |
| Extend the selection         | `Shift` + left click                   |

- Dragging past the top or bottom of a pane scrolls it.
- What counts as a word for a double click is set by `word_separators` in the
  [configuration](configuration.md#selection). By default a URL or a `host:port` is one
  word.
- To select a whole [command block](command-blocks.md#selecting-a-block), click its
  header line or status bar; `Shift` or `Ctrl` + click (`Cmd` on macOS) selects several.
- The selection stays while the program redraws the same text; it is cleared when you
  type, when you paste, or when the selected text changes.

At the prompt, you can also select your command line with the keyboard: see
[Input editor](input-editor.md).

## Copying

| Copy to                          | How                                          |
|----------------------------------|----------------------------------------------|
| The clipboard                    | `Ctrl+Shift+C` (or the `Copy` key), or **Copy** in the right-click menu |
| The primary selection (Linux)    | Automatic: releasing the mouse after a selection copies it there |

`Ctrl+Shift+C` never sends `Ctrl+C` to the program, even with nothing selected, so it
cannot interrupt a command by mistake.

Some Wayland desktops do not support the primary selection; the clipboard still works.

To paste a whole command block with its colors, or as a picture, use the
[export window](command-blocks.md#exporting-blocks).

With text selected, **Create a trigger**, below **Close pane** in the right-click menu, starts a
[trigger](triggers.md#creating-a-trigger-from-a-selection) that looks for its first line.

### Programs which copy text

A program can write to the clipboard (OSC 52): this is how Neovim or tmux copy, over SSH
too. Only the program of the active pane of a focused window may do it: otherwise nothing
is written. Reading the clipboard this way is always refused.

**Clipboard writes by programs**, in the **Selection** section of the settings
(`clipboard.program_write` in the [configuration](configuration.md#clipboard)), decides
what happens:

| Value               | Effect |
|---------------------|--------|
| **Allow** (default) | The text is copied |
| **Ask**             | A dialog shows the text and waits for your agreement |
| **Refuse**          | Nothing is copied, without a message |

A small note in the bottom right corner of the panes tells about each copied text and each
refused write, except with **Refuse**. The dialog works like the one before
[a paste of several lines](#pasting-several-lines): **Cancel** is highlighted when it
opens. It shows the first eight lines, with control and invisible characters written as
`<U+001B>`. While a box or a menu is open, a write which would need your agreement is
refused.

These notes stack, three at most, the newest at the bottom: a fourth one takes the place of
the oldest, and the same message is not shown twice. Each has an icon for its level. An
information, such as a copied text, closes after 5 seconds; an error, such as a refused
write, takes the error colors of the theme and closes after 10 seconds. A note under the
mouse stays, and its time resumes once the mouse leaves it. A click closes only that note.

Failures are told by the same error notes: a copy the system refuses, a paste or an address
left out because a box is open over the window, an address Graphene does not open, a
dropped path not inserted, a shell or an editor which does not start, the recent entries of
the command palette not saved, and a command of the [assistant](assistant.md) not inserted
or not run.

## What gets copied

Copied text is cleaned up so it pastes well:

- spaces at the end of each line are removed;
- indentation common to all lines is removed;
- there is no newline at the end, so pasting a copied command never runs it by
  itself.

A selection holding one image (see [Images and links](images-and-links.md)) also puts
the image on the clipboard, next to the text: pasting into an image editor or a chat
gives the image.

## Copy mode

Press `Ctrl+Shift+Y` (`Cmd+Shift+Y` on macOS), or pick **Copy mode** in the command
palette, to move a cursor over the output with the keyboard. The cursor starts on the
last visible line, or on the first line of the selected [block](command-blocks.md#selecting-a-block).

| Keys                                   | Move the cursor                     |
|----------------------------------------|-------------------------------------|
| Arrows, or `H` `J` `K` `L`             | One cell or one line                |
| `W` / `B` / `E`                        | Next word / previous word / end of word |
| `0` or `Home`, `$` or `End`, `^`       | Start / end of the line, first character |
| `PageUp` / `PageDown`                  | One page                            |
| `G` / `Shift+G`                        | Start / end of the block            |
| `[` / `]`                              | Previous / next block, on its first line |
| `/` or `Ctrl+Shift+F`                  | [Search](command-blocks.md#searching-the-history), to jump to a result |

| Keys                    | Select and copy                                        |
|-------------------------|--------------------------------------------------------|
| `V`                     | Select characters from the cursor, or stop selecting   |
| `Shift+V`               | Select whole lines                                     |
| `Ctrl+V`                | Select a rectangle                                     |
| `Shift` + arrows        | Select while moving                                    |
| `Y` or `Enter`          | Copy the selection and leave                           |

- A selection goes from where it started to the cursor, both included, and stays in the
  block. The other movements extend it. `Shift+V` or `Ctrl+V` changes the kind of a
  selection already started.
- A folded block's summary line stands for its whole hidden output.
- The copied text goes to the clipboard, [cleaned up](#what-gets-copied) like a mouse
  selection, and the pane goes back to the bottom. Without a selection, `Y` and `Enter`
  leave without copying.

- The cursor stays in its block: its command line, then its output. `[` and `]` jump to
  the previous or next block, which drops the selection.
- `Z` [folds](command-blocks.md#folding) or unfolds the block of the cursor and keeps the
  selection. A folded block is its command line and its summary line.
- `/`, `Ctrl+Shift+F` (`Cmd+F` on macOS) open the
  [search bar](command-blocks.md#searching-the-history), which then has the keyboard. It
  searches what the frozen screen holds, and the cursor goes to the current result: `Enter`
  and `Shift+Enter` move it from one to the next. A result in another block drops the
  selection, a result in a folded output is on its summary line. `Esc` closes the bar and
  leaves the cursor on the result, still in copy mode. If a search is already open when you
  enter the mode, the cursor starts on its current result. There is no search in a
  full-screen program.
- The screen is frozen: what the program prints meanwhile is shown when you leave.
- In a full-screen program (`vim`, `less`...), the cursor moves over the visible screen
  only: there is no block to jump to or to fold. Neither is there without shell
  integration, where the whole history is one block.
- The wheel scrolls without leaving; the next movement comes back to the cursor.
- To leave: `Esc`, a click, another pane or tab, resizing the pane, a menu, a dialog or
  another window. The pane goes back to the bottom.

The mouse selection is cleared when you enter the mode. The keys can be changed, like
those of the other [modes](keybindings.md#modes), in the `copy` mode.

## Pasting

| Paste                            | With                                         |
|----------------------------------|----------------------------------------------|
| The clipboard                    | `Ctrl+Shift+V`, `Shift+Insert` (or the `Paste` key), or **Paste** in the right-click menu |
| The primary selection (Linux)    | Middle click                                 |

When the program asks for it (most shells and editors do), the pasted text is marked as
a paste ("bracketed paste"), so the program does not run pasted lines one by one.

Control characters are removed from the pasted text, except tabs and line breaks, so the
program never takes a part of it as a key press. When some are removed, a small note in
the bottom right corner of the panes says so; it closes after 5 seconds, or when you click
it.

### Pasting several lines

A program which does not protect pastes runs each pasted line as it arrives. When the
text to paste holds a line break, even a single one at its end, and such a program would
receive it, Graphene asks first: the dialog shows the first eight lines and counts the
others. This covers the clipboard, the primary selection and **Insert** of the
[hints](hints.md#the-action-menu); snippets and the commands of the
[assistant](assistant.md) are not concerned.

| Key                       | In the dialog                       |
|---------------------------|-------------------------------------|
| `Enter`                   | Presses the highlighted button      |
| `Tab`, `Shift+Tab`, arrows | Move the highlight                  |
| `Escape`                  | Cancels                             |
| `Space`                   | Checks **Don't ask again**          |

**Cancel** is highlighted when the dialog opens, so `Enter` pastes nothing by itself: click
**Paste**, or move to it first. While input is
[broadcast](tabs-and-panes.md#broadcast), one dialog covers every pane. **Don't ask again**
takes effect when you paste; **Confirm multi-line pastes**, in the **Selection** section of
the settings (`clipboard.confirm_paste` in the
[configuration](configuration.md#clipboard)), brings the question back.

## Dropping files

Drop a file or a folder on the window to insert its path where you are typing. The path
is pasted, quoted for the shell when it needs it and followed by a space: nothing runs
until you press `Enter`. Several files give their paths one after the other.

- The path goes to the same panes as a paste: the active pane, or every pane of the tab
  while input is [broadcast](tabs-and-panes.md#broadcast).
- In an `ssh` session, the path is still that of your computer, which `scp` can use.
- While the [assistant panel](assistant.md#images) has the keyboard, the file is attached
  to the question instead.
- The drop is ignored while a dialog, a menu, the command palette, the settings, the
  export window, the search bar or the filter of a view takes the keyboard.
- A file whose name holds a control character (a line break, for instance) or is not
  valid UTF-8 is not inserted; the other files are.

## When a program uses the mouse

Some programs (`vim`, `htop`, `tmux`, `mc`...) use the mouse themselves. In their
screen, clicks, drags and the wheel go to the program, not to Graphene.

- Hold `Shift` to select, extend or right-click as usual anyway.
- To open a [link](images-and-links.md#clickable-links) there, `Ctrl` + click it (`Cmd` + click on macOS).
- `Ctrl` + wheel (`Cmd` on macOS) always changes the font size of the pane, it never goes to the
  program.
- In a full-screen program that does not use the mouse (`less`, `man`...), the wheel
  scrolls the program by sending it arrow keys.
- Clicks on a pane's title bar, on a block's header line, status bar or chevron, and on earlier
  command blocks are always Graphene's.
