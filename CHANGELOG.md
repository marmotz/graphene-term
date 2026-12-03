# Changelog

## 0.5.1 - 2026-12-04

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

## 0.5.0 - 2026-11-28

### Features

- **mux:** multiplexing server, detached windows and reattachment
  ([#286](https://github.com/marmotz/graphene-term/pull/286))
- **keyboard:** kitty keyboard protocol and modifyOtherKeys ([#285](https://github.com/marmotz/graphene-term/pull/285))
- **input:** input method (IME) support ([#284](https://github.com/marmotz/graphene-term/pull/284))
- **i18n:** Fluent files, regional variants and formats, Spanish, German and Italian
  ([#283](https://github.com/marmotz/graphene-term/pull/283))
- **quick-terminal:** add a switch to enable the quick terminal
  ([#282](https://github.com/marmotz/graphene-term/pull/282))
- **search:** search the pane history ([#278](https://github.com/marmotz/graphene-term/pull/278))
- **settings:** inline "+" button to add a keybinding ([#274](https://github.com/marmotz/graphene-term/pull/274))
- **cli:** keep the window open after the program with -E ([#272](https://github.com/marmotz/graphene-term/pull/272))
- **pane-font-size:** per-pane font size ([#271](https://github.com/marmotz/graphene-term/pull/271))
- **quick-terminal:** restore the quick terminal with the session
  ([#270](https://github.com/marmotz/graphene-term/pull/270))

### Changes

- **input:** link the history search from the input methods section
  ([#287](https://github.com/marmotz/graphene-term/pull/287))
- **agents:** require updating the docs and READMEs with each change
  ([3246bcd](https://github.com/marmotz/graphene-term/commit/3246bcdad6d477e96fcfdfb16980de2c7a68abdc))

### Fixes

- **blocks:** let block navigation select the current block ([#281](https://github.com/marmotz/graphene-term/pull/281))
- **quick-terminal:** stop crashing after a size change in the settings
  ([#269](https://github.com/marmotz/graphene-term/pull/269))

## 0.4.0 - 2026-11-26

### Features

- **blocks:** translucent block cards ([#253](https://github.com/marmotz/graphene-term/pull/253))
- **quick-terminal-autostart:** start the quick terminal with the session
  ([#254](https://github.com/marmotz/graphene-term/pull/254))
- **session-restore:** restore the session at launch ([#241](https://github.com/marmotz/graphene-term/pull/241))
- **settings:** show the settings in a tab of the window ([#264](https://github.com/marmotz/graphene-term/pull/264))

### Fixes

- **cli:** show the help with --help and reject unknown arguments
  ([#265](https://github.com/marmotz/graphene-term/pull/265))
- **quick-terminal:** keep the full-height quick terminal beside the desktop panels
  ([#262](https://github.com/marmotz/graphene-term/pull/262))
- **settings:** pick the quick terminal screen from a list ([#242](https://github.com/marmotz/graphene-term/pull/242))

## 0.3.0 - 2026-11-22

### Features

- **quick-terminal:** drop-down quick terminal ([#240](https://github.com/marmotz/graphene-term/pull/240))
- **progress:** OSC 9;4 progress indicator ([#239](https://github.com/marmotz/graphene-term/pull/239))
- **font:** ligatures and OpenType features ([#238](https://github.com/marmotz/graphene-term/pull/238))
- **notifications:** desktop notifications and unseen counters
  ([#237](https://github.com/marmotz/graphene-term/pull/237))
- **settings:** search the shortcuts list by name or shortcut
  ([#235](https://github.com/marmotz/graphene-term/pull/235))

## 0.2.1 - 2026-11-21

### Changes

- faster rendering and startup, split large modules ([#168](https://github.com/marmotz/graphene-term/pull/168))

## 0.2.0 - 2026-11-20

### Features

- custom theme editor ([#167](https://github.com/marmotz/graphene-term/pull/167))
- pane broadcast (Ctrl+Shift+B) ([#158](https://github.com/marmotz/graphene-term/pull/158))
- dedicated keybindings.toml file ([#157](https://github.com/marmotz/graphene-term/pull/157))

### Changes

- public documentation and terminal comparison ([#151](https://github.com/marmotz/graphene-term/pull/151))

### Fixes

- **update:** stop notifying dev builds of their own published version
  ([bb8bdaa](https://github.com/marmotz/graphene-term/commit/bb8bdaa7fb61ebc45f67923af69358876255a211))

## 0.1.3 - 2026-11-18

### Features

- rearrange panes with the mouse ([#138](https://github.com/marmotz/graphene-term/pull/138))

## 0.1.2 - 2026-11-18

### Features

- animated fold chevron inside the card ([#131](https://github.com/marmotz/graphene-term/pull/131))

### Changes

- make shell injection tests platform-independent ([#123](https://github.com/marmotz/graphene-term/pull/123))

### Fixes

- give abandoned and empty command lines their own block ([#132](https://github.com/marmotz/graphene-term/pull/132))
- resize edge panes from opposite divider ([#122](https://github.com/marmotz/graphene-term/pull/122))
- **macos:** improve app packaging and shell startup
  ([706d569](https://github.com/marmotz/graphene-term/commit/706d569da57474b3c09c9ffcd303d39c450c6a1e))

## 0.1.1 - 2026-11-16

### Fixes

- **release:** build Linux packages on ubuntu-24.04 ([#121](https://github.com/marmotz/graphene-term/pull/121))
- **arch:** accept release checksums with paths ([#120](https://github.com/marmotz/graphene-term/pull/120))

## 0.1.0 - 2026-11-15

### Features

- **release:** add macOS builds and categorized release notes
  ([1eadb44](https://github.com/marmotz/graphene-term/commit/1eadb44782498233919d775dac61af8d2f1966e9))
- add context menus for panes and tabs ([#111](https://github.com/marmotz/graphene-term/pull/111))
- **settings:** close the settings window on Escape ([#110](https://github.com/marmotz/graphene-term/pull/110))
- **palette:** only list the commands the current context allows
  ([#108](https://github.com/marmotz/graphene-term/pull/108))
- **settings:** add editable settings window ([#106](https://github.com/marmotz/graphene-term/pull/106))
- configuration settings, hot reload and system appearance ([#91](https://github.com/marmotz/graphene-term/pull/91))
- inline images and clickable links ([#84](https://github.com/marmotz/graphene-term/pull/84))
- tabs, split panes and command palette ([#83](https://github.com/marmotz/graphene-term/pull/83))
- rich input editor at the prompt ([#82](https://github.com/marmotz/graphene-term/pull/82))
- **blocks:** command blocks as one terminal per block ([#81](https://github.com/marmotz/graphene-term/pull/81))
- mouse reporting ([#61](https://github.com/marmotz/graphene-term/pull/61))
- update notification banner ([#60](https://github.com/marmotz/graphene-term/pull/60))
- **selection:** clear the selection only when its text really changes
  ([4f78a86](https://github.com/marmotz/graphene-term/commit/4f78a8638043f0c839bd13cac6559a01733e46b9))
- **selection:** auto-scroll while dragging past the grid edges
  ([2797e76](https://github.com/marmotz/graphene-term/commit/2797e76c84b9121f81f99909db54f62f75cc3b67))
- **selection:** add mouse selection, copy and primary selection paste
  ([c8b4b83](https://github.com/marmotz/graphene-term/commit/c8b4b8397b0a2bd7d3275bdf37e1c0b76a9cdee2))
- **selection:** highlight selected cells in the frame
  ([56bed15](https://github.com/marmotz/graphene-term/commit/56bed1553f8df1037ae2a52c12825575af56dc5c))
- **selection:** add selection helpers and pixel-to-cell geometry
  ([99296e1](https://github.com/marmotz/graphene-term/commit/99296e10106250b6ac5143e2d115c018b2aeae1a))
- initial GPU terminal emulator
  ([20b0585](https://github.com/marmotz/graphene-term/commit/20b0585f3ad1c4b6ca0bd9ab25827d9654a43d94))
