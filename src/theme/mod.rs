//! Color themes: TOML files read key by key into a [`Palette`], built-in themes embedded
//! in the binary, and resolution of a theme name.
//!
//! A theme file has a `[colors]` table (with `[colors.normal]` and `[colors.bright]` for
//! the 16 ANSI colors) and a `[ui]` table. A missing or invalid color keeps the value of
//! the base palette (`graphene-night`), so a partial user theme still works.

pub mod appearance;
pub mod contrast;
pub mod edit;
pub mod import;
pub mod palette;
pub mod tab_color;

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use alacritty_terminal::vte::ansi::Rgb;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::config::{CONFIG_FILE, ConfigError, ConfigErrorKind, key_path, parse_root};
use crate::i18n::{ConfigMsg, ValueError};
use crate::renderer::frame::blend;
use crate::theme::palette::{Palette, build_indexed};

/// Theme used when the configured one cannot be found.
pub const DEFAULT_THEME: &str = "graphene-night";

/// Subdirectory of the config directory holding user themes.
pub const THEMES_DIR: &str = "themes";

/// The themes used while following a system which asks for more contrast.
pub const HIGH_CONTRAST_DARK: &str = "graphene-contrast-dark";
pub const HIGH_CONTRAST_LIGHT: &str = "graphene-contrast-light";

/// Built-in themes, by name.
pub const BUILT_IN: &[(&str, &str)] = &[
    (
        "graphene-night",
        include_str!("../../themes/graphene-night.toml"),
    ),
    (
        "graphene-day",
        include_str!("../../themes/graphene-day.toml"),
    ),
    (
        "graphene-contrast-dark",
        include_str!("../../themes/graphene-contrast-dark.toml"),
    ),
    (
        "graphene-contrast-light",
        include_str!("../../themes/graphene-contrast-light.toml"),
    ),
    (
        "solarized-dark",
        include_str!("../../themes/solarized-dark.toml"),
    ),
    (
        "solarized-light",
        include_str!("../../themes/solarized-light.toml"),
    ),
    (
        "gruvbox-dark",
        include_str!("../../themes/gruvbox-dark.toml"),
    ),
    (
        "gruvbox-light",
        include_str!("../../themes/gruvbox-light.toml"),
    ),
    (
        "catppuccin-mocha",
        include_str!("../../themes/catppuccin-mocha.toml"),
    ),
    (
        "catppuccin-latte",
        include_str!("../../themes/catppuccin-latte.toml"),
    ),
    ("dracula", include_str!("../../themes/dracula.toml")),
    ("nord", include_str!("../../themes/nord.toml")),
    ("tokyo-night", include_str!("../../themes/tokyo-night.toml")),
    ("one-dark", include_str!("../../themes/one-dark.toml")),
    ("rose-pine", include_str!("../../themes/rose-pine.toml")),
    (
        "rose-pine-dawn",
        include_str!("../../themes/rose-pine-dawn.toml"),
    ),
    (
        "everforest-dark",
        include_str!("../../themes/everforest-dark.toml"),
    ),
    ("kanagawa", include_str!("../../themes/kanagawa.toml")),
    ("ayu-dark", include_str!("../../themes/ayu-dark.toml")),
    ("nightfox", include_str!("../../themes/nightfox.toml")),
];

/// Hidden themes, by name: loadable like built-in themes, but only listed by
/// [`available`] once unlocked (`theme.unlocked`).
pub const HIDDEN: &[(&str, &str)] = &[(
    crate::easter_eggs::HIDDEN_THEME,
    include_str!("../../themes/phosphor-crt.toml"),
)];

