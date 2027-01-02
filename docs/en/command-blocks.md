[Français](../fr/command-blocks.md) · [Español](../es/command-blocks.md) · [Deutsch](../de/command-blocks.md) · [Italiano](../it/command-blocks.md)

# Command blocks

With zsh, bash or fish, Graphene groups each command and its output into a **block**:
a card with a colored bar showing whether the command succeeded, that you can select,
copy and fold.

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

- [Shell integration](#shell-integration)
- [Shells typed in an integrated shell](#shells-typed-in-an-integrated-shell)
- [Shells without the integration](#shells-without-the-integration)
- [SSH sessions](#ssh-sessions)
- [Blocks](#blocks)
- [Header line](#header-line)
- [Selecting a block](#selecting-a-block)
- [Copying a command or its output](#copying-a-command-or-its-output)
- [Folding](#folding)
- [Bookmarks](#bookmarks)
- [Scrolling](#scrolling)
- [Searching the history](#searching-the-history)

## Shell integration

Blocks need to know where each command starts and ends. Graphene gets this from a small
integration script it loads into your shell when it starts it.

- **Supported shells**: zsh, bash and fish, read from the `SHELL` environment variable.
- **Nothing to install**: your dotfiles (`.zshrc`, `.bashrc`, `config.fish`...) are
  not modified, and they are loaded as usual. Prompt themes such as powerlevel10k keep
  working.
- **The shell Graphene starts** is integrated, and so are the hosts you reach with
  `ssh` from it (see [SSH sessions](#ssh-sessions)), the
  [shells you type there](#shells-typed-in-an-integrated-shell) and those you
  [open with `sudo`](#shells-opened-with-sudo),
  [`su`](#shells-opened-with-su) or [in a container](#shells-opened-in-a-container).
  Another shell started inside it (such as `kubectl exec`) gets blocks when it sends the
  standard marks (see
  [Shells inside an integrated shell](#shells-inside-an-integrated-shell)).
- **macOS**: the shell starts as a login shell, like in Terminal.app. The system Bash
  (3.2) gets blocks but not the [input editor](input-editor.md); zsh, the macOS
  default, has full support.
- Other shells (nushell, xonsh...) run normally. They get blocks when they send the
  standard marks (see [Shells without the integration](#shells-without-the-integration)).

To start the shell without the integration, set `GRAPHENE_SHELL_INTEGRATION=0` in
Graphene's environment:

```bash
GRAPHENE_SHELL_INTEGRATION=0 graphene
```

## Shells typed in an integrated shell

Type `bash`, `zsh` or `fish` in an integrated shell: the new shell is integrated too, with
nothing to set up. Its commands form full blocks, with their command line, status,
directory, copy, rerun, history search and the [input editor](input-editor.md). The same
goes on in the shells you start from there, and on a host reached with `ssh`.

- **What is integrated**: a shell you use yourself, alone or with `-i`, `-l` or `--login`
  (`-P` and `--private` too for fish). With anything else (a script, `-c`, another
  option), in a pipe or in a script, the command runs as you typed it.
- **The first block** is the one of the command you typed (`bash`): it ends when the new
  shell starts. The next blocks are those of that shell, until it exits.
- **Your setup wins**: a function of your own named `bash`, `zsh` or `fish` is left
  alone, and `command bash` starts a plain shell. A shell started another way (by its
  path, such as `/bin/bash`, or with `exec`) is a plain one.
- **Notification**: none tells the end of the shell you typed.
- **Turning it off**: uncheck **Integrate sub-shells** in the **Scrollback** section of the
  [settings window](configuration.md#settings-window), or set
  [`scrollback.subshell_integration`](configuration.md#scrollback) to `false`. It applies
  to the next command, in the shells already open too.

A startup file of the new shell which replaces it (`exec fish` at the end of `~/.bashrc`)
leaves it without blocks: type `command bash` there, or turn the setting off.

### Shells opened with sudo

A shell opened with `sudo` in an integrated shell is integrated too, with nothing to set
up: `sudo -i`, then each command you type forms a full block, as does a `bash` typed
there.

- **What is integrated**: `sudo -i`, `sudo -s`, `sudo bash` (or `zsh`, `fish`), `sudo su`
  and `sudo su -`, also for another user (`sudo -u user -i`, `sudo su - user`), when the
  shell to open is bash, zsh or fish. Any other use of `sudo` (a command, `-l`, `-v`,
  `-k`, `-e`, `-b`, another option, a pipe, a script) runs as you typed it. `sudo su`
  needs the `su` of util-linux, like `su` below, and `sudo -u user su` is not integrated.
- **Password**: `sudo` asks for it as usual, once.
- **Your rules of sudoers apply**: `sudo` is asked to run the same shell or `su` as
  typed, with arguments which start the integration. A rule which also fixes those
  arguments (such as `/bin/bash ""`) refuses them: type `command sudo` there. The logs of
  `sudo` show that longer command line.
- **Nothing left behind**: the scripts are copied to folders of `/tmp`, removed when the
  shell ends. Nothing is written in your home folder or in that of the other user.
- **As a login shell**: `sudo -i` starts in the home folder of the user and reads their
  login files. In bash, leave it with `exit` or `Ctrl+D`: `logout` and `~/.bash_logout`
  do not work there, and the PAM service of `sudo` applies instead of `sudo-i`.
- **Your setup wins**: a function or an alias of your own named `sudo` is used as you
  wrote it (`alias sudo='sudo '` keeps the integration), and `command sudo` opens a
  plain shell. The same setting turns it off.

### Shells opened with su

A shell opened with `su` in an integrated shell is integrated too, with nothing to set
up: `su -`, then each command you type forms a full block.

- **What is integrated**: `su`, `su -` (or `su -l`, `su --login`), `su user` and
  `su - user`, when the shell of that user is bash, zsh or fish. Anything else (`-c`,
  `-s`, `-p`, another option, a pipe, a script) runs as you typed it.
- **Linux only**: the `su` of util-linux, which most distributions ship. With another one
  (macOS, BSD, BusyBox, shadow), `su` runs as you typed it; see
  [shells inside an integrated shell](#shells-inside-an-integrated-shell).
- **Password**: `su` asks for it as usual, once.
- **Nothing left behind**: as with `sudo`, the scripts are copied to folders of `/tmp`,
  removed when the shell ends.
- **Login files**: with `su -`, the login files of the user (such as `/etc/profile` or
  `~/.bash_profile`) may be read twice.
- **Your setup wins**: a function or an alias of your own named `su` is used as you wrote
  it, and `command su` opens a plain shell. The same setting turns it off.

### Shells opened in a container

A shell opened in a container with `docker` or `podman` from an integrated shell is
integrated too, with nothing to set up: `docker exec -it my-container bash`, then each
command you type forms a full block.

- **What is integrated**: `exec -it`, `run -it` and `compose exec` (also written
  `container exec` and `container run`), with `docker` or `podman`, when you name `bash`,
  `zsh` or `fish`, alone or by its path, with `-i`, `-l` or `--login` at most. The usual
  options (`-u`, `-w`, `-e`, `--name`, `-v`, `--rm`, `--context`, `-f`...) are kept.
- **What runs as you typed it**: another command or shell (`sh`), a script or `-c`, no
  terminal (`-t` missing, `compose exec -T`), a detached container (`-d`), a pipe, a
  script, an option Graphene does not know, and `compose run`.
- **Images with an entrypoint**: `run` is integrated only for an image which is already on
  your machine and has no `ENTRYPOINT`, and without `--entrypoint` or `--pull=always`: an
  entrypoint would receive the arguments added for the integration. `exec` on the running
  container is integrated.
- **In the container**: its blocks are those of another machine: they show the name of the
  container or of the service, and their paths are not clickable.
- **What the container needs**: `sh`, `base64` and a writable `/tmp`, where the scripts
  are kept while the shell runs. Without them you get the plain shell.
- **Command line of the container**: the engine runs the shell you named, with arguments
  which start the integration. `docker ps` and `docker inspect` show them for a container
  of `run`.
- **Your setup wins**: a function or an alias of your own named `docker` or `podman` is
  used as you wrote it, and so is `sudo docker`. `command docker` opens a plain shell. The
  same setting turns it off.

## Shells without the integration

Many shells can mark where a command starts and ends with the standard OSC 133 sequences.
In a shell started by Graphene without its integration, Graphene cuts blocks at these
marks.

- **nushell**: nothing to configure, it sends the marks by default.
- **bash or zsh without the integration**: send the marks yourself, as below.
- **What such a block has**: the cut between commands, its status and duration, folding,
  copy, [bookmarks](#bookmarks), export, [structured view](#structured-view),
  [filtering](#filtering-an-output) and triggers.
- **What it does not have**: the [input editor](input-editor.md), the
  [block history](#block-history) and [rerunning](#rerunning-a-command). Copying the
  command takes the last line of the header of the block.
- Only the start (`133;C`) and the end (`133;D`) of a command are read, never the marks
  of the prompt, which prompt themes rewrite.
- In a shell with the integration, which cuts its blocks itself, the marks it sends are
  ignored. They are read in the [shells started inside it](#shells-inside-an-integrated-shell).
- The marks are not authenticated: a file holding them, shown on screen, cuts blocks too.

For bash 4.4 or later, in `~/.bashrc`:

```bash
PS0='\e]133;C\a'
PROMPT_COMMAND='printf "\033]133;D;%s\007" "$?"'
```

For zsh, in `~/.zshrc`:

```zsh
preexec() { print -n '\e]133;C\a' }
precmd() { print -n "\e]133;D;$?\a" }
```

To turn this off, uncheck **Blocks from standard marks** in the **Scrollback** section of
the [settings window](configuration.md#settings-window), or set
[`scrollback.standard_marks`](configuration.md#scrollback) to `false`. A block already
open still ends at its mark.

### Shells inside an integrated shell

A shell started by a command of an integrated shell, such as `kubectl exec`,
is split into blocks too when it sends the marks. This also works inside an
[SSH session](#ssh-sessions). The [shells you type](#shells-typed-in-an-integrated-shell)
and those opened with [`sudo`](#shells-opened-with-sudo),
[`su`](#shells-opened-with-su) or [in a container](#shells-opened-in-a-container) need
none of this.

- **From its first command**: the block of the outer command (`su`) ends there, and
  the next blocks are those of the inner shell, until the outer command ends.
- **What the inner blocks have**: the same as in a
  [shell without the integration](#shells-without-the-integration).
- **Notification**: the one of the outer command tells when it ends, with its status and
  total duration.
- **Before the first cut**: with a prompt on several lines, its upper lines stay at the
  end of the block of the outer command, for the first inner command only.
- A command which printed nothing before the first mark is not split.

nushell and fish 4 send the marks by default. A bash or zsh there needs the lines given
above in its own startup file, as Graphene does not change it:

- after `su`, in the `~/.bashrc` or `~/.zshrc` of the user you switch to;
- in a container reached another way, in the `~/.bashrc` of the user of the image, added
  in its `Dockerfile` or typed at the prompt for one session:

  ```bash
  kubectl exec -it my-pod -- bash
  PS0='\e]133;C\a'
  PROMPT_COMMAND='printf "\033]133;D;%s\007" "$?"'
  ```

### Current directory

Graphene reads the current directory from the shell it started. A shell run inside it may
be elsewhere: it tells its directory with the standard OSC 7 sequence,
`file://host/path`, which nushell sends by default (except on Windows). That directory
then serves the pane and tab titles, new tabs and panes, and the paths of the blocks.

- **Where it is read**: in a shell without the integration, and in a
  [shell inside an integrated one](#shells-inside-an-integrated-shell), from its first
  cut until it ends.
- **This machine only**: the host must be empty, `localhost` or the name of this machine,
  so the directory of a container or of a remote host is ignored.
- **Directory you cannot enter** (`/root` after `sudo -i`): it does not serve the titles
  nor new tabs, which keep the directory of the shell Graphene started.
- Turned off with the blocks from standard marks.

For a bash or zsh to tell its directory, replace the line which sends the end mark:

```bash
PROMPT_COMMAND='printf "\033]133;D;%s\007\033]7;file://%s%s\007" "$?" "$HOSTNAME" "$PWD"'
```

```zsh
precmd() { print -n "\e]133;D;$?\a\e]7;file://$HOST$PWD\a" }
```

## SSH sessions

Type `ssh host` as usual in an integrated shell: the commands you run on the host form
blocks, with their status, folding, copy and history search, and the
[input editor](input-editor.md) works there. There is nothing to install on the host.
An `ssh` started from the host keeps the integration too.

- **On the host**: the login shell must be zsh, bash or fish, and `base64` must be
  available. The shell starts as a login shell.
- **Host label**: a block run on a host shows `user@host` at the right of its
  [header line](#header-line), or of its first line without one, unless the command
  reaches that far. The pane and tab titles become
  `user@host:directory`, unless a program sets its own title.
- **Without blocks**: with another shell (sh, ash, nushell...), without `base64`, or
  when the scripts cannot be written, a note in the corner of the panes says **Command
  blocks unavailable on user@host** with the reason, and the session goes on as a plain
  one. A click closes the note.
- **Dropped connection**: when the connection is lost at the prompt of the host (`ssh`
  exits with the status 255), the block of that prompt is marked as failed and keeps the
  message of `ssh`. You can [reconnect](#reconnecting) from there.
- **Plain `ssh`**: `command ssh host` skips the integration for one connection. An
  `ssh` function of your own wins over Graphene's. A connection with a remote command,
  without a terminal (`-T`, `-N`, `-W`, `-f`...), or set so in `~/.ssh/config`
  (`RemoteCommand`, `RequestTTY no`) is left untouched, as is `graphene -e ssh host`.

What is sent to the host depends on the mode, set for all hosts or per host in the
[`[ssh]` section](configuration.md#ssh) of the configuration:

| Mode | Value | Effect |
|---|---|---|
| Cached (default) | `"cache"` | The scripts are copied once to `~/.cache/graphene/shell-integration` on the host and reused. Versions unused for 30 days are removed. |
| Leave no trace | `"ephemeral"` | The scripts are sent at each connection to a temporary folder, removed when the shell exits. |
| Ask | `"ask"` | A dialog opens at the first connection to a `user@host`. |
| Off | `"off"` | No integration: a plain `ssh`. |

The mode and the exceptions per host are also set in the **SSH** section of the [settings window](configuration.md#settings-window).

The dialog offers **Keep cached** (`Enter`), **Leave no trace** and **Disable**, and
remembers the choice in the configuration. `Escape` connects without integration and
remembers nothing.

When the `ssh` was started from a host, a line under the title says so: **Requested from
user@host**.

### Hosts in the command palette

The [command palette](tabs-and-panes.md#command-palette) lists the hosts of
`~/.ssh/config` as **Connect to** entries, in the **SSH hosts** group; type `ssh` to see
only them.

- The names are those of the `Host` lines, included files (`Include`) too. Patterns
  (`*`, `?`, `!`) are not listed. The file is read each time the palette opens, and
  never written.
- A destination which is not listed can be typed after `ssh `, such as
  `ssh user@server` or `ssh ssh://user@server:2222`: its entry comes first. It is a
  single word, so options are not accepted.
- `Enter` or a click opens the host in a new tab, with `Shift` in a pane to the right,
  with `Alt` (`Option` on macOS) in a pane below. The foot of the palette recalls these
  keys. In a tmux tab, or when the pane is too small to split, a new tab opens instead.
- The pane runs the shell of the default profile, without the command of that profile,
  and types `ssh host` in it: the integration above applies, the line is in the history
  of the shell, and the pane stays open after the disconnection.
- The rules of [automatic switching](profiles-and-layouts.md#automatic-switching) apply
  as for a typed `ssh`: `host` matches the name listed as well as its `HostName`, so
  `host ~ "prod*"` can give your production hosts their own look.

### Reconnecting

When `ssh` fails or its connection drops (exit status 255), the block gets a **Reconnect SSH**
button under its chevron. It runs the same `ssh` command line again, whether you typed it or opened
the host from the command palette. Nothing is retried on its own.

- The button is on the last such block only, and goes away as soon as you start another SSH
  connection.
- The same action is in the command palette, and you can bind a shortcut to it as `ssh_reconnect`
  (see [Keybindings](keybindings.md)).
- The command runs only at a prompt of the shell you typed it in: the local one, or the host from
  which you started a further `ssh`. As with [rerunning a command](#rerunning-a-command), what you
  have typed is set aside, and a message says why when nothing can run.
- A block too short to hold the button has none: use the command palette or your shortcut.
- A remote command which itself exits with the status 255, followed by leaving the host, is taken
  for a dropped connection.
- A connection which runs without the integration because of its options (a remote command, `-N`,
  `-T`...) is not offered.

## Blocks

Each block is a card holding the prompt and the command you typed, then its output.
The bar in its left margin shows its status:

| Bar color | Meaning                         |
|-----------|---------------------------------|
| Yellow    | The command is running          |
| Green     | It ended successfully (exit status 0) |
| Red       | It failed (any other exit status) |

While the pointer is over the left margin of a block, its bar gets wider, also on a block
without status color, the pointer turns into a hand and a tooltip says what a click does
there (see [Selecting a block](#selecting-a-block)).

A failed command can also be told apart without colors: its bar is dashed. A switch under
**Failed blocks** in the **Blocks** section of the
[settings window](configuration.md#settings-window) turns the dashes off, as does the
[`[blocks]` section](configuration.md#blocks) of the configuration.

While the command runs, a progress it reports (see
[Tabs and panes](tabs-and-panes.md#progress)) is also drawn on the bottom edge of its
card.

Full-screen programs (`vim`, `htop`, `less`...) run as usual; their screen is not
split into blocks.

## Header line

Above the command, each block that runs or has run one has a header line. An empty
prompt and a command line abandoned with `Ctrl+C` have none.

| Element   | Shown                                                              |
|-----------|--------------------------------------------------------------------|
| Exit code | When the command failed, as `✗ 1`, at the left                      |
| Duration  | When it ran for 1 s or more, such as `42 s` or `2 min 13 s`; it counts up while the command runs |
| Start time | When the command started, after the duration, such as `14:32` (`2:32 PM` in US English), with the date when it was before today |

The fold chevron, the [bookmark](#bookmarks) icon and name, and the
[host](#ssh-sessions) of a remote block are at the right of this line. When the window
is too narrow, the start time is left out first, then the duration, and the exit code
stays. A block taller than the window keeps its header line and its command in sight
while its output scrolls.

While the pointer is over a block, buttons also show at the right of this line, each
named by a tooltip:

| Button                    | Does                                                        |
|---------------------------|-------------------------------------------------------------|
| **Rerun block**           | [Runs the command](#rerunning-a-command) of this block again; faded when it cannot, its tooltip saying why, and not shown while the command runs |
| **Copy block command**    | Copies the command of this block                            |
| **Copy block output**     | Copies the output of this block; not shown while the command runs, nor for a command without output |
| **Block menu** (`⋯`)      | Opens the actions of this block alone under the button; a right click also offers those of the pane |

Right of them, a checkbox [selects the block](#selecting-a-block).

While a block is [watched](#rerunning-on-each-change), its header line says **Watching**, with a
square button at the right which stops the watch, shown with or without the pointer. The line is
there for this block even with all its elements turned off.

The copy buttons take this block alone, whatever is selected.

The shell gives the start time, so it is still there when a window is taken back; on a
remote host it follows the clock of that host. Without it (Bash older than 4.2), Graphene
uses its own clock, and a command still running in a window taken back shows no duration.

Each element has a switch in the **Blocks** section of the
[settings window](configuration.md#settings-window), also in the
[`[blocks]` section](configuration.md#blocks) of the configuration. With all of them off, the
header line disappears, and the chevron, the bookmark and the host are on the first line
of the command.

## Failed commands

When one of the most common failures stops a command, a sentence or two under its block
says what happened, without the assistant and without sending anything anywhere. When a
command helps to look into it, it is written below with two buttons: **Insert** puts it at
the prompt, where nothing runs until you press `Enter`, and **Run** runs it at once; what
you had typed is put aside and comes back at the next prompt. **Run** is left out when the
command does not fit the pane or holds hidden characters, and when the shell cannot put
the typed line aside.

| Failure                              | Suggested command                                        |
|--------------------------------------|----------------------------------------------------------|
| Command not found                    | A package search, with `apt`, `dnf`, `pacman`, `zypper` or `brew`, whichever you have |
| Permission denied                    | `chmod +x` for a script you ran by its path, otherwise `ls -l` |
| File or folder missing               | `ls -la` of the folder which should hold it              |
| Port already in use                  | `ss` on Linux, `lsof` on macOS, to find the program using it |
| Disk full                            | `df -h`                                                  |

The explanation shows under the last failed command only, and goes once another command
has run (an empty line or `Ctrl+C` leaves it). It is hidden while its block is
[folded](#folding) and under full-screen programs. Its text is not part of the output:
you cannot select it, and copies, exports and `graphene ctl` leave it out. The buttons can
only be pressed at the prompt.

- Failures are recognised from the exit status and from the messages of the shell and of
  the system in English, French, Spanish, German and Italian. Without certainty, nothing
  is shown.
- After a command run on a [remote host](#ssh-sessions), no package search nor port
  command is offered, that system being unknown.
- It needs the [shell integration](#shell-integration), like the blocks themselves.
- `help.tips = false`, or **Tips and explanations** in the settings, turns it
  off (see [Configuration](configuration.md#help)).

## Selecting a block

| Do this                          | With                                                        |
|----------------------------------|-------------------------------------------------------------|
| Select a block                   | Click its header line or status bar                         |
| Select a range of blocks         | `Shift` + click a header line or status bar                 |
| Add or remove a block            | `Ctrl` + click (`Cmd` on macOS) a header line or status bar |
| Add or remove a block            | Click its checkbox; `Shift` + click selects a range         |
| Select the previous / next block | `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown`                 |
| Add or remove one block          | **Select block** / **Deselect block** in the **Block** submenu of the right-click menu |
| Select a range of blocks         | **Select up to here** in the **Block** submenu              |
| Select all blocks                | **Select all blocks** in the command palette                |
| Deselect all                     | **Deselect all** in the **Block** submenu, in the right-click menu off a block, or in the command palette |

The header line is clickable outside its checkbox, buttons and icons. Dragging from it selects its
text instead, and so does a drag with `Shift`, which extends the text selection.

A checkbox shows on the header line of the block under the pointer, at its right end, just before the fold chevron.
As soon as a block is selected, every block shows its checkbox, checked on the selected
ones. Clicking it adds the block to the selection or removes it, and `Shift` + click selects
every block from the last one clicked to this one. Without a header line, the checkboxes
only show while blocks are selected, at the end of the first line of each block, over its
last three columns. The prompt and full-screen programs have none, and a window too narrow
to hold the checkbox beside the exit code leaves it out.

While blocks are selected, a bar at the bottom of the pane shows how many, with three
buttons. **Copy** copies the text of the selected blocks, **Export** opens the
[export window](#exporting-blocks) on them, and is greyed out while none of them has a
finished command, and **Cancel** deselects all. The bar floats over the last lines without
moving them, and a program using the mouse gets none of its clicks.

The current block, the last one of the pane (the running command or the prompt waiting
for input), can be selected too: `Ctrl+Shift+PageDown` moves to it from the last
finished block, and selects it directly when no block is selected. On the current
block, `Ctrl+Shift+PageDown` does nothing more. While its command runs, its command can
be copied, but its output only once the command has finished. At the prompt, it has
nothing to copy.

`Shift` + click selects every block from the last one clicked (without `Shift`) to this
one. `Ctrl` + click (`Cmd` on macOS) adds a block to the selection, or removes it. A plain click selects
one block again, and so does a navigation shortcut, which starts from the last block
clicked.

The right-click menu of a block, and the menu of the button of its header line, offer the
same without the keyboard. Both start with **Copy block command**, **Copy block
output** and **Copy block** (the command, then its output), for a finished block, then group the rest in submenus: **Block** (rerun, copy,
export, fold, structured view, filter, bookmark and selection), **Data** (the copies of a
[structured view](#structured-view)) and **Assistant**. **Select block** adds it to the
selection. **Select up to here** selects from the last block clicked or selected from the
menu, and is greyed out until there is one. **Select all blocks** takes the finished
blocks and the running command. These two actions have no shortcut: you can bind one as
`select_all_blocks` and `clear_block_selection` (see [Keybindings](keybindings.md)).

The copy and fold shortcuts act on the selected blocks. Without a selected block, they
act on the last finished block. With several blocks, their copied texts are put one
after the other, from the oldest to the most recent, and folding folds them all, or
unfolds them all when none is left to fold. Right-clicking a selected block applies the
menu to the whole selection; right-clicking another block applies it to that block
alone.

## Copying a command or its output

| Copy                                   | With                                                |
|----------------------------------------|-----------------------------------------------------|
| The command of the block               | `Ctrl+Shift+Alt+C`, or **Copy block command** in the right-click menu |
| The output of the block                | `Ctrl+Shift+Alt+O`, or **Copy block output** in the right-click menu  |
| The command and its output             | **Copy block** in the right-click menu                                |

The [buttons of the header line](#header-line) copy them too, with the mouse.

The text goes to the clipboard, cleaned like any copy (see
[Selection and clipboard](selection-and-clipboard.md#what-gets-copied)).

The assistant can be asked about a block: see [From a block](assistant.md#from-a-block).

## Rerunning a command

**Rerun block**, in the **Block** submenu of the right-click menu, the command palette or the
[buttons of the header line](#header-line), runs the command of a block again at the prompt. It has
no shortcut: you can bind one as `rerun_block` (see [Keybindings](keybindings.md)). It acts on one
block: with several selected, the most recent of them; without a selection, the last finished block.

What you have typed at the prompt is set aside and comes back at the next one, and the command goes
into the history of the shell as if you had typed it.

It is not available, and the menu and the button say why, when:

- the shell is not waiting at its prompt, or has no shell integration able to set aside what is
  typed;
- the block has no command: an empty prompt or a line abandoned with `Ctrl+C`;
- the prompt is on another [host](#ssh-sessions) than the one the command ran on;
- the command holds hidden or control characters, or several lines that the shell would run one by
  one.

The command palette only lists it when it can run.

### In the directory of the block

When the prompt is no longer in the directory the command ran in, a dialog asks where to run it:

- **Original directory** (`Enter`) runs it there. No `cd` shows, in the terminal or in the history
  of the shell, and the shell is back in the current directory at the next prompt, with its
  previous directory (`cd -`) and the exit status of the command. A `cd` made by the command
  itself is therefore undone.
- **Run here** runs it in the current directory.
- **Cancel** (`Esc`) runs nothing.

If the directory cannot be entered, for instance because it was deleted, nothing runs and a
message says so.

A shell started before this version of Graphene, or with bracketed paste turned off, cannot go to
another directory for one command: the dialog then only offers **Run here**. With bash, the prompt
is not drawn again after the directory change, so it still shows the current directory in front of
the command; the block records the right one. zsh does not run your directory hooks (`chpwd`, and
`direnv` with them) for this change.

## Rerunning on each change

**Rerun block on each change**, in the **Block** submenu of the right-click menu or the command palette, runs the command of
a block again each time a file changes, to keep the result of tests or of a build up to date. It
has no shortcut: you can bind `watch_block`, and `stop_watch` to stop it.

A box asks for:

- the **watched directory**, the one the command ran in unless you type another. A relative path
  starts from it, and `~` is your home;
- what to **also ignore**: patterns written as in a `.gitignore`, one per line, such as `*.md`
  then `dist/`.

`Tab` goes from one field to the other and `Esc` cancels. `Enter` starts from the directory field;
in the patterns it adds a line, and `Ctrl+Enter` (`Cmd+Enter` on macOS) starts. The command runs at once,
then after each change, once the files have been still for a fifth of a second. Changes made while
it runs give one more run after it. Each run happens in the directory of the block, as with
[**Original directory**](#in-the-directory-of-the-block), and is a command like any other: it goes
into the history of the shell.

Below the block you started from, which stays, there is a single block for the runs: each one
replaces the block of the run before as soon as it starts, and stays folded if that one was. A run
with a [bookmark](#bookmarks) is kept. The replaced runs do not come back when the window is
detached then restored, but the [block history](#block-history) records each of them when it is
on.

The files the `.gitignore` files exclude are ignored, as is everything in `.git`.

A command which writes into a watched file, such as a formatter or a build whose output is not
ignored, runs again and again. Stop the watch, then start it with this file in **Also ignore**.

The **Watching** line shows on the block of the latest run. The watch stops:

- with its button, **Stop watching** at the top of the right-click menu, wherever you click in the
  pane, or in the command palette;
- as soon as you type, paste, drop a file or send keys in the pane;
- when the screen is cleared (`clear`, `Ctrl+L`, or a watched command which clears it itself);
- when the shell changes host, with `ssh` or back from it;
- when the pane is closed, or the window detached or restored;
- when the watched directory is removed, or the files can no longer be watched; on Linux, a large
  tree can reach the system limit of watched files (`fs.inotify.max_user_watches`).

Only local blocks can be watched, from a local prompt. A run waits for the shell to be at its
prompt.

A notification for a long command (see [Notifications](configuration.md#notifications)) is only sent for a
watched run when it turns a success into a failure, or the reverse.

## Exporting blocks

`Ctrl+Shift+Alt+S`, or **Export block…** in the **Block** submenu of the right-click menu (**Export N blocks…** with several selected), opens a window that
copies or saves the selected blocks, or the last finished one, in the order of the terminal.
Each block holds its command after a `$` (never the prompt) and its whole output,
nothing else, except for what it [hides](#hiding-secrets). A command still running is not exported.
In a picture, the bar of each block keeps the color of its status.

| Format                                 | What goes to the clipboard                          |
|----------------------------------------|-----------------------------------------------------|
| **Markdown**                           | The text in code blocks                             |
| **HTML**                               | Rich text in the colors of the theme; a text editor gets the plain text |
| **ANSI text**                          | The text with its color sequences                   |
| **PNG image**                          | A picture of the blocks in the colors of the theme  |

The window shows a preview of the chosen format, and opens on the format copied or saved
last, Markdown the first time. **Copy** closes it. **Save…** asks for a file in the system
dialog, proposed as `graphene-export.md`, `.html`, `.ansi` or `.png`, writes the shown
format to it and closes the window; a file that cannot be written is reported in the
window. `Escape` or **Close** leaves the clipboard and your files as they were. A picture
too large for the graphics card is not drawn: export fewer blocks, or choose a text format.

### Hiding secrets

**Hide secrets**, ticked the first time, replaces tokens, keys and passwords of the commands and
their output with `[secret 1]`, `[secret 2]`…, the same number for the same value. It applies to
the preview and to every format, the picture included, and the window remembers your choice like
the format. The content of the images shown in an output is not masked. The [rules](configuration.md#secrets) recognizing secrets can be changed and completed.

**Hide my identity**, unticked the first time and remembered the same way, replaces your user
name with `[user]`, the name of the machine with `[host]` and your home folder with `~`. For the
blocks of a remote host, its user, machine and home folder are hidden too; a block exported from
the [history](#block-history) has no remote home folder, which is not recorded. Names are matched
as whole words, with the same case; `root` and names under three characters are left as they are.

The preview of the text formats underlines what is hidden, and you can correct it:

| Do this                                          | To                                                |
|--------------------------------------------------|---------------------------------------------------|
| Point at an underlined part                      | Read the original value                           |
| Click it                                         | Show the value, then dashed underlined            |
| Click a dashed underlined value                  | Hide it again                                     |
| Select a passage, then **Hide selection**        | Hide it                                           |

A correction applies to every occurrence of the value, in every format, and to the export in
progress only: the next one starts from the two boxes again. The picture takes no correction:
make it from a text format, then choose **PNG image**.

The detection does not find everything: check the preview before sharing. Copying a command or
its output outside this window hides nothing.

## Comparing blocks

To see what changed between two runs, such as two test runs or two plans, select the two
blocks (`Ctrl` + click their header lines, `Cmd` on macOS), then choose **Compare outputs**
in the **Block** submenu of the right-click menu, or in the command palette. Only two
finished commands of the same pane can be selected together.

A single finished block compares in two other ways, from the same places:

- **Compare with previous run** compares it with the last run before it, in the same pane,
  of the same command, in the same folder and on the same host. When the pane has none, it
  is searched for in the [block history](#block-history), if it is on, and a message says
  when there is none there either. Without the history, it is greyed out in the menu when
  the pane has no previous run; run from a shortcut, a message says so.
- **Mark for comparison** on one block, then **Compare with marked block** on another one,
  compares the two, even from another pane or tab of the window. A window holds one mark:
  marking another block replaces it, and it is gone with its block (pane closed, block out
  of the scrollback, or erased from the history window).

Runs of past sessions are marked and compared from the
[history window](#history-window) too.

From the command palette or a shortcut, these act on the selected block, or else on the
last finished one. None of these actions has a default shortcut: bind them as
`compare_blocks`, `compare_previous`, `mark_for_compare` and `compare_with_marked` (see
[Keybindings](keybindings.md)).

The comparison opens in a tab of its own, named `Diff:` and the command of the newer block.
The older block is on the left of the header and the newer one on the right, each with its
command, folder, host, start time, exit status and run time. Below, a bar shows the lines
added (`+`) and removed (`−`) and holds the buttons, then comes the difference of the two
outputs:

- A removed line starts with `-`, an added one with `+`; in a line which changed, the
  changed characters are highlighted.
- Identical stretches are folded, but three lines around each difference: click
  "n identical lines" to unfold one.
- Only the outputs are compared, without their colors or their trailing blanks. Lines are
  not wrapped: scroll sideways, or with the arrows, `PageUp`, `PageDown`, `Home` and `End`.

The bar also has:

| Button                      | What it does                                                    |
|-----------------------------|-----------------------------------------------------------------|
| **Previous** / **Next**     | Moves to the previous or next difference, marked on its left, as `p` and `n` do. The count beside them tells which one you are on |
| **Unified** / **Side by side** | Puts the removed lines above the added ones in one column, or the older output on the left and the newer one on the right, both scrolling sideways together. Your choice is remembered |
| **Swap sides**              | Puts each output in the place of the other: what was added shows as removed |
| **Ignore dates, durations, identifiers** | Leaves out of the comparison what changes from one run to the next. Off at first; your choice is remembered |
| **Copy the diff**           | Copies the whole comparison as a unified diff, from the left side to the right one, each named by its command and start time. Nothing to copy when the outputs are identical |

With **Ignore dates, durations, identifiers** checked, the lines are compared without:

- dates (`2027-01-31`, `31/01/2027`, syslog `Jan  3 08:09:10`) and times of day, with their
  fraction and time zone;
- durations, such as `450ms`, `1.23s`, `2m 3s` or `4.5 seconds`;
- identifiers: UUIDs, `0x…` addresses, hashes of at least seven hexadecimal characters
  mixing digits and letters, and process ids (`pid=123`, or three digits and more in
  brackets, as `sshd[1234]`).

Lines which differ only by these show as identical (the unified view shows the text of the
newer side), and in a changed line they are not highlighted. The detection is built in: it
has no setting, and a value it does not recognize stays a difference.

The copied diff holds the lines as they ran, with three identical lines around each
difference, folded on screen or not. With noise ignored it holds the differences shown only,
so `patch` cannot apply it.

The [history](#block-history) masks the secrets it recognizes before writing them. When one
side comes from it, they are masked on the other side too, so that they are not
differences, and the tab says so.

Comparing the same two blocks again shows their tab. A comparison holds a copy of both
blocks, so closing their pane does not change it. Close it as any tab, with its `×`, a
middle click or the close tab shortcut; it is not reopened with the window.

## Folding

A folded block hides its output behind a single "n lines hidden" line.

| Do this                                | With                                                |
|----------------------------------------|-----------------------------------------------------|
| Fold / unfold a block                  | Click the chevron at the top right of its card, `Ctrl+Shift+Z`, or **Fold block** / **Unfold block** in the **Block** submenu |
| Unfold a folded block                  | Click its "n lines hidden" line                     |
| Fold all finished blocks, or unfold them all | `Ctrl+Shift+Alt+Z`                            |

An output taller than the window is folded automatically when its command ends.
Unfold it to read it.

## Bookmarks

Mark a block with a bookmark to find it again in a long history, and to keep it when the history is full.

| Do this                                | With                                                |
|----------------------------------------|-----------------------------------------------------|
| Mark a block, or remove its bookmark   | Click the ribbon icon left of the chevron, `Ctrl+Shift+M`, or **Bookmark block** / **Remove bookmark** in the **Block** submenu |
| Select the previous / next bookmarked block | `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown` |
| List the bookmarked blocks                  | `Ctrl+Alt+B`                            |
| Name a bookmark | **Name the bookmark** in the **Block** submenu or the command palette, or double-click the name |

The list shows the marked blocks of the pane, the newest first: the name, or the
command, with its exit status. Type to filter on the name or the command, then press
`Enter` to go to the block.

The icon shows on the card under the pointer, and stays, filled, on a marked block. Without a selected block, `Ctrl+Shift+M` acts on the last finished block. The command still running can be marked with its icon, or once selected; its bookmark stays when it ends. An empty prompt has nothing to mark.

Without a selected block, `Ctrl+Alt+PageUp` selects the most recent bookmarked block. Past the last bookmarked block in a direction, the shortcut does nothing.

Marked blocks do not count in the history: they have a limit of their own, equal to [`scrollback.lines`](configuration.md#scrollback), so a large output cannot push them out. Past that limit, the oldest marked block is dropped. Removing a bookmark drops nothing right away. Bookmarks, their names and their blocks come back when a [window is taken back](tabs-and-panes.md#closing-and-confirmation), and disappear with their pane. A bookmark set less than a second before a crash can be lost, as can the oldest marked blocks of a pane beyond 32 MiB of output (images mostly), and an image first sent in a block that was dropped.

A bookmark can carry a name, optional: marking never asks for one. The name is typed in a box like the tab rename one, and shows at the top right of the card, next to the icon, also on a folded block; it is cut with `…` when room is missing. Naming an unmarked block marks it. An empty name leaves the bookmark without one, and removing the bookmark erases it.

A [trigger](triggers.md#bookmarks) can also mark a block when the output of its command matches a pattern.

## Structured view

When the output of a command is JSON, JSON Lines, YAML, TOML, CSV, TSV or a
table aligned in columns (`ps`, `docker ps`, `kubectl get`), its command line shows a
label with the format. The view replaces the output inside the block and follows the
colors of the theme: a tree for documents, with the first level unfolded, a table for
rows. Folding, scrolling, selecting and searching work as in the text.

| Do this | With |
|---|---|
| Show the structured view | Click the label (`JSON`, `CSV`, `Table`...), `Ctrl+Shift+J`, or **Show as JSON** in the **Block** submenu |
| Go back to the text | Click the **Text** label, `Ctrl+Shift+J`, or **Show the text** in the **Block** submenu |
| Fold or unfold a node | Click its `▸` / `▾` line |
| Sort a column: ascending, descending, none | Click its header |
| Filter the rows or nodes | Click the **Filter:** line at the top of the view, then type |

Without a selected block, `Ctrl+Shift+J` acts on the last finished block. Every block
opens as text. For an output larger than 1 MiB the label carries `⚠`: the view may be slow.

### While the command runs

CSV, TSV, JSON Lines and aligned tables are read line by line: their label shows as soon as
two complete lines are printed, and an open view follows the output, four times a second at
most. JSON, YAML and TOML documents are only offered once the command ends. The view then
stays open, with its folds, sort and filter, if the whole output has the same format;
otherwise it closes. Click the label of the running command, or select its block to use
`Ctrl+Shift+J`.

Numbers sort by value, text without regard to case, empty cells last. The filter ignores
case: a table keeps the rows with a cell containing the text, a tree the nodes whose key
or value contains it, under their unfolded parents. While the filter has the keyboard,
nothing you type goes to the shell; `Escape`, `Enter` or a click elsewhere give it back.
Elsewhere in the view, a click selects text as usual. Closing the view forgets the folds,
the sort and the filter.

Right-click in the view, then open **Data**, to copy what is under the pointer, or the whole output:

| Entry | On a tree | On a table |
|---|---|---|
| Copy value | The value of the node, compact JSON for an object or an array | The cell |
| Copy row | - | The record, as written in the output |
| Copy subtree | The object or array, as indented JSON | - |
| Copy path | Its path in `jq` syntax (`.items[0].name`) | - |
| Copy all | The output, as written | The output, as written |
| Export data | JSON, YAML, TOML, CSV or Markdown, on the clipboard | The same |

Export data only lists the conversions the data allows: TOML needs an object at the root and
no `null`, CSV a table or a list of flat objects or arrays. With a sort or a filter, the
last two entries are doubled: **as shown** (the filtered rows in the sorted order, or the
filtered nodes, in the format of the output) and **everything** (in the order of the
output). An output over 1 MiB is converted in the background, then reaches the clipboard.

## Filtering an output

Narrow down the output of a command without running it again with `| grep` or `| jq`: its
command line shows a **Filter** label when the output has at least two rows, or is JSON. The filter
replaces the output inside the block, with one row per step, then the lines that pass all
of them, in their colors. The output itself is left as it was.

| Do this | With |
|---|---|
| Open the filter | Click the **Filter** label, `Ctrl+Shift+L`, or **Filter the output** in the **Block** submenu |
| Go back to the text | Click the **Text** label, `Ctrl+Shift+L`, or **Show the text** in the **Block** submenu |
| Add a text step | `Enter`, or click **+ text** |
| Add a jq step, on JSON or JSON Lines | Click **+ jq** |
| Remove a step | Click its `×` |
| Keep or leave out the matching lines | Click **keep** / **exclude** |
| Read the pattern as a regex | Click `.*` |
| Match the case | Click `Aa` |
| Show lines around each match | Click **before** or **after**, then type a number |
| Go to the next or previous field | `Tab`, `Shift+Tab` |
| Give the keyboard back to the shell | `Escape`, or click elsewhere |
| Copy the lines shown | **Copy result** in the **Block** submenu of the block |
| Copy the matching shell command | **Copy as command** in the **Block** submenu of the block |

Each step filters what the step before it leaves, like a chain of `grep`. A step matches
text as typed, without regard to case, unless `.*` or `Aa` is on; a switch that is on is
highlighted. **before** and **after** are the `-B` and `-A` of `grep`: groups of lines
which do not touch are separated by `--`. A line that the terminal wrapped counts as one
line. A step with an empty pattern is ignored, and so is one whose regex is not valid,
with the reason on its row. The count under the steps says how many lines are left.

The filter of a running command (`tail -f`, a build) follows its output: the lines that
pass show up as they are printed, the line still being written left out, and the filter
stays when the command ends. A block at its end follows the new lines; scrolled up, it
stays where it is. Changing a step goes back to the end. There is no filter while a
full-screen program uses the alternate screen (`vim`, `less`), nor without
[shell integration](#shell-integration), which tells the commands apart.

Without a selected block, `Ctrl+Shift+L` acts on the last finished block, or on the
running command when there is none. While a field of
the filter has the keyboard, nothing you type goes to the shell. Selecting and searching
work on the lines shown; copying the output of the block, exporting it and the assistant
still use the whole output. The steps stay as long as the block does, closed filter
included, and nothing of them is written to disk. A block shows its filter or a
[structured view](#structured-view), not both.

**Copy as command** gives the command of the block piped through one `grep` or `jq` per
step, to run again or to put in a script:
`make 2>&1 | grep -F -i error | grep -F -v -i warning`. A literal step is written
`grep -F`, a regex `grep -E`, a jq step `jq '...'`. Several commands (`;`, `&&`, `||`,
`&`, several lines) are grouped first, with `{ ...; }`, or `begin; ...; end` when the shell
of the pane is fish. The entry is greyed out when the command is not known. Check a regex
before you rely on it: the filter does not read exactly the syntax of `grep -E` (`\d`, for
instance, is a digit in the filter but not for `grep -E`).

### jq steps

On an output found to be JSON or JSON Lines, **+ jq** adds a step running a
[jq](https://jqlang.org/manual/) program, such as `.items[] | select(.size > 10) | .name`.
jq itself does not need to be installed. The step reads what the steps before it leave, as
a stream of JSON values, and writes indented JSON, without the colors of the output; the
text steps after it filter that text. Programs run again as you type: an incomplete or
invalid one is ignored, with the reason on its row, and so is one that fails without
writing anything.

While the result is JSON, the format label of the command line (`JSON`, `JSON lines`) opens
it in the [structured view](#structured-view); several values show as a list. Click the
label again, or press `Ctrl+Shift+J`, to come back to the filter.

On a running command, a jq step waits while the JSON is incomplete: it keeps its last
result and says so on its row. **+ jq** is only offered once the output is found to be
JSON: for a single JSON document, when the command ends.

The programs are run by [jaq](https://gedenkt.at/jaq/manual/), which differs from jq on
some points:

- a definition cannot call itself (`def f: ... f ...;`): the built-in `recurse`, `while`,
  `until` and `repeat` work;
- `input`, `inputs`, `import` and `include` are not available;
- some filters and error messages differ, see the jaq manual.

A step writes at most 10,000 values, 20,000 lines or 1 MiB, then says that its output was
cut; an input nested more than 256 levels deep is refused. A program that loops without
writing anything (`repeat(empty)`) or builds a huge value (`[range(1e12)]`) cannot be
interrupted: the jq steps and the running commands of the window stop being filtered until
it ends, and it may take a lot of memory. Close the window to stop it.

## Scrolling

A block shows at most one window height; a longer output scrolls inside its card.
Past the start or the end of that output, scrolling goes on in the history.

| Do this                                         | With                                     |
|-------------------------------------------------|------------------------------------------|
| Scroll the block under the pointer, or the history | Mouse wheel                           |
| Scroll the selected block, or the history       | `Shift+PageUp` / `Shift+PageDown`        |
| Top / bottom of the history                     | `Shift+Home` / `Shift+End` (not at the prompt) |

## Searching the history

`Ctrl+Shift+F` opens a search bar at the top right of the active pane. It searches the
whole history of the pane as you type, and highlights every match; the current match
stands out in another color (two [theme colors](themes.md), **Search matches** and
**Current search match**).

[Triggers](triggers.md#highlighting) highlight patterns of your own in the output all the
time, without opening the search.

| Do this                                | With                                                |
|----------------------------------------|-----------------------------------------------------|
| Open the search bar, or give it the keyboard back | `Ctrl+Shift+F`, or **Search the pane's history** in the command palette |
| Go to the older / more recent match    | `Enter` / `Shift+Enter`, or the `↑` / `↓` buttons   |
| Close the bar                          | `Escape`, or the `×` button                         |
| Give the keyboard back to the shell, bar left open | Click in the pane content             |
| Give the keyboard back to the bar      | Click the bar, or `Ctrl+Shift+F`                    |

The field of the bar is edited like the other
[text fields](keybindings.md#text-fields): move the caret, select part of the text, copy,
cut and paste.

**Matching.** The search ignores the case by default. Three toggles next to the field
change it:

| Toggle | When on                                                         |
|--------|-----------------------------------------------------------------|
| `Aa`   | Upper and lower case differ                                     |
| `.*`   | The text is a regular expression (`Invalid regex` is shown while it does not parse) |
| `ab`   | Only whole words match                                          |

A match can span a line the terminal wrapped.

**Filters.** Two selectors keep part of the history; click one to go to its next value:

| Selector | Values                                                        |
|----------|---------------------------------------------------------------|
| Zone     | **All**, **Commands** (the command text, without the prompt), **Output** |
| Status   | **Any**, **Success**, **Failure** (blocks that are still running are left out of the last two) |

They are greyed out without [shell integration](#shell-integration): the search then
covers the whole history, which is not split into blocks.

**Counter.** The bar shows the current match and the number of matches, for example
`2/7`. Matches are counted from the bottom: `1` is the most recent. `Enter` goes up,
toward older matches, and wraps around at the oldest. Past 10,000 matches the counter
shows `10000+`.

**Moving to a match.** When the bar opens, the current match is the most recent one
above the bottom of the view. Moving to a match scrolls the history, or the output of
its block, to show it; a folded block unfolds when a match in its output becomes the
current one. Output added while the bar is open joins the matches without moving the
view. `Escape` leaves the view on the last match shown.

**The field.** `Left` / `Right`, `Home` / `End`, `Backspace`, `Delete` and
`Ctrl+Backspace` (erase a word; `Alt+Backspace` on macOS) edit the text; `Ctrl+Shift+V` pastes, line breaks
becoming spaces. While the bar has the keyboard, nothing you type goes to the shell, but
the other Graphene shortcuts still work. A narrow pane hides the selectors first, then
the toggles.

**Not searched:** the command line you are typing, and the screen of a full-screen
program (`vim`, `less`, `htop`...). While such a program runs, `Ctrl+Shift+F` does
nothing, and an open bar closes.

Shortcuts can be changed: see [Keyboard shortcuts](keybindings.md).

## Block history

Graphene can keep the finished commands and their output after their pane is closed. The
history is **off by default**: nothing is written to disk before you turn it on, with
**Record the history** in the **Block history** section of the
[settings window](configuration.md#settings-window), or `enabled` in
[`[history]`](configuration.md#history).

It records, for each command which ran and finished: the command line, its prompt and its
whole output with its colors, its exit status, when it started, how long it ran and its
directory. The output is what the block still holds when the command ends, at most the
[scrollback](configuration.md#scrollback) lines; images are left out.

**A command still running when its pane is closed** is recorded too, as **interrupted**: its
output so far, how long it had run and no exit status, with the same masking and exclusions.
This concerns the closings which can be [undone](tabs-and-panes.md#reopening-closed-tabs-and-panes); closing the window
or its last pane records nothing more, nor does a command which ends its shell (`exit`).

**A tab or pane reopened** gets its previous output back from the history: see
[reopening closed tabs and panes](tabs-and-panes.md#reopening-closed-tabs-and-panes). A command which was
still running is marked **interrupted** on its block.

**Recognized secrets are masked before anything is written.** Keys, tokens and passwords
that Graphene recognizes, in the command line, its prompt and the output, are recorded as
`[secret 1]`, `[secret 2]`..., the same number for the same value in one block. They are the
ones the [assistant masks](assistant.md#what-is-sent).

**Detection is not exhaustive**: a secret written in a way Graphene does not recognize is
recorded as it is.

Not recorded:

- empty and abandoned command lines;
- the commands of a remote host, in an [SSH session](#ssh-sessions), unless it is listed
  (the `ssh` command typed on your machine is recorded);
- the commands you exclude, see below;
- commands finished while no window was open, when the shell gives no start time (Bash older
  than 4.2);
- the commands of a [private pane or tab](#private-panes-and-tabs);
- commands of a shell without [shell integration](#shell-integration).

**Commands finished while no window was open** (a window left running in the
[multiplexing server](tabs-and-panes.md#closing-and-confirmation)) are recorded when the
window is taken back, with the same exclusions, if they started after the history was last
turned on and after the last **Erase all**, and within the age limit. Each command is
recorded once, however many times its window is taken back; an erased one does not come
back, and those of a private pane stay out. Only what Graphene still keeps of the output of
the pane can be recorded, and nothing when it lost what the window had saved about the
pane.

**Remote hosts are added one by one.** Under **Recorded SSH hosts**, or in `hosts`, write
each one as `user@host`, exactly as the [header line](#header-line) of its blocks shows it
(the user and host `ssh` resolves from its configuration, not an alias). Only blocks run in
an [SSH session](#ssh-sessions) with the integration have a host.

**Exclusions** keep some commands out:

- **Excluded commands** (`exclude_commands`): patterns matched against the whole command
  line, `*` standing for any text. `vault *` excludes `vault kv get api` but not
  `sudo vault status`; `*--password*` excludes every line holding `--password`.
- **Excluded folders** (`exclude_directories`): the commands run in these folders or their
  subfolders. Write a full path, or one starting with `~/`; `~` is your home folder on this
  computer, so write the full path for a folder of a remote host.

Without the integration (`command ssh host`, a host with another shell, **Disable** in the
dialog), everything an `ssh` session prints stays in one **local** block, that of the `ssh`
command, which is recorded. Exclude `ssh *` to keep it out.

Exclusions and hosts apply to the commands finished from then on: what is already recorded
stays.

The database is `history/history.db` in the state folder of Graphene
(`~/.local/state/graphene/`, or `$XDG_STATE_HOME/graphene/`), readable by you alone and
encrypted. Its key is kept in the keychain of your system (GNOME Keyring, KWallet,
KeePassXC, the macOS Keychain). Without a keychain, the history cannot be turned on:
nothing is ever written in clear.

The **Block history** section of the settings shows whether it records, or why not, and the size
it takes:

- **Paused**: the keychain is locked. The last 100 commands wait in memory and are written
  once it is unlocked (**Unlock**); closing the window loses them.
- **Unavailable**: no keychain, or the keychain no longer has the key of the recorded
  history. **Erase all** then deletes it and starts again.

The oldest blocks are removed once they are older than 90 days or the history takes more
than 500 MiB; both limits can be changed. **Erase all…** removes every recorded block, after
a confirmation. Turning the history off stops recording and keeps what is there.

### History window

**Search the block history** (`open_history`) in the
[command palette](tabs-and-panes.md#command-palette) opens the recorded blocks over the
window; its [shortcut](keybindings.md) is `Ctrl+Alt+F` (`Cmd+Alt+F` on macOS). The list shows the most recent blocks
first, each with its command, when and where it ran, how long it took, its exit code when
it failed and **interrupted** when its pane was closed while it ran. The preview beside it shows the selected block: its prompt, command and output, in
the colors of the theme. A line longer than the preview goes on on the next one. Drag the bottom right corner of the window to resize it, which widens the preview; a double click there gives its first size back.

- **Search** looks for a text in the commands and their output, whatever the case. Masked
  secrets are not found: they are not recorded.
- **Failed only** keeps the commands which exited with a non-zero code.
- **This folder only** keeps those run in the directory of the pane you opened the window
  from.
- **All hosts** restricts the list to local commands or to one remote host, once remote
  blocks are recorded.
- **Any time** restricts it to the past 24 hours, 7, 30 or 90 days.

`Up` and `Down` move the selection, `PageUp` and `PageDown` by ten blocks, `Enter` reinserts
the command and `Escape` closes the window. Older blocks are loaded as you reach the end of
the list.

The buttons under the list act on the selected block:

- **Reinsert** puts its command at the prompt of the active pane, without running it: what is
  already typed there stays. The shell must be waiting at its prompt, with
  [shell integration](#shell-integration). A command of several lines needs a shell with
  bracketed paste; without it, its line breaks would run it, so it is refused. Commands with
  hidden or control characters are refused too. The window says why.
- **Copy** puts the command, its output, or both, in the clipboard, as plain text.
- **Compare** marks the block (**Mark for comparison**), or
  [compares](#comparing-blocks) it with the marked one, of a pane or of the history
  (**Compare with marked block**); that closes the window. The footer tells when the
  selected block is the marked one. An interrupted command cannot be compared.
- **Export…** opens the [export window](#exporting-blocks) on the block, drawn in the colors
  of the theme and at the width of the active pane, to copy or save it as Markdown, HTML,
  ANSI text or PNG.
- **Erase** removes this block, the blocks of the period chosen in the filters (only those
  which also match the search and the other filters), or everything. Each asks for a
  confirmation, and cannot be undone. An erased block does not come back when its window is
  taken back.

**Masked secrets stay masked**: what is copied, reinserted or exported holds `[secret 1]` in
their place, since the value was never recorded. Replace it before running the command.

When nothing can be read or recorded, the window says why and offers the way out: **Turn on**
when the history is off (the recorded blocks stay readable), **Unlock** when the keychain is
locked, **Try again** when it is unavailable, and **Erase and start over** when the keychain
no longer has the key of the history.

### Private panes and tabs

A private pane records nothing in the history. **Private pane** (`toggle_pane_private`)
turns it on or off for the active pane, and **Private tab** (`toggle_tab_private`) for every
pane of the tab: it makes them all private, or none when they all are. Both are in the
[command palette](tabs-and-panes.md#command-palette), with the [shortcuts](keybindings.md) `Ctrl+Alt+P` for the pane and `Ctrl+Shift+Alt+P` for the tab (`Cmd` in place of `Ctrl` on macOS). A large faint padlock shows behind the text of a private pane, and a small one on its title bar and on the tab holding it.

A command is not recorded when its pane was private at any time while it ran, even if the
mode was turned off before it ended. A pane split from a private one is private too; a new
tab or window is not. The mode is kept when the window is detached and reattached, when the
last session is restored and when a closed tab or pane is reopened.

Private mode only concerns the block history: the screen, the scrollback, the blocks of the
pane and the history of your shell are not changed.
