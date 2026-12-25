[Français](../fr/remote-control.md) · [Español](../es/remote-control.md) · [Deutsch](../de/remote-control.md) · [Italiano](../it/remote-control.md)

# Remote control

The `graphene ctl` command talks to the running Graphene from a shell or a script. It
lists the windows, tabs and panes, with their directories and running commands.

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
| `detached`                | The window is closed, its programs kept in the background            |
| `not responding`          | The window did not answer within 2 seconds: its tabs are not listed  |
| `too old to be controlled` | The window runs a version without remote control: its tabs are not listed |

An id stays the same as long as its window, tab or pane lives, even when the window is
closed keeping its programs, then taken back. The programs of a pane find its id in the
`GRAPHENE_PANE_ID` variable.

## Choose what to list

| Option            | Keeps                                                                   |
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

## Use it in a script

`--json` prints a JSON object: `windows`, each with its `tabs`, each with its `panes`.

```bash
graphene ctl list --json
```

| Object | Fields                                                                             |
|--------|------------------------------------------------------------------------------------|
| Window | `id`, `kind` (`normal` or `quick`), `title`, `attached` (`false` when detached), `focused`, `focused_at_ms` (last focus, in milliseconds since 1970, or `null`), `controllable`, `responding`, `tabs` |
| Tab    | `id`, `title`, `active`, `panes`                                                   |
| Pane   | `id`, `title`, `cwd` and `command` (`null` when unknown), `active`                 |

Errors go to the standard error, and the exit code tells them apart:

| Code | Meaning                                                                              |
|------|--------------------------------------------------------------------------------------|
| 0    | Done                                                                                 |
| 1    | Refused: nothing matches, or the running Graphene cannot answer                      |
| 2    | Wrong arguments                                                                      |
| 3    | Graphene is not running: `graphene ctl list` never starts it                         |
| 4    | Remote control is turned off                                                         |

## Turn it off

Only your own user can use `graphene ctl` on your windows. To refuse it to your programs
too, turn off **Allow remote control** in the **Window** section of the
[settings tab](configuration.md#settings-tab), or write in `config.toml`:

```toml
[window]
remote_control = false
```

The change applies to the next command, without restarting Graphene.

## Limits

- A window that runs its programs itself, as the banner at its top says (see
  [Closing](tabs-and-panes.md#closing-and-confirmation)), is not listed.
- After an update of Graphene, the first `graphene ctl` moves the background process to
  the new version, as opening a window does: the windows of the previous version close and
  open again, with their programs still running.