/// Reference (`&` or `&mut`) to the required color a [`ColorKey`] stores in a
/// [`Palette`]; `None` for the optional selection foreground.
macro_rules! color_slot {
    ($key:expr, $palette:expr, $($r:tt)+) => {{
        let palette = $palette;
        match $key {
            ColorKey::Foreground => Some($($r)+ palette.foreground),
            ColorKey::Background => Some($($r)+ palette.background),
            ColorKey::Cursor => Some($($r)+ palette.cursor),
            ColorKey::CursorText => Some($($r)+ palette.cursor_text),
            ColorKey::SelectionBackground => Some($($r)+ palette.selection_background),
            ColorKey::SelectionForeground => None,
            ColorKey::NormalBlack => Some($($r)+ palette.indexed[0]),
            ColorKey::NormalRed => Some($($r)+ palette.indexed[1]),
            ColorKey::NormalGreen => Some($($r)+ palette.indexed[2]),
            ColorKey::NormalYellow => Some($($r)+ palette.indexed[3]),
            ColorKey::NormalBlue => Some($($r)+ palette.indexed[4]),
            ColorKey::NormalMagenta => Some($($r)+ palette.indexed[5]),
            ColorKey::NormalCyan => Some($($r)+ palette.indexed[6]),
            ColorKey::NormalWhite => Some($($r)+ palette.indexed[7]),
            ColorKey::BrightBlack => Some($($r)+ palette.indexed[8]),
            ColorKey::BrightRed => Some($($r)+ palette.indexed[9]),
            ColorKey::BrightGreen => Some($($r)+ palette.indexed[10]),
            ColorKey::BrightYellow => Some($($r)+ palette.indexed[11]),
            ColorKey::BrightBlue => Some($($r)+ palette.indexed[12]),
            ColorKey::BrightMagenta => Some($($r)+ palette.indexed[13]),
            ColorKey::BrightCyan => Some($($r)+ palette.indexed[14]),
            ColorKey::BrightWhite => Some($($r)+ palette.indexed[15]),
            ColorKey::TabBarBackground => Some($($r)+ palette.ui.tab_bar_background),
            ColorKey::TabActiveBackground => Some($($r)+ palette.ui.tab_active_background),
            ColorKey::TabActiveText => Some($($r)+ palette.ui.tab_active_text),
            ColorKey::TabInactiveText => Some($($r)+ palette.ui.tab_inactive_text),
            ColorKey::PaneBorder => Some($($r)+ palette.ui.pane_border),
            ColorKey::PaneBroadcast => Some($($r)+ palette.ui.pane_broadcast),
            ColorKey::PaletteBackground => Some($($r)+ palette.ui.palette_background),
            ColorKey::PaletteText => Some($($r)+ palette.ui.palette_text),
            ColorKey::PaletteMatch => Some($($r)+ palette.ui.palette_match),
            ColorKey::PaletteSelectionBackground => {
                Some($($r)+ palette.ui.palette_selection_background)
            }
            ColorKey::BannerBackground => Some($($r)+ palette.ui.banner_background),
            ColorKey::BannerText => Some($($r)+ palette.ui.banner_text),
            ColorKey::SearchMatchBackground => Some($($r)+ palette.ui.search_match_background),
            ColorKey::SearchCurrentBackground => {
                Some($($r)+ palette.ui.search_current_background)
            }
            ColorKey::HintLabelForeground => Some($($r)+ palette.ui.hint_label_foreground),
            ColorKey::HintLabelBackground => Some($($r)+ palette.ui.hint_label_background),
            ColorKey::HintTargetBackground => Some($($r)+ palette.ui.hint_target_background),
            ColorKey::HintCheckedBackground => {
                Some($($r)+ palette.ui.hint_checked_background)
            }
        }
    }};
}

/// Every color of a theme file, with its key path. The parser and the theme editor
/// both resolve keys through this table, so they cannot drift apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorKey {
    Foreground,
    Background,
    Cursor,
    CursorText,
    SelectionBackground,
    SelectionForeground,
    NormalBlack,
    NormalRed,
    NormalGreen,
    NormalYellow,
    NormalBlue,
    NormalMagenta,
    NormalCyan,
    NormalWhite,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
    TabBarBackground,
    TabActiveBackground,
    TabActiveText,
    TabInactiveText,
    PaneBorder,
    PaneBroadcast,
    PaletteBackground,
    PaletteText,
    PaletteMatch,
    PaletteSelectionBackground,
    BannerBackground,
    BannerText,
    SearchMatchBackground,
    SearchCurrentBackground,
    HintLabelForeground,
    HintLabelBackground,
    HintTargetBackground,
    HintCheckedBackground,
}

