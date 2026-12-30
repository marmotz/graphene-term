[Français](../fr/input-editor.md) · [Español](../es/input-editor.md) · [Deutsch](../de/input-editor.md) · [Italiano](../it/input-editor.md)

# Input editor

At the shell prompt, Graphene lets you edit your command line like in a text editor:
click to move the cursor, select with the keyboard, replace a selection by typing.

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

- [When it is available](#when-it-is-available)
- [Shortcuts at the prompt](#shortcuts-at-the-prompt)
- [Shortcuts on macOS](#shortcuts-on-macos)
- [Selecting and replacing](#selecting-and-replacing)
- [Input methods (IME)](#input-methods-ime)
- [Limits](#limits)

## When it is available

The input editor works at the prompt of zsh, bash or fish started by Graphene with its
[shell integration](command-blocks.md#shell-integration). It is off while a command
runs, inside full-screen programs, and in shells without the integration: there, every
key goes to the program as in any terminal.

Your shell keeps full control of the command line: completion (`Tab`), history
(`Up` / `Down`) and your own key bindings behave as usual.

## Shortcuts at the prompt

| Keys                            | Action                                        |
|---------------------------------|-----------------------------------------------|
| Left click in the command line  | Move the cursor there                         |
| `Ctrl+Left` / `Ctrl+Right`      | Start of the previous / next word             |
| `Ctrl+Backspace` / `Ctrl+Delete` | Erase the word before / after the cursor     |
| `Home` / `End`                  | Start / end of the line                       |
| `Ctrl+Home` / `Ctrl+End`        | Start / end of a multi-line command           |
| `Shift+Left` / `Shift+Right`    | Extend the selection by a character           |
| `Shift+Up` / `Shift+Down`       | Extend the selection by a line                |
| `Shift+Home` / `Shift+End`      | Extend the selection to the start / end of the line |
| `Ctrl+Shift+Left` / `Ctrl+Shift+Right` | Extend the selection to the start / end of a word |
| `Ctrl+A`                        | Select the whole command line                 |
| `Shift+Enter`                   | New line, without running the command         |

With several panes in the tab, `Ctrl+Shift+Left` / `Right` move the focus between panes
instead (see [Tabs and panes](tabs-and-panes.md#panes)).

At the prompt, `Ctrl+A` selects the command line instead of moving to its start as
shells usually do: use `Home` for that. These prompt shortcuts cannot be changed in the
configuration.

## Shortcuts on macOS

On macOS the prompt follows the editing keys of the system. The `Ctrl` keys (`Ctrl+A`,
`Ctrl+Left`...) are not taken: they go to the shell. Clicking, `Home` / `End`, `Shift`
with the arrows, `Home` or `End`, and `Shift+Enter` work as above.

| Keys                                        | Action                                             |
|---------------------------------------------|----------------------------------------------------|
| `Alt+Left` / `Alt+Right`                    | Start of the previous / next word                  |
| `Alt+Backspace` / `Alt+Delete`              | Erase the word before / after the cursor           |
| `Cmd+Left` / `Cmd+Right`                    | Start / end of the line                            |
| `Cmd+Up` / `Cmd+Down`                       | Start / end of a multi-line command                |
| `Alt+Shift+Left` / `Alt+Shift+Right`        | Extend the selection to the start / end of a word  |
| `Cmd+Shift+Left` / `Cmd+Shift+Right`        | Extend the selection to the start / end of the line |
| `Cmd+A`                                     | Select the whole command line                      |

`Alt` is the Option key. `Cmd+Shift+Up` / `Down` select command blocks, as everywhere in
the pane.

## Selecting and replacing

A selection in the command line is an ordinary selection: `Ctrl+Shift+C` copies it, and
on Linux it also fills the primary selection (middle-click paste). In fish, the blanks it
draws in front of the next lines of a multi-line command are not copied.

Typing, `Backspace`, `Delete`, `Ctrl+Backspace`, `Ctrl+Delete` or `Shift+Enter` over a
selection in the command line replaces it, as in an editor. A selection that reaches
the output above the prompt is not replaced: it is cleared and the key goes to the
shell as usual.

## Input methods (IME)

Graphene types through the input method of your system (fcitx5 or IBus on Linux, input
sources on macOS): Chinese, Japanese and Korean text, emoji, composed characters.

- **In a pane**, the text being composed is drawn at the cursor, underlined. At the
  prompt, the text to its right moves over to make room; in full-screen programs it is
  drawn over the screen. The candidate window opens where the composition starts.
- **Committed text** goes to the active pane, or to every pane while
  [broadcasting](tabs-and-panes.md#broadcast). At the prompt it replaces a selection in
  the command line, like typing. It never triggers a keyboard shortcut.
- **In the command palette**, the text being composed is shown after your search,
  underlined, and filters the list once committed.
- **In the [history search](command-blocks.md#searching-the-history) field**, the text
  being composed is shown in the field, underlined, and goes into it once committed. The
  candidate window opens there.
- **In the box asking for a name** (a tab, a bookmark, a layout), the text being composed
  is shown in the field, underlined, and goes into it once committed.
- **In the settings window**, text fields use the input method as well.

Moving the focus (another pane, the palette, the search bar, another window) drops the
text being composed. To type without the input method, turn off **Input method (IME)**
in the **Keyboard** section of the settings window, or set `ime = false` in
[`[keyboard]`](configuration.md#keyboard).

## Limits

- At a continuation prompt (`>`, after a line ended with `\` or an open quote in zsh or
  bash), the lines already entered can no longer be edited: `Ctrl+A` selects the current
  line only.
- A gray autosuggestion (fish, zsh-autosuggestions) is not part of your command line
  yet: a selection dragged over it may erase more than selected. Your shell's undo
  restores the line.
- On macOS, the system Bash (3.2) cannot run the input editor: the prompt behaves as
  in a plain terminal. Use zsh (the macOS default) or a newer Bash.
- The text being composed is not shown in the history search field, only the
  committed text. The rename tab box, dialogs and context menus ignore the input
  method.
- In the command palette, the caret stays after the text being composed.
