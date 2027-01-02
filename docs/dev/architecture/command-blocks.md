# Command blocks

Part of the [architecture](../architecture.md).

- Each block is a terminal of its own. The session's `Term` is the live grid: it holds
  the current block (`timeline::Current`). On a `start` signal the live grid is
  detached (`timeline::detach`) into the current block's frozen header (prompt and
  typed command); on `end` it is detached into its output and the block joins the
  finished ones (`timeline::Block`, oldest first), with its command line and status.
  Each detach hands the session a fresh grid, so a command can never redraw an older
  block. A frozen grid lives in a `Term<VoidListener>` sized to its content rows, so
  selection, `bounds_to_string` and reflow work on it unchanged.
- The triggers that act once (`notify`, `bookmark`) are searched by `Timeline::scan_triggers` at the
  end of each `OutputReader::parse` (screen of the live grid down to the cursor, while a
  command runs, never on the alternate screen) and over the whole output on the `end`
  signal, before it is detached. `Current::fired` holds the triggers already used up by
  the command; a match queues `PaneNotice::Trigger` and/or bookmarks the current block
  (`bookmarks::name_bookmark`, unless already named). During a replay, matches only fill
  `fired`: the bookmarks come back from the layout.
- A block keeps when its command started (`Current::started_at`, `Block::started_at`).
  The shell sends `time;<Unix seconds>` just before `start` (zsh and Bash 5 from
  `EPOCHSECONDS`, Bash 4.2 to 4.4 from `printf '%(%s)T'`, fish from `date +%s`, nothing
  before Bash 4.2), so a replay gives it back; a remote host uses its own clock. It is a
  signal of its own, not a field of `start`, which older parsers would lose. Without it,
  Graphene takes its own clock, except for a replayed `start`. The header bar converts it
  to local time when the frame is built (`clock::local_datetime`) and leaves the date out
  for today: the day is part of `FrameKey`, and the midnight tick redraws.
- While a command runs, the header bar counts its duration (`Timeline::stopwatch`): from
  the `start` signal, else from `started_at` for a command started during a replay. It is
  read at each capture of the pane (`Pane::stopwatch`, `FrameKey::elapsed` in whole
  seconds), and the event loop wakes at its next second (`Session::stopwatch_tick`), only
  while such a bar is on screen with the duration on.
- A finished block keeps how long its command ran (`Block::duration`). The shell sends
  `duration;<ms>` just before `end` (zsh and Bash 5 from `EPOCHREALTIME`, fish from
  `CMD_DURATION`); an invalid value is ignored. Without it, the time between `start` and
  `end` counts, except for a command whose `start` was replayed
  (`Timeline::set_replaying`, set by `mux::client` while it parses the journal): a replay
  runs in an instant, so the duration is then unknown. The `ssh` command ended by `enter`
  and the blocks that ran nothing have none. `CommandFinished` uses the same value.
- Signals received on the alternate screen wait until it is left. A screen clear on
  the main screen pins the current block at the top of the view (`pin_top`). Without
  signals (no hook, `ssh`) or standard marks, nothing is detached: the session is one block, drawn as one
  neutral card. Frozen blocks are reflowed for new columns only when the view shows
  them (`Timeline::reflow`, from `view::prepare`).
- A block can carry a bookmark (`Block::bookmark`, `Current::bookmark`, passed on by
  `Timeline::finish`): a finished block with a command line, or the running command.
  `Timeline::evict` drops whole blocks under two independent caps, both equal to the
  scrollback: the oldest unmarked blocks while the unmarked rows (current header
  included) exceed it, then the oldest marked ones while the marked rows exceed it,
  the newest always kept. Marking or unmarking evicts nothing. `Block::closed` is the
  offset where a block ends; `take_trim` gives the greatest one among the evicted
  blocks, after which the output is continuous. Blocks can thus go from the middle of
  the timeline, even below the view: `view::follow` then takes the block at the top of
  the view as its reference, instead of the block that was current.
- Shells without the integration (`timeline/marks.rs`): the scanner reports the standard
  `133;C` and `133;D[;status]` marks, whatever the token, as `Chunk::Mark`, apart from the
  signals since they have no `Origin`; `133;A` and `133;B` are not read. While no signal
  was received in the pane, they open and close blocks like `start` and `end`, with an
  empty command (so never recorded in the history) and no prompt (no input editor, no
  rerun). After the first signal, they only cut in a nesting, as fish and some prompt
  themes send their own marks in an integrated shell. Marks on the alternate screen are
  dropped, not held. `scrollback.standard_marks` (`Timeline::set_standard_marks`, given to
  each pane, and to the replay of a detached pane by the server) stops new blocks; the one
  open still ends at its mark.