impl ColorKey {
    /// Every key, in theme file order: terminal colors, normal ANSI, bright ANSI, UI.
    pub const ALL: [ColorKey; 40] = [
        Self::Foreground,
        Self::Background,
        Self::Cursor,
        Self::CursorText,
        Self::SelectionBackground,
        Self::SelectionForeground,
        Self::NormalBlack,
        Self::NormalRed,
        Self::NormalGreen,
        Self::NormalYellow,
        Self::NormalBlue,
        Self::NormalMagenta,
        Self::NormalCyan,
        Self::NormalWhite,
        Self::BrightBlack,
        Self::BrightRed,
        Self::BrightGreen,
        Self::BrightYellow,
        Self::BrightBlue,
        Self::BrightMagenta,
        Self::BrightCyan,
        Self::BrightWhite,
        Self::TabBarBackground,
        Self::TabActiveBackground,
        Self::TabActiveText,
        Self::TabInactiveText,
        Self::PaneBorder,
        Self::PaneBroadcast,
        Self::PaletteBackground,
        Self::PaletteText,
        Self::PaletteMatch,
        Self::PaletteSelectionBackground,
        Self::BannerBackground,
        Self::BannerText,
        Self::SearchMatchBackground,
        Self::SearchCurrentBackground,
        Self::HintLabelForeground,
        Self::HintLabelBackground,
        Self::HintTargetBackground,
        Self::HintCheckedBackground,
    ];

    /// Key path in a theme file, e.g. `["colors", "normal", "red"]`.
    pub fn path(self) -> &'static [&'static str] {
        match self {
            Self::Foreground => &["colors", "foreground"],
            Self::Background => &["colors", "background"],
            Self::Cursor => &["colors", "cursor"],
            Self::CursorText => &["colors", "cursor_text"],
            Self::SelectionBackground => &["colors", "selection_background"],
            Self::SelectionForeground => &["colors", "selection_foreground"],
            Self::NormalBlack => &["colors", "normal", "black"],
            Self::NormalRed => &["colors", "normal", "red"],
            Self::NormalGreen => &["colors", "normal", "green"],
            Self::NormalYellow => &["colors", "normal", "yellow"],
            Self::NormalBlue => &["colors", "normal", "blue"],
            Self::NormalMagenta => &["colors", "normal", "magenta"],
            Self::NormalCyan => &["colors", "normal", "cyan"],
            Self::NormalWhite => &["colors", "normal", "white"],
            Self::BrightBlack => &["colors", "bright", "black"],
            Self::BrightRed => &["colors", "bright", "red"],
            Self::BrightGreen => &["colors", "bright", "green"],
            Self::BrightYellow => &["colors", "bright", "yellow"],
            Self::BrightBlue => &["colors", "bright", "blue"],
            Self::BrightMagenta => &["colors", "bright", "magenta"],
            Self::BrightCyan => &["colors", "bright", "cyan"],
            Self::BrightWhite => &["colors", "bright", "white"],
            Self::TabBarBackground => &["ui", "tab_bar_background"],
            Self::TabActiveBackground => &["ui", "tab_active_background"],
            Self::TabActiveText => &["ui", "tab_active_text"],
            Self::TabInactiveText => &["ui", "tab_inactive_text"],
            Self::PaneBorder => &["ui", "pane_border"],
            Self::PaneBroadcast => &["ui", "pane_broadcast"],
            Self::PaletteBackground => &["ui", "palette_background"],
            Self::PaletteText => &["ui", "palette_text"],
            Self::PaletteMatch => &["ui", "palette_match"],
            Self::PaletteSelectionBackground => &["ui", "palette_selection_background"],
            Self::BannerBackground => &["ui", "banner_background"],
            Self::BannerText => &["ui", "banner_text"],
            Self::SearchMatchBackground => &["ui", "search_match_background"],
            Self::SearchCurrentBackground => &["ui", "search_current_background"],
            Self::HintLabelForeground => &["ui", "hint_label_foreground"],
            Self::HintLabelBackground => &["ui", "hint_label_background"],
            Self::HintTargetBackground => &["ui", "hint_target_background"],
            Self::HintCheckedBackground => &["ui", "hint_checked_background"],
        }
    }

    /// The key whose path is `path`.
    pub fn from_path(path: &[&str]) -> Option<Self> {
        Self::ALL.into_iter().find(|key| key.path() == path)
    }

    /// Color of this key in `palette`; `None` only for an unset selection foreground.
    pub fn get(self, palette: &Palette) -> Option<Rgb> {
        if self == Self::SelectionForeground {
            return palette.selection_foreground;
        }
        color_slot!(self, palette, &).copied()
    }

    /// Sets this key in `palette`. `None` only applies to the selection foreground and
    /// is ignored for the other keys.
    pub fn set(self, palette: &mut Palette, color: Option<Rgb>) {
        if self == Self::SelectionForeground {
            palette.selection_foreground = color;
        } else if let (Some(slot), Some(color)) = (color_slot!(self, palette, &mut), color) {
            *slot = color;
        }
    }

    /// The group this key is shown in by the theme editor.
    pub fn group(self) -> ColorGroup {
        match self.path() {
            ["colors", "normal", _] => ColorGroup::Normal,
            ["colors", "bright", _] => ColorGroup::Bright,
            ["colors", ..] => ColorGroup::Terminal,
            _ => ColorGroup::Interface,
        }
    }
}

