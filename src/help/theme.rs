//! The look of the help panel: its two shades, light and dark, each a palette chosen
//! for reading, and the sizes of its text.
//!
//! The panel follows the shade of the terminal's theme until the user picks one with
//! the button of its header; the choice is remembered in `help.json`. Only the panel
//! changes: the settings tab beside it keeps the colors of the terminal's theme.

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, Visuals};
use serde::{Deserialize, Serialize};

use crate::renderer::egui_layer::search_box;

/// The shade of the help panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shade {
    Light,
    Dark,
}

impl Shade {
    /// The shade matching egui's `dark_mode`.
    pub fn of_dark_mode(dark: bool) -> Self {
        if dark { Shade::Dark } else { Shade::Light }
    }

    /// The other shade.
    pub fn toggled(self) -> Self {
        match self {
            Shade::Light => Shade::Dark,
            Shade::Dark => Shade::Light,
        }
    }

    /// The colors of the shade.
    pub fn theme(self) -> &'static Theme {
        match self {
            Shade::Light => &LIGHT,
            Shade::Dark => &DARK,
        }
    }
}

/// The colors of the kinds of changes of the version log, each readable as a shape on
/// the background of its shade (3:1, the minimum for graphics), with the background
/// itself drawn on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Hues {
    pub feature: Color32,
    pub breaking: Color32,
    pub removed: Color32,
    pub deprecated: Color32,
    pub change: Color32,
    pub performance: Color32,
    pub security: Color32,
    pub fix: Color32,
}

/// The colors of the panel in one shade.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub dark: bool,
    /// Behind the page and the header.
    pub background: Color32,
    /// Behind the header row of a table and the buttons at rest.
    pub surface: Color32,
    /// Behind a button or a row under the mouse.
    pub hover: Color32,
    /// Behind the text fields.
    pub field: Color32,
    /// The text of the page.
    pub text: Color32,
    /// Secondary text: the page of a search result, numbers of a list.
    pub muted: Color32,
    /// The headings.
    pub heading: Color32,
    /// The links, and what has the focus.
    pub accent: Color32,
    /// A link under the mouse.
    pub accent_hover: Color32,
    /// Behind a code block.
    pub code_background: Color32,
    /// Behind code inside a sentence.
    pub inline_code: Color32,
    /// The text of code.
    pub code: Color32,
    /// Lines: borders, separators, rules.
    pub border: Color32,
    /// Every other row of a table.
    pub stripe: Color32,
    /// Behind a quote.
    pub quote_background: Color32,
    /// The bar on the left of a quote.
    pub quote_bar: Color32,
    /// Behind a text the search found, and the one it went to.
    pub highlight: Color32,
    pub highlight_active: Color32,
    /// Behind selected text.
    pub selection: Color32,
    /// The kinds of changes of the version log.
    pub hues: Hues,
}

impl Theme {
    /// The colors of the search fields.
    pub fn search_box(&self) -> search_box::Colors {
        search_box::Colors {
            icon: self.muted,
            hovered: self.heading,
            hover: self.hover,
        }
    }
}

/// Light: a warm paper white, ink text, a deep blue for the links.
pub const LIGHT: Theme = Theme {
    dark: false,
    background: Color32::from_rgb(0xfb, 0xfa, 0xf8),
    surface: Color32::from_rgb(0xf1, 0xef, 0xea),
    hover: Color32::from_rgb(0xe9, 0xe6, 0xdf),
    field: Color32::from_rgb(0xff, 0xff, 0xff),
    text: Color32::from_rgb(0x2b, 0x2c, 0x30),
    muted: Color32::from_rgb(0x5f, 0x63, 0x6a),
    heading: Color32::from_rgb(0x16, 0x17, 0x1b),
    accent: Color32::from_rgb(0x1d, 0x5b, 0xbf),
    accent_hover: Color32::from_rgb(0x13, 0x45, 0x96),
    code_background: Color32::from_rgb(0xf3, 0xf1, 0xec),
    inline_code: Color32::from_rgb(0xec, 0xe9, 0xe3),
    code: Color32::from_rgb(0x2f, 0x33, 0x3a),
    border: Color32::from_rgb(0xe0, 0xdc, 0xd4),
    stripe: Color32::from_rgb(0xf6, 0xf4, 0xf0),
    quote_background: Color32::from_rgb(0xef, 0xf3, 0xfa),
    quote_bar: Color32::from_rgb(0x7f, 0xa4, 0xde),
    highlight: Color32::from_rgb(0xff, 0xe8, 0x99),
    highlight_active: Color32::from_rgb(0xff, 0xc2, 0x4d),
    selection: Color32::from_rgb(0xcc, 0xde, 0xf8),
    hues: Hues {
        feature: Color32::from_rgb(0x1f, 0x8a, 0x4c),
        breaking: Color32::from_rgb(0xc6, 0x2d, 0x2d),
        removed: Color32::from_rgb(0xa8, 0x54, 0x5c),
        deprecated: Color32::from_rgb(0xb7, 0x79, 0x1f),
        change: Color32::from_rgb(0x1d, 0x5b, 0xbf),
        performance: Color32::from_rgb(0x0e, 0x7c, 0x8f),
        security: Color32::from_rgb(0xa7, 0x3f, 0x9b),
        fix: Color32::from_rgb(0x5b, 0x8a, 0x6b),
    },
};

