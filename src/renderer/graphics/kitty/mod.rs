//! Kitty graphics protocol, still images and animations:
//! <https://sw.kovidgoyal.net/kitty/graphics-protocol/>.
//!
//! [`parse`], [`load`] and [`decode`] turn a sequence into pixels. [`Kitty`] runs the
//! commands of one terminal against its grid and [`ImageStore`], and returns the reply
//! to write back to the PTY.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use log::debug;

use super::placeholder::{MAX_CELLS, on_screen};
use super::store::BUDGET;
use super::{
    AnimationState, CursorMove, DEFAULT_GAP, ImageStore, Pixels, Placement, PlacementKind,
    SourceRect, erase, place,
};

pub(crate) mod command;
mod decode;
mod media;
use self::command::{Command, Error, parse};
use self::decode::decode;
use self::media::{encode_inline, hide_reason, inline_payload, load};

/// Largest decoded payload, decompressed data or file read: the store budget.
const MAX_DATA: usize = BUDGET;

/// Largest base64 payload of a chunked transfer: the base64 size of [`MAX_DATA`].
const MAX_TRANSFER: usize = MAX_DATA / 3 * 4 + 4;

/// Largest placement id: placeholder cells carry it in a 24-bit color.
pub const MAX_PLACEMENT: u32 = 0x00ff_ffff;

/// Cell size used until the PTY loop is told the real one.
pub const DEFAULT_CELL: (u32, u32) = (8, 16);

/// Base64 as clients send it: padding optional.
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

/// A chunked transfer (`m=1`) waiting for its last chunk.
#[derive(Debug, Clone)]
struct Transfer {
    /// The command of the first chunk.
    command: Command,
    /// Base64 data of the chunks so far.
    data: Vec<u8>,
    /// The data went over [`MAX_TRANSFER`] and was dropped.
    too_big: bool,
}

/// Kitty graphics state of one terminal.
#[derive(Debug, Clone)]
pub struct Kitty {
    transfer: Option<Transfer>,
    /// Image id of the newest image of each image number (`I`).
    numbers: HashMap<u32, u32>,
    /// Next placement id to try for a direct placement without `p`.
    next_placement: u32,
    cell_width: u32,
    cell_height: u32,
    /// The in-line sequence of the images sent by temporary file or shared memory is kept
    /// for [`take_inline`](Self::take_inline).
    inline_media: bool,
    /// See [`set_keep_sources`](Self::set_keep_sources).
    keep_sources: bool,
    /// The command running is one of them.
    rewriting: bool,
    /// The base64 data it read, once decoded.
    encoded: Option<Vec<u8>>,
    /// The in-line payload of the last command, when it was rewritten.
    inline: Option<Vec<u8>>,
}

impl Default for Kitty {
    fn default() -> Self {
        Self::new()
    }
}

impl Kitty {
    pub fn new() -> Self {
        Self {
            transfer: None,
            numbers: HashMap::new(),
            next_placement: MAX_PLACEMENT,
            cell_width: DEFAULT_CELL.0,
            cell_height: DEFAULT_CELL.1,
            inline_media: false,
            keep_sources: false,
            rewriting: false,
            encoded: None,
            inline: None,
        }
    }

    /// Whether an image sent by temporary file or shared memory (`t=t`, `t=s`) is
    /// rewritten in line (`t=d`): the window of the multiplexing server keeps that form
    /// in the journal of the pane, since the source is gone when the journal is replayed.
    pub fn set_inline_media(&mut self, inline: bool) {
        self.inline_media = inline;
    }

    /// See [`set_inline_media`](Self::set_inline_media).
    pub fn inline_media(&self) -> bool {
        self.inline_media
    }

    /// Whether the temporary files and shared memory (`t=t`, `t=s`), which reading
    /// deletes, are left for another reader: their images then fail to load.
    pub fn set_keep_sources(&mut self, keep: bool) {
        self.keep_sources = keep;
    }

    /// The payload, sent in line, of the last command handled when it was rewritten (see
    /// [`set_inline_media`](Self::set_inline_media)).
    pub fn take_inline(&mut self) -> Option<Vec<u8>> {
        self.inline.take()
    }

