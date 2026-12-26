//! Terminal graphics: kitty graphics protocol and sixel.
//!
//! `vte` 0.15 drops APC strings and `alacritty_terminal` only logs DCS, so the image
//! sequences are cut out of the PTY stream by [`sequence::Splitter`] before parsing and
//! handed to a [`Handler`] with the `Term` lock held.
//!
//! Images live in an [`ImageStore`] per terminal and are anchored in the grid by
//! placeholder cells ([`place`]), which the renderer draws the images over.

mod diacritics;
pub mod kitty;
pub mod placeholder;
pub mod sequence;
pub mod sixel;
pub mod store;

use std::sync::{Arc, Mutex};

use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::Term;
use log::debug;

use self::kitty::DEFAULT_CELL;

pub use placeholder::{CursorMove, ImageCell, erase, place};
pub use store::{
    AnimationState, DEFAULT_GAP, ImageStore, Pixels, Placement, PlacementKind, SourceRect,
};

/// An image sequence cut out of the PTY stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Image {
    /// Payload of `ESC _ G ... ESC \`, without the leading `G`.
    Kitty(Vec<u8>),
    /// Body of a sixel DCS `ESC P <params> q ... ESC \`: params, `q` and data.
    Sixel(Vec<u8>),
}

/// Receives the image sequences and full resets of the PTY stream, in stream order,
/// with the `Term` lock held and the bytes before them already applied to `term`.
pub trait Handler {
    /// An image sequence, at the current cursor position of `term`.
    fn image<L: EventListener>(&mut self, term: &mut Term<L>, image: Image);

    /// A full reset (`ESC c`) was applied to `term`.
    fn reset<L: EventListener>(&mut self, term: &mut Term<L>);
}

/// The handler of a terminal's PTY loop: runs the kitty commands against its
/// [`ImageStore`] and keeps their replies for the PTY, and places the sixel images.
#[derive(Debug, Clone)]
pub struct StoreHandler {
    store: Arc<Mutex<ImageStore>>,
    kitty: kitty::Kitty,
    /// Replies to write to the PTY, in order.
    replies: Vec<u8>,
    /// The last kitty sequence handled, rewritten in line (see [`Inline`]).
    inline: Option<Inline>,
    /// Pixel size of a cell, to size the sixel images in cells.
    cell_width: u32,
    cell_height: u32,
}

/// A kitty sequence sent by temporary file or shared memory, rewritten in line (see
/// [`StoreHandler::set_inline_media`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inline {
    /// Length of the payload replaced, without the leading `G`.
    pub replaced: usize,
    /// The in-line payload, without the leading `G`.
    pub payload: Vec<u8>,
}

/// Placement id of every sixel image: each sixel is its own image with one placement.
pub const SIXEL_PLACEMENT: u32 = 1;

impl StoreHandler {
    pub fn new(store: Arc<Mutex<ImageStore>>) -> Self {
        Self {
            store,
            kitty: kitty::Kitty::new(),
            replies: Vec::new(),
            inline: None,
            cell_width: DEFAULT_CELL.0,
            cell_height: DEFAULT_CELL.1,
        }
    }

    /// Pixel size of a cell, to size the images placed without a cell count. Zero sizes
    /// are ignored.
    pub fn set_cell_size(&mut self, width: u16, height: u16) {
        let (width, height) = (u32::from(width), u32::from(height));
        self.kitty.set_cell_size(width, height);
        if width > 0 && height > 0 {
            self.cell_width = width;
            self.cell_height = height;
        }
    }

