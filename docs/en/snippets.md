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
creates and edits the snippet files, so you never have to write TOML by hand. The tree is
read when the section opens and after each change you make.

- **Load the snippets of projects**, at the top, is the `snippets.project` setting.
- **Add a folder** takes the path of a folder (`~` stands for your home folder), which
  must exist. A folder that contains `.graphene/snippets/` is added as a project, any
  other as a folder of snippets; it is written to `snippets.folders`. The **Remove**
  button of its box takes it out of the list and leaves the files alone.
- **Create .graphene/snippets in the current folder** shows when the current directory
  of the active pane has no project folder yet.
- There is one box per root: the global folder, the projects found from the current
  directory of every pane of the window, then the added folders. A box shows its folders,
  its files and their snippets.
- On a folder or a file, buttons create a folder, a file or a snippet, and rename or delete
  it. A deletion asks to confirm; deleting a folder deletes everything in it, and deleting
  the last snippet of a file deletes the file.
- The snippet form has the name, the command (on several lines), the description, the tags
  (separated by commas), the author, the URL and the e-mail, then the parameters found in
  the command, each with a default value and a help text. **Save** writes the file, keeping
  its comments and layout, and sets `updated` to today's date. Adding a second snippet to a
  file that holds one rewrites it as `[[snippets]]`, the first snippet keeping its name.
  `Escape` closes the form.
- Under a file, a line points out what is wrong: a syntax error, a snippet without a
  `name`, a name that an earlier file of the root already defines (the snippet is ignored),
  a parameter that is declared and not used in the command.
