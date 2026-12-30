//! Glyph cache of the terminal grid (CPU side, no GPU access).
//!
//! A terminal cell holds one character, so no shaping is needed per frame: each
//! `(char, bold, italic)` is resolved once by shaping that single character (font
//! fallback included). With ligatures, a run of cells is shaped once as a whole by
//! [`Glyphs::shape_run`], so that the font can substitute its glyphs. Either way each
//! glyph is rasterized once and placed in the [`Atlas`]. The pixels of newly placed
//! glyphs wait in [`Glyphs::take_uploads`] for the GPU side to copy them.
//!
//! [`Glyphs`] also owns the font system and the cell metrics, and measures the texts of
//! the interface, which egui draws: they use a sans-serif font at a fixed size per
//! [`UiFont`], independent of the terminal font and its zoom.

mod builtin;

pub use builtin::is_builtin;

use std::collections::HashMap;
use std::rc::Rc;

use cosmic_text::{
    Attrs, AttrsOwned, Buffer, CacheKey, CacheKeyFlags, Family, FontFeatures, FontSystem, Metrics,
    Shaping, Style, SwashCache, SwashContent, Weight, fontdb,
};

use unicode_width::UnicodeWidthChar;

use super::atlas::{Atlas, Page, Region};
use crate::config::{
    DEFAULT_LETTER_SPACING, DEFAULT_LINE_HEIGHT, FaceChoice, FaceChoices, FontFace, Slant,
};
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

/// Line height of a font of `font_size` pixels, `factor` times its size.
fn line_height(font_size: f32, factor: f32) -> f32 {
    (font_size * factor).ceil()
}

/// Size of a grid font, in physical pixels. Stored as the bits of the `f32`, so that it
/// can key the caches: each size has its own metrics and glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GridSize(u32);

impl GridSize {
    pub const fn new(pixels: f32) -> Self {
        Self(pixels.to_bits())
    }

    /// The size, in physical pixels.
    pub fn pixels(self) -> f32 {
        f32::from_bits(self.0)
    }
}

/// Index of a face set in [`Glyphs`], see [`Glyphs::face_set`]. An id is only valid
/// until the next change of the configured font or of the window scale, which empties
/// the registry: ask for it again rather than keeping it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct FaceSetId(u16);

impl FaceSetId {
    /// The face set of `config.toml`.
    pub const CONFIGURED: Self = Self(0);
}

/// What the glyphs and the cells of a grid font are made of, besides its size.
#[derive(Debug, Clone, PartialEq)]
struct FaceSet {
    /// Name as given to the font system, see [`resolve_family`]; `None` uses
    /// cosmic-text's monospace lookup.
    family: Option<String>,
    /// Height of a cell, as a multiple of the font size.
    line_height: f32,
    /// Added to the width of a cell, in physical pixels.
    letter_spacing: f32,
    /// Families tried, in order, for the characters `family` lacks, before the system
    /// fallback.
    fallback: Vec<String>,
    /// Families and styles of the bold, italic and bold italic text.
    styled: FaceChoices,
}

/// The face the bold and/or italic text of a face set is shaped with, see
/// [`Glyphs::face`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct Face {
    /// `None` uses cosmic-text's monospace lookup.
    family: Option<String>,
    /// The weight and style to ask the family for.
    weight: Weight,
    style: Style,
    /// The weight and style wanted, which the fallback list is asked for.
    wanted: (Weight, Style),
}

/// A face of the fallback list drawing a character, see [`Glyphs::fallback_face`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FallbackFace {
    /// Position of its family in the list.
    family: usize,
    /// Weight and style to ask the family for.
    weight: Weight,
    style: Style,
}

/// What a pane changes of the configured face set; `None` keeps the configured value.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FaceOverrides<'a> {
    pub family: Option<&'a str>,
    pub line_height: Option<f32>,
    /// In logical pixels, scaled to the window by [`Glyphs::face_set`].
    pub letter_spacing: Option<f32>,
    /// Replaces the configured list, never adds to it.
    pub fallback: Option<&'a [String]>,
    /// Applies over the configured choices key by key.
    pub styled: Option<&'a FaceChoices>,
}