    /// Pixel size of a cell, used to size placements without `c` or `r`. Zero sizes
    /// are ignored.
    pub fn set_cell_size(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.cell_width = width;
            self.cell_height = height;
        }
    }

    /// Forgets every transfer and image number (full reset).
    pub fn reset(&mut self) {
        self.transfer = None;
        self.numbers.clear();
    }

    /// Runs the command of a sequence payload (without the leading `G`) at the cursor of
    /// `term`. Returns the reply to write to the PTY, if any.
    pub fn handle<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        store: &mut ImageStore,
        payload: &[u8],
    ) -> Option<Vec<u8>> {
        let (command, data) = match parse(payload) {
            Ok(parsed) => parsed,
            Err(err) => {
                debug!("kitty graphics command dropped: {err}");
                self.transfer = None;
                return None;
            }
        };

        // While a chunked transfer runs, every command is one of its chunks: only `m`
        // (and `q`) matter.
        if let Some(mut transfer) = self.transfer.take() {
            if !transfer.too_big {
                if transfer.data.len() + data.len() > MAX_TRANSFER {
                    transfer.too_big = true;
                    transfer.data = Vec::new();
                } else {
                    transfer.data.extend_from_slice(data);
                }
            }
            if command.quiet != 0 {
                transfer.command.quiet = command.quiet;
            }
            if command.more {
                self.transfer = Some(transfer);
                return None;
            }
            if transfer.too_big {
                return reply(&transfer.command, Err(Error::too_big()));
            }
            return self.run(term, store, &transfer.command, &transfer.data);
        }

        if command.more {
            self.transfer = Some(Transfer {
                command,
                data: data.to_vec(),
                too_big: data.len() > MAX_TRANSFER,
            });
            return None;
        }
        self.rewriting = self.inline_media
            && matches!(command.medium, b't' | b's')
            && matches!(command.action, b't' | b'T' | b'f');
        let reply = self.run(term, store, &command, data);
        self.rewriting = false;
        if let Some(encoded) = self.encoded.take() {
            self.inline = Some(inline_payload(payload, &encoded));
        }
        reply
    }

    /// The pixels a command transmits. When they come from a file or shared memory, every
    /// failure gives the same error, and the data is kept for
    /// [`take_inline`](Self::take_inline) while a command is rewritten.
    fn load_pixels(&mut self, command: &Command, data: &[u8]) -> Result<Arc<Pixels>, Error> {
        if self.keep_sources && matches!(command.medium, b't' | b's') {
            return Err(Error::unreadable());
        }
        let bytes = load(command, data)?;
        if command.medium == b'd' {
            return decode(command, bytes);
        }
        let encoded = if self.rewriting {
            encode_inline(&bytes)
        } else {
            None
        };
        let pixels = decode(command, bytes).map_err(|err| hide_reason(&err))?;
        self.encoded = encoded;
        Ok(pixels)
    }

    fn run<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        store: &mut ImageStore,
        command: &Command,
        data: &[u8],
    ) -> Option<Vec<u8>> {
        match command.action {
            b't' | b'T' | b'q' => reply(command, self.transmit(term, store, command, data)),
            b'p' => reply(command, self.put(term, store, command)),
            b'd' => {
                self.delete(term, store, command);
                None
            }
            b'f' => reply(command, self.frame(store, command, data)),
            b'c' => reply(command, self.compose(store, command)),
            // Like kitty, only errors are replied to an animation control.
            b'a' => match self.control(store, command) {
                Ok(_) => None,
                Err(err) => reply(command, Err(err)),
            },
            other => reply(
                command,
                Err(Error::invalid(format!("unknown action: {}", other as char))),
            ),
        }
    }

    /// `a=t`, `a=T`, `a=q`. Returns the image id.
    fn transmit<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        store: &mut ImageStore,
        command: &Command,
        data: &[u8],
    ) -> Result<u32, Error> {
        if command.id != 0 && command.number != 0 {
            return Err(Error::invalid("i and I cannot be used together"));
        }
        let pixels = self.load_pixels(command, data)?;
        if command.action == b'q' {
            return Ok(command.id);
        }
        let id = match command.id {
            0 => store.allocate_id(),
            id => id,
        };
        // A new image replaces the one of the same id, and its placements leave the
        // screen.
        let old = internal_placements(store, id);
        if store.insert(id, vec![pixels]).is_none() {
            return Err(Error::too_big());
        }
        for placement in old {
            erase(term, id, Some(placement));
        }
        if command.number != 0 {
            self.numbers.insert(command.number, id);
        }
        if command.action == b'T' {
            self.place(term, store, command, id)?;
        }
        Ok(id)
    }

    /// `a=p`. Returns the image id.
    fn put<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        store: &mut ImageStore,
        command: &Command,
    ) -> Result<u32, Error> {
        let id = self.image_id(command)?;
        self.place(term, store, command, id)?;
        Ok(id)
    }

    /// The image a command names, by id (`i`) or number (`I`).
    fn image_id(&self, command: &Command) -> Result<u32, Error> {
        if command.id != 0 && command.number != 0 {
            return Err(Error::invalid("i and I cannot be used together"));
        }
        match (command.id, command.number) {
            (0, 0) => Err(Error::invalid("no image id (i or I)")),
            (0, number) => self
                .numbers
                .get(&number)
                .copied()
                .ok_or_else(|| Error::new("ENOENT", format!("no image with number {number}"))),
            (id, _) => Ok(id),
        }
    }

    /// `a=f`: adds a frame to an image, or edits one (`r`). The data covers a
    /// rectangle at `x`, `y` (the whole image by default), drawn over the base frame
    /// `c`, or a `Y` background. Returns the image id.
    fn frame(
        &mut self,
        store: &mut ImageStore,
        command: &Command,
        data: &[u8],
    ) -> Result<u32, Error> {
        let id = self.image_id(command)?;
        let image = store.get(id).ok_or_else(|| no_image(id))?;
        let root = image.frames[0].clone();
        let frame_of = |number: u32| {
            image
                .frames
                .get(number as usize - 1)
                .cloned()
                .ok_or_else(|| no_frame(number))
        };
        let edited = (command.rows != 0)
            .then(|| frame_of(command.rows))
            .transpose()?;
        let base = (command.cols != 0)
            .then(|| frame_of(command.cols))
            .transpose()?;

        let mut format = command.clone();
        if format.width == 0 && format.height == 0 {
            format.width = root.width;
            format.height = root.height;
        }
        let rect = self.load_pixels(&format, data)?;
        let mut canvas = match edited.or(base) {
            Some(frame) => frame.rgba.clone(),
            None => command
                .big_y
                .to_be_bytes()
                .repeat(root.width as usize * root.height as usize),
        };
        blit(
            &mut canvas,
            root.width,
            root.height,
            &rect,
            SourceRect {
                x: 0,
                y: 0,
                width: rect.width,
                height: rect.height,
            },
            (command.x, command.y),
            command.big_x == 1,
        );
        let pixels = Pixels::new(root.width, root.height, canvas)
            .ok_or_else(|| Error::invalid("empty frame"))?;
        let gap = match command.z {
            0 => None,
            z => Some(u32::try_from(z).unwrap_or(0)),
        };
        let stored = match command.rows {
            0 => store
                .add_frame(id, pixels, gap.unwrap_or(DEFAULT_GAP))
                .is_some(),
            number => store.replace_frame(id, number as usize - 1, pixels, gap),
        };
        if !stored {
            return Err(Error::too_big());
        }
        Ok(id)
    }

    /// `a=c`: copies a `w` x `h` rectangle of frame `r`, at `X`, `Y`, onto frame `c` at
    /// `x`, `y`. Returns the image id.
    fn compose(&self, store: &mut ImageStore, command: &Command) -> Result<u32, Error> {
        let id = self.image_id(command)?;
        let image = store.get(id).ok_or_else(|| no_image(id))?;
        let frame_of = |number: u32| {
            number
                .checked_sub(1)
                .and_then(|index| image.frames.get(index as usize))
                .cloned()
                .ok_or_else(|| no_frame(number))
        };
        let source = frame_of(command.rows)?;
        let target = frame_of(command.cols)?;
        let (width, height) = (source.width, source.height);
        let w = if command.w == 0 { width } else { command.w };
        let h = if command.h == 0 { height } else { command.h };
        let fits = |x: u32, y: u32| {
            x.checked_add(w).is_some_and(|end| end <= width)
                && y.checked_add(h).is_some_and(|end| end <= height)
        };
        if !fits(command.big_x, command.big_y) || !fits(command.x, command.y) {
            return Err(Error::invalid("the rectangle is outside the frame"));
        }
        let overlaps = command.big_x < command.x + w
            && command.x < command.big_x + w
            && command.big_y < command.y + h
            && command.y < command.big_y + h;
        if command.rows == command.cols && overlaps {
            return Err(Error::invalid(
                "the source and destination rectangles overlap",
            ));
        }
        let mut canvas = target.rgba.clone();
        blit(
            &mut canvas,
            width,
            height,
            &source,
            SourceRect {
                x: command.big_x,
                y: command.big_y,
                width: w,
                height: h,
            },
            (command.x, command.y),
            command.keep_cursor,
        );
        let pixels =
            Pixels::new(width, height, canvas).ok_or_else(|| Error::invalid("empty frame"))?;
        if !store.replace_frame(id, command.cols as usize - 1, pixels, None) {
            return Err(Error::too_big());
        }
        Ok(id)
    }

    /// `a=a`: sets the gap of frame `r` (`z`), shows frame `c`, sets the loop count
    /// (`v`) and the state (`s`). Returns the image id.
    fn control(&self, store: &mut ImageStore, command: &Command) -> Result<u32, Error> {
        let id = self.image_id(command)?;
        if store.get(id).is_none() {
            return Err(no_image(id));
        }
        if command.rows != 0 && command.z != 0 {
            let gap = u32::try_from(command.z).unwrap_or(0);
            if !store.set_gap(id, command.rows as usize - 1, gap) {
                return Err(no_frame(command.rows));
            }
        }
        if command.cols != 0 && !store.set_current_frame(id, command.cols as usize - 1) {
            return Err(no_frame(command.cols));
        }
        let state = match command.width {
            1 => Some(AnimationState::Stopped),
            2 => Some(AnimationState::Loading),
            3 => Some(AnimationState::Running),
            _ => None,
        };
        let loops = (command.height != 0).then(|| command.height - 1);
        store.set_animation(id, state, loops);
        Ok(id)
    }

    /// Places image `id`: a virtual placement is only recorded, a direct one also
    /// writes its placeholder cells at the cursor.
    fn place<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        store: &mut ImageStore,
        command: &Command,
        id: u32,
    ) -> Result<(), Error> {
        if command.placement > MAX_PLACEMENT {
            return Err(Error::invalid(format!(
                "placement id above {MAX_PLACEMENT}"
            )));
        }
        let frame = store
            .get(id)
            .ok_or_else(|| Error::new("ENOENT", format!("no image with id {id}")))?
            .frame()
            .clone();
        let whole = command.x == 0 && command.y == 0 && command.w == 0 && command.h == 0;
        let source = SourceRect::resolve(
            Some(SourceRect {
                x: command.x,
                y: command.y,
                width: match command.w {
                    0 => frame.width.saturating_sub(command.x),
                    w => w,
                },
                height: match command.h {
                    0 => frame.height.saturating_sub(command.y),
                    h => h,
                },
            }),
            frame.width,
            frame.height,
        )
        .ok_or_else(|| Error::invalid("the source rectangle is outside the image"))?;
        let (cols, rows) = self.cell_box(command, source.width, source.height);
        let placement = Placement {
            cols,
            rows,
            source: (!whole).then_some(source),
            kind: if command.unicode {
                PlacementKind::Virtual
            } else {
                PlacementKind::Internal
            },
            z: command.z,
        };

        if command.unicode {
            store.place(id, command.placement, placement);
            return Ok(());
        }
        let placement_id = match command.placement {
            0 => self.allocate_placement(store, id),
            given => {
                if internal_placements(store, id).contains(&given) {
                    erase(term, id, Some(given));
                }
                given
            }
        };
        store.place(id, placement_id, placement);
        let cursor = if command.keep_cursor {
            CursorMove::Keep
        } else {
            CursorMove::After
        };
        place(term, id, placement_id, cols, rows, cursor);
        Ok(())
    }

    /// Columns and rows of a placement showing `width` x `height` pixels: `c` and `r`
    /// when given, the other one keeping the aspect ratio when only one is, else the
    /// cells the pixels cover.
    fn cell_box(&self, command: &Command, width: u32, height: u32) -> (u32, u32) {
        let (cell_w, cell_h) = (u64::from(self.cell_width), u64::from(self.cell_height));
        let (w, h) = (u64::from(width), u64::from(height));
        let (cols, rows) = match (u64::from(command.cols), u64::from(command.rows)) {
            (0, 0) => (w.div_ceil(cell_w), h.div_ceil(cell_h)),
            (cols, 0) => (cols, (cols * cell_w * h).div_ceil(w * cell_h)),
            (0, rows) => ((rows * cell_h * w).div_ceil(h * cell_w), rows),
            (cols, rows) => (cols, rows),
        };
        let clamp = |cells: u64| cells.clamp(1, u64::from(MAX_CELLS)) as u32;
        (clamp(cols), clamp(rows))
    }

    /// A placement id image `id` does not use, for a direct placement without `p`,
    /// counting down from [`MAX_PLACEMENT`].
    fn allocate_placement(&mut self, store: &ImageStore, id: u32) -> u32 {
        loop {
            let placement = self.next_placement;
            self.next_placement = match placement {
                1 => MAX_PLACEMENT,
                _ => placement - 1,
            };
            if store.placements_of(id).all(|(used, _)| used != placement) {
                return placement;
            }
        }
    }

    /// `a=d`. A lowercase `d` removes placements, an uppercase one also frees the images
    /// left without placement.
    fn delete<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        store: &mut ImageStore,
        command: &Command,
    ) {
        let free = command.delete.is_ascii_uppercase();
        // Images named by the command, freed even when they have no placement.
        let mut images = BTreeSet::new();
        let cell = |x: u32, y: u32| {
            Point::new(
                Line(y.saturating_sub(1) as i32),
                Column(x.saturating_sub(1) as usize),
            )
        };
        let targets: BTreeSet<(u32, u32)> = match command.delete.to_ascii_lowercase() {
            b'a' => on_screen(term, |_| true),
            b'i' | b'n' => {
                let id = match command.delete.to_ascii_lowercase() {
                    b'i' => Some(command.id).filter(|&id| id != 0),
                    _ => self.numbers.get(&command.number).copied(),
                };
                let Some(id) = id else {
                    return;
                };
                if command.placement == 0 {
                    images.insert(id);
                    store
                        .placements_of(id)
                        .map(|(placement, _)| (id, placement))
                        .collect()
                } else {
                    BTreeSet::from([(id, command.placement)])
                }
            }
            b'r' => {
                let range = command.x..=command.y;
                images.extend(store.ids().filter(|id| range.contains(id)));
                store
                    .placements()
                    .filter(|((id, _), _)| range.contains(id))
                    .map(|(key, _)| key)
                    .collect()
            }
            b'c' => {
                let cursor = term.grid().cursor.point;
                on_screen(term, |point| point == cursor)
            }
            b'p' => {
                let target = cell(command.x, command.y);
                on_screen(term, |point| point == target)
            }
            b'q' => {
                let target = cell(command.x, command.y);
                on_screen(term, |point| point == target)
                    .into_iter()
                    .filter(|&(id, placement)| z_of(store, id, placement) == Some(command.z))
                    .collect()
            }
            b'x' => {
                let column = cell(command.x, 1).column;
                on_screen(term, |point| point.column == column)
            }
            b'y' => {
                let line = cell(1, command.y).line;
                on_screen(term, |point| point.line == line)
            }
            b'z' => store
                .placements()
                .filter(|(_, placement)| placement.z == command.z)
                .map(|(key, _)| key)
                .collect(),
            b'f' => {
                self.delete_frame(store, command, free);
                return;
            }
            other => {
                debug!("unknown kitty deletion: {}", other as char);
                return;
            }
        };

        for &(id, placement) in &targets {
            let kind = store
                .placements_of(id)
                .find(|&(used, _)| used == placement)
                .map(|(_, value)| value.kind);
            // Cells of an image already gone from the store are erased too; the client
            // prints the cells of a virtual placement, they stay.
            if kind != Some(PlacementKind::Virtual) {
                erase(term, id, Some(placement));
            }
            store.remove_placement(id, placement);
            images.insert(id);
        }
        if free {
            for id in images {
                if store.placements_of(id).next().is_none() {
                    store.remove(id);
                    self.numbers.retain(|_, image| *image != id);
                }
            }
        }
    }
}

