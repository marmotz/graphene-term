[Français](../fr/getting-started.md) · [Español](../es/getting-started.md) · [Deutsch](../de/getting-started.md) · [Italiano](../it/getting-started.md)

# Getting started

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

## First launch

Start **Graphene Term** from your applications menu, or run `graphene` from another
terminal.

A window opens with your usual shell (the one in `$SHELL`). On the first launch,
Graphene also writes its configuration file with every setting commented out (see
[Configuration](configuration.md)); you do not need to edit it to get started.

If your shell is zsh, bash or fish, Graphene sets up its
[shell integration](command-blocks.md#shell-integration) by itself: your dotfiles are
not modified.

## Five things to try

1. **Command blocks.** Run a few commands, for example `ls` then `false`. Each
   command and its output form a block with a colored bar on the left: green for
   success, red for failure, yellow while it runs. Click the bar to select the block,
   then press `Ctrl+Shift+Alt+O` to copy its output, or `Ctrl+Shift+Z` to fold it.
   See [Command blocks](command-blocks.md).
2. **The command palette.** Press `Ctrl+Shift+P`, type a few letters (`split`,
   `theme`, `tab`...) and press `Enter`. Every action is there, with its shortcut.
   See [Tabs and panes](tabs-and-panes.md#command-palette).
3. **Split the window.** Press `Ctrl+Shift+E` to split right, `Ctrl+Shift+O` to split
   down. Click a pane or use `Ctrl+Shift+Arrow` to move between them, and drag a
   pane's title bar to move it. See [Tabs and panes](tabs-and-panes.md).
4. **The settings window.** Press `Ctrl+,` to change the font, the cursor, the
   keyboard shortcuts and more. Changes apply at once. See
   [Configuration](configuration.md#settings-window).
5. **A theme.** Right click in the window, open **Themes** and pick one; or set it in
   the settings window. See [Themes](themes.md).

At the prompt, you can also click in your command line to move the cursor, and select
text with `Shift+Arrow` like in an editor: see [Input editor](input-editor.md).

## The help panel

This guide is built into Graphene. Press `Ctrl+Shift+F1`, or run **Help** from the
command palette, to open it in a panel on the right of the window; press it again to
close it. The panel opens on the page you read last, the index the first time.

- The tab bar and the panes make room on its left, like for a narrower window. Drag its
  left edge to change its width: between 280 points and 60 % of the window, always
  leaving 20 columns to the terminal. The width is remembered for the next time.
- The arrows at the top go back and forward through the pages you read; the menu next
  to them lists every page, after the [cheat sheet of the shortcuts](keybindings.md#cheat-sheet)
  (`Ctrl+Shift+?`) and the [version log](#the-version-log). The link at the bottom opens the page on GitHub.
- The sun or moon button next to the menu switches the panel between a light and a
  dark theme, for the panel only. It follows the terminal's theme until you pick one;
  your choice is remembered.
- The field below them searches every page of the guide as you type, without regard to
  case or accents (`ecran` finds `écran`), code included. The sections found replace
  the page, each under its page title: click one to open it at its heading, the matches
  highlighted. Click the field again to get the list back; empty it to see the page.
  The cross at the end of the field empties it.
- Links to another page of the guide open in the panel. Links to anything else (the
  guide in another language, the contributor documentation, a website) open in your
  browser.
- The panel takes the keyboard only once you click in it: the terminal keeps it until
  then. Clicked, `Escape` closes it and gives the keyboard back to the pane; a click in
  a pane gives it back too. The shortcuts of Graphene keep working.
- **Learn more** in the [settings window](configuration.md#settings-window) opens it in
  the terminal used last. It works in the [quick terminal](quick-terminal.md) too.
- In the [command palette](tabs-and-panes.md#command-palette), `F1` opens it at the
  section on the selected action.

The guide follows the language of the interface: English, French, Spanish, German or
Italian (French for `fr-CA`). The Spanish, German and Italian guides are translated by AI
and not reviewed yet.

## The first steps window

At the first launch, a **First steps** window opens over the terminal, in four steps:

- **Theme**: follow the system appearance or not, and pick the theme, or the light and
  dark ones.
- **Font**: the font family and its size.
- **Tips and assistant**: keep the [tips](#tips) and the
  [explanations of failed commands](command-blocks.md#failed-commands) or not, and, if
  you want the [assistant](assistant.md), set up a provider with the same form as in the
  **Assistant** section of the settings. Press **Test**, then **Save**: saving a provider
  turns the assistant on, and what is typed and not saved is lost when the window closes.
- **Key shortcuts**: the keys worth knowing, as they are set on your machine: the command
  palette, splitting, a new tab, the history search and the help.

The theme and font steps are the same settings as in the settings window. Each change is
written to `config.toml` at once and applied to the terminal behind the window, and a few
sample lines show the colors and the font. Skipping the window keeps what you changed.

- **Previous** and **Next** walk through the steps, and **Finish** closes the window on
  the last one. **Skip** or `Escape` close it at any step.
- **Open the help**, on the last step, closes the window and opens the
  [welcome page](welcome.md) in the help panel.

It opens once, in the first window or the first time the
[quick terminal](quick-terminal.md) shows, not when the quick terminal starts hidden.
If a box is already open, such as the choice of a layout at launch, it waits for it to
close. After an update that brings it, it opens once for you too.

Everyone goes through it once, and no setting turns it off. Open it again with **First
steps** in the command palette.

## The welcome page

The [welcome page](welcome.md) sums up the key features of Graphene in a few lines, each
with its shortcut and its page. Open it from the [first steps window](#the-first-steps-window),
from the page menu of the help panel, or with **Welcome page** in the command palette.

## The version log

After an update, the help panel opens by itself on the **Version log**, titled "What's
new since version X": what the new version brings since the last one you ran. It opens
once per update, in the first window (or the first time the
[quick terminal](quick-terminal.md) shows), and not at the first launch, when there is
no earlier version to compare with. It needs no network. Turn it off with
`updates.whats_new = false`, or **Show what's new after an update** in the **Updates**
section of the settings (see [Configuration](configuration.md#updates)).

Each version shows a summary of what changed: related changes are gathered in one line,
and the smallest ones are left out. **All changes on GitHub ›**, under a version, opens
its release page, which lists them all (in English).

The changes are grouped by kind, the new features first, each group with its own icon
and color: features, breaking changes, removals, deprecations, changes, performance,
security and fixes. Breaking changes sit on a tinted banner with a red edge, so that
you read them before going on. More than five fixes are folded to their count: click
the line to unfold them. **Learn more ›** under an entry opens the page of the guide
that explains it.

**See the full history**, under the changes, shows every version: the current one
unfolded, the others folded to a line with their date and the number of changes of each
kind; click a line to unfold it. Open the version log again, whole, from the page menu of
the help panel, with **Version log** in the command palette (the `changelog` action, with
no default shortcut), or with the **Version log** button under the **Updates** settings.
Its link at the bottom opens the full journal, in English, on GitHub.

## Tips

Now and then, a short tip shows in the bottom right corner of the panes when a feature
becomes useful: what it does, its shortcuts as they are set now, and **Learn more ›**,
which opens its page in the help panel. Each tip shows once, for every window and the
quick terminal; it stays until you close it with **×** or follow its link.

| Tip                         | Shows when                                                            |
|-----------------------------|-----------------------------------------------------------------------|
| Two programs side by side   | each tab still has a single pane five minutes after the window opened |
| Arrange your panes          | you split a pane for the first time                                   |
| Every command is a block    | a command runs longer than `notifications.command_threshold`          |
| Go straight to a tab        | you open a third tab                                                  |
| Search instead of scrolling | you scroll up more than three pages in a row                          |
| Every action in one place   | you use ten shortcuts without opening the command palette             |
| Hint mode                   | you enter the [hint mode](hints.md) for the first time                |

A tip waits while the command palette, a dialog, the first steps window
or the welcome page is open, and shows once it is closed. Turn the tips off with
`help.tips = false` (see [Configuration](configuration.md#help)), which also hides the
[explanations of failed commands](command-blocks.md#failed-commands).

## Command line options

| Command                            | What it does                                                         |
|------------------------------------|----------------------------------------------------------------------|
| `graphene`                         | Opens a window running your shell                                    |
| `graphene -e <program> [args...]`  | Opens a window whose first pane runs `<program>` instead of the shell |
| `graphene -E <program> [args...]`  | Like `-e`, but the window stays open once `<program>` ends, until a key is pressed |
| `graphene --columns <n> --lines <n>` | Opens the window sized to show a grid of `<n>` columns and `<n>` lines |
| `graphene --layout <name>`         | Opens a window with the layout `<name>` (see [Opening at launch](profiles-and-layouts.md#opening-at-launch)) |
| `graphene --import-theme <file> [--name <name>] [--replace]` | Saves the colors of a theme file of another terminal as a theme of yours, without opening a window (see [Importing a theme](themes.md#importing-a-theme)) |
| `graphene --no-restore`            | Opens a new window without restoring the saved session, and keeps it out of the session (see `window.startup` in [Configuration](configuration.md#window)) |
| `graphene --restore-session <file>` | Opens the window saved in `<file>`. Graphene runs it itself to reopen each window of a restored session, or to restart after an update; you do not need it by hand |
| `graphene --quick-toggle`          | Shows or hides the quick terminal, starting it if needed (see [Quick terminal](quick-terminal.md#show-and-hide-it)) |
| `graphene --quick-quit`            | Quits the quick terminal if it runs (see [Quick terminal](quick-terminal.md#quit-the-quick-terminal)) |
| `graphene --quick [--hidden]`      | Runs the quick terminal, hidden at start with `--hidden` (see [Quick terminal](quick-terminal.md#start-with-the-session)) |
| `graphene --restart`               | Restarts Graphene without stopping your programs: the background process is handed over to this executable and the attached windows reopen. Takes no other option (see [Restart after an update](configuration.md#restart-after-an-update)) |
| `graphene --version`               | Prints the version and exits                                         |
| `graphene --help`                  | Prints the command line options and exits                            |
| `graphene --prune-config [--yes]`  | Removes the settings this version does not know from the configuration file (see [Configuration](configuration.md#removing-unknown-settings)) |

An argument before `-e` or `-E` that is not one of these options is an error: Graphene prints a message and exits with code 2 instead of opening a window.

### Running a program with `-e`

`-e` takes everything after it as the program and its arguments:

```bash
graphene -e htop
graphene -e ssh my-server
graphene -e vim --clean notes.txt
```

- The program runs directly, without a shell, so it has no command blocks.
- When it exits, its pane closes; if it was the last pane, Graphene quits.
- New panes and tabs opened afterwards start your shell as usual.
- Options placed after `-e` belong to the program: `graphene -e less --version` runs
  `less --version`. `graphene -e` with nothing after it is an error.

### Keeping the window open with `-E`

`-E` works like `-e`, except that the window does not close when the program ends, so
its output can still be read:

```bash
graphene -E ls -la
```

- Once the program ends, the pane shows `Program ended (code 0). Press any key to
  close.` below its output, with the exit code (or the signal that killed it).
- Any key closes the pane, shortcuts included; a modifier alone (`Shift`, `Ctrl`, `Alt`,
  `Super`) does not. Scrolling and selecting with the mouse still work.
- Use `-e` for interactive programs and for tools that expect the window to close
  (application launchers, `$TERMINAL -e`); use `-E` to read what a command printed.
- Like `-e`, `-E` comes last. If both are given, the first one wins and the other is
  passed to the program.

### Window size in cells

`--columns` and `--lines` size the first window to hold that grid, whatever the font
and the `window` settings: `graphene --columns 120 --lines 40 -e htop`.

- Either one can be given alone; the other dimension keeps the configured size.
- The window opens unmaximized, and its size is not remembered for the next start
  (`window.startup_mode = "remember"`).
- The window manager may still refuse the size, a tiling one for instance.

## How programs recognise Graphene

Some programs adapt to the terminal they run in. Graphene sets these variables in the
environment of the programs of each pane:

| Variable               | Value                                          |
|------------------------|------------------------------------------------|
| `TERM_PROGRAM`         | `graphene`                                     |
| `TERM_PROGRAM_VERSION` | The version, as `graphene --version` prints it |
| `TERM`                 | `xterm-256color`                               |
| `COLORTERM`            | `truecolor`                                    |

A program that does not receive these variables, on a remote host reached over SSH for
instance, can ask the terminal itself with the XTVERSION query (`CSI > q`). Graphene
answers with its name and version, `graphene(<version>)`. In a tmux pane, tmux answers
instead.

## Next steps

- [Keyboard shortcuts](keybindings.md): the full list, and how to change them.
- [Configuration](configuration.md): every setting.
- [Selection and clipboard](selection-and-clipboard.md) and
  [Images and links](images-and-links.md).
