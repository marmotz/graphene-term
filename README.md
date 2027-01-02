# Graphene Term

A modern, GPU-accelerated terminal emulator for Linux and macOS, written in Rust, with
command blocks, a mouse-friendly prompt, tabs and split panes.

[Website](https://graphene.marmotz.dev) · [Français](README.fr.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="site/src/assets/screenshots/en/overview-dark.png">
  <img alt="Graphene Term" src="site/src/assets/screenshots/en/overview-light.png">
</picture>

- [Features](#features)
- [Comparison](#comparison)
- [Install](#install)
- [Configuration](#configuration)
- [Build from source](#build-from-source)
- [Contributing](#contributing)
- [Documentation](#documentation)
- [License](#license)

## Features

- **GPU rendering** with truecolor, and a translucent background:
  [themes](docs/en/themes.md#translucent-background).
- **Command blocks**: each command and its output form a block with its exit status,
  and a header line with when it started, how long it ran and its exit code;
  select one or several with their checkboxes, clicks or the right-click menu, copy or export them
  from the selection bar, fold and unfold them, or use the buttons of the block
  under the pointer to run its command again (in its own directory when you moved since), copy its command or its output and open its menu; run a
  block again on each file change, each run replacing the one before, `.gitignore` respected; a failed one
  also has a dashed stripe, told apart without colors:
  [command blocks](docs/en/command-blocks.md).
- **Failures explained**: under a command that was not found, was refused, missed a file,
  found its port taken or its disk full, a sentence says what happened, without AI, with a
  command to look into it that a button inserts at the prompt or runs:
  [failed commands](docs/en/command-blocks.md#failed-commands).
- **Block history** (off by default): finished commands and their output are kept in an
  encrypted database, its key in the system keychain, with limits of age and size,
  recognized secrets masked, commands and folders left out, remote hosts added one by one,
  private panes and tabs which record nothing, the command running when a pane is closed
  kept as interrupted, commands finished while no window was open
  recorded when it is taken back, and a window to search them weeks later (text, failures,
  folder, host, period) with a preview of their output, to copy, reinsert, export or erase
  them:
  [block history](docs/en/command-blocks.md#block-history).
- **Block bookmarks**: mark a block with its icon or `Ctrl+Shift+M`, move between marked
  blocks, name them, list them (`Ctrl+Alt+B`), and keep them when the history is full:
  [bookmarks](docs/en/command-blocks.md#bookmarks).
- **Block export**: copy the selected blocks as Markdown, HTML in colors, ANSI text or a
  PNG image, or save them to a file, from a window with a preview (`Ctrl+Shift+Alt+S`) that hides
  the secrets it recognizes (with rules you can change and add to) and, if asked, your user name, machine and home folder, and lets you
  restore them or hide more:
  [exporting blocks](docs/en/command-blocks.md#exporting-blocks).
- **Block comparison**: select two blocks, or compare one with the previous run of its
  command (of an earlier session too, with the block history) or with a block you marked,
  and see their outputs in a tab of its own,
  unified or side by side, with the changed characters highlighted, the identical lines
  folded, `n` / `p` to move between differences, if asked dates, durations and
  identifiers ignored, and the result copied as a unified diff:
  [comparing blocks](docs/en/command-blocks.md#comparing-blocks).
- **Structured view**: show JSON, YAML, TOML, CSV or column aligned outputs as a tree or a
  table inside their block, even while the command runs for line by line formats, with a label or `Ctrl+Shift+J`, then fold, sort and filter it, and copy or export from the right-click menu:
  [structured view](docs/en/command-blocks.md#structured-view).
- **Output filter**: narrow down the output of a command without running it again, even while
  it runs, with chained text or regex steps, keeping or excluding lines with their context,
  and jq steps on JSON and JSON Lines, without installing `jq` (`Ctrl+Shift+L`), then copy
  the result or the equivalent shell command:
  [filtering an output](docs/en/command-blocks.md#filtering-an-output).
- **History search** with `Ctrl+Shift+F`: every match highlighted, case, regex and
  whole-word toggles, command / output and exit status filters:
  [history search](docs/en/command-blocks.md#searching-the-history).
- **Triggers on the output**: color the matches of your own patterns, or their whole line,
  in the output of commands, or get a notification or a block bookmark at the first match, with built-in ones
  for errors, warnings, ends of builds and password prompts;
  write your own in the settings with a live preview, or create one from the selected text:
  [triggers](docs/en/triggers.md).
- **Automatic shell integration** for zsh, bash and fish, without editing your
  dotfiles: [shell integration](docs/en/command-blocks.md#shell-integration). A `bash`,
  `zsh` or `fish` you type there keeps it:
  [shells typed in an integrated shell](docs/en/command-blocks.md#shells-typed-in-an-integrated-shell),
  and so do `sudo -i`, `su -` and `docker exec -it`:
  [shells opened with sudo](docs/en/command-blocks.md#shells-opened-with-sudo),
  [with su](docs/en/command-blocks.md#shells-opened-with-su),
  [in a container](docs/en/command-blocks.md#shells-opened-in-a-container).
- **Blocks in other shells**: nushell and any shell sending the standard OSC 133 marks get
  blocks too, with their status and duration, also inside `kubectl exec`:
  [shells without the integration](docs/en/command-blocks.md#shells-without-the-integration).
  The [current directory](docs/en/command-blocks.md#current-directory) they send with
  OSC 7 serves titles, new tabs and paths.
- **SSH sessions**: `ssh` to a host and keep command blocks and the prompt editor
  there, with nothing to install on it:
  [SSH sessions](docs/en/command-blocks.md#ssh-sessions).
- **SSH hosts in the command palette**: the hosts of `~/.ssh/config`, or a destination you
  type, opened in a new tab or a split pane:
  [hosts in the command palette](docs/en/command-blocks.md#hosts-in-the-command-palette).
- **SSH reconnection**: when a connection fails or drops, run its `ssh` command again from a
  button on the block, the command palette or a shortcut:
  [reconnecting](docs/en/command-blocks.md#reconnecting).
- **Rich prompt editor**: click to move the cursor, select with the mouse or
  `Shift+Arrow`, editor shortcuts: [input editor](docs/en/input-editor.md).
- **Input methods (IME)**: Chinese, Japanese and Korean text, emoji and composed
  characters, composed at the cursor and in the command palette:
  [input methods](docs/en/input-editor.md#input-methods-ime).
- **Paste confirmation**: a text with a line break, pasted into a program which would run
  each line at once, is shown first and waits for your agreement:
  [pasting several lines](docs/en/selection-and-clipboard.md#pasting-several-lines).
- **Clipboard control**: a program copies text (OSC 52) only from the active pane of the
  focused window, each copy is told, and a setting can ask first or refuse:
  [programs which copy text](docs/en/selection-and-clipboard.md#programs-which-copy-text).
- **Drag and drop**: a file or a folder dropped on the terminal inserts its path, quoted
  for the shell:
  [dropping files](docs/en/selection-and-clipboard.md#dropping-files).
- **Tabs and split panes**, drag panes to rearrange them, zoom a pane, type in several
  panes at once: [tabs and panes](docs/en/tabs-and-panes.md),
  [broadcast](docs/en/tabs-and-panes.md#broadcast).
- **Tab colors**: give a tab a color of the theme, or any `#rrggbb`, to find it at a glance:
  [tab colors](docs/en/tabs-and-panes.md#tab-colors). A profile can set it for the pane in
  focus: [tab color of a profile](docs/en/profiles-and-layouts.md#tab-color-of-a-profile).
- **Tab icons**: each tab shows an icon of the program its active pane runs (shell, editor,
  `ssh`, containers, `git`...), or one you pick for it:
  [tab icons](docs/en/tabs-and-panes.md#tab-icons).
- **Tab groups**: name and color groups of tabs, collapse them, drag them or their tabs
  along the bar: [tab groups](docs/en/tabs-and-panes.md#tab-groups).
- **New window** from a shortcut or the command palette, in the folder of the active pane:
  [windows](docs/en/tabs-and-panes.md#windows).
- **Move a tab to another window**, or to a new one, from its menu or the command palette, or
  drag it out of the window, its programs running on: [windows](docs/en/tabs-and-panes.md#windows).
- **Full screen** with `F11` (`Ctrl+Cmd+F` on macOS) or the command palette:
  [windows](docs/en/tabs-and-panes.md#windows).
- **Presentation mode** from the command palette or the right-click menu, enlarging the text
  of the panes of a window to show it, showing the shortcuts and special keys pressed (never
  the typed text), muting its notifications and masking the secrets it recognizes on screen
  (not every secret):
  [presentation mode](docs/en/tabs-and-panes.md#presentation-mode).
- **Reopen closed tabs and panes** with `Ctrl+Alt+U` (`Cmd+Shift+T` on macOS), layout,
  directories and name included, with new shells, and their previous output when the block
  history is on:
  [reopening](docs/en/tabs-and-panes.md#reopening-closed-tabs-and-panes).
- **Profiles**: named sets of command, directory, environment, theme, colors, font and tab color for a pane, with a
  default one: [profiles](docs/en/profiles-and-layouts.md). They and their rules are
  [edited in the settings](docs/en/profiles-and-layouts.md#editing-in-the-settings).
- **Automatic profile switching**: a pane changes colors, font and tab color by rules on the user, the ssh host (alias or `HostName`), the
  directory or the running command: [automatic switching](docs/en/profiles-and-layouts.md#automatic-switching).
- **Layouts**: tabs with their colors, icons and groups, splits and what each pane starts, described in a file or captured from the window:
  [layouts](docs/en/profiles-and-layouts.md#layout-files). Edit them
  [in the settings](docs/en/profiles-and-layouts.md#editing-layouts-in-the-settings), on a scaled preview.
- **Profiles and layouts one click away**: a menu next to `+`, command palette entries and your own
  shortcuts: [shortcuts, palette and menu](docs/en/profiles-and-layouts.md#shortcuts-palette-and-menu).
- **What opens at launch**: an empty window, the last session, a default layout or a list asking which, and
  `graphene --layout <name>`: [opening at launch](docs/en/profiles-and-layouts.md#opening-at-launch).
- **Session restore**: tabs, pane layout, directories and font sizes come back at the
  next launch: [configuration](docs/en/configuration.md#window).
- **Programs that outlive the window**: they run in a background process. Close the
  window keeping them in the background, or let it crash, and the next launch opens it
  again with its screens, scrollback and command blocks, even after an update. An icon
  in the notification area (the menu bar on macOS) reopens them or stops them:
  [tabs and panes](docs/en/tabs-and-panes.md#closing-and-confirmation).
- **tmux sessions**: run `tmux -CC` and the windows and panes of the session are tabs and
  panes of Graphene, with their history, even through `ssh`. Split, move, resize, rename and
  close them as any other; they come back by themselves after a crash or an update: [tmux sessions](docs/en/tmux.md).
- **Remote control**: from the command line or a script, `graphene ctl` lists the windows,
  tabs and panes with their directories and running commands, opens windows and tabs, with a
  profile or a whole layout, splits, focuses and closes panes, types text or keys in them, reads their screen,
  history or command blocks, even in the windows kept in the background, shows and hides
  the quick terminal, and prints what happens as it happens (command ended, pane closed,
  focus moved), with JSON output: [remote control](docs/en/remote-control.md).
- **Per-pane font size**, zoomed with `Ctrl+=` / `Ctrl+-` or `Ctrl` + mouse wheel
  (`Cmd` on macOS):
  [keyboard shortcuts](docs/en/keybindings.md#scrolling-and-font-size).
- **Font ligatures** and OpenType features: [font settings](docs/en/configuration.md#font).
- **Line height and letter spacing**, adjustable to your eyes, screen and font, also per
  profile: [font settings](docs/en/configuration.md#font).
- **Fallback fonts** of your choice, in order, for the symbols, icons or scripts your font
  lacks, also per profile: [font settings](docs/en/configuration.md#font).
- **Fonts of bold and italic text**: a family and a style for each of bold, italic and bold
  italic, also per profile: [font settings](docs/en/configuration.md#font).
- **Seamless frames and Powerline separators**: box drawing, block and Powerline
  characters are drawn by the terminal, joined whatever the font and line height:
  [font settings](docs/en/configuration.md#font).
- **Command palette** with fuzzy search over every action, listed in titled groups with
  their icons and your recent actions first, what the selected one does, and `F1` to open
  its help:
  [command palette](docs/en/tabs-and-panes.md#command-palette).
- **Snippets**: commands saved in TOML files, global or kept in a project, listed in the
  command palette and inserted at the prompt with `Ctrl+Shift+S`, with a popup to fill
  their `{{name}}` parameters in the command itself, and created, sorted into categories and edited in the
  settings window; one holding hidden characters is not inserted:
  [snippets](docs/en/snippets.md).
- **AI assistant** (optional, off by default): ask a question in a panel beside the
  terminal (`Ctrl+Shift+A`), with Claude Code, Codex, Ollama or an OpenAI or Anthropic
  API (its models loaded from the server, the one asked chosen in the panel), with extra HTTP headers when a service asks for them, secret ones kept in the system
  keychain. The content sent to a remote provider is previewed, secrets masked, and the
  assistant runs nothing. On your click, a proposed command is inserted at the prompt, or
  executed while what you had typed is kept (never a command holding hidden characters, which
  is shown with them written out), and a failed command can
  be explained or fixed from its block. Screenshots can be pasted or dropped into a
  question for models that accept images: [assistant](docs/en/assistant.md).
- **Built-in user guide**: this documentation in a panel on the right of the window,
  offline and searchable, light or dark, in English, French, Spanish, German or Italian, opened with
  `Ctrl+Shift+F1`, with a cheat sheet of the shortcuts in use (`Ctrl+Shift+?`):
  [help panel](docs/en/getting-started.md#the-help-panel),
  [cheat sheet](docs/en/keybindings.md#cheat-sheet), and a short
  [welcome page](docs/en/welcome.md) of the key features.
- **First steps**: at the first launch, a window lets you pick the theme and the font,
  offers the tips and the optional assistant, shows the keys worth knowing, as they are
  set on your machine, and links to the help
  ([first steps](docs/en/getting-started.md#the-first-steps-window)); then a
  [tip](docs/en/getting-started.md#tips) shows once when a feature becomes useful.
- **Version log**: after an update, a summary of the changes since the version you last ran
  opens in the help panel, grouped by kind with an icon and a color, the breaking changes
  on a banner, in the language of the interface; the whole history and every change on
  GitHub are one click away:
  [version log](docs/en/getting-started.md#the-version-log).
- **Inline images** (kitty graphics protocol with animations, sixel) and **clickable
  links** (OSC 8 and detected URLs), an unusual scheme asking before it opens:
  [images and links](docs/en/images-and-links.md#clickable-links).
- **Clickable file paths**: `src/main.rs:12:5` in the output of a compiler or `grep -n`
  opens at its line in your editor, in a split pane for a terminal editor, with your own
  rules by extension: [file paths](docs/en/images-and-links.md#file-paths).
- **Hints**: `Ctrl+Shift+Space` labels the URLs, file paths, identifiers, numbers and your own
  patterns on screen, to copy, open or insert one or several from the keyboard (never a text
  holding hidden characters):
  [hints](docs/en/hints.md).
- **Copy mode**: `Ctrl+Shift+Y` moves a cursor over the output from the keyboard, on a
  screen frozen while the command keeps running, to select characters, lines or a
  rectangle and copy them without the mouse, jumping from command to command, folding
  them and searching the history to reach a result:
  [copy mode](docs/en/selection-and-clipboard.md#copy-mode).
- **Mouse selection**, including rectangular selection, and mouse reporting to
  applications: [selection and clipboard](docs/en/selection-and-clipboard.md).
- **Remappable keybindings**, with `Cmd` shortcuts by default on macOS, shown with the
  Mac key symbols (the shortcuts
  and mouse gestures written `Ctrl` in this file are those of Linux):
  [keyboard shortcuts](docs/en/keybindings.md), [on macOS](docs/en/keybindings.md#macos-shortcuts).
- **Key sequences and modes** (`Ctrl+A V`, a resize mode, your own), set in
  `keybindings.toml` or in the settings:
  [key sequences](docs/en/keybindings.md#key-sequences) and [modes](docs/en/keybindings.md#modes).
- **Kitty keyboard protocol** and xterm's modifyOtherKeys for the programs that ask for
  them (Neovim, Helix, fish 4, Vim), Graphene shortcuts kept:
  [keyboard protocols](docs/en/keybindings.md#keyboard-protocols).
- **Desktop notifications** for long commands, programs (OSC 9, OSC 777) and the bell,
  and a **progress indicator** (OSC 9;4), its errors and pauses told apart without colors:
  [notifications](docs/en/configuration.md#notifications),
  [progress](docs/en/tabs-and-panes.md#progress).
- **Quick terminal** attached to a screen edge, opt-in (`enabled`), shown and hidden by
  `graphene --quick-toggle` (macOS, X11, and Wayland through XWayland), started and
  restored with the session, with an optional global shortcut (through the XDG desktop
  portal under Wayland),
  ended by `graphene --quick-quit`:
  [quick terminal](docs/en/quick-terminal.md).
- **Settings window** of its own, to place beside the terminal or on another screen and see
  each change live, with a search field, each setting explained with a link to its help, the
  modified settings marked, filtered and reset to their default one by one or a section at
  a time,
  live config reload, unknown settings deleted in one click, remembered window size, update
  notification, restart on the version just
  installed with the tabs and programs kept, or on demand with
  `graphene --restart` or the command palette:
  [configuration](docs/en/configuration.md).
- **Twenty built-in themes**, two of them high contrast, your own theme files, a theme
  editor, and themes that follow the system light/dark mode, with the high contrast ones
  when the system asks for more contrast: [themes](docs/en/themes.md).
- **Theme import**: **Import a theme…** in the theme editor, with a live preview, or
  `graphene --import-theme <file>`, takes the colors of an iTerm2, Kitty, Alacritty or
  Ghostty theme file: [importing a theme](docs/en/themes.md#importing-a-theme).
- **Minimum contrast** (opt-in): a text too faint to read on its background is corrected
  on screen, to 4.5:1 or 7:1: [themes](docs/en/themes.md#minimum-contrast).
- **Animated cursor** (opt-in): a smooth glide or a
  fading blink, off while the window does not have the focus. You can also write your
  own cursor effect
  as a WGSL shader, reloaded when saved: [visual effects](docs/en/effects.md).
- **Window effect** (opt-in): the look of an old CRT screen, or your own WGSL shader
  reading what is drawn, over the terminal, the interface or the whole window:
  [visual effects](docs/en/effects.md#window-effect).
- **Interface in English and French**, with their British and Canadian variants, and in
  Spanish, German and Italian, following the system language and
  region, numbers, configuration errors and settings lists included:
  [language setting](docs/en/configuration.md#general).

## Comparison

Graphene compared with other Linux terminals, each with its default configuration.

✅ supported, ❌ not supported, ⚠️ partial (see the notes under the table).

| Feature | Graphene | Alacritty 0.17.0 | Kitty 0.51.1 | Ghostty 1.4.0 | WezTerm nightly 20261223 | Terminator 2.1.6 | GNOME Terminal 3.60.0 |
|---|---|---|---|---|---|---|---|
| **Rendering** |  |  |  |  |  |  |  |
| GPU rendering | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ |
| Truecolor | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Inline images (kitty graphics protocol, with animations) | ✅ | ❌ | ✅ | ✅ | ⚠️¹ | ❌ | ❌ |
| Sixel images | ✅ | ❌ | ❌ | ❌ | ✅ | ✅ | ⚠️² |
| Translucent background | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ |
| Your own shaders | ✅ | ❌ | ✅ | ✅ | ❌ | ❌ | ❌ |
| **Shell** |  |  |  |  |  |  |  |
| Command blocks with exit status | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Fold / unfold outputs | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Bookmark command blocks, kept when the history is full | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Highlight output matching your own patterns | ✅ | ❌ | ⚠️²⁰ | ❌ | ❌ | ❌ | ❌ |
| Copy a command or its output | ✅ | ❌ | ⚠️³ | ⚠️²³ | ⚠️⁴ | ❌ | ❌ |
| Export a command and its output (Markdown, HTML, ANSI, image) | ✅ | ❌ | ⚠️¹⁷ | ⚠️²³ | ❌ | ❌ | ⚠️¹⁸ |
| Structured view of a block output (JSON, YAML, TOML, CSV, tables) | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Filter a command output without running it again | ✅ | ❌ | ⚠️²⁷ | ❌ | ❌ | ❌ | ❌ |
| Automatic shell integration (zsh, bash, fish) without editing dotfiles | ✅ | ❌ | ✅ | ✅ | ⚠️²⁵ | ❌ | ❌ |
| Shell integration over SSH, nothing to install on the host | ✅ | ❌ | ⚠️¹¹ | ❌ | ❌ | ❌ | ❌ |
| Rich prompt editor (mouse cursor, selection, editor shortcuts) | ✅ | ❌ | ⚠️⁵ | ⚠️⁵ | ❌ | ❌ | ❌ |
| **Layout** |  |  |  |  |  |  |  |
| Tabs | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Split panes | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ❌ |
| Drag panes to rearrange | ✅ | ❌ | ✅ | ✅ | ❌ | ✅ | ❌ |
| Zoom a pane | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ❌ |
| Profiles (command, directory, colors, font per pane) | ✅ | ❌ | ⚠️¹² | ❌ | ⚠️¹³ | ✅ | ⚠️¹⁴ |
| Saved layouts (tabs, splits, what each pane starts) | ✅ | ❌ | ✅ | ❌ | ⚠️¹⁵ | ✅ | ❌ |
| Automatic profile switching by rules | ✅ | ❌ | ❌ | ❌ | ⚠️¹⁶ | ❌ | ❌ |
| Command palette (fuzzy) | ✅ | ❌ | ✅ | ⚠️²⁴ | ✅ | ❌ | ❌ |
| Programs survive closing or a crash of the window | ✅ | ❌ | ❌ | ❌ | ⚠️¹⁰ | ❌ | ❌ |
| List the windows, tabs and panes from the command line | ✅ | ❌ | ⚠️²¹ | ❌ | ✅ | ⚠️²² | ❌ |
| Type in a pane and read its text from the command line | ✅ | ❌ | ⚠️²¹ | ❌ | ✅ | ❌ | ❌ |
| tmux windows as tabs and panes (`tmux -CC`) | ✅ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ |
| AI assistant on your command blocks (optional) | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| **Interaction** |  |  |  |  |  |  |  |
| Clickable links (OSC 8 and detected URLs) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Keyboard hints: label URLs on screen to copy or open them | ✅ | ✅ | ✅ | ❌ | ✅ | ❌ | ❌ |
| Open a file path in the editor at its line, with a click | ✅ | ❌ | ⚠️¹⁹ | ❌ | ❌ | ❌ | ❌ |
| Select and copy any text from the keyboard | ✅ | ✅ | ❌ | ⚠️²⁶ | ✅ | ❌ | ❌ |
| Rectangular selection | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Mouse reporting to applications | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Remappable keybindings | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Key sequences and modal keybindings | ✅ | ❌ | ✅ | ✅ | ✅ | ❌ | ❌ |
| **Configuration** |  |  |  |  |  |  |  |
| Settings window (GUI) | ✅ | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ |
| Live config reload | ✅ | ✅ | ✅ | ⚠️⁶ | ✅ | ✅ | ✅ |
| Themes following the system light/dark mode | ✅ | ❌ | ✅ | ✅ | ⚠️⁷ | ❌ | ⚠️⁸ |
| Built-in themes | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Interface translated (en, fr, es, de, it) | ✅ | ❌ | ❌ | ✅ | ❌ | ✅ | ✅ |
| Remembered window size | ✅ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ |
| Update notification | ✅ | ❌ | ⚠️⁹ | ❌ | ✅ | ❌ | ❌ |

1. WezTerm implements part of the kitty graphics protocol.
2. GNOME Terminal: off by default, to turn on in the profile preferences.
3. Kitty copies or shows the last command's output with a shortcut, not the command.
4. WezTerm selects a command or its output once its shell integration is set up (see
   note 25).
5. Kitty and Ghostty move the cursor to a click in the prompt, without mouse selection.
6. Ghostty reloads its configuration with a shortcut (`Ctrl+Shift+,`), not by itself.
7. WezTerm needs a few lines of Lua in the configuration.
8. GNOME Terminal follows the system mode only with the system theme colors.
9. Kitty checks for updates only in its official builds, not in distribution packages.
10. WezTerm keeps the programs in its multiplexer server once a unix domain is
    configured and connected to.
11. Kitty: with `kitten ssh` in place of `ssh`.
12. Kitty has no named profiles: each `launch` command takes its own directory,
    environment and colors.
13. WezTerm launch menu entries set the command, directory and environment, not colors
    or font.
14. GNOME Terminal: one profile per tab or window, it has no split panes.
15. WezTerm: written as a Lua script, without saving the current window.
16. WezTerm: written as a Lua script, changing a whole window.
17. Kitty: the last command's output only, as ANSI text, with `kitten @ get-text`.
18. GNOME Terminal copies a selection made by hand as HTML.
19. Kitty: from the keyboard (`Ctrl+Shift+P`, then `N`), not with a click.
20. Kitty: with marks, turned on by a shortcut or a command.
21. Kitty: with `kitten @`, once `allow_remote_control` is on.
22. Terminator: `remotinator` lists the ids of the terminals, then tells the tab and the
    window of one at a time.
23. Ghostty: `Ctrl` + triple-click selects the output of a command, without the command,
    to copy it as text, HTML or ANSI.
24. Ghostty: the command palette searches for the text as typed, not fuzzily.
25. WezTerm: some packages (Fedora, Debian, Arch) turn its shell integration on for bash
    and zsh; otherwise you add it to your dotfiles.
26. Ghostty: the keyboard only adjusts a selection made with the mouse or by selecting
    everything.
27. Kitty: opens the last command's output in a pager, such as `less`, which can filter its
    lines.

## Install

On **Arch Linux**, install `graphene-term-bin` from the AUR
(`paru -S graphene-term-bin` or `yay -S graphene-term-bin`). Otherwise, download a
package from the [releases page](https://github.com/marmotz/graphene-term/releases):

Linux packages exist for x86_64 and ARM64 computers.

- **Debian, Ubuntu**: the signed apt repository (updates with the system), or the `.deb`
- **Fedora, RHEL**: the signed dnf repository (updates with the system), or the `.rpm`
- **openSUSE**: `.rpm`
- **Any Linux**: `.AppImage` or `.tar.gz`
- **macOS** (Apple Silicon or Intel): `brew install --cask marmotz/tap/graphene-term` (updates
  with `brew upgrade`), `.dmg`, or `.tar.gz` for the command line

Install commands, the macOS first launch and uninstalling are in the
[installation guide](docs/en/installation.md).

## Configuration

Settings live in `~/.config/graphene/config.toml` on Linux, or
`~/Library/Application Support/graphene/config.toml` on macOS. The file is created on
first launch with every setting commented out, and changes apply as soon as it is
saved. The settings window (`Ctrl+,`) edits the same file.

Every setting is described in the [configuration guide](docs/en/configuration.md).

## Build from source

You need Rust (stable, through [rustup](https://rustup.rs)), Git and a C compiler, plus
Perl and `make` on Linux.

```bash
git clone https://github.com/marmotz/graphene-term.git
cd graphene-term
cargo build --release
```

The program is `target/release/graphene`. Details per system are in the
[installation guide](docs/en/installation.md#build-from-source); to work on Graphene
itself, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Contributing

Bug reports and pull requests are welcome: read [CONTRIBUTING.md](CONTRIBUTING.md).

## Documentation

- [User guide](docs/en/README.md), also [en français](docs/fr/README.md),
  [en español](docs/es/README.md), [auf Deutsch](docs/de/README.md) and
  [in italiano](docs/it/README.md): installation, configuration, themes, shortcuts, tabs
  and panes, command blocks and more.
- [Contributor documentation](docs/dev/README.md): vision, architecture, technical
  decisions, development guide.

## License

Graphene Term is licensed under either of [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE), at your option.
