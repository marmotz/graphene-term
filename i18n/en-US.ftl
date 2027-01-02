# English (United States): the reference. Every message of the application is defined
# here, and every other language defines a subset of these identifiers.

## Terminal actions

copy = Copy
paste = Paste
scroll-page-up = Scroll up one page
scroll-page-down = Scroll down one page
scroll-line-up = Scroll up one line
scroll-line-down = Scroll down one line
move-tab-left = Move tab left
move-tab-right = Move tab right
move-tab-to-new-window = Move tab to a new window
move-tab-to-window = Move tab to window…
move-tab = Move to window
add-to-tab-group = Add to group
move-to-tab-group = Move to group
move-to-new-window = New window
# $title: title of the window, $tabs: how many tabs it holds.
move-to-other-window = { $title } ({ $tabs ->
    [one] 1 tab
   *[other] { $tabs } tabs
})
move-tab-placeholder = Choose a window
untitled-window = Untitled window
scroll-to-top = Scroll to top
scroll-to-bottom = Scroll to bottom
font-size-increase = Increase font size
font-size-decrease = Decrease font size
font-size-reset = Reset font size
font-size-reset-all = Reset font size in all panes

## Command blocks actions

previous-block = Previous command block
next-block = Next command block
select-all-blocks = Select all blocks
clear-block-selection = Deselect all
select-block = Select block
deselect-block = Deselect block
select-up-to-here = Select up to here
copy-command = Copy block command
copy-output = Copy block output
copy-block = Copy block
toggle-fold = Fold / unfold block
toggle-fold-all = Fold / unfold all blocks
fold-block = Fold block
unfold-block = Unfold block
rerun-block = Rerun block
ssh-reconnect = Reconnect SSH
watch-block = Rerun block on each change
stop-watch = Stop watching
# Submenu of the right-click menu holding the actions on the clicked block.
block-submenu = Block
# Submenu of the right-click menu holding the copies and exports of a structured view.
data-submenu = Data
toggle-bookmark = Bookmark / unbookmark block
toggle-structured-view = Structured view / text
show-as-format = Show as { $format }
show-as-text = Show the text
toggle-filter = Filter the output / text
filter-output = Filter the output
copy-result = Copy result
copy-as-command = Copy as command
copy-value = Copy value
copy-row = Copy row
copy-subtree = Copy subtree
copy-path = Copy path
copy-all = Copy all
copy-all-shown = Copy all: as shown
copy-all-data = Copy all: everything
export-data = Export data
export-data-shown = Export: as shown
export-data-all = Export: everything
structured-text = Text
structured-table = Table
structured-filter = Filter:
structured-slow = Large output: the structured view may be slow
filter-label = Filter
filter-keep = keep
filter-exclude = exclude
filter-before = before
filter-after = after
filter-add-text = + text
filter-waiting = waiting for the end of the JSON
filter-not-json = the input is not JSON
filter-truncated = output cut: too large
filter-lines = { $shown ->
    [one] { $shown } line
   *[other] { $shown } lines
}
# $shown: the lines the filter leaves; $total: the lines of the output.
filter-count = { $total ->
    [one] { $shown } / { $total } line
   *[other] { $shown } / { $total } lines
}
block-menu = Block menu
rerun-no-command = This block has no command to run again.
rerun-other-host = The prompt is not on the host this command ran on.
reconnect-no-connection = There is no dropped connection to reconnect.
rerun-no-directory-change = This shell cannot go to the directory of the block.
rerun-directory-title = Run in the directory of the block?
rerun-directory-message = The prompt is no longer in the directory this command ran in.
rerun-directory-unavailable = This shell cannot go back there for one command. Open a new one.
rerun-directory-original = Block:  { $path }
rerun-directory-current = Prompt: { $path }
rerun-here = Run here
rerun-original = Original directory
rerun-directory-failed = Command not run: cannot enter { $path }
watch-remote = Files of a remote host cannot be watched.
watch-no-thread = The files cannot be watched.
watch-indicator = Watching
watch-stop-tooltip = Stop watching { $path }
watch-box-title = Rerun on each file change
watch-box-directory = Watched directory
watch-box-patterns = Also ignore
watch-box-patterns-hint = Patterns as in .gitignore, one per line. Files .gitignore excludes are already ignored.
watch-box-keys = { $modifier }+Enter: start   Tab: next field   Esc: cancel
watch-no-directory = This directory does not exist.
watch-invalid-pattern = Invalid pattern: { $pattern }
watch-directory-gone = Watch stopped: the directory was removed.
watch-limit = Watch stopped: the system limit of watched files is reached. Ignore more files or watch a smaller directory.
watch-failed = Watch stopped: { $error }
watch-stopped-cleared = Watch stopped: the screen was cleared.
watch-stopped-host = Watch stopped: the shell changed host.
blocks-selected = { $count ->
    [one] 1 block selected
   *[other] { $count } blocks selected
}
selection-export = Export
# Tooltip of the status bar of a block, on the left. $modifier: the key held to add or
# remove a block, Ctrl or Cmd.
block-status-bar = Click: select the block · Shift+click: range · { $modifier }+click: add or remove
name-bookmark = Name the bookmark
previous-bookmark = Previous bookmark
next-bookmark = Next bookmark
list-bookmarks = List the bookmarks
create-trigger = Create a trigger
bookmark-block = Bookmark block
remove-bookmark = Remove bookmark
# Summary of a folded block: its hidden output rows.
lines-hidden = { $rows ->
    [one] { $rows } line hidden
   *[other] { $rows } lines hidden
}
# Explanations under the last failed command, then the button inserting the suggested
# command at the prompt.
failure-command-not-found = The command "{ $name }" was not found. It may not be installed, or its name may be misspelled.
failure-command-unknown = A command was not found. It may not be installed, or its name may be misspelled.
failure-not-executable = "{ $path }" is not allowed to run. Give it the permission to be executed, then run it again.
failure-permission = You are not allowed to access "{ $path }". Check who owns it and its permissions.
failure-permission-unknown = You are not allowed to do this. Check the permissions of the files involved.
failure-no-such-file = "{ $path }" does not exist. Check the name and the folder you are in.
failure-no-such-file-unknown = A file or folder does not exist. Check the names and the folder you are in.
failure-port-in-use = Port { $port } is already used by another program. Stop that program, or choose another port.
failure-port-in-use-unknown = The network port is already used by another program. Stop that program, or choose another port.
failure-disk-full = The disk is full. Free some space, then run the command again.
failure-insert = Insert
failure-run = Run

## Search bar

open-search = Search the pane's history
open-history = Search the block history
hints = Label the targets on screen
copy-mode = Copy mode
copy-left = Cursor left
copy-right = Cursor right
copy-up = Cursor up
copy-down = Cursor down
copy-word-next = Next word
copy-word-previous = Previous word
copy-word-end = End of word
copy-line-start = Start of line
copy-line-end = End of line
copy-first-non-blank = First character of the line
copy-page-up = Cursor one page up
copy-page-down = Cursor one page down
copy-block-start = Start of block
copy-block-end = End of block
copy-select = Select characters
copy-select-lines = Select lines
copy-select-block = Select a rectangle
copy-extend-left = Extend selection left
copy-extend-right = Extend selection right
copy-extend-up = Extend selection up
copy-extend-down = Extend selection down
hint-open = Open
hint-insert = Insert
# Name of the global shortcut, shown by the desktop under Wayland.
global-shortcut-description = Show or hide the quick terminal
hint-help = Hint mode · Type a label, then c copy · o open · i insert · Space select several · Esc quit
hint-check = Check / uncheck
hint-checked = Hint mode · { $count } checked · Type another label then Space, or Enter to act on them · Esc quit
search-placeholder = Search
invalid-regex = Invalid regex
search-zone-both = All
search-zone-command = Commands
search-zone-output = Output
search-status-all = Any
search-status-success = Success
search-status-failure = Failure

## Tabs and panes actions

