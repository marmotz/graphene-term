# Changelog

_This file is generated from `changelog.toml`: do not edit it by hand._

## 0.11.0 - 2026-12-30

### Features

- Block history: keep finished commands and their output in an encrypted history on this computer, then search it, copy from it, rerun from it or erase it. Off by default, it masks the secrets it recognizes (detection is not exhaustive), and panes and tabs can be made private.
- Copy mode (`Ctrl+Shift+Y`, `Cmd+Shift+Y` on macOS): move through commands and their output, search, select and copy with the keyboard, while the program keeps running.
- The settings open in a window of their own, which replaces the settings tab: place it beside the terminal and see the changes in every terminal window.
- A **First steps** window opens at the first launch (once after this update too) to pick the theme and the font, choose whether to keep tips and explanations, set up the optional assistant and see the keys worth knowing.
- Common command failures (not found, permission denied, missing file, port in use, full disk) are explained under the block, with a command to look into it that you can insert or run. Turn it off with `help.tips`.
- More font settings: fallback fonts, fonts for bold and italic text, line height and letter spacing. Box drawing and Powerline characters now stay joined at any size.
- Readability: two high contrast themes, used when the system asks for more contrast, a minimum contrast setting for faint text, and failures, errors and pauses that can be told apart without colors.

### Changes

- A more consistent interface: dialogs and lists dim the window behind them, errors show as notes in the corner of the panes, and the command palette groups its entries, your latest actions first.

### Performance

- Graphene takes about a fifth less disk space and uses less memory. Building it from source takes about twice as long, and on Linux now also needs Perl and `make`.

### Security

- A message from another program on D-Bus can no longer make Graphene use up memory or lose its connection to the bus (RUSTSEC-2026-0740).

### Fixes

- Chinese, Japanese, Korean and other characters missing from the interface fonts are no longer empty boxes, and input methods work in the history search and name fields.

<details>
<summary>All changes</summary>

### Features

