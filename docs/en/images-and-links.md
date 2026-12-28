[Français](../fr/images-and-links.md) · [Español](../es/images-and-links.md) · [Deutsch](../de/images-and-links.md) · [Italiano](../it/images-and-links.md)

# Images and links

The application shortcuts on this page are those of Linux. On macOS they use `Cmd`: see [macOS shortcuts](keybindings.md#macos-shortcuts).

- [Inline images](#inline-images)
- [Clickable links](#clickable-links)
- [File paths](#file-paths)

## Inline images

Programs can draw images right in the terminal. Graphene supports the two common
formats:

- the **kitty graphics protocol**, still images and animations, including the
  placeholder mode used by `tmux` and some editors;
- **sixel** images.

To try it, use a program that supports either format, such as `chafa` or `img2sixel`
(libsixel):

```bash
chafa picture.png
img2sixel picture.png
```

How images behave:

- An image sits in the text like a block of characters: it scrolls with the output,
  stays in the history, and is erased when the program clears that part of the screen.
- Text printed over an image replaces that part of it.
- Zooming the font (`Ctrl+=` / `Ctrl+-`) resizes images with the text.
- Making the window narrower can cut an image; widening it back restores it.
- Each pane keeps up to 256 MiB of image data. A very large image or animation over
  that limit is refused.
- Selecting and copying a part of the screen holding one image also copies the image
  (see [Selection and clipboard](selection-and-clipboard.md#what-gets-copied)).

## Clickable links

Graphene makes two kinds of links clickable:

- **links set by programs**, which mark a piece of text as a link (the OSC 8 escape
  sequence; `ls --hyperlink`, `gcc`, `systemd` tools and others can emit them);
- **URLs detected in the text**, starting with `http://`, `https://`, `file:` or
  `mailto:`. Punctuation right after a URL (a final period, a closing quote or bracket)
  is left out of it.

A link under the mouse pointer is underlined.

| Do this                                    | With                                             |
|--------------------------------------------|--------------------------------------------------|
| Open a link                                | Click it (without moving the mouse)              |
| Open a link where a program uses the mouse | `Ctrl` + click (`Cmd` on macOS)                  |
| Select text inside a link                  | Drag, double or triple click, or `Shift` + click |

Links open with your desktop's default application for them: your browser for web
links, your mail program for `mailto:`. A `file:` link to a file opens like a
[file path](#file-paths); one to a folder opens in your file manager.

For safety, a program cannot make a click do anything it likes:

- `http`, `https`, `mailto` and `file` links open directly;
- a link set by a program with any other scheme (`ssh:`, `vscode:`...) asks first. The
  box shows the whole address, over several lines if needed, a very long one with its
  middle cut out. Blanks and every character outside plain ASCII are written `%XX`, so
  that none passes for another; the address opened is the original one. **Cancel** has
  the focus: click **Open**, or press `Tab` then `Enter`;
- an address without a scheme is never opened;
- a `file://` link naming another machine (`file://other-host/...`) is not opened: only
  files on your own machine are.

Detected URLs are limited to the four schemes above.

In the output of another machine (an SSH session, or the block of an
[integrated `ssh`](command-blocks.md#ssh-sessions)), a `file:` link is not a link at all:
it would open a file of your machine chosen by the other one. Other links work there.

## File paths

The path of an existing file shown in the output, such as `src/main.rs:12:5` in the
message of a compiler, a linter, a test or `grep -n`, is clickable too: it is underlined
under the pointer and opens at its line. The same clicks as for links apply.

- A path with or without `:line` or `:line:column` is recognized. Folders are not.
- A relative path is looked up in the folder the command started in, then in the folder
  it ended in (for `cd x && make`). Without the
  [shell integration](command-blocks.md#shell-integration), in the current folder of the
  shell.
- A path with spaces is recognized between quotes, or with its spaces escaped by `\`.
- Nothing is detected in an SSH session (`ssh`, `mosh`...), where the path names a file
  of another machine, nor in the command line you are typing. The same goes for what
  the [integrated `ssh`](command-blocks.md#ssh-sessions) prints in its own block, such as
  the welcome message of the host, even when you start it through an alias.
- Other forms such as `file(12,5)` open the file without going to the line.

Graphene chooses the application in this order, for paths and `file:` links:

1. your rule for the extension of the file (see [configuration](configuration.md#links));
2. for a file that is not text (image, PDF, archive): the default application of your
   desktop;
3. for a text file: `$VISUAL`, else `$EDITOR`, as set in the shell of the pane;
4. with neither: the default application of your desktop, without going to the line.

Editors with their own window (VS Code, Zed, JetBrains, Kate, Sublime Text, Emacs...)
start by themselves. Other editors (Vim, Neovim, nano, Helix, micro, Kakoune...) open in
a new pane, to the right of a wide pane or below a tall one. When the pane is too small,
the other side is tried, then a new tab. The pane closes when the editor ends, and closing
it asks for confirmation like any running program. To turn the detection off, set
[`links.file_paths`](configuration.md#links) to `false`. You can also switch it off, and edit the rules, in the **Links** section of the settings.
