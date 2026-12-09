[Français](../fr/snippets.md) · [Español](../es/snippets.md) · [Deutsch](../de/snippets.md) · [Italiano](../it/snippets.md)

# Snippets

A snippet is a command you save once and insert at the prompt whenever you need it, from
the [command palette](tabs-and-panes.md#command-palette). Snippets are plain TOML files,
global or kept with a project.

- [Inserting a snippet](#inserting-a-snippet)
- [Where snippets live](#where-snippets-live)
- [Snippet files](#snippet-files)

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
- A snippet with parameters is not inserted yet: the form that fills them is not part of
  this version.
- Snippets are not added to the recent actions of the palette.

The snippets offered are the ones of the current directory of the active pane. They are
read again each time the palette opens.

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
