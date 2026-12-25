[Français](../fr/assistant.md) · [Español](../es/assistant.md) · [Deutsch](../de/assistant.md) · [Italiano](../it/assistant.md)

# Assistant

The assistant answers questions beside the terminal, with the model you choose. It is
optional and off by default: while it is off, nothing of it shows outside the settings
and nothing is ever sent.

- [Turning it on](#turning-it-on)
- [The panel](#the-panel)
- [What is sent](#what-is-sent)
- [Answers and commands](#answers-and-commands)
- [With the help panel](#with-the-help-panel)

## Turning it on

Set `enabled = true` and describe a provider in the configuration file: a command you
already use (Claude Code, Codex), a local API such as Ollama, or a remote API with your
key.

```toml
[ai]
enabled = true

[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "<model>"
```

Every key is described in [Configuration](configuration.md). Codex is not available on
macOS.

## The panel

`Ctrl+Shift+A` opens the panel on the right of the window, or closes it; the command
palette lists **Assistant** too. The panes narrow to leave it its place. Drag its left
edge to change its width.

- Each pane has its own conversation: the panel shows the one of the active pane, and
  closing the pane loses it.
- The list at the top picks the provider, shown as **local** or **remote**.
- Type a question, then press `Enter` to send it; `Shift+Enter` adds a line.
- **Cancel** stops the answer being received.
- `Escape`, or a click in a pane, gives the keyboard back to the terminal.

## What is sent

The draft under the conversation is the preview: it shows exactly what leaves, and
nothing leaves a remote provider before **Send**. A provider is local when its address is
this computer, except for the remote models a local Ollama serves. A command always
counts as remote, and the panel lists what it adds by itself, such as your account email
and the date.

Recognized secrets (keys, tokens, passwords) are replaced by `[secret N]`. You can send
one in clear, for that request only, when it was recognized by mistake. Detection does not
find every secret: read the preview.

After a change of provider, the preview also shows the earlier messages, which the new one
never received.

## Answers and commands

Answers are shown formatted: text, lists and code. Images and HTML stay text and nothing is
downloaded. The address of a link is shown under its paragraph and opens only on a click.

Each proposed command has two buttons:

- **Insert** writes it at the cursor of the prompt of the active pane, and only that one,
  even while typing is broadcast. It is not run: read it, then press `Enter` yourself.
- **Copy** puts it in the clipboard.

**Insert** is greyed out, with the reason on hover, when it could run something by itself:
the shell is not waiting at its prompt (or has no
[shell integration](command-blocks.md#shell-integration)), the command holds control characters, or it has
several lines and the shell does not take them as a paste.

## With the help panel

With the [help panel](getting-started.md#the-help-panel) open too, the window shows the
terminal, the assistant, then the help. In a window too narrow for both, they share one
area with a tab for each; nothing is lost when switching.