    /// Decodes a sixel image and places it at the cursor of `term`, which ends on the
    /// line below the image. The pixels are padded with transparent ones to whole cells,
    /// so the image keeps its pixel size, anchored at the top-left of its cells.
    fn sixel<L: EventListener>(&mut self, term: &mut Term<L>, body: &[u8]) {
        let Some(bitmap) = sixel::decode(body) else {
            debug!("sixel sequence without image ({} bytes)", body.len());
            return;
        };
        let cols = bitmap
            .width
            .div_ceil(self.cell_width)
            .min(placeholder::MAX_CELLS);
        let rows = bitmap
            .height
            .div_ceil(self.cell_height)
            .min(placeholder::MAX_CELLS);
        let Some(pixels) = pad(bitmap, cols * self.cell_width, rows * self.cell_height) else {
            return;
        };
        let mut store = lock(&self.store);
        let id = store.allocate_id();
        if store.insert(id, vec![pixels]).is_none() {
            debug!("sixel image of {cols}x{rows} cells refused by the store");
            return;
        }
        store.place(
            id,
            SIXEL_PLACEMENT,
            Placement {
                cols,
                rows,
                source: None,
                kind: PlacementKind::Internal,
                z: 0,
            },
        );
        place(term, id, SIXEL_PLACEMENT, cols, rows, CursorMove::Below);
    }

    /// Whether the kitty images sent by temporary file or shared memory are rewritten in
    /// line, for [`take_inline`](Self::take_inline).
    pub fn set_inline_media(&mut self, inline: bool) {
        self.kitty.set_inline_media(inline);
    }

    /// See [`set_inline_media`](Self::set_inline_media).
    pub fn inline_media(&self) -> bool {
        self.kitty.inline_media()
    }

    /// Whether the sources that reading an image deletes are left alone (see
    /// [`kitty::Kitty::set_keep_sources`]).
    pub fn set_keep_sources(&mut self, keep: bool) {
        self.kitty.set_keep_sources(keep);
    }

    /// The last kitty sequence handled, when it was rewritten in line.
    pub fn take_inline(&mut self) -> Option<Inline> {
        self.inline.take()
    }

    /// The replies to write to the PTY since the last call, `None` when there is none.
    pub fn take_replies(&mut self) -> Option<Vec<u8>> {
        (!self.replies.is_empty()).then(|| std::mem::take(&mut self.replies))
    }
}

/// `bitmap` in the top-left corner of a `width` x `height` transparent image, cropped
/// when larger.
fn pad(bitmap: sixel::Bitmap, width: u32, height: u32) -> Option<Arc<Pixels>> {
    if (width, height) == (bitmap.width, bitmap.height) {
        return Pixels::new(width, height, bitmap.rgba);
    }
    let mut rgba = vec![0u8; width as usize * height as usize * 4];
    let copy = bitmap.width.min(width) as usize * 4;
    for row in 0..bitmap.height.min(height) as usize {
        let from = row * bitmap.width as usize * 4;
        let to = row * width as usize * 4;
        rgba[to..to + copy].copy_from_slice(&bitmap.rgba[from..from + copy]);
    }
    Pixels::new(width, height, rgba)
}

/// Locks `store`, recovering it when a thread panicked while holding it: the store
/// stays consistent between calls.
pub fn lock(store: &Mutex<ImageStore>) -> std::sync::MutexGuard<'_, ImageStore> {
    store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Handler for StoreHandler {
    fn image<L: EventListener>(&mut self, term: &mut Term<L>, image: Image) {
        match image {
            Image::Kitty(payload) => {
                let mut store = lock(&self.store);
                if let Some(reply) = self.kitty.handle(term, &mut store, &payload) {
                    self.replies.extend_from_slice(&reply);
                }
                self.inline = self.kitty.take_inline().map(|inline| Inline {
                    replaced: payload.len(),
                    payload: inline,
                });
            }
            Image::Sixel(body) => self.sixel(term, &body),
        }
    }

    /// A full reset cleared the grid: no cell shows an image any more.
    fn reset<L: EventListener>(&mut self, _term: &mut Term<L>) {
        lock(&self.store).clear();
        self.kitty.reset();
    }
}

/// Helpers for the tests of the images sent by file.
#[cfg(test)]
pub mod testing;

#[cfg(test)]
mod tests;
