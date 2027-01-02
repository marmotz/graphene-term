# Rendering pipeline

Part of the [architecture](../architecture.md).

1. `Frame::capture` reads the rows given by `view::rows` from their source grid (frozen
   rows from their block's `Term`, live rows from the session's; colors overrides and
   cursor from the live `renderable_content()`, the selection of each grid) and
   produces one `FrameCell`
   per visible cell, plus one `RowDecoration` (hidden rows summary) per row and the
   block cards (`Frame::cards`, by `frame::marks`): character, final fg/bg (after DIM, INVERSE, HIDDEN, OSC overrides),
   bold/italic/underline/strikeout, wide-char spacer flag.
   The block cursor is baked into the cell colors; other shapes (beam, underline,
   hollow when unfocused) are returned separately. A placeholder cell (`U+10EEEE`, see
   "Images") becomes an image cell (`FrameCell::image`: image, placement, row, column)
   with no text and no background; `Frame::attach_images` then looks up each shown
   placement in the pane's `ImageStore` (`Frame::images`: box in cells, source rect,
   current frame pixels).
2. `scene::build` converts the frame into:
    - `under` rects: the card backgrounds (radius a quarter of a cell height) and
      status stripes (a sixth of a cell wide, at least 2 px, round ends), then the cell
      backgrounds, consecutive same-color cells merged, default background skipped (it
      is the clear color, so the card shows through); rows are placed at
      `GridLayout::row_top` of their view offset (`Frame::row_tops`, in half-lines);
    - image quads: one per run of image cells showing consecutive columns of one row of
      one placement; the image is scaled to fit its placement's box of cells, aspect
      ratio kept, centered, and each quad shows the part falling in its cells;
    - `over` rects: underline, strikeout, the fold chevrons (a bent stroke, SDF shape
      of the rect pipeline) and bookmark icons, non-block cursor;
    - glyph instances: one per drawn cell (spaces and wide-char spacers skipped),
      anchored at the cell origin, plus the fold summaries (one character per cell);
    - overlay rects and glyph instances at pixel positions (hint labels).
3. A pane in hint mode is not captured: its frame is the one taken on entry
   (`HintMode::base`) with `Frame::with_hints` over it, keyed by the mode's revision (the rest dimmed, the labels as `Frame::badges` drawn by the scene over the cells; the help strip is painted by `egui_layer::banner::hint_help`), so
   the screen stays still while the PTY goes on being read.
   While the presentation mode masks secrets, `renderer::frame::redact` replaces them by
   bullets in the captured frame: `FrameText::read` reads the logical lines of the source
   grids (with the lines around the view), `Redactor::frame` masks the cells, before
   `Frame::with_preedit` moves them. The hint mode reads the text with its frozen frame
   and masks a copy of it before its labels. Texts outside the grids (titles, palette,
   menus, tooltips, messages, notifications, comparison) go through the same `Redactor`
   (`ScreenMask`). The number of values it knows is part of `FrameKey`, and a redraw
   follows when it grows. The terminals are never changed.
