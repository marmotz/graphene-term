//! Placement of rasterized glyphs in the glyph atlas (pure, no GPU access).
//!
//! The atlas has two square pages: one for alpha masks (`R8Unorm`) and one for color
//! glyphs such as emoji (`Rgba8Unorm`). Each page is filled by a shelf allocator: glyphs
//! are packed left to right on horizontal shelves, a new shelf opening below the last
//! one when no existing shelf fits. Nothing is ever freed: when a page is full, the
//! owner resets the whole atlas and drops its glyph cache (rare, a terminal draws few
//! distinct glyphs).

/// Empty pixels kept around each glyph so linear sampling never bleeds a neighbor in.
const GUTTER: u32 = 1;

/// Page of the atlas holding a glyph, which also tells how its pixels are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    /// 8-bit alpha mask, tinted with the cell color (`R8Unorm`).
    Mask,
    /// 32-bit RGBA bitmap drawn as is (`Rgba8Unorm`).
    Color,
}

impl Page {
    /// Bytes per pixel of the page texture.
    pub fn bytes_per_pixel(self) -> u32 {
        match self {
            Page::Mask => 1,
            Page::Color => 4,
        }
    }
}

/// Pixel rectangle of a glyph inside its page, gutter excluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
struct Shelf {
    y: u32,
    height: u32,
    /// First free column.
    next_x: u32,
}

/// Shelf allocator of one square page.
#[derive(Debug, Clone)]
pub struct ShelfAllocator {
    size: u32,
    shelves: Vec<Shelf>,
    /// First row below the last shelf.
    next_y: u32,
}

impl ShelfAllocator {
    pub fn new(size: u32) -> Self {
        Self {
            size,
            shelves: Vec::new(),
            next_y: 0,
        }
    }

    /// Side of the page, in pixels.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// Reserves a `width` x `height` region. `None` when the page has no room left.
    pub fn allocate(&mut self, width: u32, height: u32) -> Option<Region> {
        let (w, h) = (width + 2 * GUTTER, height + 2 * GUTTER);
        if w > self.size || h > self.size {
            return None;
        }
        // Best fit: the lowest shelf tall enough that still has room, so tall shelves
        // are not wasted on small glyphs.
        let best = self
            .shelves
            .iter_mut()
            .filter(|shelf| shelf.height >= h && self.size - shelf.next_x >= w)
            .min_by_key(|shelf| shelf.height);
        let shelf = match best {
            Some(shelf) => shelf,
            None => {
                if self.size - self.next_y < h {
                    return None;
                }
                let index = self.shelves.len();
                self.shelves.push(Shelf {
                    y: self.next_y,
                    height: h,
                    next_x: 0,
                });
                self.next_y += h;
                &mut self.shelves[index]
            }
        };
        let region = Region {
            x: shelf.next_x + GUTTER,
            y: shelf.y + GUTTER,
            width,
            height,
        };
        shelf.next_x += w;
        Some(region)
    }

    /// Frees every region.
    pub fn reset(&mut self) {
        self.shelves.clear();
        self.next_y = 0;
    }
}

/// The two pages of the glyph atlas.
#[derive(Debug, Clone)]
pub struct Atlas {
    mask: ShelfAllocator,
    color: ShelfAllocator,
}

impl Atlas {
    /// Creates an atlas whose pages are `size` x `size` pixels.
    pub fn new(size: u32) -> Self {
        Self {
            mask: ShelfAllocator::new(size),
            color: ShelfAllocator::new(size),
        }
    }

    /// Side of each page, in pixels.
    pub fn size(&self) -> u32 {
        self.mask.size()
    }

    /// Reserves a region on `page`. `None` when that page is full.
    pub fn allocate(&mut self, page: Page, width: u32, height: u32) -> Option<Region> {
        match page {
            Page::Mask => self.mask.allocate(width, height),
            Page::Color => self.color.allocate(width, height),
        }
    }

    /// Frees every region of both pages.
    pub fn reset(&mut self) {
        self.mask.reset();
        self.color.reset();
    }
}

#[cfg(test)]
mod tests;