impl Kitty {
    /// `d=f`: removes frame `r` (clamped to the last one, the first when 0). The only
    /// frame left stays; with `d=F`, an image down to it and without placement is
    /// freed.
    fn delete_frame(&mut self, store: &mut ImageStore, command: &Command, free: bool) {
        let Ok(id) = self.image_id(command) else {
            return;
        };
        let Some(count) = store.get(id).map(|image| image.frames.len()) else {
            return;
        };
        let number = (command.rows as usize).clamp(1, count);
        let removed = store.remove_frame(id, number - 1);
        if !removed && free && store.placements_of(id).next().is_none() {
            store.remove(id);
            self.numbers.retain(|_, image| *image != id);
        }
    }
}

fn no_image(id: u32) -> Error {
    Error::new("ENOENT", format!("no image with id {id}"))
}

fn no_frame(number: u32) -> Error {
    Error::new("ENOENT", format!("no frame number {number}"))
}

/// Draws `rect` of `source` onto the `width` x `height` RGBA `canvas` with its top left
/// corner at `at`, clipped to the canvas: blended over it, or replacing it when
/// `overwrite`.
fn blit(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    source: &Pixels,
    rect: SourceRect,
    at: (u32, u32),
    overwrite: bool,
) {
    let Some(rect) = SourceRect::resolve(Some(rect), source.width, source.height) else {
        return;
    };
    let columns = rect.width.min(width.saturating_sub(at.0)) as usize;
    let rows = rect.height.min(height.saturating_sub(at.1));
    // Past the right edge: the offsets below would point outside the canvas.
    if columns == 0 {
        return;
    }
    for row in 0..rows {
        let from = (((rect.y + row) * source.width + rect.x) * 4) as usize;
        let to = (((at.1 + row) * width + at.0) * 4) as usize;
        let src = &source.rgba[from..from + columns * 4];
        let dst = &mut canvas[to..to + columns * 4];
        if overwrite {
            dst.copy_from_slice(src);
            continue;
        }
        for (dst, src) in dst
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(src.as_chunks::<4>().0)
        {
            blend(dst, src);
        }
    }
}