/// A group of color keys in the theme editor, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorGroup {
    /// Text, background, cursor and selection.
    Terminal,
    /// The 8 normal ANSI colors.
    Normal,
    /// The 8 bright ANSI colors.
    Bright,
    /// Tabs, panes, command palette and banners.
    Interface,
}

impl ColorGroup {
    pub const ALL: [ColorGroup; 4] = [Self::Terminal, Self::Normal, Self::Bright, Self::Interface];

    /// The keys of this group, in [`ColorKey::ALL`] order.
    pub fn keys(self) -> impl Iterator<Item = ColorKey> {
        ColorKey::ALL
            .into_iter()
            .filter(move |key| key.group() == self)
    }
}

/// Why a name cannot be used for a new theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    /// Holds `/` or `\`, or starts with `.`: it would point outside the themes directory.
    Invalid,
    /// A user or built-in theme already has this name.
    Taken,
}

impl std::fmt::Display for NameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Empty => "the theme name is empty",
            Self::Invalid => "the theme name cannot contain `/` or `\\` nor start with `.`",
            Self::Taken => "a theme with this name already exists",
        })
    }
}

impl std::error::Error for NameError {}

/// Whether `name` can be read from or written to the themes directory.
fn is_plain(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\']) && !name.starts_with('.')
}

/// Checks a name for a new theme (duplicate or rename): non-empty, no path separator,
/// no leading `.`, and not already used by a user, built-in or hidden theme.
pub fn valid_name(name: &str, config_dir: Option<&Path>) -> Result<(), NameError> {
    if name.is_empty() {
        Err(NameError::Empty)
    } else if !is_plain(name) {
        Err(NameError::Invalid)
    } else if is_hidden(name) || available(config_dir, &[]).iter().any(|theme| theme == name) {
        Err(NameError::Taken)
    } else {
        Ok(())
    }
}

/// User file of a theme, `<config_dir>/themes/<name>.toml`; `None` for a name that
/// would point outside the themes directory.
pub fn user_file(config_dir: &Path, name: &str) -> Option<PathBuf> {
    is_plain(name).then(|| config_dir.join(THEMES_DIR).join(format!("{name}.toml")))
}

