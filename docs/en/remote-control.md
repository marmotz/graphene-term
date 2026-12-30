[Français](../fr/remote-control.md) · [Español](../es/remote-control.md) · [Deutsch](../de/remote-control.md) · [Italiano](../it/remote-control.md)

# Remote control

The `graphene ctl` command talks to the running Graphene from a shell or a script. It
lists the windows, tabs and panes, opens, closes and focuses them, types in them, reads
their text and tells what happens in them.

`graphene ctl --help` lists the actions, and `graphene ctl <action> --help` the options of
one of them.

## List the windows, tabs and panes

```bash
graphene ctl list
```

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  build  [focused]
├─ tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  build  [active]
│  ├─ pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  build  cwd:/home/ada/app  cmd:cargo build  [active]
│  └─ pane 0197a3c4-08d7-7e42-b6c1-5a4b3c2d1e0f  ~/app  cwd:/home/ada/app
└─ tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60  ~
   └─ pane 0197a3c5-91a9-7d14-8e9f-7c6b5a493827  ~  cwd:/home/ada  [active]
```

Each line gives an id, a title and, for a pane, its directory (`cwd:`) and the command
running in it (`cmd:`). Without the
[shell integration](command-blocks.md#shell-integration), the command is only the name of
the program. The marks in brackets tell what is special:

| Mark                      | Meaning                                                              |
|---------------------------|----------------------------------------------------------------------|
| `focused`                 | The window has the keyboard focus                                    |
| `active`                  | The tab shown by the window, the pane with the focus in its tab      |
| `quick terminal`          | The window is the [quick terminal](quick-terminal.md)                |
| `hidden`                  | The quick terminal is running, but not on the screen                 |
| `detached`                | The window is closed, its programs kept in the background            |
| `not responding`          | The window did not answer within 2 seconds: its tabs are not listed  |
| `too old to be controlled` | The window runs a version without remote control: its tabs are not listed |

An id stays the same as long as its window, tab or pane lives, even when the window is
closed keeping its programs, then taken back. The programs of a pane find its id in the
`GRAPHENE_PANE_ID` variable.

## Choose a target

| Option            | Target                                                                  |
|-------------------|-------------------------------------------------------------------------|
| `--window <id>`   | The window with this id                                                 |
| `--tab <id>`      | The tab with this id                                                    |
| `--pane <id>`     | The pane with this id                                                   |
| `--match <filter>` | The panes that match; repeat it to add conditions, which must all be met |

| Filter         | Matches                                                                    |
|----------------|----------------------------------------------------------------------------|
| `title:<text>` | A title of the pane or of its tab that contains the text                   |
| `cwd:<text>`   | A directory that contains the text; a leading `~` is your home folder      |
| `cmd:<text>`   | A running command that contains the text                                   |
| `kind:<kind>`  | `quick` for the quick terminal, `normal` for the other windows             |

```bash
graphene ctl list --match cwd:~/app
graphene ctl list --match title:build --match cmd:cargo
graphene ctl list --match kind:quick
graphene ctl list --pane "$GRAPHENE_PANE_ID"
```

The text is searched as is, upper and lower case apart. When nothing matches, the command
prints an error and exits with the code 1.

`list` shows everything that matches, and everything without a target. The actions below
take a single target, except `new-window` and `watch`, which take none:

- Without a target, they apply to the pane the command runs in, or, outside Graphene, to
  the active pane of the window that had the focus last. A hidden
  [quick terminal](quick-terminal.md) comes after the windows on the screen.
- A window stands for its active tab, and a tab for its active pane.
- When `--match` finds several targets, nothing is done: the error lists them with their
  ids.

## Open windows, tabs and panes

```bash
graphene ctl new-window --cwd ~/app
graphene ctl new-tab --title logs --cwd /var/log -- tail -f syslog
graphene ctl split --direction down --ratio 0.3
graphene ctl new-tab --profile prod
graphene ctl open-layout dev
```

`new-window` opens a window, `new-tab` a tab in the target window, and `split` cuts the
target pane in two. The new pane takes the [default profile](profiles-and-layouts.md#default-profile),
or the one of `--profile`. It runs the program written after `--`, else the one of its
profile or your shell, and takes the focus. `open-layout` opens the tabs of a
[layout](profiles-and-layouts.md#layout-files) after those of the target window.

`new-window` starts Graphene when it is not running. So do `new-tab` and `open-layout`
without a target, which open a window when none is on the screen, even with a hidden quick
terminal. The window opens next to the detached ones, without taking them back, and stays
out of the [saved session](configuration.md#window).

| Option               | Action             | Effect                                                                            |
|----------------------|--------------------|-----------------------------------------------------------------------------------|
| `--cwd <folder>`     | `new-window`, `new-tab`, `split` | Starts in this folder, instead of the one of the profile, else of the active pane, or, for `new-window`, of the command |
| `--title <text>`     | `new-window`, `new-tab` | Names the tab                                                                |
| `--profile <name>`   | `new-window`, `new-tab`, `split` | Uses this [profile](profiles-and-layouts.md); `--cwd` and the program after `--` win over its own |
| `--layout <name>`    | `new-window`       | Opens the tabs of this layout. Only `--cwd` goes with it, for the panes whose layout gives no folder |
| `--direction <side>` | `split`            | Puts the new pane on the right (`right`, by default) or below (`down`)            |
| `--ratio <number>`   | `split`            | Gives the new pane this part of the split one, between 0 and 1 (`0.5` by default) |

They print the ids of the window, the tab and the new pane:

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04
tab 0197a3c8-22b1-7c40-a5d6-4e3f2a1b0c9d
pane 0197a3c8-22b0-7f12-91c3-8d7e6f5a4b3c
```