/// `src` over `dst`, straight alpha.
fn blend(dst: &mut [u8; 4], src: &[u8; 4]) {
    let (sa, da) = (u32::from(src[3]), u32::from(dst[3]));
    // Alphas scaled to 255 * 255.
    let dst_weight = da * (255 - sa);
    let out = sa * 255 + dst_weight;
    if out == 0 {
        *dst = [0; 4];
        return;
    }
    for channel in 0..3 {
        let value = u32::from(src[channel]) * sa * 255 + u32::from(dst[channel]) * dst_weight;
        dst[channel] = ((value + out / 2) / out) as u8;
    }
    dst[3] = ((out + 127) / 255) as u8;
}

/// Ids of the direct placements of image `id`.
fn internal_placements(store: &ImageStore, id: u32) -> Vec<u32> {
    store
        .placements_of(id)
        .filter(|(_, placement)| placement.kind == PlacementKind::Internal)
        .map(|(placement, _)| placement)
        .collect()
}

fn z_of(store: &ImageStore, id: u32, placement: u32) -> Option<i32> {
    store
        .placements_of(id)
        .find(|&(used, _)| used == placement)
        .map(|(_, value)| value.z)
}

/// The reply to a command: `ESC _ G i=..,I=..,p=..;OK ESC \` or the error, nothing when
/// the command names no image (`i` or `I`) or its `q` mutes it. The message is printable
/// ASCII only: the program in the foreground reads it as typed, so a line break taken
/// from the command would run as a shell command.
fn reply(command: &Command, result: Result<u32, Error>) -> Option<Vec<u8>> {
    if command.id == 0 && command.number == 0 {
        if let Err(err) = &result {
            debug!("kitty graphics command failed: {err}");
        }
        return None;
    }
    let (id, message) = match result {
        Ok(_) if command.quiet >= 1 => return None,
        Err(_) if command.quiet >= 2 => return None,
        Ok(id) => (id, "OK".to_owned()),
        Err(err) => (command.id, printable(&err.to_string())),
    };
    let mut keys = Vec::new();
    if id != 0 {
        keys.push(format!("i={id}"));
    }
    if command.number != 0 {
        keys.push(format!("I={}", command.number));
    }
    if command.placement != 0 {
        keys.push(format!("p={}", command.placement));
    }
    Some(format!("\x1b_G{};{message}\x1b\\", keys.join(",")).into_bytes())
}

/// `message` with every character but printable ASCII replaced by `?`.
fn printable(message: &str) -> String {
    message
        .chars()
        .map(|c| if matches!(c, ' '..='~') { c } else { '?' })
        .collect()
}

#[cfg(test)]
mod tests;