/// Whether `name` is a theme of the themes directory or a built-in one.
pub fn exists(name: &str, config_dir: Option<&Path>) -> bool {
    config_dir
        .and_then(|dir| user_file(dir, name))
        .is_some_and(|file| file.is_file())
        || (is_plain(name) && built_in(name).is_some())
}

/// The `graphene-night` palette, parsed once.
pub fn default_palette() -> &'static Palette {
    static DEFAULT: OnceLock<Palette> = OnceLock::new();
    DEFAULT.get_or_init(|| {
        #[expect(
            clippy::expect_used,
            reason = "the default theme is embedded in the binary"
        )]
        let text = built_in(DEFAULT_THEME).expect("graphene-night is built in");
        let (palette, errors) = parse(text, &Palette::blank(), Path::new("graphene-night.toml"));
        debug_assert!(errors.is_empty(), "graphene-night has errors: {errors:?}");
        palette
    })
}

/// Source of a built-in or hidden theme.
pub fn built_in(name: &str) -> Option<&'static str> {
    BUILT_IN
        .iter()
        .chain(HIDDEN)
        .find(|(built_in, _)| *built_in == name)
        .map(|(_, text)| *text)
}

/// Lists user themes (`themes/*.toml`) before built-in themes, then the hidden themes
/// named in `unlocked`, without duplicates.
///
/// If `config_dir` is absent or its themes directory cannot be read, only built-in
/// (and unlocked hidden) themes are returned.
pub fn available(config_dir: Option<&Path>, unlocked: &[String]) -> Vec<String> {
    let mut themes: Vec<String> = config_dir
        .and_then(|dir| {
            let dir = dir.join(THEMES_DIR);
            std::fs::read_dir(&dir)
                .inspect_err(|error| {
                    // The folder is optional.
                    if error.kind() != std::io::ErrorKind::NotFound {
                        log::debug!("cannot list {}: {error}", dir.display());
                    }
                })
                .ok()
        })
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "toml"))
        .filter_map(|path| path.file_stem()?.to_str().map(str::to_owned))
        .collect();
    themes.sort();
    themes.dedup();
    let unlocked = HIDDEN
        .iter()
        .filter(|(name, _)| unlocked.iter().any(|unlocked| unlocked == name));
    for (name, _) in BUILT_IN.iter().chain(unlocked) {
        if !themes.iter().any(|theme| theme == name) {
            themes.push((*name).to_owned());
        }
    }
    themes
}

/// Whether `name` is a hidden theme.
pub fn is_hidden(name: &str) -> bool {
    HIDDEN.iter().any(|(hidden, _)| *hidden == name)
}

/// Resolves a theme name: `<config_dir>/themes/<name>.toml` first, then the built-in
/// themes. An unknown name yields an error and `graphene-night`.
pub fn load(name: &str, config_dir: Option<&Path>) -> (Palette, Vec<ConfigError>) {
    let base = default_palette();
    // A name with a path separator would read outside the themes directory.
    let plain = is_plain(name);

    if let Some(file) = config_dir.and_then(|dir| user_file(dir, name)) {
        match std::fs::read_to_string(&file) {
            Ok(text) => return parse(&text, base, &file),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return (
                    base.clone(),
                    vec![ConfigError::read(
                        file,
                        ConfigMsg::CannotReadTheme(error.to_string()),
                    )],
                );
            }
        }
    }

    if let Some(text) = built_in(name).filter(|_| plain) {
        return parse(text, base, Path::new(&format!("{name}.toml")));
    }

    let file = config_dir.map_or_else(|| PathBuf::from(CONFIG_FILE), |dir| dir.join(CONFIG_FILE));
    (
        base.clone(),
        vec![ConfigError {
            file,
            line: None,
            key: None,
            kind: ConfigErrorKind::InvalidValue,
            detail: Box::new(ConfigMsg::UnknownTheme {
                name: name.to_owned(),
                fallback: DEFAULT_THEME.to_owned(),
            }),
        }],
    )
}

