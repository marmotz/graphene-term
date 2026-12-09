[Français](../fr/snippet-editor.md) · [Español](../es/snippet-editor.md) · [Deutsch](../de/snippet-editor.md) · [Italiano](../it/snippet-editor.md)

# Snippet editor

The **Snippets** section of the [settings tab](configuration.md#settings-tab) creates and
edits the [snippet](snippets.md) files, so you never have to write TOML by hand. Open it
with `Ctrl+,`, then click **Snippets** in the sidebar.

- [The tree](#the-tree)
- [Adding folders and projects](#adding-folders-and-projects)
- [Folders, files and snippets](#folders-files-and-snippets)
- [The snippet form](#the-snippet-form)
- [Parameters](#parameters)
- [Warnings](#warnings)
- [A complete example](#a-complete-example)

## The tree

Under the switch and the field that adds a folder, the section shows one box per place
where snippets live, in the order Graphene reads them:

1. the global folder (`snippets/` in the [configuration directory](configuration.md#file-locations));
2. the projects found from the current directory of every pane of the window;
3. the folders you added.

A box lists its folders, its files and, under each file, its snippets. The tree is read
when the section opens and again after each change you make. If you edit a file by hand
while the section is open, change something here or reopen the section to see it.

**Load the snippets of projects**, at the top, is the `snippets.project` setting: it
turns the `.graphene/snippets/` folders on or off.

## Adding folders and projects

**Add a folder** takes the path of a folder; `~` stands for your home folder. The folder
must exist. A folder that contains `.graphene/snippets/` is added as a project, any other
one as a folder of snippets. It is written to `snippets.folders`.

The **Remove** button of an added folder takes it out of the list and leaves its files
alone.

**Create .graphene/snippets in the current folder** shows when the current directory of
the active pane has no project folder yet. It creates the folder, ready for the snippets
you keep with that project.

## Folders, files and snippets

Each folder and each file has its own buttons:

- on a folder, **New folder**, **New file**, **Rename** and **Delete**;
- on a file, **New snippet**, **Rename** and **Delete**;
- on a snippet, **Edit** and **Delete**.

A new folder or file asks for a name first: a name without a slash, not used yet in that
place. File names get the `.toml` extension for you.

A deletion asks to confirm. Deleting a folder deletes everything in it, and deleting the
last snippet of a file deletes the file. None of this can be undone.

## The snippet form

**New snippet** and **Edit** open the form under the file. **Save** writes the file,
keeping its comments and layout, and sets `updated` to today's date. **Cancel**, or
`Escape`, closes the form without writing anything.

| Field | What to enter |
|---|---|
| Name | The name shown in the command palette. Unique in its file. |
| Command | The text to insert. Press `Enter` for a new line: a command on several lines is inserted as is. Write `{{name}}` where a value is asked for. |
| Description | A sentence shown next to the name, and searched with it. |
| Tags | Words separated by commas, to find the snippet by topic. |
| Author, URL, E-mail | Who wrote the snippet and where to reach them. Optional, useful for a shared folder. |
| Parameters | One line per parameter found in the command: see below. |

Adding a second snippet to a file that holds one turns it into a `[[snippets]]` file, the
first snippet keeping its name.

## Parameters

A parameter is a name between double braces in the command, such as `{{container}}`.
The form lists them as you type the command, so you do not declare them yourself. For
each one you can set:

- a **default value**, selected in the [form that asks for the values](snippets.md#filling-the-parameters)
  when you insert the snippet, so `Enter` accepts it;
- a **help text**, shown under the field in that form.

A name uses letters, digits, `_` and `-`, and does not start with a digit. Spaces around
the name are allowed (`{{ container }}`). The same name used twice is asked once.
Anything else between double braces stays as text.

## Warnings

Under a file, a line points out what is wrong:

- a syntax error: the file is skipped until you fix it;
- a snippet without a `name`, which is ignored;
- a name that an earlier file of the same box already defines: this snippet is ignored;
- a parameter declared in the file (a default or a help text) and not used in the command.

Errors of reading are also written to the [log](configuration.md#logs).

## A complete example

To save a command that opens a shell in a container:

1. Click **New file** on the global folder and name it `docker`.
2. Click **New snippet** on that file.
3. Enter the name `Shell in a container`.
4. Enter the command `docker exec -it {{container}} {{shell}}`. The two parameters
   appear below.
5. Give `shell` the default value `sh`, and `container` the help text `Name or id`.
6. Click **Save**.

Then open the command palette with `Ctrl+Shift+S`, pick the snippet, fill the container
and press `Enter`: the command is inserted at the prompt, not run.
