[Français](../fr/snippets.md) · [Español](../es/snippets.md) · [Deutsch](../de/snippets.md) · [Italiano](../it/snippets.md)

# Snippets

A snippet is a command you save once and insert at the prompt whenever you need it, from
the [command palette](tabs-and-panes.md#command-palette). Snippets are plain TOML files,
global or kept with a project.

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

- [Inserting a snippet](#inserting-a-snippet)
- [Filling the parameters](#filling-the-parameters)
- [Where snippets live](#where-snippets-live)
- [Snippet files](#snippet-files)
- [Editing snippets](#editing-snippets)

## Inserting a snippet

`Ctrl+Shift+S` opens the command palette on the snippets only. The snippets are also
listed in the full palette (`Ctrl+Shift+P`), in their **Snippets** group.

- Type to filter. The search looks at the name, the description and the tags of a
  snippet; only the name is highlighted.
- The right edge of a row tells where the snippet comes from: `global`, or the folder of
  its project, with your home folder written `~`. The selected snippet shows its
  description under its name.
- `Enter` inserts the snippet at the cursor of the prompt, as a paste: nothing runs until
  you press `Enter` again, and a command of several lines is inserted as it is written.
  With a [broadcast](tabs-and-panes.md#broadcast) on, it goes to every pane that gets
  your typing.
- A snippet with parameters opens a [popup](#filling-the-parameters) first.
- A snippet holding [hidden characters](#hidden-characters) is not inserted.
- Snippets are not added to the recent actions of the palette.

The snippets offered are the ones of the current directory of the active pane. They are
read again each time the palette opens.

Snippets are listed by name, ignoring case, in the palette and in the settings; numbers
count as numbers, so `2` comes before `10`. Start a name with a number to choose the order.

### Hidden characters

A command holding bidirectional controls, which reorder the text shown, or invisible
characters may not be what you read. Such a snippet is inserted in no pane, whether the
characters come from its command or from the values of its parameters, defaults included. A
note in the corner of the panes says so and shows the part concerned, each of these characters
written as `<U+202E>`; a click closes it, and so does the next snippet or hint inserted. Emoji and scripts which join or
vary their characters are accepted. Flags of subdivisions, such as Scotland's, and a joiner
at the end of a word are refused.

## Filling the parameters

Choosing a snippet whose command has `{{name}}` parameters opens a popup over the dimmed
window instead of inserting it. Nothing is written in the terminal until you confirm.

- The popup shows the command itself, filled in place, in the font and colors of the
  terminal: the values are colored and told apart from the rest of the command, and the
  one being edited is framed. A long command wraps, and scrolls to keep the active value
  shown. The name of the snippet and its description come first.
- Under the command are the name of the active parameter, its position (`2/3`) and its
  help; a reminder of the keys closes the popup.
- The first value is active, its default selected: type to replace it, or press `Left` or
  `Right` to put the cursor at its start or end and complete it. A name used several times
  in the command is typed once.
- A value is edited like the other [text fields](keybindings.md#text-fields): move by
  character or word, select a part with `Shift`, copy, cut and paste.
- A parameter without a default is required: its name shows in grey, replaced as soon as
  you type, and is never kept in the command.
- `Tab` goes to the next value, `Shift+Tab` to the previous one, without wrapping around;
  a click on a value makes it the active one and places the caret there.
- `Enter` inserts the filled command, like a snippet without parameters (see
  [above](#inserting-a-snippet)). While a required value is empty, `Enter` goes to the
  first one instead. `Escape`, or a click outside the popup, closes it and inserts
  nothing.
- An input method (Chinese, Japanese, Korean...) types in the active value, its
  composition shown at the cursor.

## Where snippets live

For the current directory of the pane, Graphene looks for snippets in these folders,
deepest first:

| Folder                                              | Snippets from                                          |
|-----------------------------------------------------|--------------------------------------------------------|
| `.graphene/snippets/` in the directory and each of its parents | The project (turn off with `snippets.project`)     |
| Each folder of `snippets.folders` that contains the directory  | A shared folder of snippets, added in the settings |
| `snippets/` in the [configuration directory](configuration.md#file-locations) | Global snippets, everywhere |

When two snippets have the same name, the deeper folder wins, then the global one. Inside
a folder, every `*.toml` file is read, subfolders included, in the order of their paths.
A file that cannot be read is skipped and the reason is written to the
[log](configuration.md#logs). See [`[snippets]`](configuration.md#snippets) for the two
settings.

## Snippet files

A file holds one snippet, its keys at the root. Its name is the one of the file, without
`.toml`, unless `name` is given.

```toml
# snippets/docker/exec.toml
description = "Shell in a running container"
tags = ["docker"]
command = "docker exec -it {{container}} {{shell}}"
author = "Jane"            # optional
url = "https://example.com" # optional
mail = "jane@example.com"  # optional

[params.shell]
default = "sh"
description = "Shell to start"
```

A file can hold several snippets as `[[snippets]]` tables, each with a `name`:

```toml
[[snippets]]
name = "rebase-last"
command = "git rebase -i HEAD~{{n}}"

[snippets.params.n]
default = "3"
```

- `command` is required. A multi-line TOML string (`"""..."""`) makes a multi-line
  snippet.
- `{{name}}` marks a parameter, with spaces allowed around the name (`{{ n }}`); the name
  uses letters, digits, `_` and `-`, and does not start with a digit. Any other `{{` stays
  as text. `[params.name]` gives the parameter a default value and a help text.
- A file cannot mix a `command` at the root with `[[snippets]]`. In a `[[snippets]]`
  file, a snippet without a `name` is ignored.

## Editing snippets

The **Snippets** section of the [settings window](configuration.md#settings-window) (`Ctrl+,`)
creates and edits the snippet files, so you never have to write TOML by hand. The
[snippet editor](snippet-editor.md) page describes the tree, the form, the parameters and
the warnings.