/// A grid font: what its metrics and glyphs depend on, besides the style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GridFont {
    pub faces: FaceSetId,
    pub size: GridSize,
}

impl GridFont {
    /// The face set of `config.toml` at `size`.
    pub const fn new(size: GridSize) -> Self {
        Self {
            faces: FaceSetId::CONFIGURED,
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
    pub font: GridFont,
}

impl GlyphKey {
    /// A character of the grid font `font`, in bold and/or italic.
    pub fn grid(c: char, font: impl Into<GridFont>, bold: bool, italic: bool) -> Self {
        Self {
            c,
            bold,
            italic,
            font: font.into(),
        }
    }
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

/// The grid font: family, cell spacing and OpenType options.
#[derive(Debug, Clone, PartialEq)]
pub struct FontOptions {
    /// `None` uses the system monospace font.
    pub family: Option<String>,
    /// Height of a cell, as a multiple of the font size.
    pub line_height: f32,
    /// Added to the width of a cell, in logical pixels.
    pub letter_spacing: f32,
    /// Families tried for the characters `family` lacks, see [`Glyphs`].
    pub fallback: Vec<String>,
    /// Families and styles of the bold, italic and bold italic text.
    pub faces: FaceChoices,
    /// Shows the ligatures of the fonts that have some.
    pub ligatures: bool,
    /// OpenType features applied to the grid text, not to the interface text.
    pub features: FontFeatures,
}

impl Default for FontOptions {
    fn default() -> Self {
        Self {
            family: None,
            line_height: DEFAULT_LINE_HEIGHT,
            letter_spacing: DEFAULT_LETTER_SPACING,
            fallback: Vec::new(),
            faces: FaceChoices::default(),
            ligatures: true,
            features: FontFeatures::new(),
        }
    }
}

pub struct Glyphs {
    font_system: FontSystem,
    swash_cache: SwashCache,
    /// Face sets by [`FaceSetId`], the configured one first, then those the panes asked
    /// for.
    sets: Vec<FaceSet>,
    /// `font.letter_spacing`, in logical pixels.
    letter_spacing: f32,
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
    /// Face of each `(set, bold, italic)` shaped so far.
    faces: HashMap<(FaceSetId, bool, bool), Face>,
    /// Face of the fallback list drawing each character, by `(set, char, bold, italic)`;
    /// `None` when the list does not serve it.
    fallbacks: HashMap<(FaceSetId, char, bool, bool), Option<FallbackFace>>,
    /// Shaped runs of the grid, by `(font, bold, italic)` then text.
    runs: HashMap<(GridFont, bool, bool), RunCache>,
    /// Number of entries of `runs`.
    cached_runs: usize,
    /// Rasterized glyphs, shared by characters and runs; `None` for glyphs with nothing
    /// to draw (space, empty bitmap). Dropped with the atlas.
    raster: HashMap<CacheKey, Option<Glyph>>,
    /// Masks drawn by the terminal, see [`is_builtin`], by `(char, width, height)`.
    /// Dropped with the atlas.
    builtin: HashMap<(char, u32, u32), Option<Glyph>>,
    atlas: Atlas,
    uploads: Vec<Upload>,
    /// Bumped each time the atlas is reset: glyphs obtained before are stale.
    generation: u64,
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
    /// (`assets/fonts/`), so the tests do not depend on the system fonts. The
    /// family of `font` is ignored.
    #[cfg(test)]
    pub(super) fn with_test_font(font: &FontOptions, font_size: f32) -> Self {
        let mut db = fontdb::Database::new();
        db.load_font_file(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fonts/JetBrainsMono-Regular.ttf"
        ))
        .expect("test font is vendored");
        let font_system = FontSystem::new_with_locale_and_db("en-US".to_owned(), db);
        let font = FontOptions {
            family: Some(TEST_FONT_FAMILY.to_owned()),
            ..font.clone()
        };
        Self::with_font_system(font_system, &font, font_size, ATLAS_SIZE)
    }

    /// The fonts of the database, without scanning the system again.
    pub fn font_system(&self) -> FontSystem {
        FontSystem::new_with_locale_and_db(
            self.font_system.locale().to_owned(),
            self.font_system.db().clone(),
        )
    }

    /// The fonts of the system, as scanned for the grid.
    pub fn font_database(&self) -> &fontdb::Database {
        self.font_system.db()
    }

    /// The same fonts with nothing cached, to draw outside the window: the font
    /// database is shared rather than scanned again, and [`FaceSetId`]s keep their
    /// meaning.
    pub(super) fn detached(&self) -> Self {
        let font_system = self.font_system();
        let font = FontOptions {
            family: self.sets[0].family.clone(),
            line_height: self.sets[0].line_height,
            letter_spacing: self.letter_spacing,
            fallback: self.sets[0].fallback.clone(),
            faces: self.sets[0].styled.clone(),
            ligatures: self.ligatures,
            features: self.features.clone(),
        };
        let size = self.base.pixels();
        let mut copy = Self::with_font_system(font_system, &font, size, self.atlas_size());
        copy.ui_scale = self.ui_scale;
        copy.sets.clone_from(&self.sets);
        copy.grids.clear();
        copy.grid(GridFont::new(copy.base));
        copy
    }

    fn with_font_system(
        font_system: FontSystem,
        font: &FontOptions,
        font_size: f32,
        atlas_size: u32,
    ) -> Self {
        let mut font_system = font_system;
        let set = FaceSet {
            family: resolve_family(font_system.db(), font.family.clone()),
            line_height: font.line_height,
            letter_spacing: font.letter_spacing,
            fallback: font.fallback.clone(),
            styled: font.faces.clone(),
        };
        let base = GridSize::new(font_size);
        let grid = Self::measure(&mut font_system, &set, font_size);
        Self {
            font_system,
            swash_cache: SwashCache::new(),
            sets: vec![set],
            letter_spacing: font.letter_spacing,
            ligatures: font.ligatures,
            features: font.features.clone(),
            base,
            grids: HashMap::from([(GridFont::new(base), grid)]),
            ui_scale: 1.0,
            chars: HashMap::new(),
            faces: HashMap::new(),
            fallbacks: HashMap::new(),
            runs: HashMap::new(),
            cached_runs: 0,
            raster: HashMap::new(),
            builtin: HashMap::new(),
            atlas: Atlas::new(atlas_size),
            uploads: Vec::new(),
            generation: 0,
        }
    }

    /// Computes the cell size from the advance of a reference glyph.
    fn measure(font_system: &mut FontSystem, set: &FaceSet, font_size: f32) -> (Metrics, CellSize) {
        let line_height = line_height(font_size, set.line_height);
        let metrics = Metrics::new(font_size, line_height);
        let mut buffer = Buffer::new(font_system, metrics);
        buffer.set_text(
            "M",
            &Attrs::new().family(family(&set.family)),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(font_system, false);
        // Keep the exact advance: rounding it would make text drift off the grid.
        let advance = buffer
            .layout_runs()
            .next()
            .and_then(|run| run.glyphs.first().map(|g| g.w))
            .unwrap_or(font_size * 0.6);
        let width = (advance + set.letter_spacing).max(1.0);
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

    /// The id of the configured face set changed by `overrides`, registering it on first
    /// use.
    pub fn face_set(&mut self, overrides: FaceOverrides<'_>) -> FaceSetId {
        let configured = &self.sets[0];
        let set = FaceSet {
            family: overrides
                .family
                .map(str::to_owned)
                .or_else(|| configured.family.clone()),
            line_height: overrides.line_height.unwrap_or(configured.line_height),
            letter_spacing: overrides
                .letter_spacing
                .map_or(configured.letter_spacing, |spacing| spacing * self.ui_scale),
            fallback: overrides
                .fallback
                .map_or_else(|| configured.fallback.clone(), <[String]>::to_vec),
            styled: overrides.styled.map_or_else(
                || configured.styled.clone(),
                |styled| styled.or(&configured.styled),
            ),
        };
        let index = match self.sets.iter().position(|known| *known == set) {
            Some(index) => index,
            None => {
                self.sets.push(set);
                self.sets.len() - 1
            }
        };
        // Past `u16::MAX` sets, which no set of profiles reaches.
        u16::try_from(index).map_or(FaceSetId::CONFIGURED, FaceSetId)
    }

    /// The face set `id`, the configured one for an id no longer registered.
    fn set(&self, id: FaceSetId) -> &FaceSet {
        self.sets.get(usize::from(id.0)).unwrap_or(&self.sets[0])
    }

    /// Empties the registry but for `configured`, with every metric and glyph.
    fn reset_sets(&mut self, configured: FaceSet) {
        self.sets = vec![configured];
        self.grids.clear();
        self.clear();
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
        // Borrowed apart from the font system.
        let set = self
            .sets
            .get(usize::from(font.faces.0))
            .unwrap_or(&self.sets[0]);
        let grid = Self::measure(&mut self.font_system, set, font.size.pixels());
        self.grids.insert(font, grid);
        grid
    }

    /// Changes the base font size, see [`Self::font_size`]. The glyphs of every size
    /// stay cached: they do not depend on the base size.
    pub fn set_font_size(&mut self, font_size: f32) {
        self.base = GridSize::new(font_size);
        self.grid(GridFont::new(self.base));
    }

    /// Changes the font (family, spacing, fallback list, ligatures, features) and base size: new
    /// metrics, and every face set and cached glyph is dropped.
    pub fn set_font(&mut self, font: &FontOptions, font_size: f32) {
        self.letter_spacing = font.letter_spacing;
        self.ligatures = font.ligatures;
        self.features = font.features.clone();
        self.reset_sets(FaceSet {
            family: resolve_family(self.font_system.db(), font.family.clone()),
            line_height: font.line_height,
            letter_spacing: font.letter_spacing * self.ui_scale,
            fallback: font.fallback.clone(),
            styled: font.faces.clone(),
        });
        self.set_font_size(font_size);
    }

    /// Whether the grid shows the ligatures of the font, shaping its text by runs.
    pub fn ligatures(&self) -> bool {
        self.ligatures
    }

    /// The face the text of the set `id` in bold and/or italic is shaped with. Without
    /// a family nor a style of its own, it asks the family of the set for bold and
    /// italic. A chosen one asks for the face of its family closest to its style, which
    /// cosmic-text would pass over for another family when it is not exact.
    fn face(&mut self, id: FaceSetId, bold: bool, italic: bool) -> Face {
        if let Some(face) = self.faces.get(&(id, bold, italic)) {
            return face.clone();
        }
        let set = self.set(id);
        let styled = FontFace::of(bold, italic);
        let choice = styled.map_or_else(FaceChoice::default, |styled| set.styled[styled].clone());
        let chosen = choice != FaceChoice::default();
        let style = choice.style.or_else(|| styled.map(FontFace::default_style));
        let (weight, style) = style.map_or((Weight::NORMAL, Style::Normal), |wanted| {
            let style = match wanted.slant {
                Slant::Upright => Style::Normal,
                Slant::Italic => Style::Italic,
                Slant::Oblique => Style::Oblique,
            };
            (Weight(wanted.weight), style)
        });
        let mut face = Face {
            family: choice.family.or_else(|| set.family.clone()),
            weight,
            style,
            wanted: (weight, style),
        };
        // A family which is not installed keeps the request, left to cosmic-text.
        if chosen
            && let Some((_, weight, style)) = self.closest_face(family(&face.family), weight, style)
        {
            (face.weight, face.style) = (weight, style);
        }
        self.faces.insert((id, bold, italic), face.clone());
        face
    }

    /// Attributes the grid text is shaped with: its family, style and OpenType features.
    /// Owned, so that the font system can be borrowed while shaping with them.
    fn grid_attrs(&mut self, id: FaceSetId, bold: bool, italic: bool) -> AttrsOwned {
        let face = self.face(id, bold, italic);
        self.attrs(family(&face.family), face.weight, face.style, face.wanted.1)
    }

    /// Attributes asking `family` for `weight` and `style`, slanting the glyphs when an
    /// upright face stands for the `wanted` slant.
    fn attrs(&self, family: Family<'_>, weight: Weight, style: Style, wanted: Style) -> AttrsOwned {
        let mut attrs = Attrs::new()
            .family(family)
            .font_features(self.features.clone())
            .weight(weight)
            .style(style);
        // Asking for the upright style of the face would leave the text upright.
        if wanted != Style::Normal && style == Style::Normal {
            attrs = attrs.cache_key_flags(CacheKeyFlags::FAKE_ITALIC);
        }
        AttrsOwned::new(&attrs)
    }

    /// The face of the fallback list of the set `id` that draws `c`: `None` when the
    /// requested face has the character, or when no family of the list has it, which
    /// leaves it to the system fallback.
    fn fallback_face(
        &mut self,
        id: FaceSetId,
        c: char,
        bold: bool,
        italic: bool,
    ) -> Option<FallbackFace> {
        if self.set(id).fallback.is_empty() {
            return None;
        }
        if let Some(&face) = self.fallbacks.get(&(id, c, bold, italic)) {
            return face;
        }
        let face = self.find_fallback(id, c, bold, italic);
        self.fallbacks.insert((id, c, bold, italic), face);
        face
    }

    fn find_fallback(
        &mut self,
        id: FaceSetId,
        c: char,
        bold: bool,
        italic: bool,
    ) -> Option<FallbackFace> {
        let primary = self.face(id, bold, italic);
        let (weight, style) = primary.wanted;
        let fallback = self.set(id).fallback.clone();
        if self
            .face_with(family(&primary.family), c, primary.weight, primary.style)
            .is_some()
        {
            return None;
        }
        fallback.iter().enumerate().find_map(|(index, name)| {
            let (weight, style) = self.face_with(Family::Name(name), c, weight, style)?;
            Some(FallbackFace {
                family: index,
                weight,
                style,
            })
        })
    }

    /// The face of `family` closest to `weight` and `style`, with the weight and style
    /// to ask the family for; `None` when the family is not installed. A family without
    /// the requested weight would otherwise be passed over by cosmic-text.
    fn closest_face(
        &mut self,
        family: Family<'_>,
        weight: Weight,
        style: Style,
    ) -> Option<(fontdb::ID, Weight, Style)> {
        let db = self.font_system.db();
        let id = db.query(&fontdb::Query {
            families: &[family],
            weight,
            style,
            ..fontdb::Query::default()
        })?;
        let face = db.face(id)?;
        let (face_weight, face_style) = (face.weight, face.style);
        let font = self.font_system.get_font(id, weight)?;
        // A variable font draws the requested weight itself.
        let variable = font
            .as_swash()
            .variations()
            .find_by_tag(u32::from_be_bytes(*b"wght"))
            .is_some_and(|axis| {
                (axis.min_value()..=axis.max_value()).contains(&f32::from(weight.0))
            });
        Some((id, if variable { weight } else { face_weight }, face_style))
    }

    /// [`Self::closest_face`], `None` as well when that face has no glyph for `c`.
    fn face_with(
        &mut self,
        family: Family<'_>,
        c: char,
        weight: Weight,
        style: Style,
    ) -> Option<(Weight, Style)> {
        let (id, face_weight, face_style) = self.closest_face(family, weight, style)?;
        let font = self.font_system.get_font(id, weight)?;
        (font.as_swash().charmap().map(c) != 0).then_some((face_weight, face_style))
    }

    /// Scales the interface font and the letter spacing of the grid to a window of scale
    /// factor `scale`; when it changes, every face set and cached glyph is dropped.
    pub fn set_ui_scale(&mut self, scale: f32) {
        if scale != self.ui_scale {
            self.ui_scale = scale;
            let mut configured = self.sets[0].clone();
            configured.letter_spacing = self.letter_spacing * scale;
            self.reset_sets(configured);
            self.grid(GridFont::new(self.base));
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
        Metrics::new(font_size, line_height(font_size, DEFAULT_LINE_HEIGHT))
    }

    /// The family the grid is shaped with, `None` for the monospace family of the system.
    pub fn grid_family(&self) -> Option<&str> {
        self.sets[0].family.as_deref()
    }

    /// Width of `text` on one line in the interface font `font`, in pixels.
    pub fn ui_text_width(&mut self, font: UiFont, text: &str) -> f32 {
        let metrics = self.ui_metrics(font);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_text(
            text,
            &Attrs::new().family(ui_family(font, &self.sets[0].family)),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);
        buffer.layout_runs().next().map_or(0.0, |run| run.line_w)
    }

    /// Drops every cached glyph and shaped run, and frees the atlas.
    pub fn clear(&mut self) {
        self.chars.clear();
        self.faces.clear();
        self.fallbacks.clear();
        self.runs.clear();
        self.cached_runs = 0;
        self.reset_atlas();
    }

    /// Frees the atlas and drops the rasterized glyphs, keeping the shaping.
    fn reset_atlas(&mut self) {
        self.raster.clear();
        self.builtin.clear();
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
            Attrs::new().family(family(&self.sets[0].family)),
        )
    }

    /// The glyph of `key`, rasterized and placed in the atlas on first use. `None` when
    /// there is nothing to draw.
    pub fn get(&mut self, key: GlyphKey) -> Option<Glyph> {
        self.get_at(key, 0.0)
    }

    /// [`Self::get`] for a cell whose left edge is at the pixel `x`, which the
    /// characters drawn by the terminal need: their mask ends where the next cell
    /// starts.
    pub fn get_at(&mut self, key: GlyphKey, x: f32) -> Option<Glyph> {
        if is_builtin(key.c) {
            return self.builtin_glyph(key, x);
        }
        let shaped = self.shaped(key)?;
        Some(self.raster(shaped.raster)?.offset_by(shaped.offset))
    }

    /// The mask of `key`, a character of [`is_builtin`], filling the cell at `x`.
    /// Bold and italic do not change it.
    fn builtin_glyph(&mut self, key: GlyphKey, x: f32) -> Option<Glyph> {
        let cell = self.grid(key.font).1;
        // With a fractional cell width, cells are rounded to whole pixels, so their
        // widths differ by one. The bias makes two masks overlap rather than leave a
        // gap should the sum round apart from the origin of the next cell.
        let right = (x + cell.width + 1.0 / 64.0).round();
        let width = (right - x.round()).max(1.0) as u32;
        let height = cell.height as u32;
        if let Some(glyph) = self.builtin.get(&(key.c, width, height)) {
            return *glyph;
        }
        let glyph = self.allocate(Page::Mask, width, height).map(|region| {
            self.uploads.push(Upload {
                page: Page::Mask,
                region,
                data: builtin::mask(key.c, width, height),
            });
            Glyph {
                page: Page::Mask,
                region,
                left: 0,
                top: 0,
            }
        });
        self.builtin.insert((key.c, width, height), glyph);
        glyph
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
        let id = key.font.faces;
        let attrs = match self.fallback_face(id, key.c, key.bold, key.italic) {
            Some(found) => {
                let wanted = self.face(id, key.bold, key.italic).wanted.1;
                let name = Family::Name(&self.set(id).fallback[found.family]);
                self.attrs(name, found.weight, found.style, wanted)
            }
            None => self.grid_attrs(id, key.bold, key.italic),
        };
        let metrics = self.grid(key.font).0;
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
        // Centered in the columns the character covers, spacing included.
        let columns = key.c.width().unwrap_or(1).max(1);
        let shift = self.spacing_shift(key.font.faces, columns);
        let physical = run.glyphs.first()?.physical((shift, 0.0), 1.0);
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

    /// The glyphs of the run `text`. The characters served by the fallback list are
    /// shaped alone, outside ligatures, and the stretches between them together.
    fn shape_text(
        &mut self,
        text: &str,
        font: GridFont,
        bold: bool,
        italic: bool,
    ) -> Vec<RunGlyph> {
        if self.set(font.faces).fallback.is_empty() {
            return self.shape_stretch(text, font, bold, italic);
        }
        let mut glyphs = Vec::new();
        // Byte and cell where the current stretch starts.
        let mut start = (0, 0);
        for (cell, (byte, c)) in text.char_indices().enumerate() {
            if self.fallback_face(font.faces, c, bold, italic).is_none() {
                continue;
            }
            self.push_stretch(
                &text[start.0..byte],
                start.1,
                font,
                bold,
                italic,
                &mut glyphs,
            );
            start = (byte + c.len_utf8(), cell + 1);
            let alone = self.shaped(GlyphKey::grid(c, font, bold, italic));
            if let (Some(alone), Ok(cell)) = (alone, u16::try_from(cell)) {
                glyphs.push(RunGlyph {
                    cell,
                    raster: alone.raster,
                    offset: alone.offset,
                    ligated: false,
                });
            }
        }
        self.push_stretch(&text[start.0..], start.1, font, bold, italic, &mut glyphs);
        glyphs
    }

    /// Appends to `glyphs` those of `text`, a stretch of a run starting at its cell
    /// `first`.
    fn push_stretch(
        &mut self,
        text: &str,
        first: usize,
        font: GridFont,
        bold: bool,
        italic: bool,
        glyphs: &mut Vec<RunGlyph>,
    ) {
        if text.is_empty() {
            return;
        }
        let stretch = self.shape_stretch(text, font, bold, italic);
        glyphs.extend(stretch.into_iter().filter_map(|glyph| {
            let cell = u16::try_from(first + usize::from(glyph.cell)).ok()?;
            Some(RunGlyph { cell, ..glyph })
        }));
    }

    /// The glyphs of `text` shaped together with the requested face.
    fn shape_stretch(
        &mut self,
        text: &str,
        font: GridFont,
        bold: bool,
        italic: bool,
    ) -> Vec<RunGlyph> {
        let attrs = self.grid_attrs(font.faces, bold, italic);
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
            // A ligature is centered in all the cells of its cluster.
            let cells = cell_of(glyph.end) - cell;
            let shift = self.spacing_shift(font.faces, cells);
            let physical = glyph.physical((shift - cluster.1, 0.0), 1.0);
            let alone = self.shaped(GlyphKey::grid(c, font, bold, italic));
            let same_glyph = alone.is_some_and(|alone| {
                (alone.raster.font_id, alone.raster.glyph_id)
                    == (physical.cache_key.font_id, physical.cache_key.glyph_id)
            });
            glyphs.push(RunGlyph {
                cell: index,
                raster: physical.cache_key,
                offset: [physical.x, line_y + physical.y],
                ligated: cells > 1 || !same_glyph,
            });
        }
        glyphs
    }

    /// Moves a glyph covering `cells` cells of the face set `id` by half their letter
    /// spacing, in pixels.
    fn spacing_shift(&self, id: FaceSetId, cells: usize) -> f32 {
        self.set(id).letter_spacing * cells as f32 / 2.0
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
mod tests;