new-window = New window
toggle-fullscreen = Toggle full screen
toggle-presentation-mode = Toggle presentation mode
reopen-closed = Reopen closed tab or pane
new-tab = New tab
close-tab = Close the tab
close-pane = Close pane
next-tab = Next tab
previous-tab = Previous tab
# $tab: 1-based tab number.
go-to-tab = Go to tab { $tab }
split-right = Split right
split-down = Split down
focus-pane = { $direction ->
    [left] Focus pane on the left
    [right] Focus pane on the right
    [up] Focus pane above
   *[down] Focus pane below
}
resize-pane = { $direction ->
    [left] Resize pane to the left
    [right] Resize pane to the right
    [up] Resize pane upwards
   *[down] Resize pane downwards
}
next-pane = Next pane
previous-pane = Previous pane
toggle-zoom = Zoom / unzoom pane
toggle-broadcast-all = Broadcast input to all panes / stop
toggle-pane-private = Private pane: record nothing / stop
toggle-tab-private = Private tab: record nothing / stop
zoom-pane = Zoom the pane
unzoom-pane = Unzoom the pane
split-vertical = Split vertically
split-horizontal = Split horizontally
equalise-panes = Equalise panes
detach-pane = Move pane to a new tab
rename-tab = Rename the tab
# Palette entry coloring the active tab. $color: red, green, yellow, blue, magenta, cyan,
# custom or default.
tab-color = { $color ->
    [red] Color the tab red
    [green] Color the tab green
    [yellow] Color the tab yellow
    [blue] Color the tab blue
    [magenta] Color the tab magenta
    [cyan] Color the tab cyan
    [custom] Color the tab with a custom color...
   *[default] Remove the tab color
}
# Submenu of the tab menu, and its entries.
tab-color-menu = Color
tab-color-name = { $color ->
    [red] Red
    [green] Green
    [yellow] Yellow
    [blue] Blue
    [magenta] Magenta
    [cyan] Cyan
    [custom] Other...
   *[default] Default
}
# Box asking for a color of a tab: its heading, its help line and its refusal.
tab-color-heading = Tab color
tab-color-hint = Type a color as #rrggbb, or leave empty for the default.
tab-color-invalid = This is not a color: type # and six hexadecimal digits.
# Entries of the tab menu, of the menu of a group label and of the palette about groups of
# tabs; new-tab-group and rename-tab-group also head the box asking the name.
new-tab-group = New tab group
remove-tab-from-group = Remove from the group
rename-tab-group = Rename the group
collapse-tab-group = Collapse the group
expand-tab-group = Expand the group
ungroup-tabs = Ungroup the tabs
# Submenu of the tab menu choosing the group of the tab.
tab-group-menu = Group
# Palette entry coloring the group of the active tab. $color: red, green, yellow, blue,
# magenta, cyan or custom.
tab-group-color = { $color ->
    [red] Color the tab group red
    [green] Color the tab group green
    [yellow] Color the tab group yellow
    [blue] Color the tab group blue
    [magenta] Color the tab group magenta
    [cyan] Color the tab group cyan
   *[custom] Color the tab group with a custom color...
}
# Box asking for a color of a group: its heading and its help line.
tab-group-color-heading = Group color
tab-group-color-hint = Type a color as #rrggbb.
# Palette entry giving the active tab an icon. $icon: the name of an icon, or automatic.
tab-icon = { $icon ->
    [shell] Set the tab icon: Shell
    [editor] Set the tab icon: Editor
    [ssh] Set the tab icon: SSH
    [docker] Set the tab icon: Containers
    [kubernetes] Set the tab icon: Kubernetes
    [git] Set the tab icon: Git
    [python] Set the tab icon: Python
    [rust] Set the tab icon: Rust
    [javascript] Set the tab icon: JavaScript
    [java] Set the tab icon: Java
    [database] Set the tab icon: Database
    [build] Set the tab icon: Build
    [packages] Set the tab icon: Packages
    [files] Set the tab icon: File manager
    [pager] Set the tab icon: Pager
    [monitor] Set the tab icon: System monitor
    [network] Set the tab icon: Network
    [assistant] Set the tab icon: Assistant
    [program] Set the tab icon: Other program
   *[automatic] Automatic tab icon
}
# Submenu of the tab menu, and its entries.
tab-icon-menu = Icon
tab-icon-name = { $icon ->
    [shell] Shell
    [editor] Editor
    [ssh] SSH
    [docker] Containers
    [kubernetes] Kubernetes
    [git] Git
    [python] Python
    [rust] Rust
    [javascript] JavaScript
    [java] Java
    [database] Database
    [build] Build
    [packages] Packages
    [files] File manager
    [pager] Pager
    [monitor] System monitor
    [network] Network
    [assistant] Assistant
    [program] Other program
   *[automatic] Automatic
}
themes = Themes
more-themes = More...
command-palette = Command palette
insert-snippet = Insert a snippet
snippets-placeholder = Type a snippet
bookmarks-placeholder = Type a bookmark or a command
startup-placeholder = Choose what to open
restore-last-session = Restore the last session
empty-window = Empty window
layout-tag = Layout
snippet-popup-keys = Tab: next value · Shift+Tab: previous · Enter: insert · Esc: cancel
snippet-global = global
# Settings window, snippets section.
add = Add
remove = Remove
snippets-global-root = Global snippets
# $name: the folder of the project.
snippets-project-root = Project { $name }
# $path: the current folder of the active pane.
snippets-current-root = Current folder: { $path }
snippets-current-pending = .graphene/snippets is created with the first snippet
snippets-add-folder = Add a location
snippets-add-folder-hint = A folder of snippets, or a project with a .graphene/snippets folder. ~ stands for the home folder.
snippets-folder-missing = This folder does not exist
snippets-new-category = New category
snippets-subcategory = Subcategory
snippets-no-category = No category
snippets-search = Search a snippet
snippets-move = Move
snippets-warnings = Warnings
snippets-advanced = Advanced options
snippets-new-snippet = New snippet
snippets-name-invalid = Enter a name without a slash
snippets-name-taken = This name is already used
# $name: the category or the snippet to delete.
snippets-confirm-delete = Delete { $name }? This cannot be undone.
snippets-empty = Nothing here yet
snippet-save = Save
edit = Edit
# Short help under a field of the snippet form.
snippet-hint = { $hint ->
    [name] Shown in the command palette. Unique in its location.
    [command] Press Enter for a new line. Write {"{{"}name{"}}"} where a value is asked for.
    [description] Shown next to the name and searched with it.
    [tags] Words to find the snippet by topic.
    [credits] Author, URL and e-mail are optional: they credit a shared snippet.
   *[params] Found in the command. The default is preselected when the value is asked, and the help is shown under the field.
}
snippet-params-hint = Parameters are the names between double braces in the command.
# $name: the snippet that is ignored.
snippet-notice-duplicate = { $name } is also defined by an earlier file: this one is ignored.
# $param: the parameter, $snippet: the snippet that declares it.
snippet-notice-unused = Parameter { $param } of { $snippet } is not used in the command.
# Label of a field of the snippet form.
snippet-label = { $label ->
    [name] Name
    [category] Category
    [command] Command
    [description] Description
    [tags] Tags (comma-separated)
    [author] Author
    [url] URL
    [mail] E-mail
    [params] Parameters
    [param-default] Default
   *[param-help] Help
}
open-settings = Settings
quit = Quit Graphene
quit-quick-terminal = Quit the quick terminal
restart-graphene = Restart Graphene
toggle-help = Help
show-shortcuts = Keyboard shortcuts
show-welcome = Welcome page
show-onboarding = First steps

## Settings window