/// Dark: a deep blue-grey, soft light text, a clear blue for the links.
pub const DARK: Theme = Theme {
    dark: true,
    background: Color32::from_rgb(0x1b, 0x1d, 0x22),
    surface: Color32::from_rgb(0x24, 0x27, 0x2e),
    hover: Color32::from_rgb(0x2d, 0x31, 0x3a),
    field: Color32::from_rgb(0x14, 0x16, 0x1a),
    text: Color32::from_rgb(0xd8, 0xdb, 0xe0),
    muted: Color32::from_rgb(0x9a, 0xa0, 0xaa),
    heading: Color32::from_rgb(0xf2, 0xf4, 0xf7),
    accent: Color32::from_rgb(0x7c, 0xb2, 0xff),
    accent_hover: Color32::from_rgb(0xa8, 0xcc, 0xff),
    code_background: Color32::from_rgb(0x23, 0x26, 0x2d),
    inline_code: Color32::from_rgb(0x2c, 0x30, 0x38),
    code: Color32::from_rgb(0xe1, 0xe4, 0xe9),
    border: Color32::from_rgb(0x33, 0x37, 0x40),
    stripe: Color32::from_rgb(0x20, 0x22, 0x28),
    quote_background: Color32::from_rgb(0x1f, 0x26, 0x33),
    quote_bar: Color32::from_rgb(0x4d, 0x7c, 0xc4),
    highlight: Color32::from_rgb(0x4f, 0x44, 0x18),
    highlight_active: Color32::from_rgb(0x7a, 0x53, 0x00),
    selection: Color32::from_rgb(0x2e, 0x4a, 0x78),
    hues: Hues {
        feature: Color32::from_rgb(0x4c, 0xc2, 0x7a),
        breaking: Color32::from_rgb(0xff, 0x6b, 0x6b),
        removed: Color32::from_rgb(0xc9, 0x77, 0x7d),
        deprecated: Color32::from_rgb(0xf2, 0xc1, 0x4e),
        change: Color32::from_rgb(0x7c, 0xb2, 0xff),
        performance: Color32::from_rgb(0x4c, 0xc9, 0xd9),
        security: Color32::from_rgb(0xd9, 0x8a, 0xdf),
        fix: Color32::from_rgb(0x7f, 0xb0, 0x8f),
    },
};

/// Rounding of the buttons, fields, code blocks and tables.
pub const RADIUS: u8 = 6;

/// The egui look of the panel's widgets (buttons, the search field, the menu of the
/// pages) in `theme`.
pub fn visuals(theme: &Theme) -> Visuals {
    let mut visuals = if theme.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let radius = CornerRadius::same(RADIUS);
    let border = Stroke::new(1.0, theme.border);
    visuals.override_text_color = None;
    visuals.panel_fill = theme.background;
    visuals.window_fill = theme.background;
    visuals.window_stroke = border;
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.extreme_bg_color = theme.field;
    visuals.faint_bg_color = theme.stripe;
    visuals.code_bg_color = theme.inline_code;
    visuals.hyperlink_color = theme.accent;
    visuals.weak_text_color = Some(theme.muted);
    visuals.selection.bg_fill = theme.selection;
    visuals.selection.stroke = Stroke::new(1.0, theme.accent);
    visuals.text_cursor.stroke = Stroke::new(2.0, theme.accent);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = theme.background;
    widgets.noninteractive.weak_bg_fill = theme.background;
    widgets.noninteractive.bg_stroke = border;
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme.text);
    widgets.noninteractive.corner_radius = radius;
    for state in [&mut widgets.inactive, &mut widgets.open] {
        state.bg_fill = theme.surface;
        state.weak_bg_fill = theme.surface;
        state.bg_stroke = border;
        state.fg_stroke = Stroke::new(1.0, theme.text);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    for state in [&mut widgets.hovered, &mut widgets.active] {
        state.bg_fill = theme.hover;
        state.weak_bg_fill = theme.hover;
        state.bg_stroke = Stroke::new(1.0, theme.muted);
        state.fg_stroke = Stroke::new(1.5, theme.heading);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    visuals
}

/// A size of text of the page: its font size and the height of its lines, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextSize {
    pub size: f32,
    pub line: f32,
}

