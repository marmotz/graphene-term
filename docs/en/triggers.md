[Français](../fr/triggers.md) · [Español](../es/triggers.md) · [Deutsch](../de/triggers.md) · [Italiano](../it/triggers.md)

# Triggers

A trigger looks for a pattern in the output of your commands. Each one says what a match
does: highlight it, notify you, or bookmark the command block.

Turn the built-in triggers on in the settings, or write `triggers.toml`, a file of its own
next to [`config.toml`](configuration.md#file-locations). Your own triggers are written there
too. Saved changes apply without restarting.

## In the settings

The **Triggers** section of the [settings window](configuration.md#settings-window) lists the
built-in triggers, each with its switch and what it looks for: turning one on writes its
entry to `triggers.toml`; turning it off removes the entry, or keeps it with
`enabled = false` when it changes the actions. Below are your own triggers, in the order of
the file, each with its switch, its actions and a **Delete** button, to be confirmed. The
comments of the file are kept. While the file is not valid TOML, the section cannot be
edited: fix the file by hand.

### The trigger editor

**Add a trigger** opens the editor, as do **Edit** on one of your triggers and
**Customize** on a built-in one: the latter starts a copy of it and, when you save, turns
the built-in trigger off. The editor holds the name, the pattern with its **Regex** and
**Match case** switches, the actions (**Highlight**, the match or the whole line with its
color, **Notify** and **Bookmark the block**), then **Save** and **Cancel** (`Escape`). An
invalid regular expression is reported under the pattern and cannot be saved.

The preview below lists the lines of the command output of the active pane that match, the
most recent first (at most 50), with the number of matches. It follows each change of the
pattern.

### Creating a trigger from a selection

Select some text in a pane, then **Create a trigger** in the
[right-click menu](selection-and-clipboard.md#copying), under **Copy**, or in the
[command palette](tabs-and-panes.md#command-palette). The editor opens on a new trigger
whose pattern is the first line of the selection, trimmed, with **Regex** off: the text is
looked for as written. Give it a name, choose what it does and save. The action is
`create_trigger`; it has [no default shortcut](keybindings.md#action-names). Both entries
are offered only while text is selected.

## The triggers file

```toml
# A built-in trigger: its pattern comes from Graphene.
[[trigger]]
preset = "errors"

[[trigger]]
name = "Deployment done"
pattern = 'deployed to (\w+)'
regex = true
case_sensitive = false
highlight = "line"
color = "green"
notify = true
bookmark = false
enabled = true
```

| Key | Default | Values |
|---|---|---|
| `preset` | not set | Name of a built-in trigger, below. |
| `name` | required | Name of your trigger. |
| `pattern` | required | What is looked for. |
| `regex` | `false` | `true`: the pattern is a regular expression, with the syntax of the [history search](command-blocks.md). `false`: it is matched as written. |
| `case_sensitive` | `false` | `true`: upper and lower case differ. |
| `highlight` | not set | `"match"` or `"line"`: what is highlighted. Not set: nothing. |
| `color` | `"yellow"` | `"red"`, `"yellow"`, `"green"`, `"blue"`, `"magenta"` or `"cyan"`. |
| `notify` | `false` | `true`: send a notification. |
| `bookmark` | `false` | `true`: bookmark the command block. |
| `enabled` | `true` | `false`: the trigger does nothing. |

An invalid entry (missing name or pattern, invalid regular expression, unknown built-in
trigger or value) is reported with its line and ignored; the other ones stay active. A file
that is not valid TOML keeps the triggers loaded before.

## Built-in triggers

None is active until the file names it.

| `preset` | Looks for | By default |
|---|---|---|
| `errors` | `error:`, `error[E0308]:`, `panicked at`, Python tracebacks, lines starting with `FAIL`, errors of npm and make | highlights the line in red |
| `warnings` | `warning:`, `WARN:`, warnings of npm | highlights the line in yellow |
| `build-finished` | the summary line of a build or of tests: cargo, Jest, pytest, Node.js, Gradle and Maven | notifies |
| `password` | a prompt asking for a password or a passphrase, such as those of sudo and ssh | notifies |

A `preset` entry may change `highlight`, `color`, `notify`, `bookmark` and `enabled`. The
other keys are refused: the pattern stays the one of Graphene, and follows its versions.

## Highlighting

A trigger with `highlight` tints the background of what it matches with its color of the
[theme](themes.md): the match itself (`"match"`) or the whole line, wrapped rows included
(`"line"`). The text keeps its colors. Where two triggers cover the same text, the last
one of the file wins, and the matches of the [history search](command-blocks.md#searching-the-history)
show on top.

Only the output of commands is highlighted, never the prompt or the typed command, and
not while a full-screen program is shown. It applies to the whole history as soon as the
file is saved. It needs the [shell integration](command-blocks.md#shell-integration): a
pane without it has no command output to search.

## Notifications

A trigger with `notify` sends a desktop notification when the output of a command matches
it: its title is the name of the trigger, its body the line, cut at 200 characters. It
notifies once per command, at the first match, as soon as the line appears, a prompt with
no line break such as `Password:` included.

As the other notifications, it is not shown for the pane you are looking at, it is counted
on its tab, and it obeys the [rate limit](configuration.md#notificationsrate_limit).
Nothing is sent for the text of the prompt, for a full-screen program or without the shell
integration.

When a command ends while you have not looked at its trigger notification yet, the
[command finished](configuration.md#notifications) notification is not sent: it would
replace the one of the trigger.

## Bookmarks

A trigger with `bookmark` [bookmarks](command-blocks.md#bookmarks) the command block as
soon as the output matches, and names the bookmark after the trigger. A bookmark without
a name gets that name; one you named is left as it is. It acts once per command: a
bookmark you remove while the command runs does not come back.

## Limits

A match stays within one line, wrapped rows included.