settings-section = { $section ->
    [language] Language
    [font] Font
    [window] Window
    [scrollback] Scrollback
    [blocks] Blocks
    [history] Block history
    [cursor] Cursor
    [effects] Effects
    [selection] Selection
    [tabs] Tabs
    [presentation] Presentation
    [theme] Theme
    [keyboard] Keyboard
    [triggers] Triggers
    [notifications] Notifications
    [quick-terminal] Quick terminal
    [help] Help
    [snippets] Snippets
    [ssh] SSH
    [profiles] Profiles
    [layouts] Layouts
    [links] Links
    [hints] Hints
    [secrets] Secrets
   *[updates] Updates
    [assistant] Assistant
}
# Title of a group of sections in the sidebar of the settings.
settings-sidebar-group = { $group ->
    [appearance] Appearance
    [terminal] Terminal
    [automation] Keyboard and automation
    [sessions] Sessions
   *[application] Application
}
settings-field = { $field ->
    [language] Language
    [font-family] Family
    [font-size] Size
    [font-line-height] Line height
    [font-letter-spacing] Letter spacing
    [font-ligatures] Ligatures
    [font-features] OpenType features
    [font-bold-family] Bold font
    [font-bold-style] Bold style
    [font-italic-family] Italic font
    [font-italic-style] Italic style
    [font-bold-italic-family] Bold italic font
    [font-bold-italic-style] Bold italic style
    [startup-mode] Window size
    [window-startup] At launch
    [default-layout] Default layout
    [window-width] Width
    [window-height] Height
    [padding] Padding
    [background-opacity] Background opacity
    [window-progress] Show program progress
    [on-close] When a window closes
    [remote-control] Allow remote control
    [scrollback-lines] Lines kept
    [standard-marks] Blocks from standard marks
    [subshell-integration] Integrate sub-shells
    [history-enabled] Record the history
    [history-max-size-mb] Maximum size (MiB)
    [history-max-age-days] Maximum age (days)
    [blocks-show-duration] Duration
    [blocks-show-exit-code] Exit code
    [blocks-show-start-time] Start time
    [blocks-rerun-button] Rerun button
    [blocks-copy-command-button] Copy command button
    [blocks-copy-output-button] Copy output button
    [blocks-menu-button] Menu button
    [blocks-failure-dashes] Dashed stripe
    [cursor-shape] Shape
    [cursor-blinking] Blinking
    [effects-cursor] Cursor effect
    [effects-window] Window effect
    [effects-window-scope] Area of the window effect
    [effects-animated] Animate your shaders
    [effects-reduced-motion] Reduced motion
    [keyboard-ime] Input method (IME)
    [keyboard-sequence-timeout] Time between the keys of a sequence (ms)
    [keyboard-key-hints-delay] Delay before the key hints (ms)
    [word-separators] Word separators
    [program-write] Clipboard writes by programs
    [confirm-paste] Confirm multi-line pastes
    [tab-position] Position
    [tab-icons] Program icons
    [theme-follow] Follow the system appearance
    [theme-name] Theme
    [theme-light] Light theme
    [theme-dark] Dark theme
    [theme-minimum-contrast] Minimum contrast
    [updates-check] Check for updates
    [updates-interval] Check interval
    [updates-whats-new] Show what's new after an update
    [notifications-program] Notifications from programs
    [notifications-command-finished] Notify when a long command finishes
    [notifications-command-threshold] Long command threshold (seconds)
    [notifications-bell] Notify on terminal bell
    [notifications-burst-count] Notifications in a row before limiting
    [notifications-per-second] Notifications per second after that (0: no limit)
    [quick-terminal-enabled] Enable the quick terminal
    [quick-terminal-hotkey] Global shortcut
    [quick-terminal-edge] Screen edge
    [quick-terminal-size] Size (% of the screen)
    [quick-terminal-screen] Screen
    [quick-terminal-animation] Slide duration (ms)
    [quick-terminal-hide-on-focus-loss] Hide when the focus is lost
    [help-tips] Tips and explanations
    [presentation-text-size] Text size (%)
    [presentation-show-keys] Show the keys pressed
    [presentation-mute-notifications] Mute notifications
    [presentation-mask-secrets] Mask secrets
    [snippets-project] Load the snippets of projects
    [ssh-integration] Integration
    [default-profile] Default profile
    [file-paths] Clickable file paths
   *[quick-terminal-autostart] Start with the session
    [ai-enabled] Turn the assistant on
    [ai-provider] Default provider
}
# Title of a group of fields in a section of the settings window.
settings-group = { $group ->
    [layout-list] Layouts
    [profile-list] Profiles
    [rules] Rules
    [built-in-triggers] Built-in triggers
    [own-triggers] Your triggers
    [startup] Startup
    [appearance] Appearance
    [effects] Effects
    [closing] Closing
    [remote-control] Remote control
    [clipboard] Clipboard
    [triggers] Triggers
    [limits] Limits
    [display] Display
    [hosts] Hosts
    [history-state] State
    [font-faces] Bold and italic
    [font-fallback] Fallback fonts
    [history-hosts] Recorded SSH hosts
    [history-commands] Excluded commands
    [history-directories] Excluded folders
    [open-rules] Open rules
    [hint-patterns] Custom patterns
    [secret-rules] Detection rules
   *[behavior] Behavior
    [providers] Providers
    [failed-blocks] Failed blocks
}
# Line under each field of the settings window: what it does and its default.
# $default: the default of a number field, formatted for the language.
settings-field-hint = { $field ->
    [language] Language of the menus, the palette and the settings. Default: the system's.
    [font-family] Font of the terminal text. Default: the system monospace font.
    [font-size] Size of the terminal text, in points. Default: { $default }.
    [font-line-height] Height of a line, as a multiple of the font size, from 1 to 2. Default: { $default }.
    [font-letter-spacing] Pixels added between characters, or removed when negative, from -2 to 10. Default: { $default }.
    [font-ligatures] Draws -> or === as one symbol, with the fonts that have ligatures. Default: on.
    [font-features] OpenType features of the font, such as zero or ss01. Default: none.
    [font-bold-family] Font of bold text. Default: the terminal font.
    [font-bold-style] Weight and slant of bold text. Default: Bold.
    [font-italic-family] Font of italic text. Default: the terminal font.
    [font-italic-style] Weight and slant of italic text. Default: Italic.
    [font-bold-italic-family] Font of bold italic text. Default: the terminal font.
    [font-bold-italic-style] Weight and slant of bold italic text. Default: Bold Italic.
    [startup-mode] Size of a new window. Default: configured size.
    [window-startup] What Graphene opens when it starts. Default: empty window.
    [default-layout] Layout opened at launch when Window › At startup is set to a layout. Default: none.
    [window-width] Width of a new window, in pixels. Default: { $default }.
    [window-height] Height of a new window, in pixels. Default: { $default }.
    [padding] Space around the text, in pixels. Default: { $default }.
    [background-opacity] From 0 (transparent) to 1 (opaque). Default: { $default }.
    [window-progress] Program progress in tabs and taskbar. Default: on.
    [on-close] What closing a window does to the programs still running. Default: ask.
    [remote-control] The graphene ctl command can list the windows, tabs and panes. Default: on.
    [scrollback-lines] History lines kept by each pane. Default: { $default }.
    [standard-marks] Shells without the integration, also inside an integrated one (kubectl exec), cut blocks with their OSC 133 marks and tell their directory with OSC 7. Default: on.
    [subshell-integration] A bash, zsh or fish typed in a shell of Graphene, or opened with sudo, su, docker or podman, keeps full command blocks, history and directory. Default: on.
    [history-enabled] Commands and their output, encrypted on this computer, recognized secrets masked. Default: off.
    [history-max-size-mb] The oldest blocks are removed beyond it. Default: { $default }.
    [history-max-age-days] Older blocks are removed. Default: { $default }.
    [blocks-show-duration] Run time in the block header, from 1 s. Default: on.
    [blocks-show-exit-code] Exit code of a failed command in the header. Default: on.
    [blocks-show-start-time] Start of the command, with the date before today. Default: on.
    [blocks-rerun-button] Runs the command of the hovered block again. Default: on.
    [blocks-copy-command-button] Copies the command of the hovered block. Default: on.
    [blocks-copy-output-button] Copies the output of the hovered block. Default: on.
    [blocks-menu-button] Opens the menu of the hovered block. Default: on.
    [blocks-failure-dashes] Dashes the status stripe of a failed command. Default: on.
    [cursor-shape] Shape of the cursor; programs can change it. Default: block.
    [cursor-blinking] Makes the cursor blink; programs can change it. Default: off.
    [effects-cursor] Animates the text cursor. Default: off.
    [effects-window] Changes the look of the window. Default: off.
    [effects-window-scope] Part of the window the effect covers. Default: terminal text.
    [effects-animated] Redraws your own shaders continuously. Default: off.
    [effects-reduced-motion] Turns every animation off. Default: off.
    [keyboard-ime] Types through the system input method: CJK text, emoji. Default: on.
    [keyboard-sequence-timeout] Time to type the next key of a shortcut sequence; 0 waits forever. Default: { $default }.
    [keyboard-key-hints-delay] Wait before the next keys of a sequence or a mode are listed. Default: { $default }.
    [word-separators] Characters that end a word when you double-click.
    [program-write] What a program which copies text may do, from the active pane of the focused window. Default: allow.
    [confirm-paste] Asks before pasting several lines into a program which would run each one at once. Default: on.
    [tab-position] Edge of the window the tab bar is on. Default: top.
    [tab-icons] Shows on each tab an icon of the program of its active pane. An icon picked for a tab always shows. Default: on.
    [theme-follow] Switches between a light and a dark theme with the system. Default: off.
    [theme-name] Theme of the terminal and the interface. Default: Graphene Night.
    [theme-light] Theme used while the system is in light mode.
    [theme-dark] Theme used while the system is in dark mode.
    [theme-minimum-contrast] Adjusts terminal text too faint to read on its background. Default: off.
    [updates-check] Asks GitHub for a newer version. Default: on.
    [updates-interval] Time between two checks. Default: automatic, every 24 hours.
    [updates-whats-new] Lists the changes after an update, offline. Default: on.
    [notifications-program] Shows the notifications that programs send. Default: on.
    [notifications-command-finished] Notifies when a long command finishes. Default: on.
    [notifications-command-threshold] Shorter commands do not notify. Default: { $default }.
    [notifications-bell] Turns the terminal bell into a notification. Default: off.
    [notifications-burst-count] Notifications a pane can send at once. Default: { $default }.
    [notifications-per-second] Pace of the notifications past that number. Default: { $default }.
    [quick-terminal-enabled] Lets Graphene start the quick terminal. Default: off.
    [quick-terminal-hotkey] Shows or hides the quick terminal from any application. Under Wayland, the desktop asks you to confirm it and may use another key. Default: none.
    [quick-terminal-edge] Edge of the screen it slides from. Default: top.
    [quick-terminal-size] Its height, or its width from a side edge. Default: { $default }.
    [quick-terminal-screen] Screen it shows on. Default: the screen under the mouse cursor.
    [quick-terminal-animation] Duration of the slide; 0 for none. Default: { $default }.
    [quick-terminal-hide-on-focus-loss] Hides it when another window takes the focus. Default: on.
    [help-tips] Occasional tips, and failed commands explained. Default: on.
    [presentation-text-size] Text of the panes in presentation mode; 100 keeps its size. Default: { $default }.
    [presentation-show-keys] Shortcuts and special keys in presentation mode, never the typed text. Default: on.
    [presentation-mute-notifications] No desktop notification or badge in presentation mode. Default: on.
    [presentation-mask-secrets] Recognized secrets drawn as bullets in presentation mode. Detection does not find every secret. Default: on.
    [snippets-project] Reads .graphene/snippets here and above. Default: on.
    [ssh-integration] Command blocks on the hosts reached with ssh. Default: cached.
    [default-profile] Profile of the panes opened without one, from the profiles folder. Default: none.
    [file-paths] Paths of existing files in the output open in your editor, at their line. On by default.
   *[quick-terminal-autostart] Starts it hidden when you log in. Default: off.
    [ai-enabled] Ask a model to explain, correct or propose a command. Default: off.
    [ai-provider] The provider a conversation starts with. Default: the first one.
}
choice-effect = { $effect ->
   *[off] Off
    [glide] Glide
    [fade] Fade
    [crt] CRT screen
}
choice-window-scope = { $scope ->
   *[terminal] Terminal text
    [interface] Panels and bars too
    [window] Whole window
}
effect-file = File…
not-a-shader-file = Enter the path of a .wgsl file
effects-guide = About effects and your own shaders in the guide
system-monospace = System monospace
no-profile = None
no-layout = None
active-screen = Screen under the mouse cursor
primary-screen = Primary screen
unknown-keys = Unknown keys
# $key: unknown key of the file, $line: its 1-based line.
key-at-line = { $key } (line { $line })
fix-file-by-hand = The file cannot be read: fix it by hand. The settings stay disabled until then.
quick-terminal-unavailable-on-wayland = The quick terminal needs XWayland on Wayland, and none is available
quick-terminal-disabled = Turn it on to change the settings below. Takes effect the next time Graphene starts.
cannot-save = Cannot save the change: { $error }
not-a-number = Enter a number
not-a-whole-number = Enter a whole number
at-least = Must be at least { $min }
at-most = Must be at most { $max }

## Keyboard shortcuts

add-shortcut = Add
add-shortcut-hint = Add shortcut
change-shortcut = Change
remove-shortcut = Remove this shortcut
no-shortcut = No shortcut
# $value: the default value of the setting, as its control shows it.
reset-to-default = Reset to default ({ $value })
modified-only = Modified only
no-modified-settings = No setting differs from its default.
no-modified-shown = No modified setting to show in this section.
reset-section = Reset section…
# $names: the names of the modified settings of the section, separated by commas.
confirm-reset-section = Reset these settings to their default values: { $names }?
reset-section-confirm = Reset
default-on = on
default-off = off
default-empty = empty
press-shortcut = Press a shortcut · Esc to cancel
press-keys = Press the keys · Enter to confirm · Esc to cancel
# $shortcut: key names of the captured shortcut, $action: label of the other action.
already-used-by = { $shortcut }: Already used by { $action }
# $shortcut: the captured keys, $other: the sequence they overlap with.
sequence-conflict = { $shortcut } conflicts with { $other }: a shortcut cannot also start a sequence
replace = Replace
filter-actions = Filter actions
no-action-matches = No action matches
search-shortcut = Find a shortcut
no-action-for-shortcut = No action uses this shortcut
# $group: the group, one of the selector keys below.
action-group = { $group ->
    [tabs] Tabs
    [panes] Panes
    [clipboard] Clipboard
    [blocks] Blocks
    [scroll] Scrolling and search
    [font] Font
   *[application] Application
}
# $count: number of shortcuts in the group, or of matches while a filter is set.
action-group-count = { action-group } ({ $count })
settings-shortcuts-title = Keyboard shortcuts
unfold-all = Unfold all
fold-all = Fold all

## Theme editor

theme-editor = Theme editor
theme-editor-intro = Change the colors of your own themes. Built-in themes cannot be changed: duplicate one to get a copy you can edit.
theme-colors-hint = Click a swatch to pick a color, or type or paste its #rrggbb code. Each change is saved to the theme file right away.
invalid-hex-color = Enter a color as #rrggbb
open-themes-folder = Open the themes folder
import-theme = Import a theme…
theme-import = Theme import
theme-import-intro = Use a theme file of iTerm2, Kitty, Alacritty or Ghostty. Its colors are shown in the theme editor below, and nothing is written until you save.
theme-import-preview = Not saved yet: the terminal shows the colors of this imported theme until you save or cancel.
theme-import-name = Theme name
theme-import-save = Save
theme-import-colors-hint = Click a swatch to pick a color, or type or paste its #rrggbb code. Nothing is written until you save.
theme-import-taken = You already have a theme named { $name }. Replace it, or type another name.
theme-import-built-in = { $name } is a built-in theme: type another name.
theme-import-replace = Replace
theme-import-read-error = Cannot read the file: { $error }
theme-import-too-large = This file is larger than 1 MiB: it is not a theme.
theme-import-syntax-error = This file is not a valid theme: { $error }
theme-import-no-colors = This file has no background or text color: it is not a theme Graphene can import.
theme-import-unsupported-color = { $key }: the color { $value } is not supported and was left out.
theme-import-include = The included file { $file } is not read.
theme-import-more-warnings = { $count ->
    [one] { $count } more item was left out.
   *[other] { $count } more items were left out.
}
edited-theme = Theme to edit
duplicate = Duplicate
rename = Rename
delete = Delete
new-theme-name = New name
confirm = Confirm
confirm-delete-theme = Delete the theme { $name }? Its file is removed.
built-in-theme = This built-in theme cannot be changed. Click Duplicate to create a copy you can edit.
keep-text-color = Keep the text color
theme-color-group = { $group ->
    [terminal] Terminal colors
    [normal] Normal ANSI colors
    [bright] Bright ANSI colors
   *[interface] Interface colors
}
theme-color = { $key ->
    [foreground] Text
    [background] Background
    [cursor] Cursor
    [cursor-text] Text under the cursor
    [selection-background] Selection background
    [selection-foreground] Selected text
    [normal-black] Normal black
    [normal-red] Normal red
    [normal-green] Normal green
    [normal-yellow] Normal yellow
    [normal-blue] Normal blue
    [normal-magenta] Normal magenta
    [normal-cyan] Normal cyan
    [normal-white] Normal white
    [bright-black] Bright black
    [bright-red] Bright red
    [bright-green] Bright green
    [bright-yellow] Bright yellow
    [bright-blue] Bright blue
    [bright-magenta] Bright magenta
    [bright-cyan] Bright cyan
    [bright-white] Bright white
    [tab-bar-background] Tab bar background
    [tab-active-background] Active tab background
    [tab-active-text] Active tab text
    [tab-inactive-text] Inactive tab text
    [pane-border] Pane border
    [pane-broadcast] Broadcast pane title bar
    [palette-background] Command palette background
    [palette-text] Command palette text
    [palette-match] Command palette matches
    [palette-selection-background] Command palette selection
    [banner-background] Banner background
    [banner-text] Banner text
    [search-match-background] Search matches
    [hint-label-foreground] Hint label text
    [hint-label-background] Hint label background
    [hint-target-background] Hint target background
    [hint-checked-background] Checked hint target
   *[search-current-background] Current search match
}
theme-name-error = { $error ->
    [empty] Enter a name
    [invalid] A name cannot contain / or \ nor start with a dot
   *[taken] A theme with this name already exists
}