/// The body text: 15 points on lines of 24, about 1.6 times the size.
pub const BODY: TextSize = TextSize {
    size: 15.0,
    line: 24.0,
};
/// Secondary text: the page of a search result, the footer.
pub const SMALL: TextSize = TextSize {
    size: 12.5,
    line: 18.0,
};
/// Code, in blocks and inside sentences.
pub const CODE: TextSize = TextSize {
    size: 13.5,
    line: 20.0,
};

/// The look of a heading level: its text, and the space above and below it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadingLook {
    pub text: TextSize,
    pub above: f32,
    pub below: f32,
    /// A line under it, across the page.
    pub rule: bool,
}

/// The look of a heading of `level` (1 for `#`).
pub fn heading(level: u8) -> HeadingLook {
    match level {
        1 => HeadingLook {
            text: TextSize {
                size: 26.0,
                line: 34.0,
            },
            above: 30.0,
            below: 14.0,
            rule: false,
        },
        2 => HeadingLook {
            text: TextSize {
                size: 20.0,
                line: 28.0,
            },
            above: 30.0,
            below: 12.0,
            rule: true,
        },
        3 => HeadingLook {
            text: TextSize {
                size: 17.0,
                line: 25.0,
            },
            above: 22.0,
            below: 8.0,
            rule: false,
        },
        _ => HeadingLook {
            text: TextSize {
                size: 15.0,
                line: 24.0,
            },
            above: 18.0,
            below: 6.0,
            rule: false,
        },
    }
}

/// Space between two paragraphs, lists, tables or code blocks.
pub const BLOCK_GAP: f32 = 14.0;
/// Space between two items of a list.
pub const ITEM_GAP: f32 = 5.0;
/// Width the marks of a list take, before its items.
pub const LIST_INDENT: f32 = 24.0;
/// Space around the page, on its sides and at its top.
pub const PAGE_MARGIN: f32 = 24.0;
/// Widest a line of the page gets: about 75 characters of body text.
pub const MAX_LINE: f32 = 680.0;
/// Space inside a cell of a table.
pub const CELL_PADDING: egui::Vec2 = egui::vec2(10.0, 6.0);
/// Space inside a code block.
pub const CODE_PADDING: egui::Vec2 = egui::vec2(14.0, 11.0);

/// The family of bold text: the sans-serif face installed in bold, see
/// `renderer::egui_layer::fonts`.
pub fn bold_family() -> FontFamily {
    FontFamily::Name(crate::renderer::egui_layer::fonts::BOLD.into())
}

/// The family of italic text, as [`bold_family`].
pub fn italic_family() -> FontFamily {
    FontFamily::Name(crate::renderer::egui_layer::fonts::ITALIC.into())
}

/// The families the panel writes with, those the egui context lacks replaced by the
/// regular one (a context without the faces of the window, in the tests).
#[derive(Debug, Clone, PartialEq)]
pub struct Faces {
    pub bold: FontFamily,
    pub italic: FontFamily,
}

impl Faces {
    /// The faces installed in `ctx`.
    pub fn of(ctx: &egui::Context) -> Self {
        let has = |family: &FontFamily| {
            ctx.fonts(|fonts| fonts.definitions().families.contains_key(family))
        };
        let pick = |family: FontFamily| {
            if has(&family) {
                family
            } else {
                FontFamily::Proportional
            }
        };
        Self {
            bold: pick(bold_family()),
            italic: pick(italic_family()),
        }
    }

    /// The font of text `size`, bold and italic as asked.
    pub fn font(&self, size: f32, bold: bool, italic: bool) -> FontId {
        let family = match (bold, italic) {
            (true, _) => self.bold.clone(),
            (false, true) => self.italic.clone(),
            (false, false) => FontFamily::Proportional,
        };
        FontId::new(size, family)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The relative luminance of `color` (WCAG 2).
    fn luminance(color: Color32) -> f32 {
        let channel = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    /// The contrast ratio of two colors (WCAG 2): from 1 to 21.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// WCAG AA for body text.
    const AA: f32 = 4.5;

    #[test]
    fn the_contrast_of_black_on_white_is_21() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 0.01);
    }