/// Label colors of a theme file that sets none: black on amber stands out from the
/// background and the text of every palette.
const HINT_LABEL_FOREGROUND: Rgb = Rgb {
    r: 0x10,
    g: 0x10,
    b: 0x10,
};
const HINT_LABEL_BACKGROUND: Rgb = Rgb {
    r: 0xff,
    g: 0xc8,
    b: 0x2e,
};

/// Share of the label color in the background of the targets.
const HINT_TARGET_TINT: f32 = 0.18;

/// Gives the hint colors a theme file does not set their values: fixed label colors,
/// targets tinted with them, checked targets in the selection color.
fn derive_hint_colors(palette: &mut Palette, set: &[ColorKey]) {
    let defaults = [
        (ColorKey::HintLabelForeground, HINT_LABEL_FOREGROUND),
        (ColorKey::HintLabelBackground, HINT_LABEL_BACKGROUND),
        (
            ColorKey::HintTargetBackground,
            blend(palette.background, HINT_LABEL_BACKGROUND, HINT_TARGET_TINT),
        ),
        (
            ColorKey::HintCheckedBackground,
            palette.selection_background,
        ),
    ];
    for (key, color) in defaults {
        if !set.contains(&key) {
            key.set(palette, Some(color));
        }
    }
}

/// Parses a theme file on top of `base`: every color found replaces the one of `base`,
/// a missing or invalid one keeps it. A TOML syntax error returns `base` unchanged.
pub fn parse(text: &str, base: &Palette, file: &Path) -> (Palette, Vec<ConfigError>) {
    let mut reader = Reader {
        text,
        file,
        errors: Vec::new(),
    };
    let root = match parse_root(text) {
        Ok(root) => root,
        Err((span, detail)) => {
            reader.error(span, None, ConfigErrorKind::Syntax, *detail);
            return (base.clone(), reader.errors);
        }
    };

    let mut palette = base.clone();
    let mut hint_keys = Vec::new();
    for (key, value) in root.iter() {
        let name = key.get_ref().as_ref();
        let Some(table) = reader.table(name, value) else {
            continue;
        };
        match name {
            "colors" => {
                for (key, value) in table.iter() {
                    let name = key.get_ref().as_ref();
                    match name {
                        "normal" | "bright" => {
                            let path = format!("colors.{name}");
                            let Some(table) = reader.table(&path, value) else {
                                continue;
                            };
                            for (key, value) in table.iter() {
                                let color = key.get_ref().as_ref();
                                reader.key_color(
                                    &mut palette,
                                    &["colors", name, color],
                                    key,
                                    value,
                                );
                            }
                        }
                        _ => reader.key_color(&mut palette, &["colors", name], key, value),
                    }
                }
            }
            "ui" => {
                for (key, value) in table.iter() {
                    let name = key.get_ref().as_ref();
                    reader.key_color(&mut palette, &["ui", name], key, value);
                    hint_keys.extend(ColorKey::from_path(&["ui", name]));
                }
            }
            _ => reader.unknown(key, &[name]),
        }
    }
    derive_hint_colors(&mut palette, &hint_keys);
    #[expect(
        clippy::expect_used,
        reason = "a slice of 16 colors converts to an array of 16"
    )]
    let ansi: [Rgb; 16] = palette.indexed[..16].try_into().expect("16 ANSI colors");
    palette.indexed = build_indexed(ansi);
    // Keys are visited in alphabetical order: report errors in file order.
    reader.errors.sort_by_key(|error| error.line);
    (palette, reader.errors)
}

/// Formats a color as `#rrggbb`, the inverse of [`parse_color`].
pub fn format_color(color: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

/// Parses `#rrggbb`.
pub fn parse_color(text: &str) -> Option<Rgb> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some(Rgb {
        r: (value >> 16) as u8,
        g: (value >> 8) as u8,
        b: value as u8,
    })
}