- The command palette lists its entries in titled groups, your five latest actions first, and shows the icon of its group beside each entry. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- A command that fails for a common reason (not found, permission denied, missing file, port in use, full disk) is now explained under its block, with a command to look into it that the **Insert** button puts at the prompt and the **Run** button runs. Turn it off with `help.tips`. ([#771](https://github.com/marmotz/graphene-term/pull/771))
- A **First steps** window opens at the first launch (once after this update too) with the keys worth knowing and a link to the help, whose welcome page no longer opens by itself. Open it again from the command palette. ([#771](https://github.com/marmotz/graphene-term/pull/771))
- The **First steps** window has a step to keep the tips and explanations or not and to set up a provider of the optional assistant: saving one turns the assistant on. ([#771](https://github.com/marmotz/graphene-term/pull/771))
- The **First steps** window now starts with two steps to pick the theme and the font with its size, with a sample of the result. ([#771](https://github.com/marmotz/graphene-term/pull/771))
- In the block history window, copy a command, its output or both, put a command back at the prompt without running it, export a block, and erase one block, a period or everything. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- Keep the finished commands and their output in an encrypted history on this computer, with limits of age and size. Off by default: turn it on in the Block history section of the settings. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- Panes and tabs can be made private (Private pane and Private tab in the command palette): the commands they run are not recorded in the block history. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- Search the block history from the command palette: a window lists the recorded commands with a preview of their output, and filters them by text, failure, folder, host and period. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- The block history also keeps the command still running when you close its pane or tab, with its output so far, marked as interrupted. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- The block history also records the commands finished while no window was open, when their window is taken back. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- The block history can record chosen SSH hosts (user@host) and leave out command lines (with * wildcards) and folders, from the Block history section of the settings. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- The block history masks the keys, tokens and passwords it recognizes before writing anything. Detection is not exhaustive. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- The previous output of a reopened tab or pane stays after its window is detached and taken back, its tab moved to another window or Graphene restarted. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- With the block history on, a reopened tab or pane shows its previous output again, a command which was still running marked interrupted; with it off, a line says that turning it on would keep it. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- A failed command can now be told apart without colors: its status bar is dashed. Turn the dashes off in the **Blocks** section of the settings, or with `blocks.failure_dashes`. ([#783](https://github.com/marmotz/graphene-term/pull/783))
- A new theme.minimum_contrast setting corrects terminal text too faint to read on its background: readable (4.5:1) or strong (7:1). It is off by default and only changes what is shown on screen. ([#783](https://github.com/marmotz/graphene-term/pull/783))
- Themes following the system now switch to the high contrast themes when the system asks for more contrast. A theme picked in the menu or the settings wins until the next change of the system appearance. ([#783](https://github.com/marmotz/graphene-term/pull/783))
- Two high contrast themes, graphene-contrast-dark and graphene-contrast-light, are built in: text and ANSI colors reach 7:1 on the background. ([#783](https://github.com/marmotz/graphene-term/pull/783))
- Copy mode: Ctrl+Shift+Y (Cmd+Shift+Y on macOS) moves a cursor over a command and its output with the keyboard, on a screen frozen while the program keeps running. A key mode of your own already named copy is merged with it. ([#785](https://github.com/marmotz/graphene-term/pull/785))
- In copy mode, `[` and `]` jump to the previous or next command block and `Z` folds or unfolds the block of the cursor. ([#785](https://github.com/marmotz/graphene-term/pull/785))
- In copy mode, / or Ctrl+Shift+F searches the frozen history and puts the cursor on the current result, so that you can select from there. ([#785](https://github.com/marmotz/graphene-term/pull/785))
- Select text in the copy mode with the keyboard: `V` for characters, `Shift+V` for lines, `Ctrl+V` for a rectangle, or `Shift` with the arrows, then `Y` or `Enter` to copy and leave. ([#785](https://github.com/marmotz/graphene-term/pull/785))
- Choose the fallback fonts: an ordered list of families tried for the characters the terminal font lacks, in the settings, config.toml and profiles. ([#784](https://github.com/marmotz/graphene-term/pull/784))
- Choose the fonts of bold and italic text: a family and a style for bold, italic and bold italic, in the settings, config.toml and profiles. ([#784](https://github.com/marmotz/graphene-term/pull/784))
- Set the line height and the letter spacing of the terminal text, in the settings window, in `config.toml` (`font.line_height`, `font.letter_spacing`) or per profile. ([#784](https://github.com/marmotz/graphene-term/pull/784))
- The settings open in a window of their own, to place beside the terminal or on another screen, and every terminal window shows the changes while it stays open. One settings window serves all terminal windows, reopens at its last size and position, and closes with the last visible terminal window. It replaces the settings tab. ([#791](https://github.com/marmotz/graphene-term/pull/791))

### Changes

- Banners, tips, notices, tooltips and key hints have the look of the rest of the interface, banners now using its font, and stay readable above the dimmed window of an open box. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- Failures that were only logged, such as a refused copy, a shell or an editor that does not start or an address not opened, are now reported by error notes in the corner of the panes. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- Notes in the corner of the panes now stack, three at most, each with an icon; errors close after 10 seconds, and a note under the mouse stays. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- Text refused for hidden characters, an SSH host without command blocks and a too old tmux are now reported by error notes in the corner of the panes, which no longer move the panes. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- The box asking for a name (tab, bookmark, layout) now dims the window behind it. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- The command palette, and the lists of snippets, bookmarks and layouts, now dim the window behind them, the help panel included. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- The confirmation dialogs (closing, SSH integration, paste, links, replacing a layout) now dim the window behind them. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- The context menus have a new look, with rounded corners and a shadow like the other boxes of the window. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- The popup filling the parameters of a snippet now dims the window behind it. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- The changelog and the GitHub releases show a short summary of each version first, with all its changes below. ([#770](https://github.com/marmotz/graphene-term/pull/770))
- The detailed changelog, with every change, is now in English only: `CHANGELOG.md`. The version summaries shown in the application stay in your language. ([#770](https://github.com/marmotz/graphene-term/pull/770))
- The version log shows a short summary of each version, with a link to its release on GitHub for every change. The link at the bottom of the page opens the English journal in every language. ([#770](https://github.com/marmotz/graphene-term/pull/770))
- Building Graphene from source on Linux now also needs Perl and `make`. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- The command palette now names the two searches "Search the pane's history" and "Search the block history". The latter has a shortcut (Ctrl+Alt+F), as do private panes (Ctrl+Alt+P) and private tabs (Ctrl+Shift+Alt+P), and a private pane shows a large faint padlock. ([#781](https://github.com/marmotz/graphene-term/pull/781))
- A progress bar now tells an error and a pause apart without colors: its filled part is dashed after an error, and cut by two notches while paused. ([#783](https://github.com/marmotz/graphene-term/pull/783))
- Box drawing, block and Powerline characters are now drawn by the terminal instead of the font: frames and prompt separators stay joined at any size, line height and letter spacing. ([#784](https://github.com/marmotz/graphene-term/pull/784))

### Performance

- The command palette, the dialogs, the menus and the settings tab open faster: they no longer scan the system fonts again. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- Graphene is smaller: the program takes about a fifth less disk space, the packages are smaller to download, and it uses a little less memory. Building it from the source now takes about twice as long. ([#792](https://github.com/marmotz/graphene-term/pull/792))
- Use a few MiB less memory after a burst of output: the multiplexing server now releases the queue of the output sent to a window. ([#792](https://github.com/marmotz/graphene-term/pull/792))
- Use a few MiB less memory: only the translations of the interface language are now loaded. ([#792](https://github.com/marmotz/graphene-term/pull/792))
- Use tens of MiB less memory: the GPU driver is now asked to favour memory use. ([#792](https://github.com/marmotz/graphene-term/pull/792))

### Security

- A message from another program on D-Bus can no longer make Graphene use up memory or lose its connection to the bus (RUSTSEC-2026-0740). ([#771](https://github.com/marmotz/graphene-term/pull/771))

### Fixes

- Chinese, Japanese, Korean and other characters missing from the interface fonts are drawn with a font of the system instead of empty boxes. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- Reading a long history with `graphene ctl get-text` no longer fails after two seconds on a slow machine. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- Text being composed with an input method now shows in the history search field, with the candidate window next to it. ([#769](https://github.com/marmotz/graphene-term/pull/769))
- Text composed with an input method can be typed into the box asking for a name (tab, bookmark, layout). ([#769](https://github.com/marmotz/graphene-term/pull/769))
- A selection of whole lines which goes from a command line into its output, or over several commands, no longer copies an extra blank line between them. ([#785](https://github.com/marmotz/graphene-term/pull/785))

</details>

## 0.10.0 - 2026-12-28

### Breaking changes

- On macOS, the default shortcuts use `Cmd` instead of `Ctrl`, and the freed `Ctrl` keys go to the program in the terminal. Your own shortcuts still apply: if you prefer the `Ctrl` ones, put them back in `keybindings.toml`, where `Cmd` can be written instead of `Super`.
- On macOS, mouse gestures use `Cmd` instead of `Ctrl` (links in programs that use the mouse, font zoom with the wheel, broadcast and block selection clicks), and `Option` + drag selects a rectangle.

### Features

- tmux integration: with `tmux -CC`, the windows and panes of a session become tabs and panes of Graphene, even through `ssh`, with their history, the usual shortcuts and the mouse. They come back by themselves after a crash or an update, and closing the window leaves the session running.
- Optional AI assistant, off by default, in a panel beside the terminal (`Ctrl+Shift+A`): it shows what is sent, with secrets masked. It can explain or fix a command from its block, run or insert the commands it proposes, and read screenshots. Providers and keys are set up in the settings.
- Command blocks have a header line with the start time, the duration (counting while the command runs) and the exit code of a failed command, and buttons to copy the command or its output.
- Move a tab to a new or another window, by dragging it out or from its menu, while its programs keep running. Open new windows, reopen closed tabs and panes, and go full screen with `F11` (`Ctrl+Cmd+F` on macOS), which no longer reaches the program in the terminal.
- The quick terminal works under Wayland. Its global shortcut also works from Wayland applications, through the desktop, which may ask you to confirm it and may use another key.
- More ways to install and update: signed apt and dnf repositories, a Homebrew cask on macOS, and Linux packages for ARM64. Downloads can be checked (signed `.rpm` packages, provenance attestation).

### Changes

- On macOS, shortcuts are shown with the Mac key symbols, and text fields and the command line at the prompt use the editing keys of the system; their `Ctrl` keys are no longer intercepted.
- Unknown settings are listed in the settings with a button to delete them, and their banner is now neutral.

### Security

- Hardened SSH integration: each connection now has its own token, limited to that connection. Reconnect the SSH sessions opened before the update.
- Pasted text can no longer act on the shell like a key press: control characters, except tabs and line breaks, are removed. Pasting several lines into a program that would run each one at once now asks for confirmation, with a preview.
- Snippets, the Insert action of hints and the assistant no longer paste, insert or run a text holding hidden characters (bidirectional or invisible ones), which could read differently from what it does. The assistant also masks more secrets before sending them.
- No file path or `file:` link is clickable in the output of a remote session or of an integrated ssh command. A link with an unusual scheme shows its whole address and asks before opening; an address without a scheme is never opened.
- A program can copy to the clipboard only from the active pane of the focused window, and a note tells you; a setting can also ask first or always refuse.
- Fixed a flaw where a single message received over D-Bus could cut Graphene off from the Linux desktop services.

### Fixes

- Dropping a file or folder on the terminal inserts its path, quoted for the shell, under Wayland too.
- Programs can recognise Graphene and its version, including over SSH (XTVERSION and `TERM_PROGRAM_VERSION`).
- The last output of a program that exits is no longer lost, a crash with some animated images is fixed, and on macOS **Quit** asks for confirmation when a program is still running.

<details>
<summary>All changes</summary>

### Breaking changes

- On macOS, the default shortcuts now use `Cmd` instead of `Ctrl` (`Cmd+C`, `Cmd+V`, `Cmd+T`, `Cmd+W`...), and the `Ctrl` keys they used go to the program in the terminal. Your own shortcuts still apply: put the `Ctrl` ones back in `keybindings.toml` if you prefer. `Cmd` can be written there instead of `Super`. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- On macOS, the mouse gestures use Cmd instead of Ctrl (link in a program that uses the mouse, font zoom with the wheel, broadcast and block selection clicks), and Option + drag selects a rectangle. ([#694](https://github.com/marmotz/graphene-term/pull/694))

### Features

- Open a tmux session with `tmux -CC`: its windows and panes are tabs and panes of Graphene, with their history, even through `ssh`. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- Split, close, move, resize, zoom and rename the tabs and panes of a tmux session from Graphene, with the usual shortcuts and the mouse. Their font size changes for the whole session. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- The tabs of a tmux session come back by themselves after a crash, an update of Graphene or a window kept in the background. Closing the window leaves the session, whose programs go on. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- A command proposed by the assistant can be executed with one click; what you had typed at the prompt comes back afterwards. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Ask the assistant to explain or fix a command from its block: context menu, command palette and a button on failed commands. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Attach screenshots to a question of the assistant: paste them or drop PNG files, for models that accept images ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Choose how an API of the AI assistant receives its key: Authorization: Bearer or x-api-key. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Choose the model of the AI assistant in its panel, among those you list for a provider. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Configure the AI assistant in the settings: turn it on, add, change or remove providers, store an API key in the system keychain and test a provider. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Load the models of an API provider of the assistant in the settings, and pick one in a filterable list. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Mark an HTTP header of an assistant provider as secret: its value is kept in the system keychain instead of the configuration file. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Optional AI assistant: ask a model questions in a panel beside the terminal (Ctrl+Shift+A), with a preview of what is sent and secrets masked. Off by default. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Send your own HTTP headers to an API provider of the assistant, with {session_id} for an identifier of the conversation. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- The answers of the assistant are formatted, and each proposed command can be copied, or inserted at the prompt without running it. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- When control characters are removed from a paste, a small notice in the bottom right corner of the panes says so; it closes after 5 seconds or on click. ([#569](https://github.com/marmotz/graphene-term/pull/569))
- Debian and Ubuntu: a signed apt repository brings the new versions of Graphene Term with the system updates. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Fedora and RHEL: a signed dnf repository brings the new versions of Graphene Term with the system updates. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Linux packages for ARM64 computers: `.deb`, `.rpm`, AppImage and `.tar.gz`, next to the x86_64 ones. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- macOS: install Graphene Term with Homebrew (`brew install --cask marmotz/tap/graphene-term`), and get new versions with `brew upgrade`. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- The AUR package `graphene-term-bin` also installs on ARM64 (aarch64) computers. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- The `.rpm` packages are signed with the repository key of Graphene Term: `rpm --checksig` shows that a download is authentic. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Each command block has a header line showing how long the command ran and the exit code of a failed one. The **Blocks** section of the settings turns each of them off. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- The block under the pointer offers buttons to copy its command, copy its output and open its menu. The **Blocks** section of the settings turns each of them off. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- The header line of a command still running counts how long it has been running, from 1 s. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- The header line of a command block now shows when the command started, with the date if it was not today. The **Blocks** section of the settings turns it off. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- Drag a tab out of the window to move it to a new window: its programs keep running. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Move a tab to a new window or to another one from its menu or the command palette: its programs keep running. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Open a new window from `Ctrl+Shift+N` (`Cmd+N` on macOS) or the command palette, in the folder of the active pane. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Reopen the last closed tabs and panes with `Ctrl+Alt+U` (`Cmd+Shift+T` on macOS) or from the command palette, with their layout, directories and name, in new shells. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Toggle full screen with `F11` (`Ctrl+Cmd+F` on macOS) or from the command palette. `F11` no longer reaches the program running in the terminal. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- The quick terminal now works under Wayland, through XWayland: `graphene --quick-toggle` shows and hides it with nothing to configure. ([#757](https://github.com/marmotz/graphene-term/pull/757))
- Under Wayland, the global shortcut of the quick terminal now works from Wayland applications too, through the desktop: it may ask you to confirm it and may use another key. ([#757](https://github.com/marmotz/graphene-term/pull/757))

### Changes

- The settings tab lists the unknown settings of every configuration, theme and profile file with their file, and each has a **Delete** button. ([#540](https://github.com/marmotz/graphene-term/pull/540))
- When the only configuration problems are unknown settings, the banner is now neutral, says they are ignored, and offers **View** to open the settings and **×** to hide it. ([#540](https://github.com/marmotz/graphene-term/pull/540))
- The SSH integration dialog says which host the request comes from when ssh was started from a remote host. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- On macOS, shortcuts are shown with the Mac key symbols in the command palette, menus, settings, key help and cheat sheet. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- On macOS, text fields and the command line at the prompt use the editing keys of the system: `Cmd+A`, `Cmd+Left` / `Right`, `Option+Left` / `Right` by word, and in text fields `Cmd+C`, `Cmd+X`, `Cmd+V`. Their `Ctrl` keys are no longer intercepted. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- On X11, a tab dragged out of its window becomes a window that the desktop moves and snaps; drop it on a tab bar to move it there or to cancel. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- In the graphene-night theme, the shown tab stands out more from the tab bar. ([#759](https://github.com/marmotz/graphene-term/pull/759))
- The pane title bars are thinner and a shade apart from the terminal background: with several panes, the active one is told by its frame and a title with more contrast. Broadcast panes keep their colored bar. ([#759](https://github.com/marmotz/graphene-term/pull/759))

### Security

- Control characters, except tabs and line breaks, are removed from pasted text, so that it can no longer act on the shell like a key press. ([#569](https://github.com/marmotz/graphene-term/pull/569))
- Snippets and the Insert action of hints no longer paste a text holding hidden characters (bidirectional or invisible ones), which could read differently from what it does; a banner shows where they are. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- The assistant no longer inserts or runs a command holding hidden characters (bidirectional or invisible ones), which could read differently from what it does; it shows them by their code, such as U+202E. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- The assistant now masks more secrets before sending: Google, npm and Hugging Face tokens, the values of options such as `--password`, of names such as `DB_PASS`, and the password given to `curl -u`. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- Harden the SSH integration: each connection now has its own token, limited to that connection. Reconnect the SSH sessions opened before the update. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- No file path and no file: link is clickable in the output of a remote session, nor in the block of an integrated ssh command, even when it is started through an alias. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- A link set by a program with an unusual scheme, such as `ssh:`, now shows its whole address and asks before it opens. An address without a scheme is never opened. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- Pasting text with a line break into a program which would run each line at once now asks for confirmation, with a preview. **Don't ask again** turns it off, and **Confirm multi-line pastes** in the settings turns it back on. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- A program can now copy text to the clipboard only from the active pane of the focused window, and a note tells you when it does or is refused. **Clipboard writes by programs** in the settings can also ask first or refuse every time. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- Fix a flaw where a single message received over D-Bus could cut Graphene off from the Linux desktop services. ([#657](https://github.com/marmotz/graphene-term/pull/657))
- A security policy explains how to report a vulnerability privately on GitHub. Only the latest version receives security fixes. ([#750](https://github.com/marmotz/graphene-term/pull/750))
- Release files have a provenance attestation: `gh attestation verify` shows that a download was built by the release workflow of the project. ([#750](https://github.com/marmotz/graphene-term/pull/750))

### Fixes

- The error shown when `links.open`, `profiles.rules`, `hints.patterns` or `trigger` is not a list of tables now says what to write, for instance `[[links.open]]`. ([#566](https://github.com/marmotz/graphene-term/pull/566))
- Graphene now answers the XTVERSION query with its name and version, so that programs running over SSH can recognise it. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- On Linux, the window now identifies itself to the desktop, so that the dock can show the Graphene icon and group its windows. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- Programs can now read the Graphene version in the TERM_PROGRAM_VERSION environment variable, to adapt their behaviour to it. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- Dropping a file or a folder on the terminal inserts its path, quoted for the shell, under Wayland too, where the assistant also receives dropped images. ([#570](https://github.com/marmotz/graphene-term/pull/570))
- An action chosen in the command palette opened from the Settings tab no longer acts on the terminal hidden behind it: the settings are left first, so you see what happens. ([#571](https://github.com/marmotz/graphene-term/pull/571))
- The tab shortcuts and the command palette work from the Settings tab, instead of typing into its search field. ([#571](https://github.com/marmotz/graphene-term/pull/571))
- The last output of a program that exits is no longer lost. ([#573](https://github.com/marmotz/graphene-term/pull/573))
- A window taken back keeps the integration of its SSH sessions, and their blocks keep their host, even when the oldest output is gone. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- The banner saying that command blocks are unavailable on a host no longer shows invisible characters in its reason. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- On macOS, **Quit** in the application menu now asks for confirmation when a program is still running, as closing the window does, and `Cmd+Q` follows your shortcuts. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- Fixes a crash with some animated images. ([#750](https://github.com/marmotz/graphene-term/pull/750))
- A graphene ctl command sent while a window is being attached again is no longer refused ([#753](https://github.com/marmotz/graphene-term/pull/753))
- An unknown value of an effect, of the update interval or of the SSH integration keeps the previous value, and a setting of the wrong type is reported with a clear message ([#753](https://github.com/marmotz/graphene-term/pull/753))
- The banners at the top of the window now show over the settings tab instead of leaving an empty strip ([#753](https://github.com/marmotz/graphene-term/pull/753))
- A tab dragged along the bar now hides the titles it passes over instead of mixing with them. ([#756](https://github.com/marmotz/graphene-term/pull/756))

</details>

## 0.9.0 - 2026-12-25

### Features

- Control Graphene from the command line and your scripts with `graphene ctl`: list, open, split and close windows, tabs and panes, type in them, read their output and watch events. It also reads, types in and closes windows kept in the background. The setting **Allow remote control** turns it off.
- Structured view: show a JSON, YAML, TOML, CSV or column aligned output as a tree or table, then sort, filter, fold, copy or export it. CSV, TSV, JSON Lines and aligned tables can be followed while the command runs.
- Hint mode (`Ctrl+Shift+Space`) labels the URLs, file paths, identifiers, numbers and your own patterns on screen, to copy, open or insert them from the keyboard. Clicking a file path such as `src/main.rs:12:5` opens it at its line in your editor.
- Bookmark command blocks (`Ctrl+Shift+M`), name them, list them and jump between them. Bookmarked blocks are kept when the history is full.
- Triggers: highlight text in the output, get a desktop notification or bookmark the block when your patterns match. Create them in the settings or from a selection.
- Bind actions to key sequences such as `Ctrl+A V`, and use modes where single keys resize panes, move between them, manage tabs or scroll, with a list of the next keys on screen.
- Search the settings (`Ctrl+Shift+F`), with the matches highlighted; their sections are now sorted into titled groups.

### Changes

- `file:` links now open like file paths: in your editor for a text file, or by your rule for its extension.

### Fixes

- Text fields (command palette, name box, search bar, snippet values) let you place the caret, select, copy and paste.
- Scrolling past the start of a long output goes on to the previous commands, a regular expression starting with `^` finds every line, and ANSI exports keep the underline styles.

<details>
<summary>All changes</summary>

### Features

- Click a file path in the output, such as `src/main.rs:12:5`, to open it at its line in your editor, in a split pane for a terminal editor. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- The settings have a new **Links** section: switch clickable file paths on or off and edit the rules that choose how files open by extension. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Label the URLs, identifiers, numbers and your own patterns on screen with Ctrl+Shift+Space, then copy, open or insert one or several from the keyboard. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- The hint mode also labels the existing file paths shown on screen, to copy, insert or open them at their line. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- Your own hint patterns can be edited in the new Hints section of the settings. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- Bookmark command blocks: mark them with their icon or Ctrl+Shift+M, move between bookmarks with Ctrl+Alt+PageUp/PageDown, and keep them when the history is full. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Bookmarks, their names and their blocks come back when a window is taken back after a crash, a close that keeps its programs or an update. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- List the bookmarked blocks of a pane with Ctrl+Alt+B or the command palette, filter them and jump to one. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Name a bookmark: from the right-click menu or the command palette, or with a double click on the name, shown at the top right of the block. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- In the structured view, fold the nodes of a tree, sort a table by clicking a column header, and filter rows or nodes from the line at the top of the view. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Right-click in the structured view to copy a value, a row, a subtree, a jq path or the whole output, or to export it as JSON, YAML, TOML, CSV or Markdown, as shown or in full. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Show a JSON, YAML, TOML, CSV or column aligned output as a tree or a table inside its block, with the label on its command line, the right-click menu or Ctrl+Shift+J. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Show the structured view of a running command for CSV, TSV, JSON Lines and aligned tables; it follows the output as it comes. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Create a trigger from the selected text, with the right-click menu or the command palette. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Get a desktop notification when the output of a running command matches a trigger, such as a password prompt or the end of a build. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Highlight the matches of your own patterns, or their whole line, in the output of commands. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Triggers can bookmark the command block whose output matches them, under their name. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Turn the built-in triggers on and off, and turn off or delete your own, in the Triggers section of the settings. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Write your own triggers in the settings, with a live preview of the lines of the active pane that match, or customize a built-in one. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Bind actions to key sequences such as Ctrl+A V, and switch to modes where single keys resize panes, move between them, manage tabs or scroll (keybindings.toml). ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Capture key sequences in the settings: click +, type the keys, then Enter. A shortcut that would also start a sequence is refused. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Manage the modes in the Keyboard section of the settings: change their keys, choose which ones leave the mode, create, rename and delete your own modes, and restore the built-in ones. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- New actions to bind to a key: scroll one line up or down, and move the tab to the left or right. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- The command palette lists an entry to enter each mode, with the shortcut bound to it. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- While typing a key sequence or in a mode, a badge shows where you are and a list of the next keys appears after a short delay. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Find an action or a mode from the search of the settings: the shortcuts list only keeps the actions found, and the modes found unfold with their keys. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Find your profiles, layouts, snippets and triggers by name from the search of the settings, as well as the colors of the theme editor, the built-in triggers, the fields of a profile or a layout and the texts of the other lists. A snippet found shows in its location, its folders open. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Search the settings: the field above the sidebar keeps the sections holding a name, a setting or a key of the configuration file. It has the keyboard when the settings open, and `Ctrl+Shift+F` goes back to it. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- See what a search finds in the settings: the text is highlighted in the page, which scrolls to the first match. Titles of boxes are searched too. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- The sidebar of the settings sorts its sections into titled groups: Appearance, Terminal, Keyboard and automation, Sessions and Application. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Control Graphene from the command line: `graphene ctl list` lists the windows, tabs and panes with their ids, directories and running commands, as a tree or as JSON for your scripts, and narrows the list with `--match`. The new setting **Allow remote control** turns it off. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Drive a window closed with its programs kept in the background: `graphene ctl` reads its panes (`get-text`), types in them (`send-text`, `send-key`) and closes them (`close`) without opening it, and `graphene ctl show` opens it again. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Drive your windows from a script: `graphene ctl` opens tabs (`new-tab`), splits, closes and focuses panes (`split`, `close`, `focus`), and types text or keys in them (`send-text`, `send-key`). Choose the target by id or with `--match`; the new ids are printed, as JSON with `--json`. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Follow what happens in your windows from a script: `graphene ctl watch` prints a line, or a JSON object with `--json`, when a command ends, when a window, tab or pane opens or closes, and when the focus moves. `--event` only keeps the types you want. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Open a window from a script: `graphene ctl new-window` starts Graphene if needed, runs your program in the folder you choose, and prints the ids of the window, tab and pane. `graphene ctl new-tab` opens a window too when none is open. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Open profiles and layouts from a script: `graphene ctl new-window`, `new-tab` and `split` take `--profile <name>`, `new-window --layout <name>` opens a window on a layout, and `open-layout <name>` adds its tabs to an open window. The ids of every tab and pane opened are printed. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Read a pane from a script: `graphene ctl get-text` prints its screen, its whole history (`--history`) or a command block with its output and exit code (`--block 1` for the last one), with its colors if you add `--ansi`, or as JSON with `--json`. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Show or hide the quick terminal from a script: `graphene ctl show --match kind:quick` brings it up, starting it if needed, and `graphene ctl hide --match kind:quick` puts it away, whatever its state. ([#526](https://github.com/marmotz/graphene-term/pull/526))

### Changes

- `file:` links to a file now open like file paths: in your editor for a text file, or by your rule for its extension. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- The pattern field of the trigger editor takes the full width and wraps on several lines. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- The sidebar of the settings tab is wider. ([#518](https://github.com/marmotz/graphene-term/pull/518))

### Fixes

- Click in the field of the command palette, the name box, the search bar or a snippet value to place the caret there. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- In the command palette and the box that names a tab, a bookmark or a layout, move the caret, select, copy, cut and paste to correct the typed text. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- In the search bar, select part of the text, move by word, copy and cut to correct the typed query. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- In the values of a snippet, select part of the text, move by word, copy, cut and paste. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- Scrolling past the start of a long command output goes on to the previous commands. ([#517](https://github.com/marmotz/graphene-term/pull/517))
- A history search for a regular expression starting with ^ now finds every line, not only the first ones. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- The notification of a trigger is no longer replaced by the one of the finished command. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Exporting command blocks as ANSI text keeps double, curly, dotted and dashed underlines instead of turning them into plain ones. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Quitting the quick terminal while it shows no longer slides it in again before asking for the confirmation. ([#526](https://github.com/marmotz/graphene-term/pull/526))

</details>

## 0.8.0 - 2026-12-14

### Features

- Command blocks and the input editor work in SSH sessions, with nothing to install on the remote host.
- Profiles set the command, directory, variables, colors and font of a pane, and rules can switch colors and font on their own, for instance while you are root or on a given ssh host.
- Layouts describe tabs, splits and what each pane starts; open them at launch or from the window. Profiles and layouts are edited in the settings.
- Export command blocks as Markdown, colored HTML, ANSI text or a PNG image, and select several blocks to copy or fold them together.

### Changes

- The setting `window.startup` replaces `window.restore_session`; an existing configuration is updated at launch.

### Fixes

- Configuration files that are symbolic links stay links when Graphene saves them, and are reloaded when their target changes.

<details>
<summary>All changes</summary>

### Features

- Command blocks and the input editor now work in SSH sessions, with nothing to install on the remote host. The mode and the exceptions per host are set in the SSH section of the settings. ([#501](https://github.com/marmotz/graphene-term/pull/501))
- A Layouts section in the settings creates, renames and edits layouts on a scaled preview, or saves the open window as one. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Edit profiles and their automatic switching rules in the settings: create, copy, rename and delete profiles, set their command, directory, variables, theme, font and colors, and order the rules. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Layouts: describe tabs, splits and what each pane starts in a file of the `layouts` folder, to open as new tabs or to capture from the current window. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Open a layout at launch with `graphene --layout <name>`, or choose what a launch opens: a default layout, a list asking which, the last session or an empty window. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Open a layout or a pane of a profile from the menu next to the + of the tab bar, the command palette or a shortcut of your own. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Profiles can set a theme and colors of their own: their panes take them, for instance a red background for production. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Profiles: name a command, a directory and environment variables in a file of the `profiles` folder, and pick the default one of new panes in the settings. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Profiles can set a font family and size of their own: their panes use them, and the zoom of a pane applies on top. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Rules can switch the colors and font of a pane on their own, after the user, the ssh host, the directory or the running command: for instance a red background while you are root. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Export the selected command blocks, or the last one, as Markdown, HTML in colors, ANSI text or a PNG image, from a window with a preview (Ctrl+Shift+Alt+S or the right-click menu). ([#504](https://github.com/marmotz/graphene-term/pull/504))
- Save exported command blocks to a file from the export window. ([#504](https://github.com/marmotz/graphene-term/pull/504))
- Select several command blocks with Shift or Ctrl + click on their status bars, then copy or fold them together. ([#504](https://github.com/marmotz/graphene-term/pull/504))

### Changes

- Several banners can show at once, stacked at the top of the window: a configuration error no longer hides the restart or update banner. ([#499](https://github.com/marmotz/graphene-term/pull/499))
- The setting `window.startup` replaces `window.restore_session`; an existing configuration is updated at launch. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- The command palette and the snippet popup have wider margins, and visual effects no longer distort the snippet popup. ([#504](https://github.com/marmotz/graphene-term/pull/504))

### Fixes

- Fix some English (UK) Settings group labels. ([#503](https://github.com/marmotz/graphene-term/pull/503))
- Configuration files that are symbolic links, to a dotfiles repository for instance, stay links when Graphene saves them, and are reloaded when their target changes. ([#505](https://github.com/marmotz/graphene-term/pull/505))

</details>

## 0.7.0 - 2026-12-11

### Features

- Snippets: save your commands, organize them in the settings, and insert them with `Ctrl+Shift+S` or the command palette, filling their `{{name}}` parameters on the way.
- Visual effects: an old CRT screen look, a gliding or fading cursor, or your own WGSL shaders.
- After an update, a **Version log** in the help panel lists what changed; reopen it at any time, or turn it off in the settings.
- Restart Graphene without stopping your programs, with `graphene --restart` or the command palette.

### Changes

- The settings are easier to read, with icons, grouped boxes and shorter explanations; keyboard shortcuts are now in the **Keyboard** section.

### Fixes

- After a restart or when taking back a detached window, the terminal content comes back as it was, including progress bars and other output redrawn in place.
- At the prompt, `Ctrl+A` selects only your command, copying a multi-line command in fish adds no extra blanks, and the settings tab keeps your place.

<details>
<summary>All changes</summary>

### Features

- After an update, the help panel opens on a **Version log** that lists what changed since the last version you ran: new features first, breaking changes on a highlighted banner, each group with its own icon, and a link to the full history. The page is also in the page menu of the help panel. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- New setting **Show what's new after an update** (`updates.whats_new`, on by default): turn it off to stop Graphene from opening the list of changes the first time a newer version starts. It needs no network, even with update checks turned off. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Reopen the whole version log at any time: the **Version log** action in the command palette (no default shortcut), the page menu of the help panel, or a button under the **Updates** settings. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Restart Graphene on demand without stopping your programs: run `graphene --restart` from any terminal, or the new "Restart Graphene" action of the command palette. The attached windows reopen with their tabs, panes and running programs. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Create and edit your snippets in the new Snippets section of the settings tab: add folders of snippets, create folders, files and snippets, and fill a form with the command, its parameters and its details. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Insert saved commands, called snippets, from the command palette: Ctrl+Shift+S lists the snippets of the current directory, and Enter puts one at the prompt. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Snippets with {{name}} parameters open a popup before they are inserted: fill each value (starting with its default) in the command itself, and press Enter. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Choose the cursor and window effects in the settings, in a new Effects section ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Give the window the look of an old CRT screen, or apply your own WGSL shader to it: set window in the [effects] section. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Two cursor effects, off by default (cursor in the [effects] section): glide slides the cursor to its new place, fade makes its blink soft. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Write your own cursor effect as a WGSL shader: set its path in the [effects] section, and it reloads when you save it. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- The command palette now has an "Insert a snippet" entry that opens the list of your snippets. ([#498](https://github.com/marmotz/graphene-term/pull/498))

### Changes

- In the settings, each section of the list has an icon, and the list stands out on its own background. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- The cursor effect can also be chosen in the Cursor section of the settings, the window effect and its area in the Window section. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- The keyboard shortcuts are now part of the **Keyboard** section of the settings, under the keyboard settings. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- The settings of each section are grouped in bordered boxes, titled in Window, Notifications and Quick terminal, with shorter explanations. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- The snippets section of the settings tab now shows categories instead of files: pick a location, search, sort snippets into categories and subcategories, move them, and fold the optional fields in Advanced options. ([#496](https://github.com/marmotz/graphene-term/pull/496))
- Snippet parameters are now filled in the command itself, in a single popup that shows the values in color, the active parameter and its help. ([#498](https://github.com/marmotz/graphene-term/pull/498))
- The snippet popup now gets the visual effects of the terminal: the window effect covers it and the cursor effect follows its text cursor. ([#498](https://github.com/marmotz/graphene-term/pull/498))

### Fixes

- After a restart (update, crash) or taking back a detached window, the terminal content comes back as it was, including what programs redraw in place (progress bars, download boxes). ([#477](https://github.com/marmotz/graphene-term/pull/477))
- The settings tab keeps your place: coming back to it shows the same section, scroll position, shortcuts filter, unfolded groups and closed snippet folders. ([#493](https://github.com/marmotz/graphene-term/pull/493))
- Ctrl+A at the prompt now selects only the command you typed, without the prompt text in front of it. ([#495](https://github.com/marmotz/graphene-term/pull/495))
- In fish, copying a multi-line command no longer includes the blanks fish draws in front of its next lines. ([#495](https://github.com/marmotz/graphene-term/pull/495))

</details>

## 0.6.1 - 2026-12-07

### Security

- A program sharing your user account can no longer crash Graphene with a crafted JSON message on the multiplexing socket (serde_json 1.0.157, advisories RUSTSEC-2026-0649 and RUSTSEC-2026-0650).

### Fixes

- Update checks resume at the next launch after the system clock was wrong.

<details>
<summary>All changes</summary>

### Fixes

- After a wrong system clock, Graphene checks for updates again at the next launch instead of staying silent until the recorded date passes. ([#456](https://github.com/marmotz/graphene-term/pull/456))
- Security: a program sharing the user account can no longer crash Graphene with a crafted JSON message on the multiplexing socket, which used to bypass the parser's nesting limit until the stack overflowed. The JSON parser is updated to serde_json 1.0.157, closing the advisories RUSTSEC-2026-0649 and RUSTSEC-2026-0650. ([#458](https://github.com/marmotz/graphene-term/pull/458))

</details>

## 0.6.0 - 2026-12-06

### Features

- Help inside Graphene: the searchable user guide (`Ctrl+Shift+F1`), a cheat sheet of your shortcuts (`Ctrl+Shift+?`), a welcome page, occasional tips and a description of each setting.
- The user guide is now available in Spanish, German and Italian, translated by AI and not reviewed yet.
- Arch Linux users can install Graphene from the AUR (`graphene-term-bin`).

### Changes

- After an update, a banner offers to restart, and every window and the quick terminal come back on the new version with their tabs and running programs.
- The Linux archive of a release is now named `graphene-v<version>-x86_64-linux-gnu.tar.gz`, without `unknown`.

### Fixes

- On Linux, after an update replaced the running executable, new windows and the quick terminal open again; opening a window no longer takes the tabs of the quick terminal or leaves an empty window.
- The settings tab shows the right pointer, and its banner buttons and `Ctrl+Shift+Q` work. Interface texts no longer lose letters joined by the font, such as the i of "fi".

<details>
<summary>All changes</summary>

### Features

- Quit the quick terminal with `graphene --quick-quit`, or with **Quit the quick terminal** in its command palette and right-click menu. It asks for a confirmation when a program still runs. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Restart Graphene from the window once a newer version is installed: a banner offers it in every window and in the quick terminal, and the tabs come back on the new version with their programs still running. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Arch Linux users can install Graphene from the AUR with `paru -S graphene-term-bin` (or `yay`), and get new versions with their system updates. ([#450](https://github.com/marmotz/graphene-term/pull/450))
- The shortcuts list of the settings is grouped by category (tabs, panes, clipboard, blocks, scrolling and search, font, application): each group folds or unfolds from its heading, which shows its count, "Unfold all" and "Fold all" sit next to the filter, and a filter unfolds the groups where it finds actions. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- At the first launch, the help panel opens on a short welcome page of the key features, with their shortcuts. Open it again with Welcome page in the command palette, or turn it off with the new Help section of the settings (help.tips). ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Each setting of the settings tab now says what it does and gives its default, with a Learn more link that opens the help panel on that setting. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Now and then, a short tip shows in the bottom right corner of the window when a feature becomes useful, such as after your first split, a long command or a long scroll up: what it does, its shortcuts and a link to its help. Each tip shows once; turn them off with help.tips = false. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Press Ctrl+Shift+? to open a cheat sheet of every keyboard shortcut in the help panel, with your own changes, grouped and filterable, and an Edit button that opens the shortcuts settings. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Read the user guide without leaving Graphene: Ctrl+Shift+F1, or Help in the command palette, opens it in a resizable panel on the right of the window, on the page you read last. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Search the help panel: the field under its buttons finds a text in every page of the guide, whatever its case or accents, and opens the section you pick with the matches highlighted. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- The command palette now says what the selected action does under its name, and F1 opens its section of the user guide in the help panel. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- The help panel is easier to read, with clearer headings, code, tables and links, and a button in its header switches it between a light and a dark theme. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- The user guide is now available in Spanish, German and Italian, in the help panel and online, translated by AI and not reviewed yet. ([#454](https://github.com/marmotz/graphene-term/pull/454))

### Changes

- After an update, every open window and the quick terminal come back on the new version with their tabs and running programs, as soon as one of them restarts or a window of the new version opens. They no longer lose their panes. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- The Linux archive of a release is now named `graphene-v<version>-x86_64-linux-gnu.tar.gz`, without `unknown`. ([#453](https://github.com/marmotz/graphene-term/pull/453))

### Fixes

- On Linux, a Graphene that was running when an update replaced its executable can open new windows and start the quick terminal again. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Opening a window no longer takes the tabs of a running quick terminal, and a window kept in the background that was already taken back no longer opens an empty window in its place. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Over the settings tab, the pointer takes the shape of what is under it (arrow, hand, text cursor in a field) right away, instead of keeping the text cursor of the terminal hidden behind it until the window loses the focus. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- The settings tab shows the arrow pointer over its titles and labels, instead of the text cursor; their text can still be selected. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- Ctrl+Shift+Q (Quit) now works while the settings tab is shown. ([#451](https://github.com/marmotz/graphene-term/pull/451))
- Interface texts no longer lose letters joined by the font, such as the i of "fi" in a tab title or a menu. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- The buttons of the banner work while the settings tab is shown. ([#454](https://github.com/marmotz/graphene-term/pull/454))

</details>

## 0.5.1 - 2026-12-04

### Changes

- When Graphene refuses its runtime folder, the banner names the folder and the reason, and a banner too long for the window keeps its buttons reachable.

### Fixes

- Stricter file handling: a socket and script folder that is a symbolic link or belongs to another user is refused, one that is too open is closed to other users, and Kitty image errors no longer describe local files.
- Desktop notifications are rate limited, so that a looping program no longer floods the desktop; the limit can be changed in the settings.
- A large paste no longer holds up the other windows, and taking back a window with a long output no longer keeps the transfer memory.

<details>
<summary>All changes</summary>

### Changes

- When Graphene refuses its runtime folder (a symbolic link, not a folder, or a folder of another user), the banner of the windows that run their programs themselves names the folder and the reason. A banner too long for the window is now cut with an ellipsis, so its buttons stay reachable. ([#323](https://github.com/marmotz/graphene-term/pull/323))

### Fixes

- Kitty images: when the file or shared memory of an image cannot be used, programs always get the same error, as the protocol requires, so it no longer describes local files. A path replaced by a symbolic link while the image is loading is refused. ([#319](https://github.com/marmotz/graphene-term/pull/319))
- The folder of the sockets and shell integration scripts is now refused when it is a symbolic link or belongs to another user, and one of yours that is too open is closed to other users instead of disabling the shell integration. ([#323](https://github.com/marmotz/graphene-term/pull/323))
- A window that sends a lot at once, such as a large paste, no longer holds up the other windows and their programs. ([#324](https://github.com/marmotz/graphene-term/pull/324))
- Taking back a detached window with a long output no longer leaves Graphene holding the memory used to transfer it. ([#324](https://github.com/marmotz/graphene-term/pull/324))
- Limit the notifications sent to the desktop: a program that loops on notifications or on the bell no longer floods it. Each pane can send 5 notifications in a row, then one per second, and the latest one is never lost while the pane stays open and unseen. The count on the window's icon and the requests for attention follow the same limit. Change it in the Notifications section of the settings tab, or with `burst_count` and `per_second` in `[notifications.rate_limit]`; `per_second = 0` turns it off. ([#325](https://github.com/marmotz/graphene-term/pull/325))
- Failures that left no trace are now written in the log: a theme change that is refused or a terminal that cannot be woken up as warnings, and secondary ones (an unreadable themes folder, a temporary file that cannot be removed, the background server not answering) at the debug level. ([#329](https://github.com/marmotz/graphene-term/pull/329))
- When a program cannot write to the clipboard (OSC 52), or when the clipboard cannot be read for a paste, Graphene now writes a warning in its log instead of failing silently. ([#329](https://github.com/marmotz/graphene-term/pull/329))
- A version built from source no longer shares its background process with an installed release: its programs keep running when its window closes, instead of the banner saying that they will stop. ([#330](https://github.com/marmotz/graphene-term/pull/330))

</details>

## 0.5.0 - 2026-11-28

### Features

- Detached windows: a multiplexing server lets you take them back later.
- Keyboard and input: the kitty keyboard protocol, modifyOtherKeys and input method (IME) support.
- The interface is available in Spanish, German and Italian, with regional variants and formats.
- Search the pane history, set the font size of each pane, and keep the window open after a program with `-E`.
- The quick terminal can be switched on or off and is restored with the session; a "+" button adds a shortcut in the settings.

### Fixes

- Block navigation can select the current block, and the quick terminal no longer crashes after a size change in the settings.

<details>
<summary>All changes</summary>

### Features

- **mux:** multiplexing server, detached windows and reattachment ([#286](https://github.com/marmotz/graphene-term/pull/286))
- **keyboard:** kitty keyboard protocol and modifyOtherKeys ([#285](https://github.com/marmotz/graphene-term/pull/285))
- **input:** input method (IME) support ([#284](https://github.com/marmotz/graphene-term/pull/284))
- **i18n:** Fluent files, regional variants and formats, Spanish, German and Italian ([#283](https://github.com/marmotz/graphene-term/pull/283))
- **quick-terminal:** add a switch to enable the quick terminal ([#282](https://github.com/marmotz/graphene-term/pull/282))
- **search:** search the pane history ([#278](https://github.com/marmotz/graphene-term/pull/278))
- **settings:** inline "+" button to add a keybinding ([#274](https://github.com/marmotz/graphene-term/pull/274))
- **cli:** keep the window open after the program with -E ([#272](https://github.com/marmotz/graphene-term/pull/272))
- **pane-font-size:** per-pane font size ([#271](https://github.com/marmotz/graphene-term/pull/271))
- **quick-terminal:** restore the quick terminal with the session ([#270](https://github.com/marmotz/graphene-term/pull/270))

### Changes

- **input:** link the history search from the input methods section ([#287](https://github.com/marmotz/graphene-term/pull/287))
- **agents:** require updating the docs and READMEs with each change ([3246bcd](https://github.com/marmotz/graphene-term/commit/3246bcdad6d477e96fcfdfb16980de2c7a68abdc))

### Fixes

- **blocks:** let block navigation select the current block ([#281](https://github.com/marmotz/graphene-term/pull/281))
- **quick-terminal:** stop crashing after a size change in the settings ([#269](https://github.com/marmotz/graphene-term/pull/269))

</details>

## 0.4.0 - 2026-11-26

### Features

- Restore the session at launch, and start the quick terminal with the session.
- The settings are shown in a tab of the window, and command blocks are translucent cards.

### Fixes

- `--help` shows the help and unknown arguments are rejected; the full-height quick terminal stays beside the desktop panels, and its screen is picked from a list.

<details>
<summary>All changes</summary>

### Features

- **blocks:** translucent block cards ([#253](https://github.com/marmotz/graphene-term/pull/253))
- **quick-terminal-autostart:** start the quick terminal with the session ([#254](https://github.com/marmotz/graphene-term/pull/254))
- **session-restore:** restore the session at launch ([#241](https://github.com/marmotz/graphene-term/pull/241))
- **settings:** show the settings in a tab of the window ([#264](https://github.com/marmotz/graphene-term/pull/264))

### Fixes

- **cli:** show the help with --help and reject unknown arguments ([#265](https://github.com/marmotz/graphene-term/pull/265))
- **quick-terminal:** keep the full-height quick terminal beside the desktop panels ([#262](https://github.com/marmotz/graphene-term/pull/262))
- **settings:** pick the quick terminal screen from a list ([#242](https://github.com/marmotz/graphene-term/pull/242))

</details>

## 0.3.0 - 2026-11-22

### Features

- Drop-down quick terminal.
- Desktop notifications, unseen counters and a progress indicator (OSC 9;4).
- Font ligatures and OpenType features, and search in the shortcuts list.

<details>
<summary>All changes</summary>

### Features

- **quick-terminal:** drop-down quick terminal ([#240](https://github.com/marmotz/graphene-term/pull/240))
- **progress:** OSC 9;4 progress indicator ([#239](https://github.com/marmotz/graphene-term/pull/239))
- **font:** ligatures and OpenType features ([#238](https://github.com/marmotz/graphene-term/pull/238))
- **notifications:** desktop notifications and unseen counters ([#237](https://github.com/marmotz/graphene-term/pull/237))
- **settings:** search the shortcuts list by name or shortcut ([#235](https://github.com/marmotz/graphene-term/pull/235))

</details>

## 0.2.1 - 2026-11-21

### Changes

- Faster rendering and startup.

<details>
<summary>All changes</summary>

### Changes

- faster rendering and startup, split large modules ([#168](https://github.com/marmotz/graphene-term/pull/168))

</details>

## 0.2.0 - 2026-11-20

### Features

- Custom theme editor.
- Broadcast your typing to several panes (`Ctrl+Shift+B`), and keep your shortcuts in a dedicated `keybindings.toml` file.

<details>
<summary>All changes</summary>

### Features

- custom theme editor ([#167](https://github.com/marmotz/graphene-term/pull/167))
- pane broadcast (Ctrl+Shift+B) ([#158](https://github.com/marmotz/graphene-term/pull/158))
- dedicated keybindings.toml file ([#157](https://github.com/marmotz/graphene-term/pull/157))

### Changes

- public documentation and terminal comparison ([#151](https://github.com/marmotz/graphene-term/pull/151))

### Fixes

- **update:** stop notifying dev builds of their own published version ([bb8bdaa](https://github.com/marmotz/graphene-term/commit/bb8bdaa7fb61ebc45f67923af69358876255a211))

</details>

## 0.1.3 - 2026-11-18

### Features

- Rearrange panes with the mouse.

<details>
<summary>All changes</summary>

### Features

- rearrange panes with the mouse ([#138](https://github.com/marmotz/graphene-term/pull/138))

</details>

## 0.1.2 - 2026-11-18

### Fixes

- Abandoned and empty command lines get their own block, and edge panes resize from the opposite divider.
- Better app packaging and shell startup on macOS.

<details>
<summary>All changes</summary>

### Features

- animated fold chevron inside the card ([#131](https://github.com/marmotz/graphene-term/pull/131))

### Changes

- make shell injection tests platform-independent ([#123](https://github.com/marmotz/graphene-term/pull/123))

### Fixes

- give abandoned and empty command lines their own block ([#132](https://github.com/marmotz/graphene-term/pull/132))
- resize edge panes from opposite divider ([#122](https://github.com/marmotz/graphene-term/pull/122))
- **macos:** improve app packaging and shell startup ([706d569](https://github.com/marmotz/graphene-term/commit/706d569da57474b3c09c9ffcd303d39c450c6a1e))

</details>

## 0.1.1 - 2026-11-16

### Fixes

- Fixed the Linux release packages: they are built on Ubuntu 24.04, and the Arch package accepts release checksums with paths.

<details>
<summary>All changes</summary>

### Fixes

- **release:** build Linux packages on ubuntu-24.04 ([#121](https://github.com/marmotz/graphene-term/pull/121))
- **arch:** accept release checksums with paths ([#120](https://github.com/marmotz/graphene-term/pull/120))

</details>

## 0.1.0 - 2026-11-15

### Features

- First release: a GPU terminal emulator with tabs, split panes, a command palette and context menus.
- Command blocks and a rich input editor at the prompt.
- Inline images, clickable links, mouse reporting, and mouse selection with copy and paste.
- A settings window with hot reload and system appearance, an update banner and macOS builds.

<details>
<summary>All changes</summary>

### Features

- **release:** add macOS builds and categorized release notes ([1eadb44](https://github.com/marmotz/graphene-term/commit/1eadb44782498233919d775dac61af8d2f1966e9))
- add context menus for panes and tabs ([#111](https://github.com/marmotz/graphene-term/pull/111))
- **settings:** close the settings window on Escape ([#110](https://github.com/marmotz/graphene-term/pull/110))
- **palette:** only list the commands the current context allows ([#108](https://github.com/marmotz/graphene-term/pull/108))
- **settings:** add editable settings window ([#106](https://github.com/marmotz/graphene-term/pull/106))
- configuration settings, hot reload and system appearance ([#91](https://github.com/marmotz/graphene-term/pull/91))
- inline images and clickable links ([#84](https://github.com/marmotz/graphene-term/pull/84))
- tabs, split panes and command palette ([#83](https://github.com/marmotz/graphene-term/pull/83))
- rich input editor at the prompt ([#82](https://github.com/marmotz/graphene-term/pull/82))
- **blocks:** command blocks as one terminal per block ([#81](https://github.com/marmotz/graphene-term/pull/81))
- mouse reporting ([#61](https://github.com/marmotz/graphene-term/pull/61))
- update notification banner ([#60](https://github.com/marmotz/graphene-term/pull/60))
- **selection:** clear the selection only when its text really changes ([4f78a86](https://github.com/marmotz/graphene-term/commit/4f78a8638043f0c839bd13cac6559a01733e46b9))
- **selection:** auto-scroll while dragging past the grid edges ([2797e76](https://github.com/marmotz/graphene-term/commit/2797e76c84b9121f81f99909db54f62f75cc3b67))
- **selection:** add mouse selection, copy and primary selection paste ([c8b4b83](https://github.com/marmotz/graphene-term/commit/c8b4b8397b0a2bd7d3275bdf37e1c0b76a9cdee2))
- **selection:** highlight selected cells in the frame ([56bed15](https://github.com/marmotz/graphene-term/commit/56bed1553f8df1037ae2a52c12825575af56dc5c))
- **selection:** add selection helpers and pixel-to-cell geometry ([99296e1](https://github.com/marmotz/graphene-term/commit/99296e10106250b6ac5143e2d115c018b2aeae1a))
- initial GPU terminal emulator ([20b0585](https://github.com/marmotz/graphene-term/commit/20b0585f3ad1c4b6ca0bd9ab25827d9654a43d94))

</details>
