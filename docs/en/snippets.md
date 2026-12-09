[Français](../fr/snippets.md) · [Español](../es/snippets.md) · [Deutsch](../de/snippets.md) · [Italiano](../it/snippets.md)

# Snippets

A snippet is a command you save once and insert at the prompt whenever you need it, from
the [command palette](tabs-and-panes.md#command-palette). Snippets are plain TOML files,
global or kept with a project.

- [Inserting a snippet](#inserting-a-snippet)
- [Filling the parameters](#filling-the-parameters)
- [Where snippets live](#where-snippets-live)
- [Snippet files](#snippet-files)
- [Editing snippets](#editing-snippets)

## Inserting a snippet

`Ctrl+Shift+S` opens the command palette on the snippets only. The snippets are also
listed in the full palette (`Ctrl+Shift+P`), after the actions and before the tabs.

- Type to filter. The search looks at the name, the description and the tags of a
  snippet; only the name is highlighted.
- The right edge of a row tells where the snippet comes from: `global`, or the folder of
  its project, with your home folder written `~`. The selected snippet shows its
  description under its name.
- `Enter` inserts the snippet at the cursor of the prompt, as a paste: nothing runs until
  you press `Enter` again, and a command of several lines is inserted as it is written.
  With a [broadcast](tabs-and-panes.md#broadcast) on, it goes to every pane that gets
  your typing.
- A snippet with parameters opens a [form](#filling-the-parameters) first.
- Snippets are not added to the recent actions of the palette.

The snippets offered are the ones of the current directory of the active pane. They are
read again each time the palette opens.

## Filling the parameters

Choosing a snippet whose command has `{{name}}` parameters opens a form over the window
instead of inserting it.

- The name of the snippet and its description come first, then one field per parameter,
  each starting with its default value, all selected: type to replace it. The help of a
  parameter is written in small text under its field.
- A preview at the bottom shows the command as it will be inserted, filled with what the
  fields hold now. A long command is cut after four lines.
- `Tab` and `Down` go to the next field, `Shift+Tab` and `Up` to the previous one, both
  wrapping around; a click on a field makes it the active one. With more than six
  parameters the form scrolls to keep the active field shown.
- `Enter` inserts the filled command, like a snippet without parameters (see
  [above](#inserting-a-snippet)). `Escape`, or a click outside the form, closes it and
  inserts nothing.
- An input method (Chinese, Japanese, Korean...) types in the active field, its
  composition shown after the text.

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

The **Snippets** section of the [settings tab](configuration.md#settings-tab) (`Ctrl+,`)
creates and edits the snippet files, so you never have to write TOML by hand. The
[snippet editor](snippet-editor.md) page describes the tree, the form, the parameters and
the warnings.