struct Reader<'a> {
    text: &'a str,
    file: &'a Path,
    errors: Vec<ConfigError>,
}

impl<'a> Reader<'a> {
    fn error(
        &mut self,
        span: Option<Range<usize>>,
        key: Option<&str>,
        kind: ConfigErrorKind,
        detail: ConfigMsg,
    ) {
        let line = span.map(|span| {
            let end = span.start.min(self.text.len());
            self.text.as_bytes()[..end]
                .iter()
                .filter(|&&b| b == b'\n')
                .count()
                + 1
        });
        self.errors.push(ConfigError {
            file: self.file.to_path_buf(),
            line,
            key: key.map(str::to_owned),
            kind,
            detail: Box::new(detail),
        });
    }

    fn unknown(&mut self, key: &Spanned<std::borrow::Cow<'_, str>>, segments: &[&str]) {
        self.error(
            Some(key.span()),
            Some(&key_path(segments)),
            ConfigErrorKind::UnknownKey,
            ConfigMsg::UnknownKey(segments.join(".")),
        );
    }

    fn table<'v, 'de>(
        &mut self,
        path: &str,
        value: &'v Spanned<DeValue<'de>>,
    ) -> Option<&'v DeTable<'de>> {
        match value.get_ref() {
            DeValue::Table(table) => Some(table),
            _ => {
                self.error(
                    Some(value.span()),
                    Some(path),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::MustBeTable(path.to_owned()),
                );
                None
            }
        }
    }

    fn string<'v>(&mut self, value: &'v Spanned<DeValue<'_>>, path: &str) -> Option<&'v str> {
        match value.get_ref() {
            DeValue::String(text) => Some(text.as_ref()),
            _ => {
                self.error(
                    Some(value.span()),
                    Some(path),
                    ConfigErrorKind::InvalidValue,
                    ConfigMsg::InvalidValue {
                        path: path.to_owned(),
                        reason: ValueError::ColorNotString,
                    },
                );
                None
            }
        }
    }

    /// Stores a `#rrggbb` color in `target`; on error `target` is left unchanged.
    fn color(&mut self, value: &Spanned<DeValue<'_>>, path: &str, target: &mut Rgb) {
        let Some(text) = self.string(value, path) else {
            return;
        };
        match parse_color(text) {
            Some(color) => *target = color,
            None => self.error(
                Some(value.span()),
                Some(path),
                ConfigErrorKind::InvalidValue,
                ConfigMsg::InvalidValue {
                    path: path.to_owned(),
                    reason: ValueError::NotAColor(text.to_owned()),
                },
            ),
        }
    }

    /// Reads the color at `path` into `palette`, or reports an unknown key.
    fn key_color(
        &mut self,
        palette: &mut Palette,
        path: &[&str],
        key: &Spanned<std::borrow::Cow<'_, str>>,
        value: &Spanned<DeValue<'_>>,
    ) {
        let dotted = path.join(".");
        match ColorKey::from_path(path) {
            Some(ColorKey::SelectionForeground) => {
                self.optional_color(value, &dotted, &mut palette.selection_foreground);
            }
            Some(color_key) => {
                if let Some(slot) = color_slot!(color_key, &mut *palette, &mut) {
                    self.color(value, &dotted, slot);
                }
            }
            None => self.unknown(key, path),
        }
    }

    /// Like [`Self::color`], an empty string meaning `None`.
    fn optional_color(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        path: &str,
        target: &mut Option<Rgb>,
    ) {
        if let Some("") = self.string_quiet(value) {
            *target = None;
            return;
        }
        let mut color = target.unwrap_or(Rgb { r: 0, g: 0, b: 0 });
        let errors = self.errors.len();
        self.color(value, path, &mut color);
        if self.errors.len() == errors {
            *target = Some(color);
        }
    }

    fn string_quiet<'v>(&self, value: &'v Spanned<DeValue<'_>>) -> Option<&'v str> {
        match value.get_ref() {
            DeValue::String(text) => Some(text.as_ref()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