## Help panel

help-back = Back
help-forward = Forward
help-online = Open this page online
help-search = Search the guide
help-no-results = No results
help-learn-more = Learn more
help-light-theme = Switch to the light theme
help-dark-theme = Switch to the dark theme
help-clear-search = Clear the search
# $count: sections the search found, at least 1.
help-results = { $count ->
    [one] 1 result
   *[other] { $count } results
}
help-shortcuts-intro = Every shortcut as it is set now, your changes included.
help-filter-shortcuts = Filter by name or key
help-edit-shortcuts = Edit
help-no-shortcut = No shortcut
help-or = or
help-shortcuts-guide = About shortcuts in the guide
# $group: a group of the cheat sheet whose keys cannot be changed.
help-sheet-group = { $group ->
    [prompt] At the prompt
   *[palette] In the command palette
}
# $key: keys of the prompt or of the command palette, in the cheat sheet.
help-sheet-key = { $key ->
    [word] Start of the previous / next word
    [delete-word] Erase the word before / after the cursor
    [line] Start / end of the line
    [buffer] Start / end of a multi-line command
    [select-char] Extend the selection by a character
    [select-line] Extend the selection by a line
    [select-to-line] Extend the selection to the start / end of the line
    [select-word] Extend the selection to the start / end of a word
    [select-all] Select the whole command line
    [new-line] New line, without running the command
    [palette-choose] Choose an entry
    [palette-run] Run the entry
    [palette-split-host] Open the SSH host to the right / below
    [palette-help] Open the help of the entry
   *[palette-close] Close the palette
}

## Command palette

palette-placeholder = Type a command, a tab or a pane
# Titles of the groups of the command palette, beside those of the actions (action-group).
palette-recent = Recent
palette-snippets = Snippets
palette-launch = Layouts and profiles
palette-modes = Modes
palette-bookmarks = Bookmarks
palette-hosts = SSH hosts
# $host: a host name of the SSH configuration, or a destination such as user@server.
connect-host = Connect to { $host }
# Foot of the command palette, after the keys opening the selected SSH host.
palette-host-tab = New tab
palette-host-right = Right
palette-host-down = Below
secret-answer = The Answer to the Ultimate Question
secret-author = marmotz on GitHub
secret-graphene = Graphene
# $tab: 1-based tab number, $title: the tab title.
tab-entry = Tab { $tab }: { $title }
# $tab, $pane: 1-based numbers, $title: the pane title.
pane-entry = Tab { $tab } > pane { $pane }: { $title }
# Line under the selected action of the palette: what it does. $action: the id of the
# action, its `_` written `-`.
action-description = { $action ->
    [new-window] Opens another window, in the folder of the active pane.
    [toggle-fullscreen] Makes the window fill the screen, or gives it back its size.
    [toggle-presentation-mode] Enlarges the text of the panes to show the window, or puts it back.
    [reopen-closed] Opens the last closed tab or pane again, with new shells.
    [new-tab] Opens a tab after the last one, with a new shell.
    [close-tab] Closes the tab and its panes, asking first if a program runs.
    [rename-tab] Gives the tab a name of your own instead of its title.
    [tab-color-red] Tints the tab with the red of the theme.
    [tab-color-green] Tints the tab with the green of the theme.
    [tab-color-yellow] Tints the tab with the yellow of the theme.
    [tab-color-blue] Tints the tab with the blue of the theme.
    [tab-color-magenta] Tints the tab with the magenta of the theme.
    [tab-color-cyan] Tints the tab with the cyan of the theme.
    [tab-color-custom] Tints the tab with the #rrggbb value you type.
    [tab-color-default] Gives the tab its default look back.
    [tab-icon-shell] Shows a terminal icon on the tab, whatever it runs.
    [tab-icon-editor] Shows a pencil icon on the tab, whatever it runs.
    [tab-icon-ssh] Shows a globe icon on the tab, whatever it runs.
    [tab-icon-docker] Shows a container icon on the tab, whatever it runs.
    [tab-icon-kubernetes] Shows a cube icon on the tab, whatever it runs.
    [tab-icon-git] Shows a branch icon on the tab, whatever it runs.
    [tab-icon-python] Shows the Python icon on the tab, whatever it runs.
    [tab-icon-rust] Shows the Rust icon on the tab, whatever it runs.
    [tab-icon-javascript] Shows the JavaScript icon on the tab, whatever it runs.
    [tab-icon-java] Shows a cup of coffee icon on the tab, whatever it runs.
    [tab-icon-database] Shows a database icon on the tab, whatever it runs.
    [tab-icon-build] Shows a hammer icon on the tab, whatever it runs.
    [tab-icon-packages] Shows a package icon on the tab, whatever it runs.
    [tab-icon-files] Shows a folder icon on the tab, whatever it runs.
    [tab-icon-pager] Shows a book icon on the tab, whatever it runs.
    [tab-icon-monitor] Shows a gauge icon on the tab, whatever it runs.
    [tab-icon-network] Shows a signal icon on the tab, whatever it runs.
    [tab-icon-assistant] Shows a robot icon on the tab, whatever it runs.
    [tab-icon-program] Shows a gear icon on the tab, whatever it runs.
    [tab-icon-automatic] Follows the program of the active pane again.
    [new-tab-group] Puts the tab in a new group, under a name you type.
    [remove-tab-from-group] Takes the tab out of its group.
    [rename-tab-group] Renames the group of the tab.
    [collapse-tab-group] Hides the tabs of the group behind its label.
    [ungroup-tabs] Dissolves the group; its tabs stay.
    [tab-group-color-red] Gives the group the red of the theme.
    [tab-group-color-green] Gives the group the green of the theme.
    [tab-group-color-yellow] Gives the group the yellow of the theme.
    [tab-group-color-blue] Gives the group the blue of the theme.
    [tab-group-color-magenta] Gives the group the magenta of the theme.
    [tab-group-color-cyan] Gives the group the cyan of the theme.
    [tab-group-color-custom] Gives the group the #rrggbb value you type.
    [close-pane] Closes the pane, asking first if a program runs.
    [split-right] Splits the pane in two, the new one on the right.
    [split-down] Splits the pane in two, the new one below.
    [next-tab] Shows the next tab of the tab bar.
    [previous-tab] Shows the previous tab of the tab bar.
    [next-pane] Gives the keyboard to the next pane of the tab.
    [previous-pane] Gives the keyboard to the previous pane of the tab.
    [focus-pane-left] Gives the keyboard to the pane on the left.
    [focus-pane-right] Gives the keyboard to the pane on the right.
    [focus-pane-up] Gives the keyboard to the pane above.
    [focus-pane-down] Gives the keyboard to the pane below.
    [resize-pane-left] Moves the edge of the pane toward the left.
    [resize-pane-right] Moves the edge of the pane toward the right.
    [resize-pane-up] Moves the edge of the pane upward.
    [resize-pane-down] Moves the edge of the pane downward.
    [toggle-zoom] Shows the pane over the whole tab, or puts it back.
    [toggle-broadcast-all] Sends what you type to every pane of the tab, or stops.
    [toggle-pane-private] Keeps the commands of the pane out of the block history, or stops.
    [toggle-tab-private] Keeps the commands of every pane of the tab out of the block history, or stops.
    [equalise-panes] Gives every pane of the tab the same size.
    [detach-pane] Moves the pane to a new tab of its own.
    [copy] Copies the selection, or the selected block, to the clipboard.
    [paste] Pastes the text of the clipboard into the pane.
    [copy-command] Copies the command of the selected block, or of the last one.
    [copy-output] Copies the output of the selected block, or of the last one.
    [export-block] Opens a window to copy the selected blocks, or the last one, as Markdown, HTML, ANSI text or an image.
    [compare-blocks] Shows what differs between the outputs of the two selected blocks, in a tab of its own.
    [compare-previous] Shows what changed since the previous run of the same command in the selected (or last) block, from the block history when the pane has none.
    [mark-for-compare] Marks the selected (or last) block, to compare another one with it.
    [compare-with-marked] Shows what differs between the marked block and the selected (or last) one.
    [previous-block] Selects the command block above.
    [next-block] Selects the command block below.
    [select-all-blocks] Selects every finished block and the running command.
    [clear-block-selection] Deselects the selected blocks.
    [toggle-fold] Folds the output of the selected (or last) block, or unfolds it.
    [toggle-fold-all] Folds every finished block, or unfolds them all.
    [toggle-structured-view] Shows the output of the selected (or last) block as a tree or a table, or goes back to its text.
    [toggle-filter] Filters the output of the selected (or last) block with text or regex steps, or goes back to its text.
    [watch-block] Runs the command of a block again on each file change.
    [stop-watch] Stops running a block again on file changes.
    [rerun-block] Runs the command of the selected block, or of the last one, again.
    [ssh-reconnect] Runs again the ssh command of the last connection which failed or dropped.
    [toggle-bookmark] Marks the selected (or last) block, or removes its bookmark. Marked blocks stay when the history is full.
    [name-bookmark] Names the bookmark of the selected (or last) block, marking it first.
    [previous-bookmark] Selects the bookmarked block above.
    [next-bookmark] Selects the bookmarked block below.
    [list-bookmarks] Lists the bookmarked blocks of the pane, to jump to one.
    [open-search] Searches the history of the pane for a text.
    [open-history] Finds past commands and their output in the block history.
    [hints] Labels the URLs, identifiers and numbers on screen, to copy, open or insert them.
    [copy-mode] Moves a cursor over the history with the keyboard.
    [copy-left] Copy mode: moves the cursor one character left.
    [copy-right] Copy mode: moves the cursor one character right.
    [copy-up] Copy mode: moves the cursor one line up.
    [copy-down] Copy mode: moves the cursor one line down.
    [copy-word-next] Copy mode: moves the cursor to the next word.
    [copy-word-previous] Copy mode: moves the cursor to the previous word.
    [copy-word-end] Copy mode: moves the cursor to the end of the word.
    [copy-line-start] Copy mode: moves the cursor to the start of the line.
    [copy-line-end] Copy mode: moves the cursor to the end of the line.
    [copy-first-non-blank] Copy mode: moves the cursor to the first character of the line.
    [copy-page-up] Copy mode: moves the cursor one page up in its block.
    [copy-page-down] Copy mode: moves the cursor one page down in its block.
    [copy-block-start] Copy mode: moves the cursor to the start of its block.
    [copy-block-end] Copy mode: moves the cursor to the end of its block.
    [copy-select] Copy mode: starts or drops a selection of characters.
    [copy-select-lines] Copy mode: starts or drops a selection of whole lines.
    [copy-select-block] Copy mode: starts or drops a rectangle selection.
    [copy-extend-left] Copy mode: selects while moving one character left.
    [copy-extend-right] Copy mode: selects while moving one character right.
    [copy-extend-up] Copy mode: selects while moving one line up.
    [copy-extend-down] Copy mode: selects while moving one line down.
    [create-trigger] Creates a trigger from the selected text, its first line as the pattern.
    [scroll-page-up] Scrolls up a page, in the selected block or the history.
    [scroll-page-down] Scrolls down a page, in the selected block or the history.
    [scroll-line-up] Scrolls up one line, in the selected block or the history.
    [scroll-line-down] Scrolls down one line, in the selected block or the history.
    [move-tab-left] Moves the active tab one place to the left.
    [move-tab-right] Moves the active tab one place to the right.
    [move-tab-to-new-window] Moves the active tab to a window of its own, its programs running on.
    [move-tab-to-window] Moves the active tab to another window, its programs running on.
    [scroll-to-top] Goes to the top of the history.
    [scroll-to-bottom] Goes back to the bottom of the history, at the prompt.
    [font-size-increase] Makes the text of the pane bigger.
    [font-size-decrease] Makes the text of the pane smaller.
    [font-size-reset] Puts the pane back to the configured font size.
    [font-size-reset-all] Puts every pane back to the configured font size.
    [open-settings] Changes Graphene in a window of its own, without editing a file.
    [toggle-help] Opens the user guide beside the terminal, or closes it.
    [toggle-assistant] Opens the assistant beside the terminal, or closes it.
    [assistant-explain] Asks the assistant to explain the selection, or the selected or last command.
    [assistant-fix] Asks the assistant to correct the failed command, the selected or last one.
    [assistant-suggest] Asks the assistant for a command from your description.
    [show-shortcuts] Lists every shortcut by group, as they are set now.
    [show-welcome] Opens the help on the welcome page: the key features at a glance.
    [show-onboarding] Opens the first steps window shown at the first launch.
    [changelog] Opens the help on the version log: what each version changed, from the latest to the first.
    [quit] Closes the window, asking first if a program runs.
    [restart] Restarts Graphene on the installed version, keeping the programs of the windows.
   *[quit-quick-terminal] Ends the quick terminal instead of hiding it.
}
# Foot of the palette, after the F1 key.
palette-help = Help
mode-resize = Resize
mode-panes = Panes
mode-tabs = Tabs
mode-scroll = Scroll
mode-copy = Copy
switch-to-mode = Mode: { $name }
enter-mode = Enter { $name } mode
exit-mode = Exit mode
modes-title = Modes
modes-hint = Single keys that replace the shortcuts until Escape.
new-mode = New mode
mode-shortcut = Shortcuts entering this mode
mode-name = Name
mode-name-error = { $error ->
    [empty] Enter a name
    [invalid] Unaccented letters, digits and "_" only
   *[taken] A mode already has this name
}
leave-after = Leave after
add-mode-key = Add a key for…
# $name: the name of the mode.
confirm-delete-mode = Delete the mode "{ $name }"? The keys entering it are removed too.
restore = Restore
# Contextual tips: the label above the title, the title and the text of each tip.
tip-badge = Tip
tip-title = { $tip ->
    [create-split] Two programs side by side
    [split] Arrange your panes
    [long] Every command is a block
    [tabs] Go straight to a tab
    [search] Search instead of scrolling
    [hints] Hint mode
   *[palette] Every action in one place
}
tip-text = { $tip ->
    [create-split] Split the pane to run another shell next to this one. Drag the divider between them to share the space.
    [split] Drag a pane by its title bar to move it elsewhere in the window or onto a tab. Zoom one to the whole tab for a moment, or type into all of them at once.
    [long] Its output is kept apart: jump from block to block, fold a long output out of the way, or copy just what the command printed.
    [tabs] Each of the first nine tabs has its own shortcut. The command palette also finds a tab or a pane by its name.
    [search] The search finds any text in the history of the pane, highlights every match and takes you from one to the next.
    [hints] Every address, path, identifier or number on screen has a letter. Type it, then choose: c to copy, o to open, i to insert. Space checks several. Esc leaves. This note shows only once.
   *[palette] The command palette lists every action with its shortcut: type a few letters to find one and run it.
}
# Before the keys of the command palette, for an action without a shortcut of its own.
tip-via-palette = Palette

