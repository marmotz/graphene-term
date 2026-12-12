//! Glyph cache of the terminal grid (CPU side, no GPU access).
//!
//! A terminal cell holds one character, so no shaping is needed per frame: each
//! `(char, bold, italic)` is resolved once by shaping that single character (font
//! fallback included). With ligatures, a run of cells is shaped once as a whole by
//! [`Glyphs::shape_run`], so that the font can substitute its glyphs. Either way each
//! glyph is rasterized once and placed in the [`Atlas`]. The pixels of newly placed
//! glyphs wait in [`Glyphs::take_uploads`] for the GPU side to copy them.
//!
//! [`Glyphs`] also owns the font system and the cell metrics, and the interface font:
//! interface text uses a sans-serif font at a fixed size per [`UiFont`], independent of
//! the terminal font and its zoom. Their glyphs share the cache and the atlas with the
//! grid's, under keys with `ui` set.

use std::collections::HashMap;
use std::rc::Rc;

use cosmic_text::{
    Attrs, AttrsOwned, Buffer, CacheKey, Family, FeatureTag, FontFeatures, FontSystem, Metrics,
    Shaping, Style, SwashCache, SwashContent, Weight, fontdb,
};

use super::atlas::{Atlas, Page, Region};
use crate::terminal::layout::CellSize;

/// Side of each atlas page, in pixels.
const ATLAS_SIZE: u32 = 1024;

/// Shaped runs kept by [`Glyphs::shape_run`] before its cache is dropped.
const MAX_CACHED_RUNS: usize = 8192;

/// Family of the test font, see [`Glyphs::with_test_font`].
#[cfg(test)]
pub(super) const TEST_FONT_FAMILY: &str = "JetBrains Mono";

/// Size of the interface font of the chrome (tab bar, dialog), in logical pixels.
pub const UI_FONT_SIZE: f32 = 13.0;

/// Size of the command palette's font, in logical pixels: larger than the chrome's, the
/// palette being read and typed in.
pub const PALETTE_FONT_SIZE: f32 = 16.0;

/// Interface font, by where its text is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiFont {
    /// Tab bar and dialog, at [`UI_FONT_SIZE`].
    Chrome,
    /// Command palette, at [`PALETTE_FONT_SIZE`].
    Palette,
    /// Fixed-width text drawn over the window (ASCII art), at [`PALETTE_FONT_SIZE`] in
    /// the grid's font family.
    Mono,
}

impl UiFont {
    /// Size of the font, in logical pixels.
    pub fn size(self) -> f32 {
        match self {
            Self::Chrome => UI_FONT_SIZE,
            Self::Palette | Self::Mono => PALETTE_FONT_SIZE,
        }
    }
}

/// Line height of a font of `font_size` pixels, for the grid and the interface alike.
fn line_height(font_size: f32) -> f32 {
    (font_size * 1.3).ceil()
}

/// Size of a grid font, in physical pixels. Stored as the bits of the `f32`, so that it
/// can key the caches: each size has its own metrics and glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GridSize(u32);

impl GridSize {
    /// Size of the keys of interface glyphs, whose size comes from their [`UiFont`].
    const UI: Self = Self(0);

    pub const fn new(pixels: f32) -> Self {
        Self(pixels.to_bits())
    }

    /// The size, in physical pixels.
    pub fn pixels(self) -> f32 {
        f32::from_bits(self.0)
    }
}

/// Index of a grid font family in [`Glyphs`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct FamilyId(u16);

impl FamilyId {
    /// The family of `config.toml`.
    pub const CONFIGURED: Self = Self(0);
}

/// A grid font: what its metrics and glyphs depend on, besides the style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GridFont {
    pub family: FamilyId,
    pub size: GridSize,
}

impl GridFont {
    /// Font of the keys of interface glyphs.
    const UI: Self = Self::new(GridSize::UI);

    /// The family of `config.toml` at `size`.
    pub const fn new(size: GridSize) -> Self {
        Self {
            family: FamilyId::CONFIGURED,
            size,
        }
    }
}

impl From<GridSize> for GridFont {
    fn from(size: GridSize) -> Self {
        Self::new(size)
    }
}

/// What a cell asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    pub c: char,
    pub bold: bool,
    pub italic: bool,
    /// Grid font; ignored, and normalized by [`Self::ui`], for the interface font.
    pub font: GridFont,
    /// Interface font (sans-serif) instead of the grid font.
    pub ui: Option<UiFont>,
}

impl GlyphKey {
    /// A character of the grid font `font`, in bold and/or italic.
    pub fn grid(c: char, font: impl Into<GridFont>, bold: bool, italic: bool) -> Self {
        Self {
            c,
            bold,
            italic,
            font: font.into(),
            ui: None,
        }
    }

    /// A character of the interface font `font`, regular.
    pub fn ui(font: UiFont, c: char) -> Self {
        Self {
            c,
            bold: false,
            italic: false,
            font: GridFont::UI,
            ui: Some(font),
        }
    }
}

/// A line of interface text shaped with the interface font: each character with its
/// x offset from the start of the line, and the width of the line.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiLine {
    pub glyphs: Vec<(f32, char)>,
    pub width: f32,
}

/// A rasterized glyph placed in the atlas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glyph {
    pub page: Page,
    pub region: Region,
    /// Offset of the bitmap from the cell origin (top-left corner), in pixels. A glyph
    /// wider than the cell overflows it instead of shifting its neighbors.
    pub left: i32,
    pub top: i32,
}

impl Glyph {
    /// The glyph moved by `offset` pixels.
    fn offset_by(self, [x, y]: [i32; 2]) -> Self {
        Self {
            left: self.left + x,
            top: self.top + y,
            ..self
        }
    }
}

/// A glyph of a run shaped by [`Glyphs::shape_run`], drawn from one of its cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunGlyph {
    /// Cell of the run the glyph is drawn from: the first character of its cluster. The
    /// other cells of the cluster draw nothing, the glyph overflowing on them.
    pub cell: u16,
    /// Glyph to rasterize, see [`Glyphs::raster`].
    pub raster: CacheKey,
    /// Offset of the pen from the cell origin, in pixels: baseline and positioning.
    pub offset: [i32; 2],
    /// Part of a ligature: its cluster covers several characters, or the font replaced
    /// the glyph the character has when shaped alone.
    pub ligated: bool,
}