- Nesting (`Marks::nested`), a shell run by a command of an integrated shell (`sudo -i`,
  `docker exec`): a `133;C` received while that command runs and output is on the grid
  opens it (the marks of the integrated shell itself come before any output). The live
  grid is cut in two: what is above the last logical line ends the block of the outer
  command as a success, recorded in the history as for `ssh`, and that line heads the
  first inner block. Until the end of the nesting, the marks cut as without the
  integration, and the inner blocks take the directory and `remote_output` of the outer
  one. The signals of the outer shell are about the outer command: its `end` closes the
  inner block left (running with that status, a prompt as empty) and queues the only
  `CommandFinished` of the outer command, with its whole duration (`duration` is kept
  for it, `cwd` sets the `end_directory` of its block). `prompt`, `cancel`, `time` and
  `start` close a nesting whose `end` was missed; `enter`, the `leave` of its host, a
  replay with a gap and `close_unfinished` drop it. Turning the setting off makes what
  follows one running block up to the `end`.
- Directory of OSC 7: the scanner reports `7;file://<host>/<path>`, decoded, absolute and
  without control characters, as `Mark::Directory`. It is taken where the marks cut,
  outside a connected host, when `links::is_local_host` accepts its host. It sets
  `directory` or `end_directory` of the current block like `cwd`, and `MarkedDir`
  (`Timeline::marked_dir`), which also wins over the directory inherited from the outer
  command of a nesting. `MarkedDir` is shared with the `Terminal`, which reads it without
  locking the timeline (path lookups hold that lock) and prefers it to `/proc` in
  `title_dir` and `current_dir` when the directory can be entered, except for a tmux
  pane. It is cleared with the nesting, when the setting is turned off and at the first
  signal of the integration (fish sends OSC 7 before its first prompt). The control
  command of the server keeps `/proc`.
- Remote sessions (`timeline/ssh.rs`): five more signals carry a session over `ssh`.
  `enter;<id>;<user@host>;<home>` ends the running block as a success,
  without a `CommandFinished` notice, pushes a level (`Timeline::levels`, read by
  `Timeline::remote`) and opens a block at the prompt. `leave;<id>;<status>` ends the
  current block (with the status of `ssh` when a command runs, as empty at the prompt)
  and pops the level of `id`, with the levels nested inside it; an `id` with no level is
  ignored. `cwd;<path>` (at most 4096 bytes) sets the directory of the innermost level
  and of the current block: `Block::directory` at the prompt, `Block::end_directory`
  while the command runs. Each block records
  the host of the level it was opened in (`Block::host`).
  `ssh-mode;<id>;<user@host>;<connection token>;<alias>` and
  `unsupported;<user@host>;<reason>` (reason cut at 64 characters, without control or
  invisible characters) are queued as `SshEvent`s for the UI thread, which
  answers the former (see below) and shows an error toast for the latter. A mode request carries
  `from`, the host of the connection which signed it (none from the local shell), that the
  dialog names under its title; announced hosts lose their control and invisible
  characters, and the dialog cuts the middle of a long one. `alias` is the destination as
  typed, without `ssh://`, user, final `/` nor the port of a URL: `Link::alias` keeps it
  (absent from older layouts and wrappers), `Level::alias` and `RuleContext::host_alias`
  carry it to the rules of profiles, whose `host` tests match it or the `HostName`. The
  displayed host and the keys of `[ssh.hosts]` stay those of `user@host`. A journal replay
  rebuilds the levels and drops the events. Text fields are base64, numbers decimal.
  An `ssh-mode` also marks the current block (`Block::remote_output`), where no path is
  detected: `ssh` started through an alias is not recognized from the command line, and a
  host may never send `enter`. A replayed announce marks its block again; a refused one
  does not, except for want of room in the registry.
  `path_lookup::blocks_link` applies the same notion of remote output to `file:` links:
  `Pane::link_at` drops them there, and `open_link` checks it again for the hint mode.
