[Français](../fr/snippet-editor.md) · [Español](../es/snippet-editor.md) · [Deutsch](../de/snippet-editor.md) · [Italiano](../it/snippet-editor.md)

# Snippet editor

The **Snippets** section of the [settings window](configuration.md#settings-window) creates and
edits the [snippet](snippets.md) files, so you never have to write TOML by hand. Open it
with `Ctrl+,`, then click **Snippets** in the sidebar.

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

- [The location](#the-location)
- [Adding locations](#adding-locations)
- [Categories and snippets](#categories-and-snippets)
- [Searching](#searching)
- [The snippet form](#the-snippet-form)
- [Parameters](#parameters)
- [Warnings](#warnings)
- [A complete example](#a-complete-example)

## The location

Under the switch, a selector chooses the location whose snippets you see, in the order
Graphene reads them:

1. **Global snippets**, the global folder (`snippets/` in the [configuration directory](configuration.md#file-locations));
2. **Current folder:** followed by the path of the current directory of the active pane;
3. **Project** followed by its folder name, for each project found from the current
   directory of every pane of the window;
4. the folders you added, named after their folder.

Two locations with the same name show their path next to it. The path of the chosen
location is shown under the selector, with **Remove** when you added it.

**Global snippets** is the location shown when the section opens. Choose **Current folder**
to keep snippets with the directory you are working in: `.graphene/snippets/` does not
have to exist, it is created with the first snippet or category. The entry follows the
active pane while the settings are open, so changing directory or pane changes the
snippets you see. While you type a snippet or a name, move a category or confirm a
deletion, the section stays on the folder you started in. A folder inside a project is
offered too, beside the project itself. The entry is not there when the current directory
is already a location of its own (the global folder, or a folder of snippets you added),
or when the active pane has no local directory.

Under it come a search field and the buttons **New category** and **New snippet**, then
the tree: each category is a header that lists its snippets (the name, the first line of
the command, **Edit** and **Delete**), and the snippets that are in no category are
under **No category**. Files are never shown: a category is a folder, and each snippet is
stored in its own file.

The tree is read when the section opens and again after each change you make. If you edit
a file by hand while the section is open, change something here or reopen the section to
see it.

**Load the snippets of projects**, at the top, is the `snippets.project` setting: it
turns the `.graphene/snippets/` folders on or off.

## Adding locations

**Add a location** opens a field that takes the path of a folder; `~` stands for your home
folder. The folder must exist. A folder that contains `.graphene/snippets/` is added as a
project, any other one as a folder of snippets. It is written to `snippets.folders`.

The **Remove** button of an added location takes it out of the list and leaves its files
alone.

## Categories and snippets

A category is a folder of the location, and it can hold other categories. Each one has
its own buttons:

- **New snippet**, to write a snippet in that category;
- **Subcategory**, to create a category inside it;
- **Rename**;
- **Move**, to put it, with everything it holds, in another category or at the root of
  the location. It is not offered when there is nowhere to go, and it is refused when the
  destination already has a category of that name;
- **Delete**.

**New category**, next to the search field, creates a category at the root of the
location. A snippet has **Edit** and **Delete**.

A new category asks for a name first: a name without a slash, not used yet in that place.
A snippet name is unique in the whole location, whatever its category.

A deletion asks to confirm. Deleting a category deletes everything in it, and deleting a
snippet deletes its file. None of this can be undone.

## Searching

The search field filters the tree on the name, the command, the description and the tags
of the snippets, without regard to case. While you search, the categories without a
result are hidden and the others are open.

## The snippet form

**New snippet** and **Edit** open the form: in place of the snippet for **Edit**, at the
end of the category (or of **No category**) for a new one. **Save** writes the file,
keeping its comments and layout, and sets `updated` to today's date. **Cancel**, or
`Escape`, closes the form without writing anything.

| Field | What to enter |
|---|---|
| Name | The name shown in the command palette. Unique in its location. |
| Category | **No category**, or a category of the location, written as `docker / compose`. Choosing another one moves the snippet. |
| Command | The text to insert. Press `Enter` for a new line: a command on several lines is inserted as is. Write `{{name}}` where a value is asked for. |
| Description | A sentence shown next to the name, and searched with it. |
| Parameters | One line per parameter found in the command: see below. |

**Advanced options**, folded by default, hold the optional fields: the tags (words
separated by commas, to find the snippet by topic), and the author, the URL and the
e-mail, which say who wrote the snippet and where to reach them, useful for a shared
folder.

A new snippet is saved in its own file, named after it, in the folder of its category. A
snippet that lives in a file written by hand with several snippets is edited in place,
and the others are left alone.

## Parameters

A parameter is a name between double braces in the command, such as `{{container}}`.
The form lists them as you type the command, so you do not declare them yourself. For
each one you can set:

- a **default value**, selected in the [popup that asks for the values](snippets.md#filling-the-parameters)
  when you insert the snippet, so `Enter` accepts it;
- a **help text**, shown under the field in that form.

A name uses letters, digits, `_` and `-`, and does not start with a digit. Spaces around
the name are allowed (`{{ container }}`). The same name used twice is asked once.
Anything else between double braces stays as text.

## Warnings

Under the tree, a block lists what is wrong in the files of the location, one line each
with the path of the file. It is the only place where a file name shows, since a file that
cannot be read has no snippet to show:

- a syntax error: the file is skipped until you fix it;
- a snippet without a `name`, which is ignored;
- a name that an earlier file of the same location already defines: this snippet is
  ignored;
- a parameter declared in the file (a default or a help text) and not used in the command.

Errors of reading are also written to the [log](configuration.md#logs).

## A complete example

To save a command that opens a shell in a container:

1. Click **New category** and name it `docker`.
2. Click **New snippet** on the `docker` category.
3. Enter the name `Shell in a container`.
4. Enter the command `docker exec -it {{container}} {{shell}}`. The two parameters
   appear below.
5. Give `shell` the default value `sh`, and `container` the help text `Name or id`.
6. Click **Save**.

Then open the command palette with `Ctrl+Shift+S`, pick the snippet, fill the container
and press `Enter`: the command is inserted at the prompt, not run.