## Toast in the bottom right corner of the panes
presentation-started = Presentation mode is on.
presentation-started-masked = Presentation mode is on. Secrets are masked, but detection does not find every one.
paste-cleaned = Control characters were removed from the pasted text.
program-copied = A program copied text to the clipboard.
tab-not-moved = The tab could not be moved.
tab-left-detached = The tab could not be opened in the other window. It is kept in a detached window.
program-copy-refused = A program was not allowed to write to the clipboard.
copied = The text was copied to the clipboard.
# $error: what the system says.
copy-failed = The text could not be copied: { $error }
# $error: what the system says.
image-not-copied = The image could not be copied: { $error }
paste-refused = Not pasted: a box is open over the window.
# $address: the address, cut when long.
address-refused = Not opened, { $reason ->
    [remote-file] a file on another host
    [no-scheme] an address without a scheme
   *[scheme] an unsupported kind of address
}: { $address }
address-not-opened = The address was not opened: a box is open over the window.
# $name: the name of the dropped file.
path-refused = Not inserted, the path is not UTF-8 or holds a control character: { $name }
# $error: what the system says.
shell-not-started = The shell could not be started: { $error }
# $name: the editor, $error: what the system says.
editor-not-started = The editor { $name } could not be started: { $error }
# $file: the path of the file, $error: what the system says.
file-not-written = Could not write { $file }: { $error }
# $reason: a sentence saying why.
command-not-inserted = Command not inserted. { $reason }
# $reason: a sentence saying why.
command-not-run = Command not run. { $reason }

## Version log page of the help panel
# Title of the page, and its entry in the menu of the pages.
whats-new-title = Version log
# $version: the version the user ran last.
whats-new-since = What's new since version { $version }
whats-new-all = See the full history
whats-new-all-changes = All changes on GitHub
# $kind: the kind of the changes of a version.
change-group = { $kind ->
    [feature] Features
    [breaking] Breaking changes
    [removed] Removed
    [deprecated] Deprecated
    [change] Changes
    [performance] Performance
    [security] Security
   *[fix] Fixes
}
# $count: fixes of a version, at least 1.
fixes-count = { $count ->
    [one] 1 fix
   *[other] { $count } fixes
}

## Close confirmation dialog

confirm-close-title = { $target ->
    [pane] Close this pane?
    [tab] Close this tab?
    [quick-terminal] Quit the quick terminal?
    [restart] Restart Graphene?
   *[window] Close the window?
}
# Foreground programs still running, at least one. $programs: their names, joined.
programs-running = { $count ->
    [one] { $programs } is still running
   *[other] { $count } programs are still running: { $programs }
}
close = Close
# The first steps window, shown at the first launch.
onboarding-title = First steps
onboarding-theme = Theme
onboarding-theme-hint = Pick the colors. The terminal behind changes at once.
onboarding-font = Font
onboarding-font-hint = The font of the terminal and its size.
onboarding-shortcuts = Key shortcuts
onboarding-shortcuts-hint = Enough to get around. The command palette finds everything else.
onboarding-help = Tips and assistant
onboarding-help-hint = What helps you while you work.
onboarding-assistant = Assistant (optional)
onboarding-assistant-hint = Ask a model about your commands, in a panel beside the terminal. Test your provider, then save it to keep it.
onboarding-open-help = Open the help
onboarding-previous = Previous
onboarding-next = Next
onboarding-finish = Finish
onboarding-skip = Skip
cancel = Cancel
keep-in-background = Keep in background
stop-all = Stop all
# Check box of the close dialog: its answer becomes the window.on_close setting.
dont-ask-again = Don't ask again

## Dialog before a paste of several lines

# $count: the lines of the text.
paste-dialog-title = { $count ->
    [one] Paste { $count } line?
   *[other] Paste { $count } lines?
}
paste-dialog-message = The program may run each line as soon as it receives it.
clipboard-dialog-title = A program wants to copy
clipboard-dialog-message = This text will replace what the clipboard holds.
# $count: the addresses to open.
open-links-dialog-title = { $count ->
    [one] Open this address?
   *[other] Open these { $count } addresses?
}
open-links-dialog-message = The application set for this kind of address will receive it.
# $count: the lines the preview leaves out.
preview-more-lines = { $count ->
    [one] + { $count } line
   *[other] + { $count } lines
}

## Shell integration dialog of an ssh host

# $host: the user@hostname ssh connects to.
ssh-dialog-title = Shell integration on { $host }
# Shown when another host asks, not this computer. $host: its user@hostname.
ssh-dialog-origin = Requested from { $host }
ssh-dialog-message = Command blocks on this host. Your choice is remembered; Esc connects without.
ssh-keep-cache = Keep cached
ssh-no-trace = Leave no trace
# A host reached by ssh without command blocks. $host: user@host, $detail: a shell name.
ssh-unsupported = Command blocks unavailable on { $host }: { $reason ->
    [shell] shell { $detail } is not supported
    [base64] base64 is missing
    [write] the scripts could not be written
   *[package] invalid integration scripts
}
ssh-disable = Disable

## Card of a tmux control pane, the one tmux -CC runs in

# $name: the tmux session.
tmux-session = tmux session { $name }
# Title of the card until tmux answers.
tmux-connecting = Connecting to tmux…
tmux-host = Host
# Label of the number of windows of the session.
tmux-windows = Windows
tmux-hint = Detaching leaves the session and its programs running in tmux. Force the exit only if tmux no longer answers.
tmux-detach = Detach
# The button after a click, until tmux leaves.
tmux-detaching = Detaching…
tmux-force-exit = Force exit
# Banner. $version: the version of tmux.
tmux-too-old = tmux { $version } is too old for tmux -CC: version 3.2 or newer is required
# Banner of a snippet or a hint not inserted. $text: the part of it showing its hidden characters.
hidden-characters-refused = Not inserted, hidden characters: { $text }
tmux-unreadable = The version of tmux cannot be read: tmux -CC requires version 3.2 or newer
# Tooltip of a tmux tab. $session: the tmux session, $host: the machine it runs on.
tmux-tab = tmux session { $session } on { $host }
# Written in a pane of tmux where tmux -CC is started again.
tmux-nested = tmux -CC does not work in a pane of tmux: start tmux without -CC