- Connections to reconnect: `Link::command` keeps the command line running `ssh` (left out
  past 4096 bytes, never cut; absent from older layouts), and the announce marks the
  current block with the connection. When `ssh` exits with 255, `Block::reconnect` gets
  the command and `from`, the host it was typed on (none for the local shell): on the
  block `leave` closes during a remote command; at the remote prompt, on the block
  `leave` ends as `Failure(255)` instead of empty, which keeps the message of `ssh`; and,
  when no `enter` came (failed connection, mode `off`, dialog cancelled), on the marked
  block at its `end`. A connection handed to `ssh` before `ssh-mode` offers nothing. A
  remote shell which exits with the 255 of its last command is taken for a dropped
  connection. A replay rebuilds the offers from the signals and the saved links.
  An `ssh-mode` which is not refused, replayed ones included, clears the earlier offers.
  `Timeline::offered_reconnect` is the last block still holding one: the only one with the
  button (`frame::offer_reconnect`, in the chevron's column under the assistant button),
  and the one `rerun::reconnect` reads for the button's tooltip, the palette and the
  `ssh_reconnect` action. The command runs through `Pane::execute_command`, only when the
  host of the prompt is `from`.
- Signal origins: a host never gets the session token. The wrapper draws a token of 32
  hex characters for each connection, announces it in `ssh-mode`, signed with the token
  of its own shell, and gives only that one to the host; `leave` keeps the token of the
  shell. `Scanner` reports each signal with its `Origin`: `Local` for the session token,
  `Connection(token)` for any other token of that form (none without a session token),
  and drops an `ssh-mode` announcing the session token. The registry is
  `Timeline::links`, not the scanner, which tmux panes recreate: id, token, parent,
  host and whether it ended. `Timeline::permits` applies this table before any signal; a
  token unknown or ended does nothing.

  | Signal | Session token | Token of the connection `c` |
  |---|---|---|
  | `time`, `start`, `duration`, `end`, `cancel`, `prompt`, `stashed`, `entered`, `cwd` | always | current level is `c` or opened from it |
  | `ssh-mode` | always | same, recorded as a child of `c` |
  | `enter <id>` | always (shells opened before connection tokens) | `id` is `c`, not entered yet |
  | `leave <id>` | always | `id` was opened from `c` |
  | `unsupported` | always | always, with the host of `c` |
  | `env` | outside levels | never |
  | `shell-mode` | always | current level is `c` or opened from it, recorded as a child of `c` |

  `ssh-mode` is ignored when its id or token is already recorded, `leave` ends the
  connection and those opened from it, and a level takes the host of its connection,
  not the one `enter` carries. A pane records at most 64 connections (`MAX_LINKS`), of
  hosts cut at 512 characters: a new one then replaces the oldest ended one from which no
  other was opened, and is ignored when there is none.
- Connections across a reattach: the window layout keeps them (`PaneLayout::links`, with
  their tokens, `Timeline::saved_links`), since the journal replayed may start after
  their `ssh-mode` and `enter`. `PaneOutput::begin_replay` gives them back
  (`Timeline::restore_links`), all open. During that replay only, a signal of a
  connection which entered but has no level first rebuilds it and the levels around it
  (`Timeline::rebuild_for`, with the saved host and home; the directory comes with the
  next `cwd`), as does the local `leave` of one. At its end (`set_replaying`), the ended
  ones are closed again with their levels, and the levels of the last open one are
  rebuilt even if the replay holds no signal of it. `Link` hides its token from `Debug`.
- A remote block's card names its `user@host` (`Card::host`, `scene::host_labels`):
  small dim text at the right of its first row, cut at a quarter of the card and left out
  when the command reaches it. While a level is open and no program set a title, the pane
  is titled `user@host:<directory>` (`TitleSource::remote_title`); new panes still start
  in the local directory (`current_dir`).
- `ssh-mode` is answered in `app/ssh.rs` by writing on the PTY of the pane the mode of
  `[ssh]` for the host (`SshConfig::mode_for`). With `ask`, the request also joins a
  per-window line and `Overlay::SshMode` shows the first one once no other overlay is
  open: "Disable", "Leave no trace", "Keep cached" (`Enter`). The choice is written in
  `[ssh.hosts]` and sent; `Escape` sends `off` and writes nothing. A request leaves the
  line only when answered, so a dialog another overlay replaced comes back; the
  requests of closed panes are dropped, and those a choice settles are answered at once.
- Sub-shells (`shell-integration/sub/`): each hook script defines `bash`, `zsh` and `fish`
  functions (zsh and fish at the first prompt, once the user's files have run), unless the
  user has one or the shell is not installed. They call `_graphene_wrap`, which runs
  `sh sub/graphene-shell check <shell> args` and, when it refuses, `command <shell> args`,
  untouched. It accepts a terminal on stdin and stdout, only the flags of an interactive
  shell, and no `subshells-off` file in the folder of the scripts: `set_subshells` writes
  it while `scrollback.subshell_integration` is off, at startup and on reload, and each
  command reads it. `graphene-shell run` then draws a token, sends
  `shell-mode;<id>;local;<shell>;<token>` with the token of the calling shell, starts the
  shell with the scripts (`sub/inject.sh`, as `shell_integration::injection` does), sends
  `enter` with the new token, and `leave` with its status once it exits. It is run by
  `bash` for a `bash`, as `sh` may drop exported functions from the environment.
- The hook scripts define `sudo` the same way, with `sub/graphene-sudo`. It takes `-i`,
  `-s`, a shell by name and `su` (with `-u`, `-g` and the options which change nothing to
  the shell) and leaves anything else to `sudo` untouched. It reads the home and shell of
  the target user from `getent passwd` (`dscl` on macOS), announces a `local` level and
  runs `sudo <options> <that shell> -c <loader>` (`sudo <options> su [-] <user> -- -c
  <loader>` for `su`), so that sudoers is asked for the same command as typed. `-i` is
  not passed on, as `sudo` would escape the arguments: the loader sets `HOME`, `SHELL`
  and the directory itself. `graphene_stage` copies the scripts to a folder of `/tmp`
  that the target user can only read, removed when `sudo` returns, and `graphene_loader`
  sources `ssh/bootstrap.sh` from there with `graphene_source`, which copies them in place
  of unpacking a package.
- The hook scripts define `su` with `sub/graphene-su`, for `su`, `su -` (`-l`) and a user
  name, with the `su` of util-linux only (`su --version`, which `graphene-sudo` checks too
  for `sudo su`), on Linux therefore. It reads
  the shell of the target user like `graphene-sudo`, stages the scripts the same way and
  runs `su [-] <user> -- -c <loader>`: the user is always named, so that the arguments
  after `--` reach the shell, and the `-c` of `su` itself is not used, as it starts a new
  session without job control.
- The hook scripts define `docker` and `podman` with `sub/graphene-docker`, for
  `[container] exec`, `[container] run` and `compose exec` with a terminal, stdin and a
  shell by name. It knows the options of each form; anything else reaches the engine
  untouched. For `run`, `image inspect` must tell that the image is there and has no
  `ENTRYPOINT`. The command of the container stays the shell typed, so that a container
  without it fails as before: `<shell> -c <dispatcher> graphene <script>` (no `graphene`
  for fish, whose `$argv[1]` is the script), and the dispatcher runs `sh -c <script>`, or
  the plain shell without `sh`. The script is one argument of at most 128 KiB, which is
  why `install` writes the scripts without their comment lines.
- `sub/common.sh` holds what the wrappers share. One which starts a shell in a container
  announces it (`graphene_announce local|container <name>`), runs
  `sh -c "$(graphene_script <shell> <login>)"` there, and calls `graphene_leave`: the script
  carries `ssh/bootstrap.sh` and the package like the remote command of `ssh`, writes the
  scripts to a temporary folder removed with the shell, and falls back on the plain shell
  without a notice. The positional parameters of that `sh` are given to the shell.
- Levels of sub-shells: `LevelKind::Local` runs on the machine of the shell which started
  it. `Timeline::remote` and the host of its blocks skip it (`block_host`), its `cwd` also
  moves the enclosing level and, on this machine, `MarkedDir`, since `/proc` only tells
  the directory of the shell Graphene started. `LevelKind::Container` is a remote level.
  The marks a sub-shell sends (fish 4) cut nothing: the pane is integrated and no nesting
  opens while its own commands have printed nothing.
- Each hook script defines an `ssh` function, unless the user has one, which runs
  `shell-integration/ssh/graphene-ssh` (POSIX sh) with the token of the shell and the folder
  of the scripts (`GRAPHENE_INTEGRATION_DIR`, kept like the token); `command ssh`
  bypasses it. The hooks also send `cwd` before each `prompt` and
  before each `start`, so that a block keeps the directory its command ran in, and again
  before `end` when the command left the directory of the prompt (remembered in the
  prompt hook: under bash, `PS0` runs in a subshell). Before `start` they also send
  `env;<NAME>=<raw value>` for `PATH`, `VISUAL` and `EDITOR`, empty when unset and not
  sent with a control character. `Timeline::shell_env` keeps the last values of the local
  shell (those received inside a remote level are ignored). Both signals are part of the
  pane's output, so a journal replay restores them.
- `graphene-ssh` hands anything but an interactive shell to `ssh` untouched: no terminal,
  options such as `-N`, `-T` or `-W`, a remote command, or a `remotecommand` /
  `requesttty no` in `ssh -G`. Otherwise it resolves `user@hostname` with `ssh -G`, sends
  `ssh-mode` and reads `ESC ] 6973 ; <id> ; <mode> ST` on the terminal, with `mode` among
  `cache`, `ephemeral`, `off` and `ask` (a dialog is open, the real answer follows). It
  waits 3 seconds for the first answer, without limit after `ask`; no answer or `off`
  runs plain `ssh`, as does a connection token which cannot be drawn.
  It then runs `ssh -t` with the remote command and sends `leave` with the status of
  `ssh`.
- The remote command is one line, `exec sh -c '...'`, without `'`, `\` nor `!` so that
  sh, bash, zsh, fish and tcsh login shells read it alike. It carries the parameters,
  `ssh/bootstrap.sh` in base64 and the package: one `<path> <base64>` entry per embedded
  script, plus `version`, the FNV-1a fingerprint of the scripts written by `install`.
  The list is in `sub/common.sh`. It also says when the sub-shell setting is off, so that
  the host writes its own `subshells-off`.
  Without `base64` on the host it signals `unsupported` and starts the plain shell.
- `bootstrap.sh` signals `unsupported` and starts the plain login shell when that shell
  is not zsh, bash or fish, or when the files cannot be written. It writes the package
  under `${XDG_CACHE_HOME:-~/.cache}/graphene/shell-integration/<fingerprint>` (`cache`:
  written once, atomically; folders unused for 30 days are removed) or in a temporary
  folder removed when the shell exits or the connection drops (`ephemeral`), injects the
  integration like a local login shell, sends `enter` and starts the shell. A `ssh` run
  there goes through the same chain.
- The integration scripts (`shell-integration/`, embedded in the binary) are written at
  startup to the `shell-integration/` folder of `config::runtime_dir` (see
  [Multiplexing server](multiplexing.md#multiplexing-server)) and injected through each shell's
  startup mechanism, without touching the user's dotfiles: `ZDOTDIR` for zsh (its
  `.zshenv` restores `ZDOTDIR` and sources the user's), `--posix` + `ENV` for bash
  (`--rcfile` on macOS; the script turns POSIX mode off and sources the usual startup
  files), `XDG_DATA_DIRS` for fish (a `vendor_conf.d` script; fish's own OSC 133 marks
  are ignored). On macOS the shell starts as a login shell
  (`shell_integration::prepare`).
- The session token (32 random hex characters, made by `Terminal::spawn`) is the one
  the scanner expects in the signals. `shell_integration::prepare` passes it to the
  shell in `GRAPHENE_BLOCK_TOKEN`; each script moves it into a non-exported shell
  variable and unsets the environment variable, so commands run from the shell never
  see it. The hooks (zsh `preexec` / `precmd`, bash `PS0` / first `PROMPT_COMMAND`
  entry, fish `fish_preexec` / `fish_postexec`) send `start` with the base64 command
  line and `end` with the status, then `prompt` before each prompt (fish
  `fish_prompt`), for the rich input editor; they never read, wrap or rebuild the
  prompt.
- `view::rows(timeline, live, lines)` lists the view rows: the source each one takes
  its cells from (`RowSource::{Bar, Header, Output, Live, Summary, Structured}`), the line in that
  source, its block, its offset from the view top in half-lines (`top`) and whether a
  gap is above it (`gap_before`). A block never shows more than `view::cap` rows: its
  header, then the last output rows that fit, shifted by its own scroll. The scroll
  positions are Graphene's: `Timeline::scroll` (half-lines from the bottom) and one per
  block; the live grid stays at `display_offset` 0. `view::follow` keeps the view still
  while output arrives when scrolled up (its `Anchor` lives in the session).
  `view::prepare` (reflow, follow, rows) is what `Frame::capture` and the mouse
  (`GridLayout::hit` / `point_at`, then `view::point`) go through. On the alternate
  screen the view is the live screen, with no card.
- The header bar (`RowSource::Bar`) is a virtual row, like the summary: no grid holds
  it, so copy, search, hints and export never see it. It is the first row of a card for
  the running command and the finished blocks but the `Empty` and `Cancelled` ones,
  while `Timeline::bar` (the `[blocks]` configuration, given to each pane by the app)
  shows an element; `Timeline::has_bar` tells which blocks want one. Under the cap, it
  comes before the header rows and is dropped only when no header row would be left
  (`view::bar_shown`). The chevron, bookmark, name and host follow the first row of the
  card; `frame::Card::bar` (`frame::HeaderBar`) holds what the renderer writes on the
  left. A selection end on it stands for the first cell of the header.
- The buttons of the bar (`BarButton`: rerun, copy command, copy output, block menu) take
  `BUTTON_COLUMNS` each at the right end of the grid, before the padding of the bookmark
  and chevron. Their columns are kept on every bar (`HeaderBar::button_columns`), so the
  name and host do not move with the pointer. `frame::bar_buttons` tells those a block
  offers; `frame::offer_buttons` shows them on the hovered card, and
  `GridLayout::with_button` turns a cell hit of the bar into `Hit::Button`. They are
  `RectInstance` icons (`Shape::Rerun`, `Shape::CopyCommand`, `Shape::CopyOutput`, three dots, a square to stop a watch), named by
  the tooltip of `app/hover.rs`.
- Rerunning a block (`timeline/rerun.rs`) tells whether its command can run at the
  prompt, and why not: no command, another host than the current one, or a refusal of
  `answer::execution`. The menu, the palette, the header button (faded, the reason in its
  tooltip) and the `rerun_block` action all read it; `Pane::rerun_block` then goes through
  the path of `execute_command`, which puts the typed line aside.
- Running it in the directory of the block: when `rerun::directories` finds it differs
  from the one of the prompt, `Session::rerun_block` opens `Overlay::RerunDirectory`
  first. With **Original directory**, `timeline::run` sends `STASH_LINE`, then on
  `stashed` pastes the path followed by `ENTER_DIRECTORY` (`CSI 59152 u`), and the
  command on `entered;ok`, once bracketed paste is on again. The widget of the shell
  changes directory (`cd -q` in zsh, `builtin cd` in bash and fish), sends `cwd` then
  `entered;ok`, so the block gets that directory. At the next prompt, after `end`, it
  goes back, restores `OLDPWD` and the exit status, then sends the `cwd` of the prompt.
  On `entered;fail` nothing runs, the line is asked back and a toast tells the path.
  `prompt;run;rundir` says the script can do it: without it, without bracketed paste, or
  for a path holding control or hidden characters, only **Run here** is offered.
- Running it on each file change: `terminal::watch::State`, kept in `Timeline::watch`, says
  when a run is due, and `Pane::watcher` holds the `watch-files` thread
  (`terminal/watch/files.rs`). `app/watch.rs` opens `Overlay::Watch`, then turns
  `UserEvent::Watch` into `Pane::files_changed`. `Pane::drive_watch`, called after each
  change and each `Wakeup`, runs the command once the shell edits its line and
  `LineRun` is idle, through the same path and directory bracket as a single rerun.
  The timeline ties the `start` and `end` signals to the run (the indicator moves to its
  block), marks `CommandFinished` as `unchanged` when success or failure did not change,
  and ends the watch on a screen clear or a change of host (`Timeline::take_watch_end`).
  User input ends it in `Pane` (`type_bytes`, `send_paste`, `execute_command`, …), not in
  `Terminal::write`, which also carries the answers to the programs. Nothing of it is
  saved. When the `start` of a run arrives, the timeline removes the block of the run
  before (`Timeline::replace_run`), never the watched block nor a bookmarked one, and
  moves every offset after it (blocks, current block, trim, private stretches).
  `OutputReader` then takes the range (`Timeline::take_cut`) and patches it out of the
  journal of the pane with an `OutputPatch` of no bytes, so a replay does not bring it
  back; the ranges to keep are sent again, the server not moving them. The indicator is the `Watching` text of `frame::HeaderBar` and
  `BarButton::StopWatch`, kept on the card by `frame::offer_stop_watch`.
- The checkbox selecting a block (`frame::Checkbox`, on `frame::Card::checkbox`) takes
  the last `BUTTON_COLUMNS` of the bar, the buttons left of it. Its columns are kept on every bar
  (`HeaderBar::checkbox_column`), and left out when they do not fit beside the exit code.
  Without a bar, it covers the end of the first row, only while blocks are selected.
  `frame::offer_checkboxes` shows it on the hovered card, or on every card while blocks
  are selected; `GridLayout::with_checkbox` turns a cell hit into `Hit::Checkbox`, and
  `Card::right_columns` keeps the name, label and host left of it.
- While blocks are selected, `chrome::selection_bar` floats at the bottom of the pane
  (`Pane::selection_bar_state`, none over the alternate screen). `app/pointer.rs` takes
  its presses before the ones of the grid, and nothing under it is hovered.
- An open structured view (`Block::structured.view`, or `Current::structured`) replaces the output as the body of
  its block (`RowSource::Structured`), so the cap, the scrolls, the selection and the
  search treat it like an output. `Timeline::reflow` draws it again when the pane width,
  the data or the language of its filter label changes. Its switch is a label
  (`frame::Badge`) on the last header row of a detected block, drawn and clicked at the
  place `frame::badge_column` gives.
- An open filter (`Block::filter.view`, or `Current::filter`, moved into the block by
  `Timeline::finish`) replaces the output too (`RowSource::Filtered`): its rows of
  controls are the tools of the card, which stay while its result scrolls. The text steps
  of a finished block apply at once. Those of the running command, and every chain with a
  jq step, apply on the `filter` thread ([threads](threads.md#threads)); a running command
  gives its complete logical lines above the cursor. The result held stays until the
  answer, a block at its bottom follows and a scrolled one keeps its rows; a jq step
  whose input is incomplete (`Note::Waiting`) keeps the last lines. Nothing is filtered or
  shown while the alternate screen is active.
- `+ jq` is drawn when the detected format of the block is JSON or JSON Lines
  (`Timeline::offer_jq`). When a jq step gave a JSON result, `Timeline::toggle_structured`
  opens the structured view on it instead of on the output: the filter view is set aside
  (`Filter::set_aside`) and restored when the view closes, and the view keeps its own data
  on reflow and detection (`StructuredView::result_text`).
- A click on a zone of a view (`StructuredView::rows`) folds a node, sorts a column or
  gives its filter the keyboard (`Pane::structured_focused`); keys then edit
  `ViewState::filter` instead of reaching the shell, as for the search bar.
  `Timeline::change_view` draws the view again and keeps its rows in place.
- A right click on a view adds a Data submenu with copy entries for the zone under the pointer
  (`timeline::structured::copy`: `ViewMenu`, `Extract`). The chosen entry makes a
  self-contained `copy::Job`; over `WARN_SIZE` of output, the `structured` thread makes it
  and answers with `UserEvent::StructuredCopy(text)` for the clipboard.
- Folding shows a block's header and one summary row (`RowSource::Summary`, "N lines
  hidden") instead of its output. `Ctrl+Shift+Z` toggles the fold of the target block;
  `Ctrl+Shift+Alt+Z` folds every finished block when any is unfolded, otherwise unfolds
  them all. A click on the chevron (`Hit::Chevron`: the right card padding of the
  card's first row) toggles the fold, a click on the summary label unfolds. Nothing is folded automatically.
- The wheel (unless an application captures it) scrolls the output of the block under
  the pointer when it shows only part of it (`view::can_scroll`), revealing the whole
  block (`view::reveal`) so its header is never cut by the view top; past either end of
  its output, scrolling moves the timeline instead;
  elsewhere (short block, gap, margin, chevron, blank space below the cards) it scrolls
  the timeline (`mouse::wheel_target`). `Shift+PageUp/PageDown` scroll the selected
  block by a page when it can scroll, otherwise the timeline (`view::page_target`);
  `Shift+Home/End` go to the timeline's top / bottom. A key press or a paste brings the
  timeline and the current block back to the bottom.
- `view::reveal_line` brings one line of a grid into the view, for the history search:
  it unfolds the block when the line is in its hidden output, scrolls the block's output
  (or the current block's live grid) the least so the line is among the rows shown,
  reveals the block, then scrolls the timeline to the line if it is still out of view.
- A block that shows only part of its output has a scroll indicator: a thin bar in the
  dim color in the card's right padding, beside its output rows (`frame::ScrollBar`).
- The window holds, from the left: the padding, a margin of half a cell, half a cell of
  card padding, the grid, the right card padding (the bookmark icon then the chevron,
  each 0.6 of a cell height wide, with card paddings around them), then the padding,
  always reserved. The view rows of one block form a card
  (`frame::Card`, by `frame::marks` from the timeline): a rounded background (the
  background blended 6 % toward the foreground, 14 % when selected) behind the grid and
  its card padding, a status stripe in the margin (green, red, yellow, or
  `DimForeground` for `Success`, `Failure`, `Running`, `Unknown`; none for the neutral
  card of the current block at its prompt), the stripe of a
  failure drawn as dashes so it does not rely on the color (`Frame::failure_dashes`,
  from `[blocks]`), and, on a finished block with output whose
  first row is shown, a fold chevron centered in the right card padding of its first
  row: a stroke in the status color bent into a slight V, pointing down unfolded and up
  folded. When the fold of a shown block changes, its chevron straightens into a line
  then bends the other way over 220 ms (`fold_animation::FoldAnimations`, kept per pane
  and applied to each frame's cards; `Session::fold_animate` requests redraws while one
  runs). A card whose
  block starts above the view (or is cut by its cap) keeps its top corners above the
  view. Left of the chevron, a card whose first row is shown has a bookmark icon
  (`Card::bookmark`, `Shape::Bookmark`): filled on a marked block, outlined on the card
  under the pointer when its block can be marked (`Hover::card`, part of
  `FrameKey`, `frame::offer_bookmark`). A click on it (`Hit::Bookmark`) is always
  Graphene's. The context menu also opens on the running command, whose Block submenu only
  holds the bookmark and selection entries. A bookmark name is drawn in the grid font at the right of that first row
  (`BookmarkMark::Set`, `frame::name_label`): over the free cells and at least a third of
  the columns, cut with an ellipsis. The cells under it are emptied before drawing, so
  only the card shows behind, and a host label goes left of it. Half a line separates two cards. The summary row of a folded block shows a dim
  label (`i18n::TerminalMsg::LinesHidden`). `GridLayout::hit` tells a margin pixel, a chevron,
  a gap between cards and a grid cell apart; a margin click selects the block (the
  margin below the cards counts as the last row's), a gap click does nothing.
  While the pointer is over the margin of a block (`Pane::status_bar_at`, kept as
  `Hover::status_bar`, part of `FrameKey`), `frame::hover_status_bar` marks its card: the
  stripe is drawn as wide as the margin (at least twice its width), dim on a neutral card,
  with a hand pointer and a tooltip. The click zone does not change.
- Text selection spans blocks (`timeline_selection::TimelineSelection`, kept as
  `Session::selection`): two ends, each a view source, a point and a side. It is split
  into one alacritty `Selection` per grid it covers, top to bottom
  (`view::sources`: each block's header, its output when not empty, the live grid
  last), the grids in between whole, and each part is set on its grid's `Term`
  (`timeline_selection::apply`), which the frame highlights. An end on a summary row
  takes the whole hidden output; live ends count lines from the top of the live
  history so they stay on their text while output scrolls. The copied text joins the
  parts with a line break, then `clean_copied_text`. The `SelectionSnapshot` applies to
  the live grid only; a selection reaching the live grid is dropped when that grid is
  detached into a block.
- Block export (`timeline/export`, pure): `Document::capture` copies the `Success`,
  `Failure` and `Unknown` blocks, so output that goes on or an evicted block does not
  change an export in progress. The command is the one the shell sent, never the header
  row (it holds the prompt); rows cut by the width (`WRAPLINE`) are joined. Markdown and
  ANSI keep the colors the program set, HTML resolves them with `Palette::cell_colors`.
  Status and duration labels are `Msg` texts.
- Export window (`app/export`): an overlay drawn in the window's egui layer over the whole
  window. It takes the keyboard, the presses and the wheel before the terminal and the help
  panel (key releases still reach the window), `Escape` closes it. It works on copies taken
  when it opens (`Document`, colors, and the picture's `Frame` unless the lines alone
  cannot fit a picture, even once masked), so what the terminal does next does not change it.
  The preview, the copy and the save read the `Document` masked by `timeline/export/redact`,
  the original being kept to mask it again when a choice changes, which also builds the
  picture's `Frame` again. The identity to hide is collected when the window opens: the
  local user, machine and `HOME`, the `user@host` of the exported remote blocks and the
  homes their connections entered (`Timeline::remote_homes`); the history records no
  remote home. A save writes what was shown when its dialog was asked for. Only
  the visible preview lines are laid out. A copy that succeeds closes it and writes
  `export.json` (format and choices).
  Save opens `rfd`'s `AsyncFileDialog::save_file` from the main thread (a macOS
  requirement) with the window as parent; a `save-dialog` thread waits for it and sends
  `UserEvent::ExportPath`, which carries the id of the export window so a closed or
  reopened one ignores it. The file is written with `write_atomic`. A quick terminal does
  not hide on focus loss while the dialog is open.
- Block picture (`renderer/export`): with the `Document`, `CapturedBlocks::capture`
  (`renderer/frame/export`) copies the output rows of each block, reflowed to the pane's
  width and grouped by logical line (`WRAPLINE`), with the same line indices as the
  document. `Frame::export` builds the picture from that copy: the command, the output
  rows, the status and a card, without cursor, selection, fold, scroll or host label,
  with the images of the output, looked up in the pane's `ImageStore` the window keeps.
  Given the marks of `timeline/export/redact`, it replaces the marked parts and wraps
  those lines again, the others being drawn as captured, so the frame can be built again
  without the timeline. `Renderer::export_png` draws it on the
  window's device with layers of its own in `Rgba8UnormSrgb` (the window's follow its
  surface format) and fonts copied from the window's (`Glyphs::detached`), reads it back
  through `OffscreenTarget` and encodes it. A side over
  `max_texture_dimension_2d` is refused (`ExportError::TooLarge`) before any allocation.
- Block actions (`block_actions`): the selectable blocks are the finished ones, then
  the current one (`Timeline::contains`). The session keeps a `BlockSelection`
  (`block_selection`, pure): a set of ids, in terminal order since ids increase with
  time, the anchor of a range and the last block targeted. A margin click selects one
  block, `Shift` + click the range from the anchor, `Ctrl` + click adds or removes one.
  The targets (`block_actions::targets`) are the selected blocks still there, otherwise
  the last finished block. `Ctrl+Shift+PageUp/PageDown` selects, alone, the neighbour of
  the last block targeted (the current block coming after the last finished one; without
  a selection, `PageUp` gives the last finished block and `PageDown` the current one;
  scrolled into view by `view::reveal`), and `Shift+PageUp/PageDown` scrolls that block.
  Selected cards are `selected` (`card_selected` color), and the whole texts of the
  selection (`block_actions::blocks_text`: command line, then output, of each block) go
  to the primary selection and to `Ctrl+Shift+C`. `Ctrl+Shift+Alt+C` / `O` copy the
  commands (the signal's command line, or the last header row) / the outputs, one after
  the other; an empty part is skipped, and nothing to copy leaves the clipboard
  untouched. Folding folds every target when one is unfolded, otherwise unfolds them.
  A right click on a selected block applies the menu to the selection
  (`context_menu::BlockTarget`), elsewhere to the clicked block alone. The current block
  has a command once it runs (from `Current`), none at the prompt, and never an output
  (frozen only at `end`).
- Copy with images (`Pane::copy_content`, `platform/clipboard/`): copied text never holds the
  image placeholders (`clean_copied_text` strips `U+10EEEE` and its diacritics). When
  the text selection covers exactly one image placement
  (`timeline_selection::images`, over every grid), `Ctrl+Shift+C` offers the shown part
  (placement source rectangle) of the image's current frame as `image/png`, with the
  text when there is any; no image or several images copy the text only through
  `arboard`. On Wayland (`WAYLAND_DISPLAY` set) `wl-clipboard-rs` serves both MIME
  types from its own thread; without data control, or on X11, a new `x11rb` connection
  owns `CLIPBOARD` and a `clipboard-owner` thread answers `TARGETS`, `UTF8_STRING`,
  `text/plain;charset=utf-8` and `image/png` (data over 256 KiB, or the server's
  maximum request size, sent with `INCR`) until another client takes the selection. If
  both fail, the text is copied through `arboard`. The primary selection stays text
  only.
- Failure diagnosis (`timeline/diagnosis.rs`): when a block finishes with
  `Status::Failure`, `Diagnosis::of` reads the exit code, the command line and the last
  60 rows of the output (wrapped lines joined) into `Block::diagnosis`; a replay computes
  it again, nothing is saved. 127 is a command not found, 126 a refused permission unless
  the output gives another reason; otherwise the last line holding a known message tells.
  The messages (en, fr, es, de, it) come from real outputs (`diagnosis/fixtures/`) and
  from the catalogs of bash and the C library, never from memory. Without a conclusion
  there is no diagnosis. `Diagnosis::suggestion` gives the command line helping with it,
  for the `System` it is given (package manager found once in the `PATH`, `ss` or `lsof`);
  a block of a remote shell, or one an `ssh` of the integration ran in, is offered no
  package search and no port command. Names, paths and ports come from untrusted output:
  a name is kept only when made of `[A-Za-z0-9._+-]` with no leading `-`, a path with no
  control character, backslash or leading `-`, single-quoted in the command, which never
  holds a line break.