4. `Session::redraw` captures one frame per pane shown by the active tab, through its
   `FrameCache`: a pane's frame is captured again only when its `FrameKey` changed (the
   pane's `Workspace::revision`, raised by every `pane_mut`/`panes_mut`, by `touch` for
   changes behind a lock or a cell, and for a pane with a pending redraw; the view rows,
   palette, focus, cursor blink phase, dimming, language and hovered link), and
   always while one of its fold chevrons animates. With `theme.minimum_contrast` on,
   `Frame::ensure_contrast` then corrects the text color of each cell against its
   background (`theme::contrast`), after selection, triggers, search, link and
   preedit: hidden text (`fg == bg`), U+2500-U+259F, U+E0B0-U+E0BF and images are
   left alone, exports and the interface too. The hint mode applies it to its frozen
   frame before `with_hints`, and the level is part of `FrameKey`. When the tab
   shows several panes, the inactive ones go through `Frame::dimmed(INACTIVE_PANE_DIM)`
   (every color mixed 30 % toward the background). The chrome under the rest of the
   interface is painted by egui from layouts computed without it (`egui_layer::tab_bar`,
   `pane_bar`, `tmux_card`, `search_bar`, in that order), so their heights still size the
   PTYs. `chrome::scene` gives the interface layer (`UiLayer`: rects only, the text of the
   interface being egui's) over it. The chrome holds the title bar of every pane
   (`chrome::pane_bar::PaneBarLayout`, one interface text line high plus 3 logical
   pixels above and below, lower than a tab, titled by `Workspace::pane_title`; filled with the terminal background of the
   pane, `PANE_BAR_TINT` of `ui.tab_active_text` mixed into it; its title in
   `ui.tab_active_text` for the active pane and `ui.tab_inactive_text` otherwise (pushed
   away from the bar when below a 4.5 contrast); a pane of the broadcast set has a bar filled with
   `ui.pane_broadcast` when active, with `INACTIVE_BROADCAST_BAR` of it mixed into
   `ui.tab_bar_background` otherwise, and its text starts with `»<count>`),
   the interface layer the dividers (`ui.pane_border`) and a 2 px border inside the active pane (`ui.palette_match`, the accent color) when
   the tab shows several panes, and the tab bar (`chrome::tab_bar::TabBarLayout`), always
   shown with the settings button first, on the edge of `tabs.position` (`TabBarPosition`): side by
   side along the top or bottom edge, stacked in a bar `TAB_MAX_WIDTH` wide (at most a
   third of the window) on the left or right. The panes area is the window minus the
   bar (`TabBarPosition::content_area`); each grid is centred in its pane under its
   title bar (`pane_bar::split`), and `Geometry::title_bar` adds the bar to the minimum
   pane height. A press goes to the first of: overlay, banner, tab bar, divider, pane
   bar, pane content; a press on a pane bar (`pane_bar::hit_at`, routed by
   `pane_bar::press_action`) is never reported to the application: `×` closes the pane,
   a right click opens the pane menu, a click on the title focuses the pane and a double
   click (a `ClickTracker<PaneId>`) toggles the zoom. A left press on the title also arms
   a `Drag::Pane` gesture, started once the pointer moves `pane_bar::PANE_DRAG_THRESHOLD`
   (4 logical pixels) away: the tab is unzoomed (`was_zoomed` remembered), the panes are
   laid out again,
   the pointer is `Grabbing`. Each move looks the target up with
   `workspace::drop::target` (a move `Workspace::can_move_pane` refuses is no target, nor
   the pane's own tab), and `chrome::scene::drop_highlight` draws its
   `workspace::drop::highlight` as one `ui.palette_match` rect at `DROP_HIGHLIGHT`
   opacity, after the tab bar and under the bubbles. Staying over another tab for
   `drop::TAB_HOVER_DELAY` shows it (`Session::pane_drag_tick`, a deadline of
   `about_to_wait`), the drag going on. The release runs `move_pane`, `swap_panes`,
   `move_pane_to_tab` or `move_pane_to_new_tab`; without target, a refused move,
   `Escape`, the window losing the focus or any pane closing cancels it: the pane gets
   the focus back in its tab, zoomed again when it was. While started, the drag takes
   every key (only `Escape` acts) and ignores the other buttons. The context menu, the
   dialogs, the command palette and the other boxes are drawn by egui, see below. The banners
   and the bubbles (`egui_layer::banner`, `egui_layer::bubbles`: tip, toasts, key hints,
   link tooltip) are painted by egui too, from layouts computed without it, which the
   mouse hits. The tooltip is left out while an overlay of egui is open.
5. `Renderer::render` builds the scene of each pane with its own `GridLayout`, resolves
   the glyph instances through the glyph cache (one group per pane, then the interface
   hint labels), uploads the newly rasterized glyphs, then draws
   in one pass: clear; for each pane, clipped to its rect by a scissor, `under` rects,
   images, glyphs, `over` rects; then over the whole window the interface rects, the interface
   the rects and glyphs of the hint labels. Colors are linearized when the surface
   format is sRGB. The egui frame is painted in three parts (`ContentStage`), each in a pass
   of its own: the chrome after the panes, under the interface rects, so that the active
   pane border and the drop highlight of a drag cover it; the bubbles after those rects
   and the hint labels (banners, tip, toasts, key hints); then the views, followed by what
   stays over them (help of the hint mode, its tip, link tooltip). While a modal box is
   open, the bubbles move into the views, on the layer `modal::beneath`, between the
   dimming and the box, so they stay readable. A window effect of scope `interface`
   covers the chrome and the bubbles, not the views.
6. With `effects.cursor`, the cursor effect is drawn after the panes and before the
   interface, in the same pass, with a viewport and scissor of the active pane and
   premultiplied alpha blending. `app::effects::Effects` gives it its uniform at each
   redraw from `EffectClock` (cursor cell of the captured frame, previous cell, ages of
   the last movement and key), and nothing when no animation runs, the window has no
   focus or `reduced_motion` is set. While one runs, `Session::effects_tick` (a deadline
   of `about_to_wait`) asks for a frame every monitor refresh period, then one last to
   clear it; at rest there is no deadline. The effect is not part of the `FrameKey`: the
   pane frames are not captured again. Every effect is a fragment function appended to
   `effects/effect.wgsl` (`fn effect(uv: vec2<f32>) -> vec4<f32>`).
   `glide` and `fade` draw the cursor themselves: their uniform is given at every redraw
   (still without a deadline at rest) and `scene::build` is told to leave the cursor
   rect of that pane out (`CursorPaint::Effect`). `fade` also keeps a block cursor baked
   in the frame while the blink hides it, and the scene shows it at the blink opacity.
   The `block` of the uniform, for user shaders, is the card of
   the captured frame holding the cursor line (`scene::card_rect`), the pane without one.
7. With a window effect (`effects.window`, or else the effect of the shown theme,
   `easter_eggs::window_effect`), `Layers::draw` goes through two textures of the size of
   the window, which exist only then. Pass A draws the scene into the first one up to the
   point of `effects.window_scope`: after the panes and the cursor effect (`terminal`),
   after the bubbles (`interface`) or after the views (`window`). Pass E copies it into
   the second one, then runs the effect over its zones (each pane for `terminal`, else the
   window), replacing the pixels, alpha included. The rest of the frame is drawn over the
   second texture, and pass F copies it to the surface or the X11 target (which may lack
   `COPY_DST`, hence a pass). Without a window effect, the frame is drawn straight into
   the target. The window prefix adds the scene and `sample_scene` to `effect.wgsl`. Only
   a user window shader is told the clock and the cursor (`Effects::window_frame`) and
   may be animated; `crt` and the theme effect are still and never wake the window up.

The interface text is drawn by egui. `renderer::glyphs` still measures it for the
layouts (`Renderer::ui_text_width`), in the font of each `UiFont` (`Chrome`:
`UI_FONT_SIZE`, 13 px, for the tab bar; `Palette`: `PALETTE_FONT_SIZE`, 16 px, for the
command palette) times the window scale factor, independent of the terminal font and its
zoom; `renderer/ui_text.rs` cuts a text too long with `…`.

## Banner

`renderer/banner.rs` holds the content of the banners and `BannerLayout`, which places
them in pixels (stacked by `BannerLayout::stack`, each shifted down by the height of the
ones above; the strip follows the grid cell, the texts are measured in the interface
font). `egui_layer::banner::banners` paints each with the colors of its `BannerTone`:
`ui.banner_background` and `ui.banner_text` for `Error`, `ui.palette_background` and
`ui.palette_text` for `Info` (every theme defines them, so no new theme key). They cover
the top of the window, over the panes. A layout gives the pixel rect of each action, and
`Session::banner_press` hit-tests every banner before starting a selection. The panes,
the tab bar and the help panel start under all of them (`BannerLayout::stack_height`). A
message too long for the window is cut with `…`, so that the actions stay in it.

The configuration banner shows the first error of `config.toml`, the theme and the profile
files, with the count of the others when there are several (`ErrorMsg::MoreConfigErrors`, a
plural), in the interface language; every error is also logged, in English. It is of tone
`Error`, and any click hides it, unless every error is an unknown key listed by the
settings (not one of a layout file): it is then of tone `Info`, says that the key is
ignored (`ErrorMsg::ConfigKeyIgnored`) and only its actions take a click (`ConfigAction`, run
from `Banner::config_press`): **View** asks for the settings window and hides it, "×" hides
it.

`Shown::all` returns the banners to stack, top to bottom: configuration errors, the one of
a window whose programs run in it rather than in the multiplexing server (`Shown::Local`,
closed by its "×"), then the one of a newer version installed (`Shown::Restart`), then the
update banner, which leaves out a release already installed (at most four, one per kind;
closing one leaves the others). When `config::runtime_dir_refusal` tells that the
runtime folder is refused (`Session.banners.runtime_refusal`), the `Shown::Local` one names the folder
and the reason (`TerminalMsg::LocalProgramsRefused`), the path last since the end is what a
narrow window cuts.

## Images

An image is anchored in the grid by placeholder cells, as kitty's Unicode placeholders:
`graphics::place` writes `U+10EEEE` at the cursor for each cell of the placement, the
image id in the foreground color (low 24 bits; its high byte in a third diacritic), the
placement id in the underline color, and the cell's row and column in the image as
combining diacritics (kitty's table, `renderer/graphics/diacritics.rs`). Rows go down from the
cursor line, scrolling at the bottom like text, and are clipped at the right edge. `Term`
then scrolls, erases, keeps in history and clears these cells like any other, and
`graphics::erase` blanks the cells of a deleted image or placement (screen and history).
A cell without a column diacritic continues its left neighbour (column + 1).

Kitty graphics (`renderer/graphics/kitty/`): a command is parsed from its control keys; a
chunked transfer (`m=1`) collects the base64 data of every chunk until `m=0` and runs the
first chunk's command (a later `q` applies to the reply). The data is base64 (padding
optional), or names a file (`t=f`, not under `/proc`, `/sys`, `/dev`), a temporary file
(`t=t`, only under the temp directory with `tty-graphics-protocol` in its path, deleted
after reading) or a POSIX shared memory object (`t=s`, unlinked after reading), with `S`
and `O` selecting a range. It is inflated when `o=z`, then decoded as PNG (`f=100`) or
raw RGB / RGBA (`f=24` / `f=32` with `s`, `v`). Every decoded or read size is capped at
the 256 MiB store budget.

The path of a file is resolved (symbolic links followed) and checked, then
`kitty::media::open_resolved` opens it one directory at a time with `openat` and
`O_NOFOLLOW`, and only a regular file. A temporary file is deleted with `unlinkat` from
the directory it was opened in. Whatever makes a file or shared memory object unusable,
its content included, is logged (`debug`) and replied as
`EBADF:Failed to read image file`
([why](../decisions.md#kitty-graphics-one-error-for-every-unusable-source)).

- `a=t` stores the image; `a=T` also places it; `a=q` decodes without storing. A client
  id `i` replaces the image of that id and erases its direct placements; an image
  number `I` gets a terminal id from the top of the 32-bit range, and `a=p` / `d=n` with
  `I` address the newest image of that number.
- `a=p` places an image. A direct placement writes its cells at the cursor through
  `graphics::place` (cursor after the image, kept with `C=1`); without `p` it gets its own
  placement id counting down from `0xFFFFFF`, so several unnamed placements of one image
  coexist, and a reused `p` erases the old cells. A virtual placement (`U=1`) is only
  recorded. Its box is `c` x `r`, the missing one keeping the aspect ratio, or the cells
  the source rectangle (`x`, `y`, `w`, `h`) covers.
- `a=d` removes placements (lowercase) or also frees the images left without placement
  (uppercase): all on screen (`a`), by id (`i`, with `p`), by number (`n`), at the cursor
  (`c`), at a cell (`p`, `q` with `z`), in a column (`x`) or row (`y`), by `z`, by id
  range (`r`). Position deletes scan the placeholder cells of the screen; the cells of a
  virtual placement, printed by the client, stay.
- A command naming an image (`i` or `I`) gets `ESC _ G i=..,I=..,p=..;OK ESC \` or
  `CODE:message` (`EINVAL`, `ENOENT`, `ENODATA`, `EFBIG`, `EBADF`), in printable ASCII
  only; `q=1` mutes `OK`, `q=2` mutes errors too.

Kitty animations: an image holds its frames, each with a gap in milliseconds (0 is a
gapless frame, skipped when playing; the root frame starts gapless, new frames get 40
ms), and is redrawn when its shown frame changes (generation).

- `a=f` adds a frame as large as the root frame, or edits frame `r`. Its data covers the
  rectangle at `x`, `y` (`s` x `v`, the whole image by default), drawn over the base
  frame `c`, or over the `Y` background color (`0xRRGGBBAA`, transparent by default):
  alpha blended, or overwriting with `X=1`. `z` sets the gap, negative for gapless, 0
  keeping the default (or an edited frame's gap). It replies like `a=t`.
- `a=a` sets the gap of frame `r` (`z`), shows frame `c`, the loop count `v` (1 forever,
  `n` plays `n - 1` loops) and the state `s`: 1 stops (and resets the loop counter), 2
  plays and waits on the last frame for more frames, 3 plays and loops. Only errors are
  replied, as kitty does.
- `a=c` copies the `w` x `h` rectangle (the whole frame by default) of frame `r` at `X`,
  `Y` onto frame `c` at `x`, `y`, blended or overwriting with `C=1`; a rectangle out of
  the frame, or overlapping itself within one frame, is `EINVAL`.
- `d=f` / `d=F` removes frame `r` (clamped to the last frame, the first when 0). The only
  frame left stays; `d=F` then frees the image if it has no placement.

Playback (`ImageStore::advance`, `next_frame_deadline`) only runs for images that play
(not stopped, several frames, some frame with a gap) and have a placement. When a loop
count runs out, the animation stops on the first frame. After a long pause (hidden pane,
sleep) playback resumes from the current time instead of replaying the missed frames.

Sixel (`renderer/graphics/sixel.rs`): the DCS body `<p1>;<p2>;<p3>q<data>` is decoded to RGBA with
1024 color registers (the first 16 start with the VT340 palette), `#Pc;1;H;L;S` (HLS, DEC
hue: 0 blue, 120 red, 240 green) and `#Pc;2;R;G;B` (percent) definitions, `!Pn` repeats,
`$` (back to column 0) and `-` (next band of 6 rows). Pixels are square (the aspect
ratio of `p1` and `"` is ignored, like xterm and foot). The image is as wide as the
raster attributes (`"Pan;Pad;Ph;Pv`) or the columns reached, and as high as the raster
or the painted rows; with `p2 = 1` unset pixels are transparent, otherwise they take
color register 0 and a filled image without raster keeps whole bands. Sides are capped
at 8192 px. `StoreHandler` stores each sixel as a new image (terminal-assigned id,
placement 1), padded with transparent pixels to whole cells of the current cell size so
it keeps its pixel size at the top-left of its box, and places it with
`graphics::place`, cursor on the line below the image at its first column. An image no
cell shows any more stays in the store until the budget evicts it.

The pixels live in the pane's `ImageStore` as `Pixels` (immutable RGBA, a process-wide
uid). `ImageRenderer` (`renderer/images.rs`) keys one texture on each uid: uploaded the
first time a frame is drawn (sRGB format on an sRGB target), dropped once no store holds
those pixels. Quads of the same texture are drawn in one call. A frame larger than the
GPU texture limit is not drawn.

## Glyphs

A cell holds one character, so nothing is shaped per frame. `Glyphs` (`glyphs.rs`)
resolves each `(char, bold, italic)` once per `GridFont` (face set and size), by shaping that single character with
`Shaping::Advanced` (font fallback included), rasterizes it once and places it in the
atlas (`atlas.rs`: an `R8Unorm` mask page and an RGBA color page for emoji).

A face set (`FaceSetId`) is a family, a line height, a letter spacing, a fallback list and the
family and style of the bold, italic and bold italic faces, registered by
`Glyphs::face_set` from what a pane changes of the configuration. The cell is
`ceil(size × line_height)` high and `max(1, advance + spacing)` wide, and each glyph is
moved by half the spacing of the columns it covers. The interface fonts keep their own
line height. A change of the configured font or of the window scale empties the registry:
an id is asked for again, not kept.

`Glyphs::face` resolves the family, weight and style of each `(set, bold, italic)`, cached.
A face with no family nor style of its own asks the family of the set for bold and italic.
A chosen one (`config::FaceChoices`) asks for the weight and style of the face of its family
closest to the chosen style, since cosmic-text passes over a named family without the exact
weight, and slants an upright face standing for an italic one. Cells are measured on the
regular face alone.

cosmic-text only takes a `'static` fallback list for the whole font system, so `Glyphs`
picks the family of the fallback list itself: when the requested face lacks a character, the
first family of the list whose closest face has it shapes it, asked at the weight and style
chosen for that face (with a synthetic slant for italics), else the system fallback applies. The
choice is cached by `(set, char, bold, italic)`. In a ligature run, these characters are
shaped alone and the stretches between them together.

Box drawing, block elements and Powerline separators (U+2500 to U+259F, U+E0B0 to
U+E0B3, `glyphs::is_builtin`) are not shaped: `glyphs/builtin.rs` draws their alpha mask at
the size of the cell, cached by `(char, width, height)` and dropped with the atlas. Bold,
italic and the letter spacing shift do not apply. `Glyphs::get_at` takes the left edge of
the cell and ends the mask where the next cell starts, so that with a fractional cell width
the masks tile without gap nor overlap. These characters stay out of the ligature runs.

`CellRenderer` (`cells.rs`) turns each glyph instance into one quad at the cell origin
plus the glyph placement, rounded to whole pixels, and copies the pixels of new glyphs
into the atlas textures. A glyph wider than its cell (fallback fonts, CJK, symbols)
overflows the cell instead of shifting the rest of the line. When the atlas is full it
is reset with the glyph cache, and the frame is resolved again.