/// Shaped runs of one `(size, bold, italic)` style, by text.
type RunCache = HashMap<Box<str>, Rc<[RunGlyph]>>;

/// A character shaped alone: the glyph to rasterize and the pen offset from the cell
/// origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shaped {
    raster: CacheKey,
    offset: [i32; 2],
}

/// Pixels of a newly placed glyph, to copy into `region` of the `page` texture. Rows are
/// tightly packed (`region.width * page.bytes_per_pixel()` bytes each).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    pub page: Page,
    pub region: Region,
    pub data: Vec<u8>,
}

/// The grid font: family and OpenType options.
#[derive(Debug, Clone, PartialEq)]
pub struct FontOptions {
    /// `None` uses the system monospace font.
    pub family: Option<String>,
    /// Shows the ligatures of the fonts that have some.
    pub ligatures: bool,
    /// OpenType features applied to the grid text, not to the interface text.
    pub features: FontFeatures,
}

impl Default for FontOptions {
    fn default() -> Self {
        Self {
            family: None,
            ligatures: true,
            features: FontFeatures::new(),
        }
    }
}

pub struct Glyphs {
    font_system: FontSystem,
    swash_cache: SwashCache,
    /// Grid font families by [`FamilyId`], the configured one first, then those the panes
    /// asked for. Names as given to the font system, see [`resolve_family`]; `None` uses
    /// cosmic-text's monospace lookup.
    families: Vec<Option<String>>,
    ligatures: bool,
    /// OpenType features of the grid text, see [`Self::grid_attrs`].
    features: FontFeatures,
    /// Size of the grid font everything but the panes uses (banner, geometry), see
    /// [`Self::cell_size`]. Always in `grids`.
    base: GridSize,
    /// Metrics and cell of each grid font used so far, measured on demand.
    grids: HashMap<GridFont, (Metrics, CellSize)>,
    /// Scale factor of the window, applied to the interface fonts.
    ui_scale: f32,
    /// Characters shaped alone; `None` when no font has a glyph for them.
    chars: HashMap<GlyphKey, Option<Shaped>>,
    /// Shaped runs of the grid, by `(font, bold, italic)` then text.
    runs: HashMap<(GridFont, bool, bool), RunCache>,
    /// Number of entries of `runs`.
    cached_runs: usize,
    /// Rasterized glyphs, shared by characters and runs; `None` for glyphs with nothing
    /// to draw (space, empty bitmap). Dropped with the atlas.
    raster: HashMap<CacheKey, Option<Glyph>>,
    atlas: Atlas,
    uploads: Vec<Upload>,
    /// Bumped each time the atlas is reset: glyphs obtained before are stale.
    generation: u64,
}

/// `attrs` in bold and/or italic.
fn styled(mut attrs: Attrs<'_>, bold: bool, italic: bool) -> Attrs<'_> {
    if bold {
        attrs = attrs.weight(Weight::BOLD);
    }
    if italic {
        attrs = attrs.style(Style::Italic);
    }
    attrs
}

fn family(name: &Option<String>) -> Family<'_> {
    match name {
        Some(name) => Family::Name(name),
        None => Family::Monospace,
    }
}

/// Family the interface font `font` is shaped with: sans-serif, or the grid family
/// `grid` for [`UiFont::Mono`].
fn ui_family(font: UiFont, grid: &Option<String>) -> Family<'_> {
    match font {
        UiFont::Chrome | UiFont::Palette => Family::SansSerif,
        UiFont::Mono => family(grid),
    }
}

/// Family to shape with: the configured one, else the system monospace family by name.
///
/// Shaping with [`Family::Monospace`] makes cosmic-text load every monospaced font of
/// the system (each mapped and parsed, ~20 MB with a hundred of them) as soon as a
/// character is missing from the default font, which happens on the first shaping.
/// A named family falls back through the script fallback lists instead, loading only
/// the fonts that actually cover the character. `None` when the system monospace family
/// is not installed, keeping cosmic-text's own lookup.
fn resolve_family(db: &fontdb::Database, configured: Option<String>) -> Option<String> {
    if configured.is_some() {
        return configured;
    }
    let name = db.family_name(&Family::Monospace);
    db.faces()
        .any(|face| face.families.iter().any(|(family, _)| family == name))
        .then(|| name.to_owned())
}

impl Glyphs {
    pub fn new(font: &FontOptions, font_size: f32) -> Self {
        Self::with_atlas_size(font, font_size, ATLAS_SIZE)
    }

    pub(super) fn with_atlas_size(font: &FontOptions, font_size: f32, atlas_size: u32) -> Self {
        Self::with_font_system(FontSystem::new(), font, font_size, atlas_size)
    }