    #[test]
    fn every_text_of_both_shades_reads_at_least_at_wcag_aa() {
        for theme in [&LIGHT, &DARK] {
            let pairs = [
                ("text", theme.text, theme.background),
                ("heading", theme.heading, theme.background),
                ("muted", theme.muted, theme.background),
                ("muted on surface", theme.muted, theme.surface),
                ("link", theme.accent, theme.background),
                ("link under the mouse", theme.accent_hover, theme.background),
                ("link in a quote", theme.accent, theme.quote_background),
                ("text in a quote", theme.text, theme.quote_background),
                ("code", theme.code, theme.code_background),
                ("inline code", theme.code, theme.inline_code),
                ("text of a striped row", theme.text, theme.stripe),
                ("header of a table", theme.heading, theme.surface),
                ("text found", theme.text, theme.highlight),
                ("text gone to", theme.text, theme.highlight_active),
                ("selected text", theme.text, theme.selection),
                ("field", theme.text, theme.field),
                ("button under the mouse", theme.heading, theme.hover),
            ];
            for (what, fg, bg) in pairs {
                let ratio = contrast(fg, bg);
                assert!(ratio >= AA, "{} {what}: {ratio:.2}", theme.dark);
            }
            // The body text reads at AAA.
            assert!(contrast(theme.text, theme.background) >= 7.0);
        }
    }

    #[test]
    fn every_hue_of_the_version_log_shows_on_the_background_and_carries_it() {
        for theme in [&LIGHT, &DARK] {
            let hues = &theme.hues;
            let all = [
                ("feature", hues.feature),
                ("breaking", hues.breaking),
                ("removed", hues.removed),
                ("deprecated", hues.deprecated),
                ("change", hues.change),
                ("performance", hues.performance),
                ("security", hues.security),
                ("fix", hues.fix),
            ];
            for (what, hue) in all {
                // A badge on the page, and the icon (the background) on the badge.
                let ratio = contrast(hue, theme.background);
                assert!(ratio >= 3.0, "{} {what}: {ratio:.2}", theme.dark);
            }
            // The hues of the kinds are told apart.
            for (index, (_, hue)) in all.iter().enumerate() {
                assert!(all[index + 1..].iter().all(|(_, other)| other != hue));
            }
        }
    }

    #[test]
    fn the_lines_are_seen_without_drawing_the_eye() {
        for theme in [&LIGHT, &DARK] {
            let ratio = contrast(theme.border, theme.background);
            assert!((1.1..2.0).contains(&ratio), "{}: {ratio:.2}", theme.dark);
        }
    }

    #[test]
    fn a_shade_toggles_and_follows_dark_mode() {
        assert_eq!(Shade::of_dark_mode(true), Shade::Dark);
        assert_eq!(Shade::of_dark_mode(false), Shade::Light);
        assert_eq!(Shade::Dark.toggled(), Shade::Light);
        assert_eq!(Shade::Light.toggled(), Shade::Dark);
        assert!(Shade::Dark.theme().dark);
        assert!(!Shade::Light.theme().dark);
    }

    #[test]
    fn the_widgets_take_the_colors_of_the_shade() {
        let visuals = visuals(&DARK);
        assert!(visuals.dark_mode);
        assert_eq!(visuals.panel_fill, DARK.background);
        assert_eq!(visuals.widgets.noninteractive.fg_stroke.color, DARK.text);
        assert_eq!(visuals.widgets.hovered.bg_fill, DARK.hover);
        assert_eq!(visuals.hyperlink_color, DARK.accent);
        assert!(!super::visuals(&LIGHT).dark_mode);
    }

    #[test]
    fn headings_shrink_with_their_level_and_stay_above_the_body() {
        let sizes: Vec<f32> = (1..=4).map(|level| heading(level).text.size).collect();
        assert!(sizes.windows(2).all(|pair| pair[0] > pair[1]), "{sizes:?}");
        assert!(sizes[3] >= BODY.size);
        assert_eq!(heading(6), heading(4));
        for level in 1..=4 {
            let look = heading(level);
            assert!(look.text.line >= look.text.size * 1.2, "{level}");
        }
    }

    // The body text leaves room between its lines.
    const _: () = assert!(BODY.line >= BODY.size * 1.5);

    #[test]
    fn a_context_without_the_faces_writes_with_the_regular_one() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let faces = Faces::of(&ctx);
        assert_eq!(faces.bold, FontFamily::Proportional);
        assert_eq!(faces.font(15.0, true, false).size, 15.0);
    }
}