## Icon of the windows kept in the background

# Entry of the menu of the icon, and action of its notification: opens Graphene, which
# takes the windows kept in the background back.
reopen = Reopen
# Tooltip of the icon and body of its notification. $count: the windows kept in the
# background, at least one.
windows-in-background = { $count ->
    [one] One window kept in the background
   *[other] { $count } windows kept in the background
}

## Update banner

# $tag: the tag of the newer release.
update-available = Graphene { $tag } is available
open-release = Open release
ignore-version = Ignore this version

## Banner of a newer version installed while Graphene runs

# $version: the version just installed, newer than the running one.
version-installed = Graphene { $version } is installed
# Button of the banner, and of the dialog asking for a confirmation.
restart = Restart

## Banner of a window that runs its programs itself

# Shown when the multiplexing server cannot be reached: the programs of the window stop
# when it closes, unlike the usual case where they keep running in the background.
local-programs = Programs in this window will stop when it closes
# Same, because the folder of the server's socket is refused. The path comes last: a
# narrow window cuts the end of the text. $dir: the path of the folder.
local-programs-refused = Programs will stop with this window, { $reason ->
    [symlink] symbolic link refused
    [not-a-directory] not a folder
   *[other-owner] folder of another user refused
}: { $dir }

## Desktop notifications

command-finished = Command finished
command-failed = Command failed (code { $code })
bell = Bell
show-pane = Show pane
# Duration of a command, in its two largest units; a zero last unit is left out.
# $s: seconds.
duration-seconds = { $s } s
# $min: minutes, $s: seconds below a minute.
duration-minutes = { $s ->
    [0] { $min } min
   *[other] { $min } min { $s } s
}
# $h: hours, $min: minutes below an hour.
duration-hours = { $min ->
    [0] { $h } h
   *[other] { $h } h { $min } min
}

## Comparison tab

compare-blocks = Compare outputs
compare-previous-run = Compare with previous run
mark-for-compare = Mark for comparison
compare-with-marked = Compare with marked block
compare-no-previous-run = No previous run of this command in this pane.
compare-no-recorded-run = No previous run of this command in this pane or in the block history.
compare-secrets-hidden = One side comes from the block history, which masks secrets: they are masked on both sides.
compare-marked = Block marked for comparison.
# $command: command of the newer block.
compare-tab = Diff: { $command }
compare-tab-unnamed = Diff
compare-older = Older
compare-newer = Newer
compare-no-command = No command
compare-succeeded = Succeeded
compare-computing = Comparing…
compare-identical = The two outputs are identical.
compare-identical-noise = The two outputs are identical, dates, durations and identifiers aside.
# $count: identical lines hidden, two or more.
compare-folded = { $count } identical lines
compare-unified = Unified
compare-side-by-side = Side by side
compare-swap = Swap sides
compare-copy = Copy the diff
compare-ignore-noise = Ignore dates, durations, identifiers
compare-previous = Previous
compare-previous-tip = Previous difference (p)
compare-next = Next
compare-next-tip = Next difference (n)

## Export window

export-block = Export block…
# $count: selected blocks exported, two or more.
export-blocks = Export { $count } blocks…
# $count: blocks exported.
export-title = { $count ->
    [one] Export one block
   *[other] Export { $count } blocks
}
# $format: what the blocks are exported as.
export-format = { $format ->
    [html] HTML
    [ansi] ANSI text
    [png] PNG image
   *[markdown] Markdown
}
export-mask-secrets = Hide secrets
export-mask-identity = Hide my identity
export-mask-hint = Detection does not find everything: check the preview before sharing.
export-mask-selection = Hide selection
export-mark-restore = Click to show it
export-mark-hide = Click to hide it again
export-picture-corrections = To correct what is hidden, choose a text format: the picture follows.
# $max: longest side of a picture, in pixels.
export-too-large = The picture would exceed the { $max } pixels the graphics card can draw. Export fewer blocks, or choose a text format.
# $error: what went wrong, from the system.
export-picture-failed = Could not draw the picture: { $error }
export-copy-failed = Copy failed: { $error }
export-save = Save…
export-save-failed = Could not save the file: { $error }

## History window
history-window-title = Block history
history-window-search = Search commands and output
history-window-failed-only = Failed only
history-window-this-folder = This folder only
history-window-all-hosts = All hosts
history-window-local-host = This computer
history-window-period = { $period ->
    [day] Past 24 hours
    [week] Past 7 days
    [month] Past 30 days
    [quarter] Past 90 days
   *[any] Any time
}
history-window-count = { $count ->
    [one] { $count } block
   *[other] { $count } blocks
}
history-window-count-more = { $count } most recent blocks
history-window-loading = Reading the history…
history-window-empty = Nothing recorded yet.
history-window-no-match = No block matches.
history-window-exit = exit { $code }
history-window-interrupted = interrupted
restored-output = ── Output from before the pane was closed ──
restored-output-hint = Turn on the block history to keep the output of reopened tabs and panes.
history-window-turn-on = Turn on
history-window-locked = The keychain is locked: the history cannot be read.
history-window-start-over = Erase and start over…
history-window-start-over-confirm = Erase and start over
history-window-reinsert = Reinsert
history-window-reinsert-hint = Put the command at the prompt without running it (Enter)
history-window-copy = Copy
history-window-copy-command = Command
history-window-copy-output = Output
history-window-copy-both = Command and output
history-window-export = Export…
history-window-compare = Compare
history-window-erase = Erase
history-window-erase-block = This block…
history-window-erase-period = Blocks of this period…
history-window-erase-block-ask = Erase this block? This cannot be undone.
history-window-erase-period-ask = Erase the blocks of this period which match the search and the filters? This cannot be undone.
history-window-erase-confirm = Erase
history-window-erase-failed = The blocks could not be erased.

## Program run by -E

# $exit: how it ended, $value: its exit code or signal.
program-exited = { $exit ->
    [code] Program ended (code { $value }). Press any key to close.
    [signal] Program ended (signal { $value }). Press any key to close.
   *[unknown] Program ended. Press any key to close.
}

## Configuration errors

# The texts of the toml crate ($detail of config-syntax) and of the system ($detail of
# the I/O errors) stay in English. Paths, names and values in backticks or quotes are
# written as in the file.
config-syntax = invalid syntax: { $detail }
config-cannot-read = cannot read the file: { $detail }
config-cannot-read-theme = cannot read the theme: { $detail }
config-cannot-write = cannot write the file: { $detail }
config-no-config-dir = cannot resolve the configuration file path
config-unknown-key = unknown key `{ $path }`
config-must-be-table = `{ $path }` must be a table
config-must-be-table-list = `{ $path }` must be a list of tables: write `[[{ $path }]]`
config-unknown-profile = `profiles.default`: no profile named "{ $name }"
config-unknown-profile-theme = no theme named "{ $name }": the colors of the window stay
config-keybindings-moved = keyboard shortcuts moved to { $file }
# $reason: why the value is rejected; the previous value is kept.
config-invalid-value = invalid value for `{ $path }`: { $reason ->
    [not-a-number] not a number
    [not-negative] must be a non-negative number
    [at-least] must be at least { $min }
    [greater-than-zero] must be greater than 0
    [not-empty] must not be empty
    [not-string] must be a string
    [direction] expected "right" or "down"
    [ratio] expected a number between 0 and 1
    [tab-tables] expected [[tab]] tables
    [group-tables] expected [[group]] tables
    [duplicate-group] another group already has this name
    [unknown-group] no [[group]] is named "{ $name }"
    [invalid-feature] invalid feature "{ $item }", expected "tag", "+tag", "-tag" or "tag=N" with a tag of 4 ASCII characters
    [font-style] unknown style "{ $style }", expected a weight such as "Regular" or "Bold", followed or not by "Italic" or "Oblique"
    [empty-screen] must not be empty, expected "active", "primary" or a screen name
    [unknown-modifier] unknown modifier "{ $modifier }" in "{ $shortcut }"
    [missing-key] missing key in "{ $shortcut }"
    [unknown-key-name] unknown key "{ $key }" in "{ $shortcut }"
    [unknown-action] unknown action "{ $action }"
    [sequence-prefix] a key cannot be both a shortcut and the start of a sequence: "{ $shortcut }"
    [escape-reserved] "Escape" cancels sequences and modes, it cannot be bound there
    [sequence-in-mode] a mode only takes single keys
    [unknown-mode] unknown mode "{ $mode }"
    [mode-name] a mode name only has unaccented letters, digits and "_"
    [color-not-string] expected a "#rrggbb" string
    [not-a-color] `{ $text }` is not a "#rrggbb" color
    [not-a-tab-color] `{ $text }` is not red, green, yellow, blue, magenta, cyan or a "#rrggbb" color
    [variable-name] not a variable name
    [header-name] not an HTTP header name
    [header-reserved] Graphene writes this header itself
    [header-secret] its value is secret and cannot be written in clear
    [header-value] only unaccented characters on one line
    [header-twice] this header is already set, whatever its case
    [model-list] a list of tables, each with a name and, if wanted, images = true or false
    [model-twice] this model is already listed
    [header-list] expected a list of header names
    [font-size] a size from { $min } to { $max }, or a signed string such as "+2"
    [number-range] a number from { $min } to { $max }
    [not-one-of] invalid value "{ $value }", expected one of { $expected }
    [provider-name] a provider name only has unaccented letters, digits, "-" and "_"
    [base-url] expected an https:// address without a user name, "?" nor "#"
    [remote-http] http is only accepted for this computer, use https
   *[detail] { $detail }
}
config-out-of-range = `{ $path }`: { $value } is out of { $min } to { $max }, using { $used }
config-above-maximum = `{ $path }`: { $value } is above the maximum, using { $max }
# $expected: the accepted values, as written in the file.
config-unknown-interval = `{ $path }`: invalid value "{ $value }", expected one of { $expected }; using "{ $used }"
config-effect-shader = `{ $path }`: invalid shader: { $message }; no effect is used
config-unknown-effect = `{ $path }`: invalid value "{ $value }", expected one of { $expected } or a .wgsl path; using "{ $used }"
config-unknown-ssh-mode = `{ $path }`: invalid value "{ $value }", expected one of { $expected }; using "{ $used }"
config-unknown-ssh-host-mode = `{ $path }`: invalid value "{ $value }", expected one of { $expected }; entry ignored
config-unknown-theme = unknown theme `{ $name }`, using `{ $fallback }`
config-theme-not-found = unknown theme `{ $name }`
config-invalid-theme-name = invalid theme name `{ $name }`
config-theme-exists = a theme named `{ $name }` already exists
config-hotkey-no-key = the global hotkey "{ $hotkey }" has no key on this system
config-hotkey-taken = the global hotkey "{ $hotkey }" is already used by another application
config-hotkey-failed = cannot register the global hotkey: { $detail }
config-hotkey-no-portal = this desktop has no portal for global shortcuts: bind `graphene --quick-toggle` to "{ $hotkey }" in its keyboard shortcuts
config-hotkey-refused = the desktop did not grant the global hotkey "{ $hotkey }": bind `graphene --quick-toggle` in its keyboard shortcuts instead
# Banner of several errors: the first one ($first), then the count of the others.
more-config-errors = { $first } (+{ $more } more)
# $error: the first error, when every error is an unknown key.
config-key-ignored = { $error }, ignored
# Button of the banner of unknown keys: opens the settings.
view-settings = View