    /// Glyphs whose font system only knows the test font, JetBrains Mono Regular
    /// (`tests/fixtures/fonts/`), so the tests do not depend on the system fonts. The
    /// family of `font` is ignored.
    #[cfg(test)]
    pub(super) fn with_test_font(font: &FontOptions, font_size: f32) -> Self {
        let mut db = fontdb::Database::new();
        db.load_font_file(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/fonts/JetBrainsMono-Regular.ttf"
        ))
        .expect("test font is vendored");
        let font_system = FontSystem::new_with_locale_and_db("en-US".to_owned(), db);
        let font = FontOptions {
            family: Some(TEST_FONT_FAMILY.to_owned()),
            ..font.clone()
        };
        Self::with_font_system(font_system, &font, font_size, ATLAS_SIZE)
    }

    /// The same fonts with nothing cached, to draw outside the window: the font
    /// database is shared rather than scanned again, and [`FamilyId`]s keep their
    /// meaning.
    pub(super) fn detached(&self) -> Self {
        let font_system = FontSystem::new_with_locale_and_db(
            self.font_system.locale().to_owned(),
            self.font_system.db().clone(),
        );
        let font = FontOptions {
            family: self.families[0].clone(),
            ligatures: self.ligatures,
            features: self.features.clone(),
        };
        let size = self.base.pixels();
        let mut copy = Self::with_font_system(font_system, &font, size, self.atlas_size());
        copy.families.clone_from(&self.families);
        copy.ui_scale = self.ui_scale;
        copy
    }

    fn with_font_system(
        font_system: FontSystem,
        font: &FontOptions,
        font_size: f32,
        atlas_size: u32,
    ) -> Self {
        let mut font_system = font_system;
        let family = resolve_family(font_system.db(), font.family.clone());
        let base = GridSize::new(font_size);
        let grid = Self::measure(&mut font_system, &family, font_size);
        Self {
            font_system,
            swash_cache: SwashCache::new(),
            families: vec![family],
            ligatures: font.ligatures,
            features: font.features.clone(),
            base,
            grids: HashMap::from([(GridFont::new(base), grid)]),
            ui_scale: 1.0,
            chars: HashMap::new(),
            runs: HashMap::new(),
            cached_runs: 0,
            raster: HashMap::new(),
            atlas: Atlas::new(atlas_size),
            uploads: Vec::new(),
            generation: 0,
        }
    }

    /// Computes the cell size from the advance of a reference glyph.
    fn measure(
        font_system: &mut FontSystem,
        name: &Option<String>,
        font_size: f32,
    ) -> (Metrics, CellSize) {
        let line_height = line_height(font_size);
        let metrics = Metrics::new(font_size, line_height);
        let mut buffer = Buffer::new(font_system, metrics);
        buffer.set_text(
            "M",
            &Attrs::new().family(family(name)),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(font_system, false);
        // Keep the exact advance: rounding it would make text drift off the grid.
        let width = buffer
            .layout_runs()
            .next()
            .and_then(|run| run.glyphs.first().map(|g| g.w))
            .unwrap_or(font_size * 0.6)
            .max(1.0);
        (
            metrics,
            CellSize {
                width,
                height: line_height,
            },
        )
    }

    /// Cell of the base size, see [`Self::font_size`].
    pub fn cell_size(&self) -> CellSize {
        self.grids[&GridFont::new(self.base)].1
    }

    /// Metrics of the base size, see [`Self::font_size`].
    pub fn metrics(&self) -> Metrics {
        self.grids[&GridFont::new(self.base)].0
    }

    /// Base size of the grid font: the size of everything drawn with the grid font
    /// outside the panes, and of the panes that do not change it.
    pub fn font_size(&self) -> GridSize {
        self.base
    }

    /// The id of the grid font family `name`, registering it on first use. `None` is
    /// the configured family.
    pub fn family_id(&mut self, name: Option<&str>) -> FamilyId {
        let Some(name) = name else {
            return FamilyId::CONFIGURED;
        };
        let known = self.families.iter().skip(1);
        let index = match known.map(Option::as_deref).position(|f| f == Some(name)) {
            Some(index) => index + 1,
            None => {
                self.families.push(Some(name.to_owned()));
                self.families.len() - 1
            }
        };
        // Past `u16::MAX` families, which no set of profiles reaches.
        u16::try_from(index).map_or(FamilyId::CONFIGURED, FamilyId)
    }

    /// Cell of the grid font `font`, measured on first use.
    pub fn cell_size_at(&mut self, font: impl Into<GridFont>) -> CellSize {
        self.grid(font.into()).1
    }

    /// Metrics and cell of the grid font `font`, measured on first use.
    fn grid(&mut self, font: GridFont) -> (Metrics, CellSize) {
        if let Some(&grid) = self.grids.get(&font) {
            return grid;
        }
        let name = &self.families[usize::from(font.family.0)];
        let grid = Self::measure(&mut self.font_system, name, font.size.pixels());
        self.grids.insert(font, grid);
        grid
    }

    /// Changes the base font size, see [`Self::font_size`]. The glyphs of every size
    /// stay cached: they do not depend on the base size.
    pub fn set_font_size(&mut self, font_size: f32) {
        self.base = GridSize::new(font_size);
        self.grid(GridFont::new(self.base));
    }

    /// Changes the font (family, ligatures, features) and base size: new metrics, and
    /// every cached glyph is dropped.
    pub fn set_font(&mut self, font: &FontOptions, font_size: f32) {
        self.families[0] = resolve_family(self.font_system.db(), font.family.clone());
        self.ligatures = font.ligatures;
        self.features = font.features.clone();
        self.grids.clear();
        self.clear();
        self.set_font_size(font_size);
    }

    /// Whether the grid shows the ligatures of the font, shaping its text by runs.
    pub fn ligatures(&self) -> bool {
        self.ligatures
    }

    /// Attributes the grid text is shaped with: its family, style and OpenType features.
    /// Owned, so that the font system can be borrowed while shaping with them.
    fn grid_attrs(&self, id: FamilyId, bold: bool, italic: bool) -> AttrsOwned {
        let attrs = Attrs::new()
            .family(family(&self.families[usize::from(id.0)]))
            .font_features(self.features.clone());
        AttrsOwned::new(&styled(attrs, bold, italic))
    }

    /// Scales the interface font to a window of scale factor `scale`; the cache is
    /// dropped when its size changes.
    pub fn set_ui_scale(&mut self, scale: f32) {
        if scale != self.ui_scale {
            self.ui_scale = scale;
            self.clear();
        }
    }

    /// Scale factor the interface fonts are scaled with.
    pub fn ui_scale(&self) -> f32 {
        self.ui_scale
    }

    /// Line height of the interface font `font`, in pixels.
    pub fn ui_line_height(&self, font: UiFont) -> f32 {
        self.ui_metrics(font).line_height
    }

    /// Size of the interface font `font`, in pixels.
    pub fn ui_font_size(&self, font: UiFont) -> f32 {
        self.ui_metrics(font).font_size
    }

    /// Metrics of the interface font `font`, scaled to the window.
    fn ui_metrics(&self, font: UiFont) -> Metrics {
        let font_size = font.size() * self.ui_scale;
        Metrics::new(font_size, line_height(font_size))
    }

    /// Shapes `text` on one line with the interface font `font`. A cluster of several
    /// characters (ligature, combining mark) keeps its first character only.
    pub fn shape_ui(&mut self, font: UiFont, text: &str) -> UiLine {
        let metrics = self.ui_metrics(font);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        // Each glyph is drawn as the character it starts with: a ligature would lose the
        // others ("fi" drawn "f").
        let mut features = FontFeatures::new();
        features
            .disable(FeatureTag::STANDARD_LIGATURES)
            .disable(FeatureTag::CONTEXTUAL_LIGATURES);
        buffer.set_text(
            text,
            &Attrs::new()
                .family(ui_family(font, &self.families[0]))
                .font_features(features),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);
        let Some(run) = buffer.layout_runs().next() else {
            return UiLine::default();
        };
        let glyphs = run
            .glyphs
            .iter()
            .filter_map(|glyph| Some((glyph.x, text.get(glyph.start..glyph.end)?.chars().next()?)))
            .collect();
        UiLine {
            glyphs,
            width: run.line_w,
        }
    }

    /// Drops every cached glyph and shaped run, and frees the atlas.
    pub fn clear(&mut self) {
        self.chars.clear();
        self.runs.clear();
        self.cached_runs = 0;
        self.reset_atlas();
    }

    /// Frees the atlas and drops the rasterized glyphs, keeping the shaping.
    fn reset_atlas(&mut self) {
        self.raster.clear();
        self.atlas.reset();
        self.uploads.clear();
        self.generation += 1;
    }

    /// Number of atlas resets so far. When it changed, glyphs obtained before (and the
    /// atlas textures) are stale.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Side of each atlas page, in pixels.
    pub fn atlas_size(&self) -> u32 {
        self.atlas.size()
    }

    /// Pixels placed since the last call, to copy into the atlas textures.
    pub fn take_uploads(&mut self) -> Vec<Upload> {
        std::mem::take(&mut self.uploads)
    }

    /// The font system and base attributes, to shape text the way the cache does.
    #[cfg(test)]
    fn text_system(&mut self) -> (&mut FontSystem, Attrs<'_>) {
        (
            &mut self.font_system,
            Attrs::new().family(family(&self.families[0])),
        )
    }

    /// The glyph of `key`, rasterized and placed in the atlas on first use. `None` when
    /// there is nothing to draw.
    pub fn get(&mut self, key: GlyphKey) -> Option<Glyph> {
        let shaped = self.shaped(key)?;
        Some(self.raster(shaped.raster)?.offset_by(shaped.offset))
    }

    /// The glyph of `glyph`, a glyph of a shaped run, rasterized and placed in the atlas
    /// on first use, with its offset from the origin of its cell. `None` when there is
    /// nothing to draw.
    pub fn run_glyph(&mut self, glyph: &RunGlyph) -> Option<Glyph> {
        Some(self.raster(glyph.raster)?.offset_by(glyph.offset))
    }

    /// The character of `key` shaped alone, cached.
    fn shaped(&mut self, key: GlyphKey) -> Option<Shaped> {
        if let Some(shaped) = self.chars.get(&key) {
            return *shaped;
        }
        let shaped = self.shape_char(key);
        self.chars.insert(key, shaped);
        shaped
    }

    fn shape_char(&mut self, key: GlyphKey) -> Option<Shaped> {
        let (attrs, metrics) = match key.ui {
            Some(font) => {
                let attrs = Attrs::new().family(ui_family(font, &self.families[0]));
                (
                    AttrsOwned::new(&styled(attrs, key.bold, key.italic)),
                    self.ui_metrics(font),
                )
            }
            None => (
                self.grid_attrs(key.font.family, key.bold, key.italic),
                self.grid(key.font).0,
            ),
        };
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        let mut text = [0; 4];
        // Advanced shaping keeps the font fallback for characters missing from the font.
        buffer.set_text(
            key.c.encode_utf8(&mut text),
            &attrs.as_attrs(),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);
        let run = buffer.layout_runs().next()?;
        let physical = run.glyphs.first()?.physical((0.0, 0.0), 1.0);
        let line_y = run.line_y.round() as i32;
        Some(Shaped {
            raster: physical.cache_key,
            offset: [physical.x, line_y + physical.y],
        })
    }

    /// The glyphs of `text`, a run of grid cells of one column each in the grid font
    /// `font`, shaped together so that the font can form its ligatures. Shaped once per
    /// `(text, font, bold, italic)`, then served from a cache dropped by [`Self::clear`].
    pub fn shape_run(
        &mut self,
        text: &str,
        font: GridFont,
        bold: bool,
        italic: bool,
    ) -> Rc<[RunGlyph]> {
        let style = (font, bold, italic);
        if let Some(run) = self.runs.get(&style).and_then(|runs| runs.get(text)) {
            return run.clone();
        }
        let run: Rc<[RunGlyph]> = self.shape_text(text, font, bold, italic).into();
        if self.cached_runs >= MAX_CACHED_RUNS {
            self.runs.clear();
            self.cached_runs = 0;
        }
        self.runs
            .entry(style)
            .or_default()
            .insert(text.into(), run.clone());
        self.cached_runs += 1;
        run
    }

    fn shape_text(
        &mut self,
        text: &str,
        font: GridFont,
        bold: bool,
        italic: bool,
    ) -> Vec<RunGlyph> {
        let attrs = self.grid_attrs(font.family, bold, italic);
        let metrics = self.grid(font).0;
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_text(text, &attrs.as_attrs(), Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.font_system, false);
        let Some(line) = buffer.layout_runs().next() else {
            return Vec::new();
        };
        let line_y = line.line_y.round() as i32;
        // Each character is one cell: the cell of a byte offset is its character index.
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let cell_of = |byte: usize| chars.partition_point(|&(start, _)| start < byte);
        let mut glyphs = Vec::with_capacity(line.glyphs.len());
        // Start and pen position of the current cluster: its glyphs are placed relative
        // to its cell, not to the shaped position, which keeps the grid aligned.
        let mut cluster = (usize::MAX, 0.0);
        for glyph in line.glyphs {
            if glyph.start != cluster.0 {
                cluster = (glyph.start, glyph.x);
            }
            let cell = cell_of(glyph.start);
            let (Some(&(_, c)), Ok(index)) = (chars.get(cell), u16::try_from(cell)) else {
                continue;
            };
            let physical = glyph.physical((-cluster.1, 0.0), 1.0);
            let alone = self.shaped(GlyphKey::grid(c, font, bold, italic));
            let same_glyph = alone.is_some_and(|alone| {
                (alone.raster.font_id, alone.raster.glyph_id)
                    == (physical.cache_key.font_id, physical.cache_key.glyph_id)
            });
            glyphs.push(RunGlyph {
                cell: index,
                raster: physical.cache_key,
                offset: [physical.x, line_y + physical.y],
                ligated: cell_of(glyph.end) - cell > 1 || !same_glyph,
            });
        }
        glyphs
    }

    /// The glyph `key` rasterized and placed in the atlas on first use, its offset taken
    /// from the pen position. `None` when there is nothing to draw.
    pub fn raster(&mut self, key: CacheKey) -> Option<Glyph> {
        if let Some(glyph) = self.raster.get(&key) {
            return *glyph;
        }
        let glyph = self.rasterize(key);
        // Placed after any atlas reset it caused: valid in the current atlas.
        self.raster.insert(key, glyph);
        glyph
    }

    fn rasterize(&mut self, key: CacheKey) -> Option<Glyph> {
        let image = self
            .swash_cache
            .get_image_uncached(&mut self.font_system, key)?;
        let placement = image.placement;
        if placement.width == 0 || placement.height == 0 {
            return None;
        }
        let page = match image.content {
            SwashContent::Color => Page::Color,
            SwashContent::Mask | SwashContent::SubpixelMask => Page::Mask,
        };
        let region = self.allocate(page, placement.width, placement.height)?;
        let data = match (image.content, page) {
            // Not produced by cosmic-text's rasterizer (alpha format); keep one channel.
            (SwashContent::SubpixelMask, _) => image.data.chunks(4).map(|px| px[3]).collect(),
            _ => image.data,
        };
        self.uploads.push(Upload { page, region, data });
        Some(Glyph {
            page,
            region,
            left: placement.left,
            top: -placement.top,
        })
    }

    /// Reserves an atlas region, resetting the atlas (and the rasterized glyphs) when the
    /// page is full. `None` when the glyph does not fit even an empty page.
    fn allocate(&mut self, page: Page, width: u32, height: u32) -> Option<Region> {
        if let Some(region) = self.atlas.allocate(page, width, height) {
            return Some(region);
        }
        log::debug!("glyph atlas full, resetting it");
        self.reset_atlas();
        let region = self.atlas.allocate(page, width, height);
        if region.is_none() {
            log::warn!("glyph of {width}x{height} px does not fit the atlas, skipped");
        }
        region
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONT_SIZE: f32 = 14.0;
    const SIZE: GridSize = GridSize::new(FONT_SIZE);

    fn key(c: char) -> GlyphKey {
        GlyphKey::grid(c, SIZE, false, false)
    }

    #[test]
    fn configured_family_is_kept() {
        let db = fontdb::Database::new();
        assert_eq!(
            resolve_family(&db, Some("Fira Code".into())),
            Some("Fira Code".into())
        );
    }

    #[test]
    fn system_monospace_family_is_resolved_to_its_name() {
        let mut db = FontSystem::new().db().clone();
        let installed = db
            .faces()
            .find_map(|face| face.families.first())
            .map(|(name, _)| name.clone())
            .expect("tests need at least one system font");
        db.set_monospace_family(installed.clone());
        assert_eq!(resolve_family(&db, None), Some(installed));
    }

    #[test]
    fn missing_system_monospace_family_keeps_the_generic_lookup() {
        let mut db = fontdb::Database::new();
        db.set_monospace_family("No Such Family");
        assert_eq!(resolve_family(&db, None), None);
    }

    #[test]
    fn cache_hit_returns_the_same_glyph_without_new_upload() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        let first = glyphs.get(key('a')).expect("'a' has pixels");
        assert_eq!(glyphs.take_uploads().len(), 1);
        assert_eq!(glyphs.get(key('a')), Some(first));
        assert!(glyphs.take_uploads().is_empty());
    }

    #[test]
    fn upload_matches_the_region() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        let glyph = glyphs.get(key('W')).unwrap();
        let uploads = glyphs.take_uploads();
        let upload = &uploads[0];
        assert_eq!((upload.page, upload.region), (glyph.page, glyph.region));
        assert_eq!(glyph.page, Page::Mask);
        let expected = glyph.region.width * glyph.region.height * glyph.page.bytes_per_pixel();
        assert_eq!(upload.data.len(), expected as usize);
    }

    #[test]
    fn glyph_sits_inside_its_cell() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        let cell = glyphs.cell_size();
        let glyph = glyphs.get(key('M')).unwrap();
        assert!(glyph.left >= -1 && glyph.top >= 0, "{glyph:?}");
        assert!(glyph.left as f32 + glyph.region.width as f32 <= cell.width + 1.0);
        assert!(glyph.top as f32 + glyph.region.height as f32 <= cell.height);
    }

    #[test]
    fn bold_and_italic_are_distinct_entries() {
        // Whether the font has bold and italic faces depends on the system fonts: a
        // style without its face falls back to the same raster glyph, which then shares
        // one atlas region. Regions must differ exactly when the raster glyphs differ.
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        let keys = [
            key('a'),
            GlyphKey {
                bold: true,
                ..key('a')
            },
            GlyphKey {
                italic: true,
                ..key('a')
            },
        ];
        let entries: Vec<_> = keys
            .iter()
            .map(|&k| {
                let region = glyphs.get(k).unwrap().region;
                (glyphs.shaped(k).unwrap().raster, region)
            })
            .collect();
        assert_eq!(glyphs.chars.len(), 3);
        for (i, a) in entries.iter().enumerate() {
            for b in &entries[i + 1..] {
                assert_eq!(a.0 == b.0, a.1 == b.1);
            }
        }
        let distinct: std::collections::HashSet<_> = entries.iter().map(|entry| entry.0).collect();
        assert_eq!(glyphs.take_uploads().len(), distinct.len());
    }

    #[test]
    fn space_has_nothing_to_draw() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        assert_eq!(glyphs.get(key(' ')), None);
        assert!(glyphs.take_uploads().is_empty());
    }

    #[test]
    fn missing_glyph_falls_back_without_panic() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        // Private use area: no font is expected to cover it.
        let _ = glyphs.get(key('\u{10FFFD}'));
        // Box drawing and braille usually come from a fallback font.
        let _ = glyphs.get(key('─'));
        let _ = glyphs.get(key('⣿'));
        assert!(glyphs.get(key('a')).is_some());
    }

    #[test]
    fn metrics_match_the_reference_glyph() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        let cell = glyphs.cell_size();
        assert_eq!(cell.height, (FONT_SIZE * 1.3).ceil());
        assert_eq!(glyphs.metrics(), Metrics::new(FONT_SIZE, cell.height));

        // Same computation as before the glyph cache: advance of a shaped "M".
        let (font_system, attrs) = glyphs.text_system();
        let mut buffer = Buffer::new(font_system, Metrics::new(FONT_SIZE, cell.height));
        buffer.set_text("M", &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(font_system, false);
        let advance = buffer.layout_runs().next().unwrap().glyphs[0].w;
        assert_eq!(cell.width, advance);
    }

    #[test]
    fn font_size_change_updates_the_base_metrics_and_keeps_the_other_sizes() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        let small = glyphs.get(key('a')).unwrap();
        glyphs.take_uploads();
        let generation = glyphs.generation();
        glyphs.set_font_size(FONT_SIZE * 2.0);
        assert_eq!(glyphs.font_size(), GridSize::new(FONT_SIZE * 2.0));
        assert_eq!(glyphs.cell_size().height, (FONT_SIZE * 2.0 * 1.3).ceil());
        assert_eq!(
            glyphs.metrics(),
            Metrics::new(FONT_SIZE * 2.0, (FONT_SIZE * 2.0 * 1.3).ceil())
        );
        // The glyphs of the former base size are still cached.
        assert_eq!(glyphs.generation(), generation);
        assert_eq!(glyphs.get(key('a')), Some(small));
        assert!(glyphs.take_uploads().is_empty());
        let large = glyphs
            .get(GlyphKey::grid('a', glyphs.font_size(), false, false))
            .unwrap();
        assert!(large.region.height > small.region.height);
        assert_eq!(glyphs.take_uploads().len(), 1);
    }

    #[test]
    fn each_size_has_its_own_cell() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        let base = glyphs.cell_size();
        assert_eq!(glyphs.cell_size_at(SIZE), base);
        let large = glyphs.cell_size_at(GridSize::new(FONT_SIZE * 2.0));
        assert_eq!(large.height, (FONT_SIZE * 2.0 * 1.3).ceil());
        assert!(large.width > base.width);
        // Measuring another size keeps the base one.
        assert_eq!(glyphs.cell_size(), base);
        assert_eq!(glyphs.font_size(), SIZE);
    }

    #[test]
    fn a_character_at_two_sizes_gives_two_glyphs() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        let small = glyphs.get(key('a')).unwrap();
        let large = glyphs
            .get(GlyphKey::grid(
                'a',
                GridSize::new(FONT_SIZE * 2.0),
                false,
                false,
            ))
            .unwrap();
        assert_ne!(small.region, large.region);
        assert!(large.region.height > small.region.height);
        assert_eq!(glyphs.take_uploads().len(), 2);
    }

    #[test]
    fn shaped_runs_are_cached_per_size() {
        let mut glyphs = test_font();
        let large = GridSize::new(FONT_SIZE * 2.0);
        let small_run = glyphs.shape_run("->", SIZE.into(), false, false);
        let large_run = glyphs.shape_run("->", large.into(), false, false);
        assert!(!Rc::ptr_eq(&small_run, &large_run));
        assert_ne!(small_run[1].raster, large_run[1].raster);
        assert!(Rc::ptr_eq(
            &large_run,
            &glyphs.shape_run("->", large.into(), false, false)
        ));
        assert_eq!(glyphs.cached_runs, 2);
    }

    #[test]
    fn interface_keys_ignore_the_grid_size() {
        assert_eq!(GlyphKey::ui(UiFont::Chrome, 'a').font, GridFont::UI);
    }

    #[test]
    fn a_family_is_registered_once_and_none_is_the_configured_one() {
        let mut glyphs = test_font();
        assert_eq!(glyphs.family_id(None), FamilyId::CONFIGURED);
        let first = glyphs.family_id(Some("First"));
        let second = glyphs.family_id(Some("Second"));
        assert_ne!(first, FamilyId::CONFIGURED);
        assert_ne!(first, second);
        assert_eq!(glyphs.family_id(Some("First")), first);
    }

    #[test]
    fn each_family_has_its_own_cached_glyphs_and_runs() {
        let mut glyphs = test_font();
        let other = GridFont {
            family: glyphs.family_id(Some("No Such Family")),
            size: SIZE,
        };
        glyphs.cell_size_at(other);
        glyphs.get(key('a'));
        glyphs.get(GlyphKey::grid('a', other, false, false));
        glyphs.shape_run("ab", SIZE.into(), false, false);
        glyphs.shape_run("ab", other, false, false);
        assert!(glyphs.grids.contains_key(&other));
        assert!(glyphs.chars.contains_key(&key('a')));
        assert!(
            glyphs
                .chars
                .contains_key(&GlyphKey::grid('a', other, false, false))
        );
        assert_eq!(glyphs.runs.len(), 2);
    }

    #[test]
    fn a_font_change_keeps_the_ids_of_the_other_families() {
        let mut glyphs = test_font();
        let id = glyphs.family_id(Some("Other"));
        glyphs.set_font(&FontOptions::default(), FONT_SIZE);
        assert_eq!(glyphs.family_id(Some("Other")), id);
    }

    #[test]
    fn a_pane_changing_font_gets_a_new_grid_in_the_same_rectangle() {
        let mut glyphs = test_font();
        let rect = crate::terminal::layout::Rect::from_size(800, 600);
        let grid = |cell| crate::terminal::layout::GridLayout::new(rect, cell, 0.0);
        let before = grid(glyphs.cell_size_at(SIZE));
        let larger = GridFont {
            family: glyphs.family_id(Some("No Such Family")),
            size: GridSize::new(FONT_SIZE * 2.0),
        };
        let after = grid(glyphs.cell_size_at(larger));
        assert!(after.window_size().num_cols < before.window_size().num_cols);
        assert!(after.window_size().num_lines < before.window_size().num_lines);
    }

    #[test]
    fn font_change_measures_the_sizes_again() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        glyphs.cell_size_at(GridSize::new(FONT_SIZE * 2.0));
        glyphs.set_font(&FontOptions::default(), FONT_SIZE);
        assert_eq!(glyphs.grids.len(), 1);
        assert_eq!(glyphs.cell_size_at(SIZE), glyphs.cell_size());
    }

    #[test]
    fn font_change_updates_the_family_and_metrics_and_clears_the_cache() {
        let font = FontOptions {
            family: Some("No Such Family".into()),
            ..FontOptions::default()
        };
        let mut glyphs = Glyphs::new(&font, FONT_SIZE);
        glyphs.get(key('a')).unwrap();
        let generation = glyphs.generation();
        glyphs.set_font(&FontOptions::default(), FONT_SIZE * 2.0);
        assert_eq!(
            glyphs.families[0],
            resolve_family(glyphs.font_system.db(), None)
        );
        assert_eq!(glyphs.cell_size().height, (FONT_SIZE * 2.0 * 1.3).ceil());
        assert!(glyphs.generation() > generation);
    }

    fn with_features(tags: &[&[u8; 4]]) -> FontOptions {
        let mut features = FontFeatures::new();
        for tag in tags {
            features.enable(cosmic_text::FeatureTag::new(tag));
        }
        FontOptions {
            features,
            ..FontOptions::default()
        }
    }

    /// Pixels of the glyph `key`, as uploaded to the atlas.
    fn pixels(glyphs: &mut Glyphs, key: GlyphKey) -> Vec<u8> {
        glyphs.get(key).expect("glyph has pixels");
        glyphs
            .take_uploads()
            .pop()
            .expect("glyph was uploaded")
            .data
    }

    #[test]
    fn test_font_is_the_only_font_loaded() {
        let glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
        assert_eq!(glyphs.families[0].as_deref(), Some(TEST_FONT_FAMILY));
        let families: Vec<_> = glyphs
            .font_system
            .db()
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
            .collect();
        assert_eq!(families, [TEST_FONT_FAMILY]);
    }

    #[test]
    fn opentype_feature_changes_the_grid_glyph() {
        let mut plain = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
        let mut zero = Glyphs::with_test_font(&with_features(&[b"zero"]), FONT_SIZE);
        // `zero` swaps the dotted zero of JetBrains Mono for a slashed one.
        assert_ne!(pixels(&mut plain, key('0')), pixels(&mut zero, key('0')));
        // Other characters are untouched.
        assert_eq!(pixels(&mut plain, key('a')), pixels(&mut zero, key('a')));
    }

    #[test]
    fn opentype_features_are_not_applied_to_the_interface_font() {
        let mut plain = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
        let mut zero = Glyphs::with_test_font(&with_features(&[b"zero"]), FONT_SIZE);
        let mono = GlyphKey::ui(UiFont::Mono, '0');
        assert_eq!(pixels(&mut plain, mono), pixels(&mut zero, mono));
    }

    #[test]
    fn features_change_reloads_the_font_and_clears_the_cache() {
        let mut glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
        let dotted = pixels(&mut glyphs, key('0'));
        let generation = glyphs.generation();
        let font = FontOptions {
            family: Some(TEST_FONT_FAMILY.to_owned()),
            ..with_features(&[b"zero"])
        };
        glyphs.set_font(&font, FONT_SIZE);
        assert!(glyphs.generation() > generation);
        assert_eq!(glyphs.features, font.features);
        assert_ne!(pixels(&mut glyphs, key('0')), dotted);
    }

    #[test]
    fn ligatures_option_is_kept_by_set_font() {
        let mut glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
        assert!(glyphs.ligatures);
        let font = FontOptions {
            family: Some(TEST_FONT_FAMILY.to_owned()),
            ligatures: false,
            ..FontOptions::default()
        };
        glyphs.set_font(&font, FONT_SIZE);
        assert!(!glyphs.ligatures);
    }

    #[test]
    fn full_atlas_resets_and_drops_the_cache() {
        let mut glyphs = Glyphs::with_atlas_size(&FontOptions::default(), FONT_SIZE, 48);
        let first = glyphs.get(key('A')).unwrap();
        let generation = glyphs.generation();
        for c in 'B'..='Z' {
            glyphs.get(key(c));
        }
        assert!(glyphs.generation() > generation, "atlas never filled up");
        // Uploads from before the reset are gone; the cache was dropped too, so 'A' is
        // rasterized and uploaded again.
        let uploads_after_reset = glyphs.take_uploads().len();
        assert!(uploads_after_reset < 25);
        let again = glyphs.get(key('A')).unwrap();
        assert_eq!(glyphs.take_uploads().len(), 1);
        assert_eq!(again.region.width, first.region.width);
    }

    #[test]
    fn glyph_larger_than_the_atlas_is_skipped() {
        let mut glyphs = Glyphs::with_atlas_size(&FontOptions::default(), FONT_SIZE, 4);
        assert_eq!(glyphs.get(key('M')), None);
        assert!(glyphs.take_uploads().is_empty());
    }

    #[test]
    fn ui_font_has_a_fixed_size_scaled_to_the_window() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        assert_eq!(glyphs.ui_font_size(UiFont::Chrome), UI_FONT_SIZE);
        glyphs.set_font_size(FONT_SIZE * 3.0);
        assert_eq!(glyphs.ui_font_size(UiFont::Chrome), UI_FONT_SIZE);
        let generation = glyphs.generation();
        glyphs.set_ui_scale(2.0);
        assert_eq!(glyphs.ui_font_size(UiFont::Chrome), UI_FONT_SIZE * 2.0);
        assert_eq!(
            glyphs.ui_line_height(UiFont::Chrome),
            (UI_FONT_SIZE * 2.0 * 1.3).ceil()
        );
        assert!(glyphs.generation() > generation);
        // Same scale: the cache is kept.
        let generation = glyphs.generation();
        glyphs.set_ui_scale(2.0);
        assert_eq!(glyphs.generation(), generation);
    }

    #[test]
    fn palette_font_is_larger_than_the_chrome_font() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        glyphs.set_ui_scale(2.0);
        assert_eq!(
            glyphs.ui_font_size(UiFont::Palette),
            PALETTE_FONT_SIZE * 2.0
        );
        assert!(glyphs.ui_line_height(UiFont::Palette) > glyphs.ui_line_height(UiFont::Chrome));
        let chrome = glyphs.get(GlyphKey::ui(UiFont::Chrome, 'M')).unwrap();
        let palette = glyphs.get(GlyphKey::ui(UiFont::Palette, 'M')).unwrap();
        assert!(palette.region.height > chrome.region.height);
        assert!(
            glyphs.shape_ui(UiFont::Palette, "abc").width
                > glyphs.shape_ui(UiFont::Chrome, "abc").width
        );
    }

    #[test]
    fn mono_font_has_the_palette_size_and_a_fixed_advance() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        assert_eq!(glyphs.ui_font_size(UiFont::Mono), PALETTE_FONT_SIZE);
        let narrow = glyphs.shape_ui(UiFont::Mono, "iiii").width;
        let wide = glyphs.shape_ui(UiFont::Mono, "MMMM").width;
        assert!((narrow - wide).abs() < 0.5, "{narrow} != {wide}");
        let mono = glyphs.get(GlyphKey::ui(UiFont::Mono, 'M')).unwrap();
        let palette = glyphs.get(GlyphKey::ui(UiFont::Palette, 'M')).unwrap();
        assert_ne!(mono.region, palette.region);
    }

    #[test]
    fn ui_glyphs_are_distinct_from_grid_glyphs() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), 30.0);
        let grid = glyphs
            .get(GlyphKey::grid('a', glyphs.font_size(), false, false))
            .unwrap();
        let ui = glyphs.get(GlyphKey::ui(UiFont::Chrome, 'a')).unwrap();
        assert_ne!(grid.region, ui.region);
        // The interface font is smaller than this grid font.
        assert!(ui.region.height < grid.region.height);
        assert_eq!(glyphs.take_uploads().len(), 2);
    }

    #[test]
    fn shaped_ui_line_places_each_character() {
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        let line = glyphs.shape_ui(UiFont::Chrome, "ab c");
        let chars: Vec<char> = line.glyphs.iter().map(|&(_, c)| c).collect();
        assert_eq!(chars, ['a', 'b', ' ', 'c']);
        assert_eq!(line.glyphs[0].0, 0.0);
        assert!(line.glyphs.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert!(line.width > line.glyphs[3].0);
        assert_eq!(glyphs.shape_ui(UiFont::Chrome, ""), UiLine::default());
    }

    #[test]
    fn interface_text_keeps_every_character_of_a_ligature() {
        // The sans-serif fonts join "fi" and "fl" into one glyph by default.
        let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
        for font in [UiFont::Chrome, UiFont::Palette] {
            let text = "first flag, office";
            let line = glyphs.shape_ui(font, text);
            let chars: String = line.glyphs.iter().map(|&(_, c)| c).collect();
            assert_eq!(chars, text, "{font:?}");
        }
    }

    fn test_font() -> Glyphs {
        Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE)
    }

    fn ligated(run: &[RunGlyph]) -> Vec<(u16, bool)> {
        run.iter()
            .map(|glyph| (glyph.cell, glyph.ligated))
            .collect()
    }

    #[test]
    fn programming_ligatures_are_ligated() {
        let mut glyphs = test_font();
        assert_eq!(
            ligated(&glyphs.shape_run("->", SIZE.into(), false, false)),
            [(0, true), (1, true)]
        );
        assert_eq!(
            ligated(&glyphs.shape_run("===", SIZE.into(), false, false)),
            [(0, true), (1, true), (2, true)]
        );
    }

    #[test]
    fn plain_text_is_not_ligated_and_keeps_the_glyphs_of_its_characters() {
        let mut glyphs = test_font();
        let run = glyphs.shape_run("ab", SIZE.into(), false, false);
        assert_eq!(ligated(&run), [(0, false), (1, false)]);
        for (glyph, c) in run.iter().zip(['a', 'b']) {
            let alone = glyphs.get(key(c));
            assert_eq!(glyphs.run_glyph(glyph), alone);
        }
    }

    #[test]
    fn ligature_glyphs_differ_from_the_characters_alone() {
        let mut glyphs = test_font();
        let run = glyphs.shape_run("->", SIZE.into(), false, false);
        let arrow: Vec<_> = run.iter().map(|g| glyphs.run_glyph(g)).collect();
        let alone = [glyphs.get(key('-')), glyphs.get(key('>'))];
        assert_ne!(arrow, alone);
    }

    #[test]
    fn shaped_runs_are_served_from_the_cache() {
        let mut glyphs = test_font();
        let first = glyphs.shape_run("->", SIZE.into(), false, false);
        assert!(Rc::ptr_eq(
            &first,
            &glyphs.shape_run("->", SIZE.into(), false, false)
        ));
        // The style is part of the key.
        assert!(!Rc::ptr_eq(
            &first,
            &glyphs.shape_run("->", SIZE.into(), true, false)
        ));
        assert_eq!(glyphs.cached_runs, 2);
        glyphs.clear();
        assert_eq!(glyphs.cached_runs, 0);
        assert!(!Rc::ptr_eq(
            &first,
            &glyphs.shape_run("->", SIZE.into(), false, false)
        ));
    }

    #[test]
    fn run_cache_is_dropped_past_its_limit() {
        let mut glyphs = test_font();
        let first = glyphs.shape_run("a0", SIZE.into(), false, false);
        for index in 1..MAX_CACHED_RUNS {
            glyphs.shape_run(&format!("a{index}"), SIZE.into(), false, false);
        }
        assert_eq!(glyphs.cached_runs, MAX_CACHED_RUNS);
        assert!(Rc::ptr_eq(
            &first,
            &glyphs.shape_run("a0", SIZE.into(), false, false)
        ));
        glyphs.shape_run("full", SIZE.into(), false, false);
        assert_eq!(glyphs.cached_runs, 1);
        assert!(!Rc::ptr_eq(
            &first,
            &glyphs.shape_run("a0", SIZE.into(), false, false)
        ));
    }

    #[test]
    fn features_change_drops_the_shaped_runs() {
        let mut glyphs = test_font();
        assert!(glyphs.shape_run("->", SIZE.into(), false, false)[0].ligated);
        let mut font = FontOptions {
            family: Some(TEST_FONT_FAMILY.to_owned()),
            ..FontOptions::default()
        };
        font.features.disable(cosmic_text::FeatureTag::new(b"calt"));
        glyphs.set_font(&font, FONT_SIZE);
        assert_eq!(
            ligated(&glyphs.shape_run("->", SIZE.into(), false, false)),
            [(0, false), (1, false)]
        );
    }

    #[test]
    fn atlas_reset_keeps_the_shaping_and_rasterizes_again() {
        let mut glyphs = test_font();
        let run = glyphs.shape_run("->", SIZE.into(), false, false);
        // JetBrains Mono draws the arrow from its last cell.
        glyphs.run_glyph(&run[1]).expect("ligature has pixels");
        glyphs.take_uploads();
        let generation = glyphs.generation();
        glyphs.reset_atlas();
        assert!(glyphs.generation() > generation);
        assert!(Rc::ptr_eq(
            &run,
            &glyphs.shape_run("->", SIZE.into(), false, false)
        ));
        glyphs.run_glyph(&run[1]).expect("ligature has pixels");
        assert_eq!(glyphs.take_uploads().len(), 1);
    }
}
