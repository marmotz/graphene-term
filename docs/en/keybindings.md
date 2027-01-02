[Français](../fr/keybindings.md) · [Español](../es/keybindings.md) · [Deutsch](../de/keybindings.md) · [Italiano](../it/keybindings.md)

# Keyboard shortcuts

Every action below has a default shortcut, and every shortcut can be changed. The
[command palette](tabs-and-panes.md#command-palette) (`Ctrl+Shift+P`) lists all actions
with their current shortcut. Linux uses `Ctrl`,
macOS uses `Cmd`: see [macOS shortcuts](#macos-shortcuts).

- [Default shortcuts](#default-shortcuts)
- [macOS shortcuts](#macos-shortcuts)
- [Text fields](#text-fields)
- [Cheat sheet](#cheat-sheet)
- [Changing shortcuts](#changing-shortcuts)
- [Key sequences](#key-sequences)
- [Modes](#modes)
- [Key help](#key-help)
- [Keyboard protocols](#keyboard-protocols)
- [Action names](#action-names)

Shortcuts that only work while editing the command line are on the
[Input editor](input-editor.md) page; mouse gestures are on the pages of each feature.

## Default shortcuts

These are the shortcuts of Linux; macOS has [its own](#macos-shortcuts).

### Clipboard

| Keys                                  | Action                                     |
|---------------------------------------|--------------------------------------------|
| `Ctrl+Shift+C`, `Copy` key            | Copy the selection to the clipboard        |
| `Ctrl+Shift+V`, `Shift+Insert`, `Paste` key | Paste                                |
| `Ctrl+Shift+Space`                    | Label the targets on screen ([hints](hints.md)) |
| `Ctrl+Shift+Y`                        | Enter the [copy mode](selection-and-clipboard.md#copy-mode) |

### Scrolling and font size

| Keys                                  | Action                                                           |
|---------------------------------------|------------------------------------------------------------------|
| `Shift+PageUp` / `Shift+PageDown`     | Scroll up / down a page (the last block clicked, or the history) |
| `Shift+Home` / `Shift+End`            | Top / bottom of the history                                      |
| `Ctrl+=` or `Ctrl++`                  | Bigger font in the active pane                                   |
| `Ctrl+-` or `Ctrl+_`                  | Smaller font in the active pane                                  |
| `Ctrl+0`                              | Active pane back to the configured font size                     |
| `Ctrl+Shift+0`                        | Every pane back to the configured font size                      |
| `Ctrl` + mouse wheel (`Cmd` on macOS) | Bigger / smaller font in the pane under the mouse                |

Each pane has its own font size. A split starts at the size of the pane it comes from, a
new tab at the configured size.

At the prompt, `Shift+Home` and `Shift+End` select in the command line instead (see
[Input editor](input-editor.md)).

### Command blocks

| Keys                                      | Action                                              |
|-------------------------------------------|-----------------------------------------------------|
| `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` | Select the previous / next command block          |
| `Ctrl+Shift+Alt+C`                        | Copy the command of the selected (or last) blocks   |
| `Ctrl+Shift+Alt+O`                        | Copy the output of the selected (or last) blocks    |
| `Ctrl+Shift+Alt+S`                        | Export the selected (or last) blocks                |
| `Ctrl+Shift+Z`                            | Fold / unfold the selected (or last) blocks         |
| `Ctrl+Shift+M`                            | Mark the selected (or last) block, or remove its bookmark |
| `Ctrl+Shift+J` | Show the structured view of the selected (or last) block, or its text |
| `Ctrl+Shift+L` | Filter the output of the selected (or last) block, or show its text |
| `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown`   | Select the previous / next bookmarked block |
| List the bookmarked blocks of the pane    | `Ctrl+Alt+B`                                |
| Search the block history                  | `Ctrl+Alt+F`                                |
| Private pane, private tab: record nothing in the block history, or record again| `Ctrl+Alt+P`, `Ctrl+Shift+Alt+P`            |
| `Ctrl+Shift+Alt+Z`                        | Fold all finished blocks, or unfold them all        |

See [Command blocks](command-blocks.md).

### History search

| Keys                           | Action                                                       |
|--------------------------------|--------------------------------------------------------------|
| `Ctrl+Shift+F`                 | Open the search bar of the active pane, or give it the keyboard back; in the settings, go to the search field |
| `Enter` / `Shift+Enter`        | In the bar: go to the older / more recent match              |
| `Escape`                       | In the bar: close it                                         |

See [Searching the history](command-blocks.md#searching-the-history).

### Panes

| Keys                                         | Action                                     |
|----------------------------------------------|--------------------------------------------|
| `Ctrl+Shift+E`                               | Split the pane, new pane on the right      |
| `Ctrl+Shift+O`                               | Split the pane, new pane below             |
| `Ctrl+Shift+W`                               | Close the pane                             |
| `Ctrl+Shift+Left` / `Right` / `Up` / `Down`  | Focus the pane in that direction           |
| `Ctrl+Shift+Alt+Left` / `Right`              | Resize the pane toward the left / right    |
| `Ctrl+Shift+Alt+Up` / `Down`, or `Ctrl+Shift+Alt+PageUp` / `PageDown` | Resize the pane upward / downward |
| `Ctrl+Tab` / `Ctrl+Shift+Tab`              | Next / previous pane                       |
| `Ctrl+Shift+X`                               | Zoom the pane to the whole tab, or back    |
| `Ctrl+Shift+B`                               | Broadcast input to every pane of the tab, or stop |

Some desktops (Cinnamon, for example) use `Ctrl+Shift+Alt+Up` / `Down` for themselves:
the `PageUp` / `PageDown` variants do the same.

See [Tabs and panes](tabs-and-panes.md).

### Tabs

| Keys                                    | Action                |
|-----------------------------------------|-----------------------|
| `Ctrl+Shift+T`                          | New tab               |
| `Ctrl+Alt+W`                            | Close the tab         |
| `Ctrl+PageDown`                         | Next tab              |
| `Ctrl+PageUp`                         | Previous tab          |
| `Alt+1` ... `Alt+9`                     | Go to tab 1 to 9      |

`Alt+1` to `Alt+9` use the digit row of the keyboard on any layout (on AZERTY too,
without `Shift`). So do `Ctrl+0` and `Ctrl+Shift+0`; with `Ctrl+Shift`, the keypad digits
are the same shortcuts as the digit row.

### Application

| Keys            | Action                     |
|-----------------|----------------------------|
| `Ctrl+Shift+N`  | [New window](tabs-and-panes.md#windows) |
| `F11`           | [Full screen](tabs-and-panes.md#windows), or back |
| `Ctrl+Alt+U`    | [Reopen the closed tab or pane](tabs-and-panes.md#reopening-closed-tabs-and-panes) |
| `Ctrl+Shift+P`  | Command palette            |
| `Ctrl+Shift+S`  | [Snippets](snippets.md)    |
| `Ctrl+,`        | Settings window            |
| `Ctrl+Shift+F1` | [Help panel](getting-started.md#the-help-panel) |
| `Ctrl+Shift+A`  | [Assistant panel](assistant.md#the-panel), when on |
| `Ctrl+Shift+?`  | [Cheat sheet of the shortcuts](#cheat-sheet) |
| `Ctrl+Shift+Q`  | Quit Graphene              |

In the command palette, on an [SSH host](command-blocks.md#hosts-in-the-command-palette),
`Enter` opens it in a new tab, `Shift+Enter` in a pane to the right and `Alt+Enter`
(`Option+Enter` on macOS) in a pane below.

## macOS shortcuts

On macOS the `Cmd` shortcuts replace the `Ctrl` ones: the `Ctrl` keys they used go to the program running in the terminal. In `keybindings.toml` they are written with `Cmd` (`Cmd+Shift+P`); you can put the `Ctrl` shortcuts back there. `Cmd` is the Command key and `Alt` the Option key. `Copy`, `Paste`, `Shift+Insert` and the scrolling keys are kept.

| Keys | Action |
|---|---|
| `Cmd+C`, `Copy` | Copy the selection to the clipboard |
| `Cmd+V`, `Shift+Insert`, `Paste` | Paste |
| `Cmd+Shift+Space` | Label the targets on screen ([hints](hints.md)) |
| `Cmd+Shift+Y` | Enter the [copy mode](selection-and-clipboard.md#copy-mode) |
| `Shift+PageUp` / `Shift+PageDown`, `Shift+Home` / `Shift+End` | Scroll a page, or to the top / bottom of the history |
| `Cmd+=` / `Cmd++`, `Cmd+-` / `Cmd+_` | Bigger / smaller font in the active pane |
| `Cmd+0`, `Cmd+Shift+0` | Active pane / every pane back to the configured font size |
| `Cmd+Shift+Up` / `Cmd+Shift+Down` | Select the previous / next command block |
| `Cmd+Alt+C`, `Cmd+Alt+O` | Copy the command / the output of the blocks |
| `Cmd+Alt+S` | Export the blocks |
| `Cmd+Shift+Z`, `Cmd+Alt+Z` | Fold / unfold the blocks, or all finished blocks |
| `Cmd+Shift+M`, `Cmd+Alt+B` | Bookmark a block; list the bookmarked blocks |
| `Cmd+Alt+F`, `Cmd+Alt+P`, `Cmd+Shift+Alt+P` | Search the block history; private pane; private tab |
| `Cmd+Shift+Alt+Up` / `Cmd+Shift+Alt+Down` | Select the previous / next bookmarked block |
| `Cmd+Shift+J` | Structured view of a block, or its text |
| `Cmd+Shift+L` | Filter the output of a block, or show its text |
| `Cmd+F` | Search the pane's history |
| `Cmd+D`, `Cmd+Shift+D` | Split the pane, new pane on the right / below |
| `Cmd+W`, `Cmd+Alt+W` | Close the pane / the tab |
| `Cmd+Alt+Left` / `Right` / `Up` / `Down` | Focus the pane in that direction |
| `Ctrl+Cmd+Left` / `Right` / `Up` / `Down` | Resize the pane toward that direction |
| `Cmd+]` / `Cmd+[` | Next / previous pane |
| `Cmd+Shift+Enter` | Zoom the pane to the whole tab, or back |
| `Cmd+Alt+I` | Broadcast input to every pane of the tab, or stop |
| `Cmd+N` | New window |
| `Ctrl+Cmd+F` | Full screen, or back |
| `Cmd+Shift+T` | Reopen the closed tab or pane |
| `Cmd+T` | New tab |
| `Cmd+Shift+]` / `Cmd+Shift+[`, `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab |
| `Cmd+1` ... `Cmd+9` | Go to tab 1 to 9 |
| `Cmd+Shift+P`, `Cmd+Shift+S` | Command palette; [snippets](snippets.md) |
| `Cmd+,` | Settings window |
| `Cmd+Shift+F1`, `Cmd+?` | Help panel; cheat sheet of the shortcuts |
| `Cmd+Shift+A` | Assistant panel, when on |
| `Cmd+Q` | Quit Graphene |

`Cmd+H` and `Cmd+Alt+H` belong to the application menu of macOS. **Quit** in that menu closes the window like its close button, with the same [confirmation](tabs-and-panes.md#closing-and-confirmation); it shows no shortcut, `Cmd+Q` following your shortcuts. `Cmd+1` to `Cmd+9` and `Cmd+0` use the digit row on any layout. The [text fields](#text-fields) and the [input editor](input-editor.md#shortcuts-on-macos) use the editing keys of macOS. With the mouse, `Cmd` replaces `Ctrl`: `Cmd` + click opens a link where a program uses the mouse, adds or removes a block from the selection, or a pane from the broadcast set, and `Cmd` + wheel changes the font size. `Alt` (Option) + drag selects a rectangle; an `Alt` + click without a drag does not move the cursor of the prompt. `Ctrl` with the mouse is no longer a command of Graphene.

On screen (command palette, menus, settings, key help, tips and cheat sheet), Graphene
shows these shortcuts with the symbols printed on Mac keyboards, for Control, Option, Shift
and Command, in that order and without `+`, and the arrows as arrow signs. The filter of
the cheat sheet accepts both forms: the symbols or `Cmd+T`. `keybindings.toml` is always
written with the names (`Cmd+Shift+P`), never with the symbols.

## Text fields

The field of the [command palette](tabs-and-panes.md#command-palette), of the box that
renames a tab, names a bookmark or saves a layout, of the
[search bar](command-blocks.md#searching-the-history) and the values of a
[snippet](snippets.md#filling-the-parameters) are edited like a line of an editor. These keys cannot be changed, except the copy and paste shortcuts. In the search
bar, a shortcut you bound to one of these keys wins, and the copy shortcut copies the
selection of the terminal when nothing is selected in the field.

- A click places the caret; there is no selection with the mouse.
- `Left` / `Right` move the caret, by word with `Ctrl`. `Home` / `End`, like `PageUp` /
  `PageDown`, go to the start and the end.
- `Shift` with these keys selects, and `Ctrl+A` selects everything.
- `Backspace` / `Delete` erase the selection or a character, a word with `Ctrl`.
- `Ctrl+C`, `Ctrl+X`, `Ctrl+V` and your copy and paste shortcuts (`Ctrl+Shift+C`,
  `Ctrl+Shift+V`) copy, cut and paste. Without a selection, copying and cutting leave the
  clipboard as it is.

On macOS, the editing keys are those of the system, and the `Ctrl` keys do nothing
special:

- `Cmd+A`, `Cmd+C`, `Cmd+X` and `Cmd+V` select everything, copy, cut and paste.
- `Alt` (Option) with `Left` / `Right` moves by word, and with `Backspace` / `Delete`
  erases a word.
- `Cmd+Left` / `Cmd+Right` and `Cmd+Up` / `Cmd+Down` go to the start and the end.
- `Shift` with these arrows selects.

## Cheat sheet

`Ctrl+Shift+?` opens the [help panel](getting-started.md#the-help-panel) on the
**Keyboard shortcuts** page, the first entry of its menu, or closes it. The page lists
every action by group with its shortcuts as set now, the changes of `keybindings.toml`
included, then the keys of the [input editor](input-editor.md) at the prompt and those of
the command palette, which cannot be changed. An action without a shortcut says so: run
it from the command palette.

- The groups are folded when the page opens: click a heading to unfold or fold it, or
  use **Unfold all** and **Fold all**. A heading shows how many rows its group holds.
- Type in the filter field to keep the rows whose name or shortcut contains the text,
  case and accents aside: the groups with a result unfold, the others stay folded with
  a count of 0.
- **Edit** opens the **Keyboard** section of the settings window, to change them.

`Ctrl+Shift+?` is written `Ctrl+?` in `keybindings.toml` and in the command palette:
`Shift` is part of typing `?` (`Shift+/` in QWERTY, `Shift+,` in AZERTY).

On macOS the cheat sheet opens with `Cmd+?`.

## Changing shortcuts

Use the **Keyboard** section of the settings window (`Ctrl+,`): click **+** after
an action's shortcuts type its keys, then `Enter`, to add it, or remove one: one key makes a shortcut,
several make a [sequence](#key-sequences), `Esc` cancels. A sequence ending with `Enter`
can only be written in the file. A shortcut already used offers to replace it; one that
would both run an action and start a sequence can only be cancelled. The actions are
grouped (Tabs, Panes, Clipboard, Blocks, Scrolling and search, Font, Application), each
group folded when the section opens: click its heading to unfold or fold it, or use
**Unfold all** and **Fold all** at the right of the filter bar. A heading shows how many
actions its group holds. Type in the field above the list to keep only the actions whose
name contains the text, or click **Find a shortcut** and press a shortcut to see the
actions that use it: the groups with a result unfold, the others stay folded with their
count at (0), and clearing the filter gives back the groups unfolded before. Or edit
`keybindings.toml`, which sits next to the [configuration
file](configuration.md#file-locations):

```toml
[keybindings]
"Ctrl+Alt+T" = "new_tab"        # adds a shortcut; Ctrl+Shift+T still works
"Ctrl+Shift+W" = "none"         # removes a default shortcut
"F12" = "toggle_zoom"
```

- Each line maps **one shortcut** to **one action**. Your lines come on top of the
  defaults: a default shortcut stays unless you map it to something else or to
  `"none"`.
- `"none"` removes a shortcut: the key goes to the program running in the terminal, as
  if Graphene had no shortcut for it. Use it to give a key back to your shell or to an
  application.
- An action can have several shortcuts.
- An invalid shortcut or action name is reported in the error banner and ignored.
- The file has the same format as `config.toml`, with a `[keybindings]` header. Graphene
  creates it on the first launch, with the defaults documented in comments.
- Saved changes apply to the open windows without restarting.
- Shortcuts that were in the `[keybindings]` section of `config.toml` are moved to
  `keybindings.toml` automatically at startup. Entries already in `keybindings.toml`
  win over the moved ones.

The layouts and the profiles take shortcuts too, listed in their own group of the
settings: see [Profiles and layouts](profiles-and-layouts.md#shortcuts-palette-and-menu).

### Writing a shortcut

A shortcut is zero or more modifiers joined with `+`, then a key:

- **Modifiers**: `Ctrl`, `Shift`, `Alt`, `Super` (`Cmd` is another name for it: the Command key on macOS).
- **Key**: one character (`T`, `5`, `,`, `+`), or a key name:
  `Left`, `Right`, `Up`, `Down`, `PageUp`, `PageDown`, `Home`, `End`, `Insert`,
  `Delete`, `Backspace`, `Tab`, `Enter`, `Escape`, `Space`, `F1` to `F24`, `Copy`,
  `Paste`, `Cut`, `ContextMenu`, `PrintScreen`, `Pause`, `ScrollLock`.

Rules:

- Names are not case-sensitive, and letters match either case: `"Ctrl+Shift+t"` is
  `Ctrl+Shift+T`.
- For a character other than a letter, `Shift` is ignored, because your keyboard
  layout already uses it to type the character: write `"Ctrl++"`, not
  `"Ctrl+Shift+="`.
- `Alt` or `Cmd` (`Super`) + a digit matches the digit row on any keyboard layout.
- On a keyboard layout without Latin letters (Cyrillic, Greek...), a letter shortcut
  matches the key where that letter is on a US keyboard.

## Key sequences

A shortcut can also be a **sequence**: several shortcuts typed one after the other, written with a space between them.

```toml
[keybindings]
"Ctrl+A V" = "split_right"         # Ctrl+A, then V
"Ctrl+A R" = "switch_mode:resize"  # enters a mode
"Ctrl+Shift+T" = "none"            # frees the key so it can start a sequence
"Ctrl+Shift+T X" = "close_tab"
```

- While a sequence is being typed, its keys do not reach the program. A key that does not
  continue it cancels it and is dropped, and so does `Escape`. A modifier pressed alone
  changes nothing.
- A sequence left unfinished is given up after five seconds: change it with
  [`[keyboard] sequence_timeout_ms`](configuration.md), `0` waits forever.
- A shortcut cannot both run an action and start a sequence: to make `Ctrl+Shift+T` a
  prefix, set it to `"none"` first. A conflicting entry is reported and ignored.
- A sequence wins over the input editor and the search bar. `Escape` cannot be part of
  a sequence, and a space is written `Space`.
- The keys of a sequence are never [broadcast](tabs-and-panes.md#broadcast).

## Modes

A **mode** replaces the shortcuts with single keys until you leave it, to resize or move several times without repeating a prefix. Enter one with `switch_mode:<name>`, bound to a shortcut or a sequence. Only the `copy` mode is bound by default, to `Ctrl+Shift+Y`.

| Mode | Keys |
|---|---|
| `resize` | Arrows or `H` `J` `K` `L`: resize the pane; `=`: equalise; `Enter`: leave |
| `panes` | Arrows or `H` `J` `K` `L`: focus; `V` / `S`: split right / down; `X`: close; `Z`: zoom; `Tab`: next pane; `R`: resize mode; `Enter`: leave |
| `tabs` | `Left` `Right` or `H` `L`: previous / next; `Shift+Left` / `Shift+Right`: move; `T`: new; `W`: close; `N`: rename and leave; `1` to `9`: go to the tab and leave; `Enter`: leave |
| `scroll` | Arrows or `K` `J`: one line; `PageUp` `PageDown`: one page; `Home` `End`: top / bottom; `[` `]`: previous / next block; `Enter`: leave |
| `copy` | Arrows or `H` `J` `K` `L`, `W` `B` `E`, `0` `$` `^`, `Home` `End`, `PageUp` `PageDown`, `G` `Shift+G`: move the cursor of the [copy mode](selection-and-clipboard.md#copy-mode); `[`, `]`: jump to the previous or next block; `Z`: fold or unfold it; `/`, `Ctrl+Shift+F`: search, to jump to a result; `V`, `Shift+V`, `Ctrl+V`, `Shift` + arrows: select; `Y`, `Enter`: copy and leave |

The **Keyboard** section of the settings window lists the modes under the shortcuts. Unfold a
mode to add a key (**+**, or **Add a key for…** for something it does not run yet),
remove one (**×**) or tick **Leave after**. **New mode** creates your own, which you can
**Rename** (the `switch_mode:` entries follow) or **Delete** (the shortcuts and keys
entering it are removed). **Restore** gives a changed built-in mode its keys back.
The field at the top of the **Add a key for…** list filters it by name.
The first line of an unfolded mode holds the shortcuts and sequences that enter it: **+** adds one.

You can also change them, or declare your own, in `keybindings.toml`:

```toml
[modes.resize]
"Q" = "exit_mode"                  # adds a key to a built-in mode

[modes.git]                        # your own mode
"S" = "split_down, exit"           # runs, then leaves the mode
"R" = "switch_mode:resize"         # replaces the active mode
```

- A mode name uses unaccented letters, digits and `_`. A mode takes single shortcuts
  only, never sequences.
- `"none"` removes a key from a built-in mode.
- `Escape` always leaves the mode. A key without a binding does nothing and does not
  reach the program.
- The mode stays when you change pane. It is left when the window loses the keyboard, a
  dialog, menu or palette opens, or a reload removes it.

## Key help

While a sequence is being typed or a mode is active, a badge in the bottom right corner
of the panes shows the keys typed or the name of the mode. After half a second, a list at
the bottom shows the keys that can follow and what they run. Change the delay with
[`[keyboard] key_hints_delay_ms`](configuration.md); `0` shows the list at once.

## Keyboard protocols

Some programs ask the terminal for a richer keyboard encoding, which tells apart keys
that the classic encoding mixes up (`Tab` and `Ctrl+I`, `Enter` and `Ctrl+M`,
`Escape` and `Ctrl+[`, `Ctrl+Shift` + a letter) and can report key releases. Graphene
supports both protocols in use:

- the **kitty keyboard protocol**, with all its options, asked for by Neovim, Helix,
  Kakoune and fish 4;
- xterm's **modifyOtherKeys**, levels 1 and 2, asked for by Vim and Emacs.

There is nothing to set: a protocol is on only while the program that asked for it
runs, and the other programs get the classic encoding. When a program turns both on,
the kitty protocol wins. With [broadcast](tabs-and-panes.md#broadcast), each pane gets
the key in the protocol its own program asked for.

What Graphene keeps for itself:

- **Graphene shortcuts** stay Graphene's, even in a program that turned a protocol on.
  To give a key to the program, remove the shortcut with `"none"` (see
  [Changing shortcuts](#changing-shortcuts)).
- **At the prompt**, the [input editor](input-editor.md) keeps its keys even when the
  shell (fish 4) turned the kitty protocol on. Only the keys it passes on to the shell
  are encoded in the protocol.
- **Key releases** are sent only to a program that asked for them, and only for keys
  whose press went to that program, to the pane that got the press. A key taken by
  Graphene sends no release, and neither does a key still held when the window loses
  the keyboard.

The state of `Caps Lock` and `Num Lock` is not reported to programs.

## Action names

| Action                                   | What it does                                      |
|------------------------------------------|---------------------------------------------------|
| `copy`                                   | Copy the selection to the clipboard               |
| `paste`                                  | Paste from the clipboard                          |
| `hints`                                  | Label the targets on screen                       |
| `copy_mode`                              | Enter the copy mode |
| `copy_left`, `copy_right`, `copy_up`, `copy_down`, `copy_word_next`, `copy_word_previous`, `copy_word_end`, `copy_line_start`, `copy_line_end`, `copy_first_non_blank`, `copy_page_up`, `copy_page_down`, `copy_block_start`, `copy_block_end` | Move the cursor of the copy mode (in the `copy` mode) |
| `copy_select`, `copy_select_lines`, `copy_select_block` | Start or drop a selection of characters, lines or a rectangle in the copy mode |
| `copy_extend_left`, `copy_extend_right`, `copy_extend_up`, `copy_extend_down` | Move the cursor of the copy mode, selecting |
| `create_trigger`                         | Open the trigger editor on the selected text (no default shortcut) |
| `scroll_page_up`, `scroll_page_down`     | Scroll a page                                     |
| `scroll_line_up`, `scroll_line_down`     | Scroll one line |
| `scroll_to_top`, `scroll_to_bottom`      | Top / bottom of the history                       |
| `font_size_increase`, `font_size_decrease`, `font_size_reset`, `font_size_reset_all` | Font size |
| `previous_block`, `next_block`           | Select the previous / next command block          |
| `select_all_blocks`, `clear_block_selection` | Select all blocks / deselect them (no default shortcut) |
| `rerun_block`                            | Run the command of a block again (no default shortcut) |
| `ssh_reconnect`                          | Reconnect a dropped SSH connection (no default shortcut) |
| `watch_block`, `stop_watch`              | Run a block again on each file change / stop (no default shortcut) |
| `copy_command`, `copy_output`            | Copy a block's command / output                   |
| `export_block`                           | Open the export window                            |
| `compare_blocks`                         | Compare the outputs of the two selected blocks (no default shortcut) |
| `compare_previous`                       | Compare a block with the previous run of its command (no default shortcut) |
| `mark_for_compare`, `compare_with_marked` | Mark a block / compare another one with it (no default shortcut) |
| `toggle_fold`, `toggle_fold_all`         | Fold a block / all blocks                         |
| `toggle_structured_view` | Show a block output as structured data, or as text |
| `toggle_filter` | Filter a block output, or show it as text |
| `toggle_bookmark`, `previous_bookmark`, `next_bookmark` | Mark a block / move between bookmarks |
| `name_bookmark` | Name a bookmark (no default shortcut) |
| `open_search`                            | Open the history search bar                       |
| `open_history`                           | Search the [block history](command-blocks.md#history-window) |
| `split_right`, `split_down`              | Split the pane                                    |
| `close_pane`                             | Close the pane                                    |
| `focus_pane_left`, `focus_pane_right`, `focus_pane_up`, `focus_pane_down` | Focus a neighbour pane |
| `resize_pane_left`, `resize_pane_right`, `resize_pane_up`, `resize_pane_down` | Resize the pane |
| `next_pane`, `previous_pane`             | Cycle through the panes of the tab                |
| `toggle_zoom`                            | Zoom the pane, or back                            |
| `toggle_broadcast_all`                   | Broadcast input to every pane of the tab, or stop |
| `toggle_pane_private`                    | Record nothing of the pane in the block history, or stop |
| `toggle_tab_private`                     | Record nothing of the tab in the block history, or stop |
| `equalise_panes`                         | Give all panes of the tab the same size (no default shortcut) |
| `detach_pane`                            | Move the pane to a new tab (no default shortcut)  |
| `move_tab_to_new_window`                 | Move the tab to a new window (no default shortcut) |
| `move_tab_to_window`                     | Move the tab to another window (no default shortcut) |
| `new_window`                             | Open another window in the folder of the active pane |
| `toggle_fullscreen`                      | Fill the screen with the window, or back          |
| `toggle_presentation_mode`               | Turn the [presentation mode](tabs-and-panes.md#presentation-mode) on or off (no default shortcut) |
| `reopen_closed`                          | Open the last closed tab or pane again            |
| `new_tab`, `close_tab`                   | Open / close a tab                                |
| `rename_tab`                             | Rename the tab (no default shortcut)              |
| `tab_color_red`, `tab_color_green`, `tab_color_yellow`, `tab_color_blue`, `tab_color_magenta`, `tab_color_cyan` | Color the active tab (no default shortcut) |
| `tab_color_custom`                       | Ask for a `#rrggbb` color of the active tab (no default shortcut) |
| `tab_color_default`                      | Remove the color of the active tab (no default shortcut) |
| `tab_icon_shell`, `tab_icon_editor`, `tab_icon_ssh`, `tab_icon_docker`, `tab_icon_kubernetes`, `tab_icon_git`, `tab_icon_python`, `tab_icon_rust`, `tab_icon_javascript`, `tab_icon_java`, `tab_icon_database`, `tab_icon_build`, `tab_icon_packages`, `tab_icon_files`, `tab_icon_pager`, `tab_icon_monitor`, `tab_icon_network`, `tab_icon_assistant`, `tab_icon_program` | Give the active tab an icon (no default shortcut) |
| `tab_icon_automatic`                     | Go back to the icon of the program (no default shortcut) |
| `new_tab_group`                          | Put the active tab in a new group (no default shortcut) |
| `remove_tab_from_group`                  | Take the active tab out of its group (no default shortcut) |
| `rename_tab_group`                       | Rename the group of the active tab (no default shortcut) |
| `collapse_tab_group`                     | Collapse the group of the active tab (no default shortcut) |
| `ungroup_tabs`                           | Dissolve the group of the active tab (no default shortcut) |
| `tab_group_color_red`, `tab_group_color_green`, `tab_group_color_yellow`, `tab_group_color_blue`, `tab_group_color_magenta`, `tab_group_color_cyan` | Color the group of the active tab (no default shortcut) |
| `tab_group_color_custom`                 | Ask for a `#rrggbb` color of the group of the active tab (no default shortcut) |
| `next_tab`, `previous_tab`               | Cycle through the tabs                            |
| `move_tab_left`, `move_tab_right`        | Move the tab one place, or out of or into a group; nothing at the edge (no default shortcut) |
| `go_to_tab_1` ... `go_to_tab_255`        | Go to a tab by its number                         |
| `command_palette`                        | Open the command palette                          |
| `open_settings`                          | Open the settings window                          |
| `toggle_help`                            | Open or close the help panel                      |
| `toggle_assistant`                       | Open or close the assistant panel, when on        |
| `assistant_explain`                      | Ask the assistant to explain a block or the selection |
| `assistant_fix`                          | Ask the assistant to fix a failed command         |
| `assistant_suggest`                      | Ask the assistant for a command                   |
| `show_shortcuts`                         | Open or close the cheat sheet of the shortcuts    |
| `show_welcome`                           | Open the help panel on the welcome page |
| `show_onboarding`                        | Open the first steps window             |
| `changelog`                              | Open the help panel on the version log, the whole history (no default shortcut) |
| `restart`                                | Restart Graphene, keeping the programs (no default shortcut) |
| `quit`                                   | Quit Graphene                                     |
| `quit_quick_terminal`                    | Quit the quick terminal, from its own window only (no default shortcut) |
| `open_layout:<name>` | Open the layout `<name>` in new tabs |
| `new_tab_profile:<name>` | Open a tab with the profile `<name>` |
| `split_right_profile:<name>`, `split_down_profile:<name>` | Split the pane, the new one with the profile `<name>` |
| `save_layout` | Save the window as a layout |
| `none`                                   | Remove the shortcut                               |