## Settings lists

# Value `auto` of the language: the language of the system.
language-auto = System language
choice-cursor-shape = { $shape ->
   *[block] Block
    [beam] Beam
    [underline] Underline
}
# Tab position and screen edge of the quick terminal.
choice-side = { $side ->
   *[top] Top
    [bottom] Bottom
    [left] Left
    [right] Right
}
choice-startup-mode = { $mode ->
   *[default] Configured size
    [maximized] Maximized
    [remember] Size of the last window
}
choice-window-startup = { $mode ->
    [session] Last session
    [layout] Default layout
    [picker] Ask
   *[fresh] Empty window
}
choice-on-close = { $choice ->
   *[ask] Ask
    [keep] Keep the programs in the background
    [stop] Stop the programs
}
choice-minimum-contrast = { $choice ->
   *[off] Off
    [readable] Readable (4.5:1)
    [strong] Strong (7:1)
}
choice-program-write = { $choice ->
   *[allow] Allow
    [ask] Ask
    [deny] Refuse
}
choice-update-interval = { $interval ->
   *[auto] Automatic
    [hours-6] Every 6 hours
    [hours-12] Every 12 hours
    [hours-24] Every 24 hours
    [days-2] Every 2 days
    [days-3] Every 3 days
    [week-1] Every week
}
choice-ssh-mode = { $mode ->
   *[cache] Cached on the host
    [ephemeral] No trace left
    [ask] Ask for each new host
    [off] Off
}
ssh-host-placeholder = user@host or host
ssh-host-new = New exception
ssh-host-add = Add
ssh-host-remove = Remove this exception
ssh-hosts-empty = No exception: every host follows the mode above.
ssh-hosts-hint = Exceptions to the mode above. user@host wins over host.
history-state-off = Off: nothing is recorded.
history-state-starting = Opening the history…
history-state-active = On: finished commands are recorded.
history-state-paused = Paused: the keychain is locked. { $count ->
    [one] { $count } block waits
   *[other] { $count } blocks wait
} in memory.
history-no-keychain = Unavailable: no system keychain (GNOME Keyring, KWallet, KeePassXC…). Nothing is written without one.
history-locked = Not turned on: the keychain stayed locked.
history-key-missing = Unavailable: the keychain has no key for the recorded history. Erase all to start again.
history-failed = Unavailable: { $detail }
history-size = Size used: { $size } MiB
history-unlock = Unlock
history-retry = Try again
history-erase-ask = Erase all…
history-erase-all = Erase all
history-erase-confirm = Erase every recorded block? This cannot be undone.
history-erase-cancel = Cancel
terminal-font = Terminal font
default-style = Default ({ $style })
font-fallback-hint = Tried in this order for the characters the terminal font lacks, before the fonts of the system.
font-fallback-empty = No fallback font: the system chooses one for missing characters.
font-fallback-add = Add a font
font-fallback-remove = Remove this font
history-hosts-hint = Local commands are recorded. Add a remote host to record its commands too, written as its blocks show it.
history-hosts-empty = No host: nothing from a remote shell is recorded.
history-host-add = Add a host
history-host-invalid = Not saved: write it as user@host.
history-commands-hint = Command lines not to record. * stands for any text.
history-commands-empty = No command is excluded.
history-command-add = Add a command
history-directories-hint = Commands run in these folders, subfolders included, are not recorded. ~ is your home folder.
history-directories-empty = No folder is excluded.
history-directory-add = Add a folder
history-directory-invalid = Not saved: enter a full path, or one starting with ~/.
history-entry-remove = Remove this entry
open-rules-hint = Command opening a file by its extension, the first match wins. {"{file}"}, {"{line}"} and {"{column}"} are replaced.
open-rules-empty = No rule: Graphene chooses the application.
open-rule-extensions = Extensions
open-rule-command = Command
open-rule-mode = Where
open-rule-add = Add a rule
open-rule-remove = Remove this rule
open-rule-needs-extensions = Not saved: enter at least one extension.
open-rule-needs-command = Not saved: enter a command.
open-rule-open-quote = Not saved: a quote is not closed.
hint-patterns-hint = Text matching a pattern also gets a label. Same syntax as the regex search.
hint-patterns-empty = No pattern: only the built-in targets get a label.
hint-pattern-name = Name
hint-pattern-regex = Regular expression
hint-pattern-add = Add pattern
hint-pattern-remove = Remove pattern
hint-pattern-needs-name = Give the pattern a name.
hint-pattern-needs-regex = Give the pattern a regular expression.
hint-pattern-invalid = Invalid regular expression.
hint-pattern-matches-empty = This expression matches an empty text.
secret-rules-hint = What these rules match is masked in exports, in the history and in what is sent to the assistant. The secret is the group named v, d, s, od or os, else the whole match. No rule finds everything.
secret-rules-own = Your rules
secret-rules-built-in = Built-in rules
secret-rule-new = New rule
secret-rule-name = Name
secret-rule-ignore = Values to ignore
secret-rule-ignore-hint = A secret this expression finds is left in clear. Empty to ignore none.
secret-rule-ignore-invalid = Invalid expression of the values to ignore.
secret-rule-regex = Regular expression
secret-rule-add = Add rule
secret-rule-remove = Remove rule
secret-rule-reset = Reset
secret-rule-needs-name = Give the rule a name.
secret-rule-name-taken = Another rule has this name.
secret-rule-needs-regex = Give the rule a regular expression.
secret-rule-invalid = Invalid regular expression.
secret-rule-matches-empty = This expression matches an empty text.
choice-open-mode = { $mode ->
    [pane] In a split pane
    [external] Outside Graphene
   *[auto] Automatic
}
save-as-layout = Save as layout
open-layout-named = Open layout: { $name }
new-tab-with-profile = New tab: { $name }
split-right-with-profile = Split right: { $name }
split-down-with-profile = Split down: { $name }
default-profile-entry = { $name } (default)
layouts-and-profiles = Layouts and profiles
replace-layout-title = Replace the layout "{ $name }"?
replace-layout-message = Its file is rewritten with the tabs of this window.
config-unknown-layout = no layout named "{ $name }"
config-unknown-layout-profile = no profile named "{ $name }": the pane opens without it
config-layout-not-opened = the layout "{ $name }" could not open any pane
config-invalid-layout-name = "{ $name }" cannot name a layout: no /, \\, nor leading dot
config-rule-expected-condition = { $path }, column { $column }: expected a condition. The rule is ignored
config-rule-unknown-field = { $path }, column { $column }: unknown field "{ $name }": use user, host, dir or command. The rule is ignored
config-rule-expected-operator = { $path }, column { $column }: expected ==, !=, ~ or !~. The rule is ignored
config-rule-expected-string = { $path }, column { $column }: expected a string between double quotes. The rule is ignored
config-rule-unterminated-string = { $path }, column { $column }: this string has no closing quote. The rule is ignored
config-rule-expected-parenthesis = { $path }, column { $column }: expected ). The rule is ignored
config-rule-unexpected = { $path }, column { $column }: unexpected "{ $character }". The rule is ignored
config-rule-too-deep = { $path }, column { $column }: too many nested parentheses. The rule is ignored
config-rule-missing-key = { $path }: the rule has no "{ $key }" and is ignored
config-open-rule-extensions = `{ $path }`: expected a non-empty list of file extensions; the rule is ignored
config-open-rule-command = `{ $path }`: expected a command; the rule is ignored
config-open-rule-quote = `{ $path }`: a quote is not closed; the rule is ignored
config-open-rule-mode = `{ $path }`: invalid value "{ $value }", expected one of { $expected }; the rule is ignored
config-hint-pattern-missing-key = { $path }: the pattern has no "{ $key }" and is ignored
config-hint-pattern-name = `{ $path }`: expected a name; the pattern is ignored
config-hint-pattern-regex = `{ $path }`: invalid regular expression; the pattern is ignored
config-hint-pattern-empty = `{ $path }`: the regular expression matches an empty text; the pattern is ignored
config-secret-rule-missing-key = { $path }: the secret rule has no "{ $key }" and is ignored
config-secret-rule-name = `{ $path }`: expected a name; the secret rule is ignored
config-secret-rule-regex = `{ $path }`: invalid regular expression; the secret rule is ignored
config-secret-rule-empty = `{ $path }`: the regular expression matches an empty text; the secret rule is ignored
config-secret-rule-ignore = `{ $path }`: invalid expression; the secret rule is ignored
config-secret-rule-enabled = `{ $path }`: expected true or false; the secret rule is ignored
config-unknown-provider = `ai.provider`: no provider named "{ $name }"
config-provider-missing-key = `{ $path }`: the provider has no "{ $key }" and is ignored
config-provider-unused-key = `{ $path }`: a provider of type "{ $type }" does not use this key; it is ignored
config-api-key-in-file = `{ $path }`: an API key does not go in this file and is ignored; store it in the system keychain, or give the name of an environment variable in `api_key_env`
config-no-default-layout = no default layout is set

layout-editor = { $label ->
    [new] New layout
    [save-window] Save window…
    [no-layouts] No layout yet. Create one, or save the window you have open.
    [broken] This file has errors: fix them by hand to edit it here.
    [name-taken] A layout with this name already exists
    [add-tab] Add tab
    [remove-tab] Remove tab
    [move-tab-left] Move tab left
    [move-tab-right] Move tab right
    [tab-title] Tab title
    [tab-title-example] e.g. api
    [tab-shown] Shown when the layout opens
    [hint] Click a pane to edit it, drag a border to resize it.
    [split-right] Split right
    [split-down] Split down
    [remove-pane] Remove pane
    [pane-profile] Profile
    [default-pane-profile] Default profile
    [pane-active] Active pane
    [no-group] No group
    [new-group-name] Name of a new group
    [group-name] Group name
    [group-color] Group color
    [group-collapsed] Collapsed when opened
   *[shell] Shell
}
confirm-delete-layout = Delete the layout "{ $name }"?