A layout prints the ids of all the tabs it opened, each followed by its panes.

A profile or a layout that does not exist, or a layout file that gives nothing to open, is
an error: nothing opens. With a smaller mistake in the file, the rest opens and the banner
of the window tells what is wrong.

## Focus and close

```bash
graphene ctl focus --match title:logs
graphene ctl close --tab 0197a3c8-22b1-7c40-a5d6-4e3f2a1b0c9d
```

Both apply to the window of `--window` (or of `--match kind:`), to the tab of `--tab`,
else to a pane.

- `focus` shows the target and brings its window to the front. Under Wayland, the desktop
  may leave the window behind the others: the command says so.
- `close` never asks, even while a program runs. A window follows
  [`on_close`](tabs-and-panes.md#closing-and-confirmation): its programs go on in the
  background with `keep`, and stop with `stop` as with `ask`.

## Type in a pane

```bash
graphene ctl send-text --match cwd:~/app $'cargo test\n'
graphene ctl send-text --stdin --pane "$pane" < commands.txt
graphene ctl send-key --match title:build ctrl+c up enter
```

`send-text` types the text as is, or the one of its standard input with `--stdin` (1 MiB
at most). A line break presses `Enter`: without one, the shell waits with the text at its
prompt. `send-key` presses keys one after the other, written as in the
[keyboard shortcuts](keybindings.md). Write `--` before a text that starts with a dash.

Only the target pane receives them, even when the input goes to several panes.

## Read a pane

```bash
graphene ctl get-text --match title:build
graphene ctl get-text --pane "$pane" --history > history.txt
graphene ctl get-text --pane "$pane" --block 1 --ansi
```

`get-text` prints the text of the target pane:

| Option             | Text                                                                            |
|--------------------|---------------------------------------------------------------------------------|
| `--screen`         | The last lines, as many as the screen has, from the last clear on (by default)   |
| `--history`        | Everything the pane keeps, [folded blocks](command-blocks.md) included           |
| `--block <number>` | A finished command block: `1` is the last one, `2` the one before                |
| `--ansi`           | Keeps the colors and attributes, as ANSI sequences; goes with the other options  |

- Lines cut by the width of the pane are joined again, and the blanks at their end are left
  out, as when you copy them.
- The rows do not depend on what you scrolled or folded in the window. A full-screen
  program, such as an editor, gives its own screen.
- A block is its command, its output, then how it ended. The running command is not counted:
  its output is in the screen and the history. The output is the one you would copy, without
  the indentation common to all its lines; `--ansi` keeps it.

```text
cargo test
error: could not compile `app`
[exit code 101]
```

Blocks need the [shell integration](command-blocks.md#shell-integration).

## Act on a detached window

A window closed with its programs kept in the background answers too, without opening:

```bash
graphene ctl get-text --match title:build
graphene ctl show --match title:build
```

- `send-text`, `send-key` and `get-text` work as in an open window.
- `close` stops the programs of the pane, tab or window, whatever `on_close` says.
- `show` opens the window again, with its programs still running. A window already open is
  left as it is.
- `new-tab`, `open-layout`, `split` and `focus` are refused: `show` the window first.

`get-text` and `send-key` go through all the output kept for the pane: after a very long
output, they may take a few seconds. They are given up with an error after 10 seconds.

## Show and hide the quick terminal

```bash
graphene ctl show --match kind:quick
graphene ctl hide --match kind:quick
```

The [quick terminal](quick-terminal.md) answers as any other window, with `kind:quick` to
designate it. Two actions show it and hide it:

- `show` slides it in and gives it the focus. When it is not running, `show` starts it,
  and Graphene with it. It needs to be
  [enabled](quick-terminal.md#enable-the-quick-terminal).
- `hide` slides it out; its programs go on. It fails when the quick terminal is not
  running, and on any other window.

Unlike `graphene --quick-toggle`, they may be repeated: `show` never hides a quick terminal
that shows, and `hide` never shows it. While it is hidden, the other actions work in it
without showing it, except `focus`.

## Watch what happens

```bash
graphene ctl watch
graphene ctl watch --event command-finished --event pane-exited
```

`watch` prints a line for each event as it comes, until you press `Ctrl+C`. `--event` only
keeps the events of one type; repeat it for several.

```text
tab-opened  window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60
command-finished  window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  [exit code 101]  4.2s  cargo test
```

| Event                        | When                                                                                           | `--json` fields, besides `type` and `window` |
|------------------------------|------------------------------------------------------------------------------------------------|----------------------------------------------|
| `window-opened`              | A window opened, or a detached one opened again                                                | None |
| `window-detached`            | A window closed, its programs kept in the background                                           | None |
| `window-closed`              | A window closed, or the last program of a detached one ended                                   | None |
| `tab-opened`, `tab-closed`   | A tab opened or closed                                                                         | `tab` |
| `pane-opened`, `pane-closed` | A pane opened or closed                                                                        | `tab`, `pane` |
| `pane-exited`                | The program of a pane ended by itself                                                          | `pane`, `exit_code` (`null` when a signal ended it) |
| `command-finished`           | A command ended in a pane (needs the [shell integration](command-blocks.md#shell-integration)) | `tab`, `pane`, `command`, `exit_code` (`null` when unknown), `duration_ms` |
| `focus-changed`              | Another pane got the keyboard focus                                                            | `tab`, `pane` |

- A window that opens or closes with its tabs and panes only gives the event of the window.
- `pane-exited` comes before the `pane-closed` of its pane, or the `window-closed` of its
  window. A pane that you close gives no `pane-exited`.
- Showing the quick terminal gives `focus-changed` once it has the focus; hiding it gives no
  event of its own.
- A pane moved to another tab neither opens nor closes; only its tab may.
- In a detached window, the commands are not followed: only the programs that end and what
  closes are told.

With `--json`, each line is a JSON object:

```bash
graphene ctl watch --event command-finished --json | jq -r '"\(.exit_code) \(.command)"'
```

`watch` does not start Graphene, and ends with the exit code 3 when Graphene stops or its
background process is updated or restarted: run it again to go on. If what reads its
output is too slow, it ends with an error rather than skip events. While it runs, the
background process keeps running, even without any window.

## Use it in a script

`--json` prints a JSON object. The one of `list` holds `windows`, each with its `tabs`,
each with its `panes`.

```bash
graphene ctl list --json
```

| Object | Fields                                                                             |
|--------|------------------------------------------------------------------------------------|
| Window | `id`, `kind` (`normal` or `quick`), `title`, `attached` (`false` when detached), `hidden` (`true` for a hidden quick terminal), `focused`, `focused_at_ms` (last focus, in milliseconds since 1970, or `null`), `controllable`, `responding`, `tabs` |
| Tab    | `id`, `title`, `active`, `panes`                                                   |
| Pane   | `id`, `title`, `cwd` and `command` (`null` when unknown), `active`                 |

`new-window`, `new-tab`, `open-layout` and `split` print the ids `window`, `tab` and `pane`; a
layout gives those it shows, and `tabs`, every tab it opened, with its id `tab` and the ids
of its `panes`. `focus` prints `raised`, `false` when the window may have stayed behind the
others; `get-text` prints `text`, or, for a block, `command` (`null` when empty), `output`,
`status` (`success`, `failure`, `unknown`, `cancelled` or `empty`) and `exit_code` (`null`
when unknown); the other actions print an empty object.

```bash
pane=$(graphene ctl split --json | jq -r .pane)
graphene ctl send-text --pane "$pane" $'make\n'
graphene ctl get-text --pane "$pane" --block 1 --json | jq .exit_code
```

`send-text` does not wait for the command to end: until then, block 1 is the one before.

Errors go to the standard error, and the exit code tells them apart:

| Code | Meaning                                                                              |
|------|--------------------------------------------------------------------------------------|
| 0    | Done                                                                                 |
| 1    | Refused: nothing or several targets match, or the action cannot be done              |
| 2    | Wrong arguments                                                                      |
| 3    | Graphene is not running, and only `new-window`, `new-tab`, `open-layout` and `show --match kind:quick` start it; or it stopped during `watch` |
| 4    | Remote control is turned off                                                         |

## Turn it off

Only your own user can use `graphene ctl` on your windows. To refuse it to your programs
too, turn off **Allow remote control** in the **Window** section of the
[settings window](configuration.md#settings-window), or write in `config.toml`:

```toml
[window]
remote_control = false
```

The change applies to the next command, without restarting Graphene. A running `watch` ends
at the next event.

## Limits

- A history of more than about 80 MB, colors included, is refused: read the screen or a block.
- A window that does not answer within 2 seconds is given up with an error, but may still
  do the action later. Sending the text of a pane (`get-text`) has 10 seconds, as has a
  new window, or one opened again, to open.
- A window that runs its programs itself, as the banner at its top says (see
  [Closing](tabs-and-panes.md#closing-and-confirmation)), is not listed.
- After an update of Graphene, the first `graphene ctl` moves the background process to
  the new version, as opening a window does: the windows of the previous version close and
  open again, with their programs still running.
- `send-text` and `send-key` are refused in the control pane of a
  [tmux session](tmux.md), which would run what is typed as its commands: use
  `tmux send-keys`.
