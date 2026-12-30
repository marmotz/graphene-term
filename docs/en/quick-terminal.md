[Français](../fr/quick-terminal.md) · [Español](../es/quick-terminal.md) · [Deutsch](../de/quick-terminal.md) · [Italiano](../it/quick-terminal.md)

# Quick terminal

The quick terminal is a terminal window attached to a screen edge, which you show and
hide with a single command. It stays resident between two uses: its shell keeps running
while it is hidden, and it comes back at once, as you left it.

## Enable the quick terminal

The quick terminal is disabled by default. Turn it on with **Enable the quick
terminal**, at the top of the **Quick terminal** section of the
[settings window](configuration.md#settings-window), or with the `enabled` key of the
[`[quick_terminal]`](configuration.md#quick_terminal) section:

```toml
[quick_terminal]
enabled = true
```

While it is off, the other settings of that section are disabled, with a note
explaining why; they can be changed again as soon as you turn it on.

While it is disabled, Graphene never starts the quick terminal: neither the first window
you open, nor the global shortcut, nor the login entry, and `graphene --quick-toggle`
fails with a message that explains how to turn it on. The change applies the next time
Graphene starts: a quick terminal already running stays until you
[quit it](#quit-the-quick-terminal) or until the end of your session, but
`graphene --quick-toggle` refuses as soon as the setting is off.

## Show and hide it

```bash
graphene --quick-toggle
```

The command shows the quick terminal when it is hidden and hides it when it is shown.
It requires `enabled = true` (see [Enable the quick terminal](#enable-the-quick-terminal)):
otherwise it prints the way to turn it on and exits with the code 1. The first time, it starts the quick terminal process, which then stays in the background
until the end of your graphical session, or until you
[quit it](#quit-the-quick-terminal). Bind the command to a key in your window
manager or in the keyboard shortcuts of your system (for example `F12`).

There is only ever one quick terminal per user: running the command several times at
once never opens a second one.

To show it or hide it whatever its state, for example from a script, use
[`graphene ctl show` and `graphene ctl hide`](remote-control.md#show-and-hide-the-quick-terminal).

## Global shortcut

Instead of binding the command in your system, you can give the quick terminal a global
shortcut of its own with the `hotkey` key of the
[`[quick_terminal]`](configuration.md#quick_terminal) section, written like a
[keyboard shortcut](configuration.md#keyboard-shortcuts):

```toml
[quick_terminal]
hotkey = "Ctrl+`"
```

The shortcut requires `enabled = true` (see
[Enable the quick terminal](#enable-the-quick-terminal)). It works from any application.
While it is set, the first Graphene window you
open also starts the quick terminal in the background, hidden, so that the shortcut
works at once, before any `graphene --quick-toggle`. Setting the shortcut in a running
Graphene, from the configuration file or the settings window, starts it the same way, and
so does turning `enabled` on while the shortcut is set.
Changing it replaces the previous one without a restart.

When the shortcut cannot be registered, because another application already uses it,
because the key has no equivalent on your system or because the desktop does not grant
it, the error is logged and shown in the
configuration banner the next time the quick terminal appears. The quick terminal keeps
working with `graphene --quick-toggle`.

- **Linux under X11**: the key is matched by the character it types on your layout
  (`Alt` with a digit by the physical key of the digit row).
- **Linux under Wayland**: the shortcut goes through the desktop, by the
  [global shortcuts portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)
  (`xdg-desktop-portal`), so that it also works from Wayland applications. The desktop
  may ask you to confirm it, and may give it another key: `hotkey` is then a preference,
  and the key is changed in the keyboard settings of the desktop. When the desktop has
  no such portal (Sway, for example) or does not grant the shortcut, the configuration
  banner says so: bind `graphene --quick-toggle` in the keyboard shortcuts of your
  desktop or compositor instead. The portal knows Graphene by its desktop entry
  (`graphene.desktop`), which the packages install: without it, as with an AppImage
  that is not integrated in the desktop, the desktop may refuse the shortcut.
- **macOS**: the key is matched on its position on a US keyboard. `Super` is the Command
  key. `F21` to `F24`, `PrintScreen`, `Pause`, `ScrollLock` and the `Copy`, `Paste` and
  `Cut` keys have no equivalent.

## Start with the session

With `autostart = true` in the [`[quick_terminal]`](configuration.md#quick_terminal)
section, or **Start with the session** checked in the settings window, the quick terminal
starts hidden when you log in, without opening any Graphene window. Graphene creates the
entry at once and removes it when the setting is turned off, and puts it back at each
start if it was deleted or if the Graphene executable moved. The entry only exists while
the quick terminal is enabled (`enabled = true`): turning it off removes the entry,
without changing `autostart`.

- **Linux**, under X11 and Wayland: `graphene-quick-terminal.desktop` in `$XDG_CONFIG_HOME/autostart/`
  (`~/.config/autostart/` by default). For an AppImage, it starts the AppImage file.
- **macOS**: `dev.marmotz.graphene.quick-terminal.plist` in `~/Library/LaunchAgents/`.

The resident quick terminal is only reached through a shortcut: set a
[global shortcut](#global-shortcut) or bind `graphene --quick-toggle` in your system.
Under Wayland without XWayland, where the quick terminal is not available, the setting
does nothing.

## Slide, focus and closing

The quick terminal slides in from its edge when shown and slides back out when hidden,
in 150 ms by default (`animation_ms`, `0` to show and hide it at once). Toggling it again
while it slides turns it back from where it is.

When it loses the focus, to another application, it hides after a short delay
(`hide_on_focus_loss`, on by default). It stays shown while the
[settings window](configuration.md#settings-window) has the focus.

Closing it, by its last pane, by the shell exiting or by the window shortcut, does not
end the quick terminal: it hides, and the next time it comes back with a single new tab,
its shell in your home directory. The confirmation asked when a program still runs is
the same as for an ordinary window.

In [full screen](tabs-and-panes.md#windows), the quick terminal stays so when you hide it and
show it again, and does not slide.

## Quit the quick terminal

To end the quick terminal process itself, without waiting for the end of your session:

```bash
graphene --quick-quit
```

You can also run **Quit the quick terminal** from the command palette or the right-click
menu of the quick terminal, or bind the `quit_quick_terminal`
[action](keybindings.md#action-names) to a shortcut. **Quit Graphene**, in the same menu,
only closes it as described above.

Its programs stop. When one still runs, the quick terminal shows and asks for a
confirmation first, as when you close it
([`window.on_close`](configuration.md#window) set to `"stop"` skips it).

The command does nothing when no quick terminal runs, never starts one, and also works
while the quick terminal is disabled. The quick terminal comes back with the next
`graphene --quick-toggle`, at your next login with `autostart`, or with the next Graphene
window while a global shortcut is set. Until then, the global shortcut does nothing.

## Restart after an update

The quick terminal runs until the end of your session, so it keeps running the previous
version after an update. Its [banner](configuration.md#restart-after-an-update) then offers
to restart it: it comes back on the new version with its tabs and their programs. It also
does by itself, hidden if it was, as soon as a window of the new version opens.

## Session restore

With [`window.startup = "session"`](configuration.md#window), the quick terminal saves its
tabs like an ordinary window, and reopens them the next time its process starts, with
`graphene --quick-toggle`, the global shortcut or at login. Each pane starts a new shell
in its saved directory. Its place and size still come from the
[`[quick_terminal]`](configuration.md#quick_terminal) section.

The quick terminal and the ordinary windows are restored apart: starting the quick
terminal never reopens an ordinary window, and a resident quick terminal does not stop
the ordinary windows from being reopened at the next launch. After it is closed, the
single new tab it starts over with is saved at once: a restart does not bring the closed
tabs back.

## Where it appears

The quick terminal covers a share of the screen against one of its edges, set in the
[`[quick_terminal]`](configuration.md#quick_terminal) section of the configuration or in
the **Quick terminal** section of the settings window:

- `edge`: the edge it is attached to, `top` by default;
- `size`: the share of the screen it covers, 40% by default;
- `screen`: the screen it appears on, the one under the mouse cursor by default. The
  settings window offers the screen under the cursor, the primary screen and the
  screens connected when it opens.

These settings apply the next time it is shown. It has no title bar, stays above the
other windows, and shows on every desktop. It is out of the taskbar on Linux, out of
the Dock and of the application switcher on macOS.

## Platforms

- **macOS**: the quick terminal appears on the current Space, above full screen
  applications, below the menu bar.
- **Linux under X11**: the quick terminal covers the whole screen edge, above the
  desktop panels. It is a dock window: the window manager plays no opening effect
  on it and lets it slide from outside the screen.
- **Linux under Wayland**: the quick terminal runs through XWayland, the X server of the
  Wayland session, with nothing to configure. The other Graphene windows stay native
  Wayland windows, and the programs started in the quick terminal keep the Wayland
  session. Its [global shortcut](#global-shortcut) goes through the portal of the
  desktop. Without XWayland (`DISPLAY` empty), `graphene --quick-toggle` prints
  `the quick terminal needs XWayland under Wayland, and no X server is available (DISPLAY is empty)`
  and exits with the code 1.