profile-editor = { $label ->
    [command] Command
    [command-example] e.g. ssh prod
    [command-unterminated] A quote is not closed
    [directory] Directory
    [directory-example] e.g. ~/work
    [environment] Environment variables
    [variable-name] Name
    [variable-value] Value
    [theme] Theme
    [window-theme] Theme of the window
    [font-family] Font family
    [global-font] Font of the settings
    [font-size] Font size
    [line-height] Line height
    [letter-spacing] Letter spacing
    [fallback-fonts] Fallback fonts
    [global-value] Value of the settings
    [custom-value] Custom
    [line-height-invalid] Enter a number from 1 to 2
    [letter-spacing-invalid] Enter a number from -2 to 10
    [global-size] Size of the settings
    [points] Points
    [relative] Relative to the size
    [size-invalid] Enter a size from 6 to 72, or a change such as +2 or -1
    [colors] Colors
    [add-color] Add a color
    [tab-color] Tab color
    [no-tab-color] No color
    [tab-color-hint] Tints the tabs whose active pane uses this profile. A color given to the tab wins.
    [remove] Remove
    [add] Add
    [new] New profile
    [new-name] Profile name
    [no-profiles] No profile yet. Create one to choose what its panes start and look like.
    [rules-hint] Change the look of a pane after what runs in it. Every matching rule applies; the higher one wins when two set the same value.
    [no-rules] No rule.
    [condition-example] e.g. user == "root"
    [new-rule] New rule
    [add-rule] Add
    [move-up] Move up
    [move-down] Move down
   *[remove-rule] Remove this rule
}
confirm-delete-profile = Delete the profile "{ $name }"?
profile-name-error = { $error ->
    [empty] Enter a name
    [invalid] A name cannot contain / or \ nor start with a dot
   *[taken] A profile with this name already exists
}
trigger-preset-errors = Errors
trigger-preset-warnings = Warnings
trigger-preset-build-finished = Build or tests finished
trigger-preset-password = Password prompt
trigger-preset-description = { $preset ->
    [errors] Highlights error lines in red.
    [warnings] Highlights warning lines in yellow.
    [build-finished] Notifies you when a build or a test run ends.
   *[password] Notifies you when a command asks for a password.
}
trigger-highlights-match = Highlights the match ({ $color ->
    [red] red
    [yellow] yellow
    [green] green
    [blue] blue
    [magenta] magenta
   *[cyan] cyan
})
trigger-highlights-line = Highlights the line ({ $color ->
    [red] red
    [yellow] yellow
    [green] green
    [blue] blue
    [magenta] magenta
   *[cyan] cyan
})
trigger-notifies = Notifies
trigger-bookmarks = Bookmarks the block
trigger-does-nothing = Does nothing
triggers-empty = No trigger of your own yet.
triggers-guide = How to write a trigger
confirm-delete-trigger = Delete the trigger "{ $name }"?
trigger-add = Add a trigger
trigger-edit = Edit
trigger-customize = Customize
trigger-editor-new = New trigger
trigger-editor-existing = Edit trigger
trigger-name = Name
trigger-pattern = Pattern
trigger-regex = Regex
trigger-case-sensitive = Match case
trigger-invalid-regex = Invalid regular expression
trigger-highlight = Highlight
trigger-notify = Notify
trigger-bookmark = Bookmark the block
trigger-save = Save
trigger-preview-title = Preview
trigger-preview-none = No output to preview
trigger-highlight-mode = { $mode ->
    [match] Match
   *[line] Whole line
}
trigger-color = { $color ->
    [red] Red
    [yellow] Yellow
    [green] Green
    [blue] Blue
    [magenta] Magenta
   *[cyan] Cyan
}
trigger-preview-count = { $count ->
    [one] { $count } match in recent blocks
   *[other] { $count } matches in recent blocks
}
trigger-preview-capped = More than { $count } matches in recent blocks
config-trigger-missing-key = { $path }: the trigger has no "{ $key }" and is ignored
config-trigger-text = `{ $path }`: expected a non-empty text; the trigger is ignored
config-trigger-boolean = `{ $path }`: expected true or false; the trigger is ignored
config-trigger-regex = `{ $path }`: invalid regular expression; the trigger is ignored
config-trigger-preset-key = `{ $path }`: a built-in trigger keeps its own; the key is ignored
config-trigger-unknown = `{ $path }`: invalid value "{ $value }", expected one of { $expected }; the trigger is ignored

## Assistant

toggle-assistant = Assistant
assistant-explain = Explain with the assistant
assistant-fix = Fix with the assistant
assistant-suggest = Propose a command
assistant-ask-about = Ask the assistant a question
assistant-title = Assistant
assistant-local = local
assistant-remote = remote
assistant-checking = checking…
assistant-no-provider = No provider is configured. Add one in the settings, under Assistant.
assistant-you = You
assistant-default-model = Default model
assistant-sent = Content sent
assistant-will-send = Content to be sent
assistant-history = Earlier messages, sent too
assistant-send-clear = Send [secret { $number }] in clear
assistant-secrets-hint = Detection does not find every secret.
assistant-also-sends = The command also sends: { $list }.
assistant-addition-email = your account email
assistant-addition-directory = a working directory
assistant-addition-system = the system
assistant-addition-shell = the shell
assistant-addition-model = the model
assistant-addition-date = the date
assistant-addition-codex = its own instructions (several thousand tokens)
assistant-placeholder = Ask a question
assistant-image-not-accepted = This model does not accept images. Remove them or pick another model ("Accepts images" in the settings).
assistant-image-too-many = Too many images: at most 4 per question and 16 per conversation.
assistant-image-too-large = This image is too large.
assistant-image-unreadable = This file cannot be read: only PNG images are supported.
assistant-image-hint = Paste an image to attach it
assistant-images-not-masked = Secrets in images are not masked: check them before sending.
assistant-remove-image = Remove this image
assistant-remove-images = Remove the images
assistant-send = Send
assistant-waiting = Waiting for the answer…
assistant-cancelled = Request cancelled.
assistant-error-missing-key = No API key: store one in the system keychain or set api_key_env.
assistant-error-missing-variable = The variable { $name } is not set.
assistant-error-keychain-unavailable = No system keychain is available.
assistant-error-keychain-locked = The system keychain is locked.
assistant-error-keychain = The keychain failed: { $detail }
assistant-error-network = The server did not answer: { $detail }
assistant-error-redirected = The server redirected the request, which is not followed.
assistant-error-no-model-list = The server did not answer with a list of models.
assistant-error-status = HTTP error { $code }: { $detail }
assistant-error-server = The server reported an error: { $detail }
assistant-error-interrupted = The answer was interrupted.
assistant-error-refused = The model declined to answer.
assistant-error-truncated = The answer was cut off at its longest size.
assistant-error-not-found = The command { $name } was not found. Set its path with the command key.
assistant-error-missing-header = The keychain has no value for the header { $name }. Type it in the settings of the provider.
assistant-error-old-version = Version { $found } of the command is too old: { $needed } or newer is needed.
assistant-error-unrestricted = The command was not limited to answering and was stopped.
assistant-error-unsupported = This command is not supported on this system.
assistant-error-command = The command failed: { $detail }
assistant-insert = Insert
assistant-insert-hidden-character = This command holds hidden characters, shown as <U+…>: it can only be copied.
assistant-insert-not-at-prompt = The shell must be waiting at its prompt, with shell integration.
assistant-insert-control-character = This command holds control characters: copy and check it.
assistant-insert-several-lines = Several lines: without bracketed paste, they would run.
assistant-execute = Execute
assistant-execute-cannot-keep-line = This shell cannot set aside what is typed: open a new pane, with shell integration and bracketed paste.

## Assistant section of the settings

choice-ai-type = { $kind ->
   *[claude-code] Claude Code
    [codex] Codex
    [openai] OpenAI-compatible API
    [anthropic] Anthropic API
}
choice-ai-auth = { $auth ->
   *[bearer] Authorization: Bearer
    [x-api-key] x-api-key
}
choice-ai-preview = { $preview ->
   *[auto] Before sending to a remote provider
    [always] Before every sending
}
settings-ai-first-provider = First in the list
settings-ai-last-used-provider = The last one used
settings-ai-providers-hint = The models the assistant can ask: a command already installed, or an API.
settings-ai-no-providers = No provider yet.
settings-ai-new-provider = New provider
settings-ai-name = Name
settings-ai-name-hint = Letters, digits, - and _. It cannot be changed afterwards.
settings-ai-name-taken = A provider already has this name.
settings-ai-type = Type
settings-ai-type-hint = A command uses its own account; an API needs a key, unless it is local.
settings-ai-model = Model
settings-ai-model-hint = Required. Type a name, or load the list of the server.
settings-ai-model-hint-claude = Empty for the default of the command, an alias such as sonnet or opus, or a full name such as claude-sonnet-5-6.
settings-ai-model-hint-codex = Empty for the default of the command, or the full name of a model.
settings-ai-models-load = Load models
settings-ai-models-loading = Loading the models…
settings-ai-models-filter = Filter the models
settings-ai-models-empty = The server lists no model.
settings-ai-models-no-match = No model matches.
settings-ai-address = Address
settings-ai-address-hint = Default: the public address of the API. http only for this computer.
settings-ai-key-variable = Key variable
settings-ai-key-variable-hint = Environment variable holding the key. When set, the keychain is not read.
settings-ai-auth = Key header
settings-ai-auth-hint = How the key is sent. Each format has its usual one.
settings-ai-headers = HTTP headers
settings-ai-headers-hint = Sent with each request. {"{session_id}"} stands for an identifier of the conversation. The value of a secret header is kept in the system keychain, not in the file, and never shown again.
settings-ai-header-name = Name
settings-ai-header-value = Value
settings-ai-header-add = Add a header
settings-ai-header-remove = Remove
settings-ai-header-secret = Secret
settings-ai-header-stored = Stored in the keychain
settings-ai-offered = Offered models
settings-ai-offered-hint = Listed in the panel, with the default model. Type their names, or load the list of the server and tick them.
settings-ai-offered-add = Add a model
settings-ai-offered-images = Accepts images
settings-ai-key = API key
settings-ai-key-hint = Saved to the system keychain, never shown again.
settings-ai-key-placeholder = Type a key to store it
settings-ai-key-remove = Remove the key
settings-ai-key-stored = Saved to the keychain.
settings-ai-key-removed = Removed from the keychain.
settings-ai-use-variable = Without a keychain, put the key in an environment variable and name it above.
settings-ai-command = Command
settings-ai-command-hint = Path of the command. Default: searched in PATH.
settings-ai-preview = Show the content
settings-ai-preview-hint = A local API receives it at once unless set to every sending.
settings-ai-save = Save
settings-ai-delete = Delete
settings-ai-delete-confirm = Delete this provider and what the keychain holds for it?
settings-ai-cancel = Cancel
settings-ai-test = Test
settings-ai-test-hint = Sends one fixed sentence, nothing from your terminal.
settings-ai-testing = Testing…
settings-ai-test-ok = The provider answered.
