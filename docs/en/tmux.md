[Français](../fr/tmux.md) · [Español](../es/tmux.md) · [Deutsch](../de/tmux.md) · [Italiano](../it/tmux.md)

# tmux sessions

Run `tmux -CC` and each window of the tmux session becomes a tab of Graphene, each tmux
pane a pane, with its history, its colors and the mouse. The session goes on in tmux when
you leave it.

- [Opening a session](#opening-a-session)
- [Tabs and panes of tmux](#tabs-and-panes-of-tmux)
- [Leaving the session](#leaving-the-session)
- [Limits](#limits)

## Opening a session

tmux 3.2 or newer is required, on the machine it runs on: yours, or a host reached with
`ssh`. With an older version, Graphene leaves the control mode at once, and a note in the
corner of the panes says why until you click it.

```bash
tmux -CC new-session -s work
```

```bash
tmux -CC attach-session -t work
```

```bash
ssh -t host tmux -CC attach-session -t work
```

The pane where you type the command becomes the **control pane**: it shows a card with the
name of the session, its host and its number of windows. Keep it open, it is the link with
tmux. The tabs of the session open after its tab.

## Tabs and panes of tmux

- An icon in the tab tells a tmux tab from the others. Hover the tab to see its session and
  its host. Its title is the name of the tmux window.
- Each pane opens with the history tmux kept, up to the
  [scrollback](configuration.md#scrollback) of Graphene.
- Type, paste, select, search and [broadcast](tabs-and-panes.md#broadcast) as in any other
  pane. A click on a pane gives it the focus in tmux too.
- Split, close, move, resize, zoom, equalise and rename with the
  [usual shortcuts and gestures](tabs-and-panes.md): Graphene asks tmux to do it. A new tab
  opened from a tmux tab is a new window of the session. What is changed in tmux shows at once
  in Graphene too.
- Closing a tmux pane or tab **ends its programs**, after a confirmation when one is running.
  To leave them running, [leave the session](#leaving-the-session) instead.
- Dragging a pane moves it inside its session: on another pane, on another tab of the session,
  or on `+` to give it a window of its own. The order of the tabs is only that of Graphene.
- A name left empty goes back to the automatic one of tmux.
- Changing the font size of a tmux pane changes it for the whole session, and tmux fits its
  windows to the room there is.
- The title bar of a tmux pane is one line high.

## Leaving the session

- **Detach**, on the card of the control pane, closes the tabs of the session. tmux keeps the
  session and its programs.
- Closing the control pane, or the window with **Stop all**, does the same.
- **Force exit** is for a tmux that no longer answers, after a lost `ssh` connection for
  instance.

`tmux -CC attach-session` brings the tabs back, with their history.

You do not have to type it when the control pane goes on
[in the background](tabs-and-panes.md#closing-and-confirmation): after a crash, a window closed
with **Keep in background** or an update of Graphene, the tabs of the session come back by
themselves, as tmux has them then, with the font size they had.

## Limits

- A pane does not move between two sessions, nor between tmux and the other tabs.
- A new tab opened with a profile or a layout, and the panes opened with
  [`graphene ctl`](remote-control.md), are outside tmux. A tmux tab cannot be split with a
  profile, and `graphene ctl` does not see the tabs of tmux.
- **Equalise panes** evens the active pane with its direct neighbours, not the whole tab.
- [Command blocks](command-blocks.md) and the [input editor](input-editor.md) do not work in
  the panes of tmux.
- `tmux -CC` started in a pane of tmux is left at once: use `tmux` without `-CC` there.
- Once the programs of the window stopped, a [restored session](configuration.md#window) opens
  a shell in place of the control pane: attach again.
- In a few nested layouts, tmux has no command to move a given border: it stays where it is.
  Move another border of the window, or change the layout.
- A pane that writes faster than Graphene reads, by more than 10 seconds, jumps to what it shows
  now and to the history tmux kept.
- [`graphene ctl`](remote-control.md) types nothing in a control pane: use `tmux send-keys`.
- With tmux 3.6 or older, a program already waiting for a paste when you attach gets the
  pasted text as if it were typed, until it redraws its prompt.
