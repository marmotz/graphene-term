[Français](../fr/assistant.md) · [Español](../es/assistant.md) · [Deutsch](../de/assistant.md) · [Italiano](../it/assistant.md)

# Assistant

The assistant answers questions beside the terminal, with the model you choose. It is
optional and off by default: while it is off, nothing of it shows outside the settings
and nothing is ever sent.

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

- [Turning it on](#turning-it-on)
- [The panel](#the-panel)
- [From a block](#from-a-block)
- [What is sent](#what-is-sent)
- [Answers and commands](#answers-and-commands)
- [With the help panel](#with-the-help-panel)

## Turning it on

The third step of the [first steps window](getting-started.md#the-first-steps-window) offers
the same form, and saving a provider there turns the assistant on. Otherwise open the settings, section **Assistant** (under
*Automation*), and:

1. Turn **Turn the assistant on** on.
2. Press **New provider** and fill in its form: a command you already use (Claude Code,
   Codex), a local API such as Ollama, or a remote API with your key.
3. Press **Test**, then **Save**. The test sends one fixed sentence, nothing from your
   terminal.

An API key is saved to the system keychain and never shown again. Without a keychain, put it
in an environment variable and name it in **Key variable**. With several providers,
**Default provider** picks the one a conversation starts with. **Delete** removes a provider
and what the keychain holds for it, after a
confirmation.

An API receives it in the usual header of its format;
**Key header** chooses the other one, for a service that expects it.

For an API, **Load models** next to **Model** asks the server for its models, with the key and
the headers typed: pick one in the list, which a filter narrows, or keep typing the name
yourself. Nothing is asked until you press the button.

A command has no such list: leave **Model** empty for its default. Claude Code also accepts an
alias such as `sonnet` or `opus`, or a full name such as `claude-sonnet-5-6`.

The **Model** of a provider is the one asked by default. **Offered models** adds others to
choose in the panel, without setting the provider up again: click **Load models** on that line and tick them, or type
their names with **Add a model** (the only way for a command). Tick **Accepts images** for a model
that reads them.

**HTTP headers** adds headers to each request, for a service that asks for them. Their values
are written in clear in the configuration file. `{session_id}` in a value
stands for an identifier which stays the same for a conversation and changes with each one.

Tick **Secret** for a header whose value must not be read, such as a token: its value is
kept in the system keychain instead of the file, and is never shown again. A header
authenticating by itself (`authorization`, `x-api-key` or `api-key`) makes the API key
optional.

The same can be written in the configuration file:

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
- When the provider has offered models, a second list picks the model. The choice belongs to
  the conversation; after a change, the preview comes back, with the history, before a sending
  to a remote model.
- Type a question, then press `Enter` to send it; `Shift+Enter` adds a line.
- **Cancel** stops the answer being received.
- `Escape`, or a click in a pane, gives the keyboard back to the terminal.

## From a block

With the assistant on, you can ask about what the terminal shows:

- The context menu of a block or of a selection has an **Assistant** submenu with
  **Explain with the assistant**, **Ask the assistant a question** and, on a failed command,
  **Fix with the assistant**.
- A failed command has a `?` button on the right of its card, under the fold chevron: it
  asks for a fix.
- The command palette lists **Explain with the assistant**, **Fix with the assistant** and
  **Propose a command**. They have no default shortcut: see
  [Keybindings](keybindings.md).

Without a selection, the palette and the shortcuts take the last command. A request sends
one block or one selection, never the other blocks. **Propose a command** sends only your
description, the directory, the shell and the system.

## What is sent

The draft under the conversation is the preview: it shows exactly what leaves, and
nothing leaves a remote provider before **Send**. A provider is local when its address is
this computer, except for the remote models a local Ollama serves. A command always
counts as remote, and the panel lists what it adds by itself, such as your account email
and the date.

Recognized secrets (keys, tokens, passwords) are replaced by `[secret N]`. Graphene looks
for private keys, the tokens of GitHub, GitLab, AWS, Slack, Stripe, OpenAI, Anthropic,
Google, npm and Hugging Face, JWTs, `Authorization` headers, passwords in a URL or given to
`curl -u`, values assigned to a name such as `API_KEY` or `DB_PASS`, and the value after an
option such as `--password` or `--token`.
These are the built-in rules: you can change them and add yours in [`[secrets]`](configuration.md#secrets).

You can send one in clear, for that request only, when it was recognized by mistake.
Detection does not find every secret: read the preview.

After a change of provider, the preview also shows the earlier messages, which the new one
never received.

## Images

You can attach screenshots or other images to a question:

- Copy the image, then paste it with `Ctrl+V` (or your paste shortcut) while the panel has
  the keyboard.
- Or drop a PNG file on the window while the panel has the keyboard. While the terminal
  has it, the [path of the file](selection-and-clipboard.md#dropping-files) is inserted
  there instead.

Each image shows as a thumbnail above the question; `×` removes it. A question takes at
most 4 images and a conversation 16. Images larger than 2576 pixels are scaled down.

A model takes images only when **Accepts images** is ticked for it in the settings. With
another model, nothing is attached, and a conversation that holds images cannot be sent to
it until you choose **Remove the images** or switch back.

**Secrets in images are not masked**: look at them before sending. A question with images
never leaves by itself, and the preview shows them. They are sent again with each following
question of the conversation.

Graphene keeps images in memory only and loses them with the pane. Codex only reads images
from files: they are written in the private, empty directory of the request, readable by
you alone, and removed when it ends.

## Answers and commands

Answers are shown formatted: text, lists and code. Images and HTML stay text and nothing is
downloaded. The address of a link is shown under its paragraph and opens only on a click.

Each proposed command has three buttons. They are actions of yours: the assistant runs
nothing.

- **Execute** inserts it at the prompt of the active pane, and only that one, then runs
  it, on your click and without confirmation. What you had typed there without running it
  is put aside, and comes back at the next prompt.
- **Insert** writes it at the cursor of the prompt of the active pane, and only that one,
  even while typing is broadcast. It is not run: read it, then press `Enter` yourself.
- **Copy** puts it in the clipboard.

**Insert** is greyed out, with the reason on hover, when it could run something by itself:
the shell is not waiting at its prompt (or has no
[shell integration](command-blocks.md#shell-integration)), the command holds control characters, or it has
several lines and the shell does not take them as a paste.

**Execute** follows the same rules, and also needs a shell which can put your typed line
aside: zsh, fish, or bash 4.4 or later with bracketed paste, with a
[shell integration](command-blocks.md#shell-integration) started by this version of Graphene (open a new
pane after an update). In an unfinished command (a continuation line) or in the search of
the shell, nothing is run and the bell rings.

A command holding hidden characters (bidirectional controls, which reorder the text shown,
or invisible characters) may not be what you read, so it is neither inserted nor run,
whatever the shell is doing. Each of these characters is shown as `<U+202E>`, with the reason
under the command, and **Copy** copies the command as it is shown. Emoji and scripts which
join or vary their characters are accepted. Flags of subdivisions, such as Scotland's, and a
joiner at the end of a word are refused.

## With the help panel

With the [help panel](getting-started.md#the-help-panel) open too, the window shows the
terminal, the assistant, then the help. When the terminal would be left with fewer than 60 columns, they share one
area with a tab for each; nothing is lost when switching.
