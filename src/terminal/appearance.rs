//! Appearance of a pane: the colors and the font of the profiles that apply to it, those
//! of the matching rules then its own, over those of the window.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use alacritty_terminal::vte::ansi::Rgb;

use crate::config::profiles::{self, FontSize, ProfileFont};
use crate::config::{FaceChoices, MAX_FONT_SIZE, MIN_FONT_SIZE};
use crate::renderer::FaceOverrides;
use crate::theme::palette::Palette;
use crate::theme::tab_color::TabColor;
use crate::theme::{self, ColorKey};

/// How a pane looks.
#[derive(Debug, Clone)]
pub struct Appearance {
    /// Colors of the grid and of the title bar of the pane. A pane that changes none of
    /// them shares the `Arc` of the window.
    pub palette: Arc<Palette>,
    pub font: PaneFont,
    /// Color of the tab while this pane is its active one; a color given to the tab wins.
    pub tab_color: Option<TabColor>,
}

/// The grid font of a pane, where it differs from that of the window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaneFont {
    /// `None` is the family of `config.toml`.
    pub family: Option<Arc<str>>,
    size: Option<FontSize>,
    /// `None` is `font.line_height`.
    line_height: Option<f32>,
    /// `None` is `font.letter_spacing`.
    letter_spacing: Option<f32>,
    /// `None` is `font.fallback`.
    fallback: Option<Arc<[String]>>,
    /// The keys of the bold and italic faces set over those of `config.toml`.
    styled: Option<Arc<FaceChoices>>,
}

impl PaneFont {
    /// What the face set of the pane changes of the configured one.
    pub fn faces(&self) -> FaceOverrides<'_> {
        FaceOverrides {
            family: self.family.as_deref(),
            line_height: self.line_height,
            letter_spacing: self.letter_spacing,
            fallback: self.fallback.as_deref(),
            styled: self.styled.as_deref(),
        }
    }

    /// Size in points of the pane before its zoom, `configured` being `font.size`.
    pub fn base_size(&self, configured: f32) -> f32 {
        match self.size {
            None => configured,
            Some(FontSize::Absolute(size)) => size,
            Some(FontSize::Relative(delta)) => {
                (configured + delta).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
            }
        }
    }
}

impl From<ProfileFont> for PaneFont {
    fn from(font: ProfileFont) -> Self {
        Self {
            family: font.family.map(Arc::from),
            size: font.size,
            line_height: font.line_height,
            letter_spacing: font.letter_spacing,
            fallback: font.fallback.map(Arc::from),
            styled: (font.faces != FaceChoices::default()).then(|| Arc::new(font.faces)),
        }
    }
}

/// `colors` over `theme`, else over `global`; `global` itself when both leave it as is.
fn resolve(
    global: &Arc<Palette>,
    theme: Option<&Arc<Palette>>,
    colors: &[(ColorKey, Rgb)],
) -> Arc<Palette> {
    let base = theme.unwrap_or(global);
    if colors.is_empty() {
        return Arc::clone(base);
    }
    let mut palette = Palette::clone(base);
    for &(key, color) in colors {
        key.set(&mut palette, Some(color));
    }
    Arc::new(palette)
}

/// The appearance of each profile, read once and kept until [`Appearances::reset`].
pub struct Appearances {
    config_dir: Option<PathBuf>,
    home: Option<PathBuf>,
    /// Colors of the window.
    global: Arc<Palette>,
    themes: RefCell<HashMap<String, Arc<Palette>>>,
    profiles: RefCell<HashMap<String, Appearance>>,
    /// Appearances of several profiles layered, by their names, first one first.
    layered: RefCell<HashMap<Vec<String>, Appearance>>,
}

impl Appearances {
    pub fn new(global: Palette, config_dir: Option<PathBuf>, home: Option<PathBuf>) -> Self {
        Self {
            config_dir,
            home,
            global: Arc::new(global),
            themes: RefCell::default(),
            profiles: RefCell::default(),
            layered: RefCell::default(),
        }
    }

    /// Takes `global` as the colors of the window and reads profiles and themes again.
    pub fn reset(&mut self, global: Palette) {
        self.global = Arc::new(global);
        self.themes.get_mut().clear();
        self.profiles.get_mut().clear();
        self.layered.get_mut().clear();
    }

    /// The appearance of a pane opened with `profile`. Without a profile, or with one
    /// that cannot be read, it is that of the window.
    pub fn of(&self, profile: Option<&str>) -> Appearance {
        let Some(name) = profile else {
            return self.window();
        };
        if let Some(appearance) = self.profiles.borrow().get(name) {
            return appearance.clone();
        }
        let appearance = self.load(&[name]);
        self.profiles
            .borrow_mut()
            .insert(name.to_owned(), appearance.clone());
        appearance
    }

    /// The appearance of a pane opened with `base` while the rules naming `rules` match:
    /// each setting comes from the first of those profiles that has it, then from
    /// `base`, then from the window.
    pub fn of_layers(&self, rules: &[String], base: Option<&str>) -> Appearance {
        if rules.is_empty() {
            return self.of(base);
        }
        let layers: Vec<String> = rules
            .iter()
            .map(String::as_str)
            .chain(base)
            .map(str::to_owned)
            .collect();
        if let Some(appearance) = self.layered.borrow().get(&layers) {
            return appearance.clone();
        }
        let names: Vec<&str> = layers.iter().map(String::as_str).collect();
        let appearance = self.load(&names);
        self.layered.borrow_mut().insert(layers, appearance.clone());
        appearance
    }

    /// The color of a tab given `manual` by the user, whose active pane was opened with
    /// `base` and matches `rules`.
    pub fn tab_color(
        &self,
        manual: Option<TabColor>,
        rules: &[String],
        base: Option<&str>,
    ) -> Option<TabColor> {
        manual.or_else(|| self.of_layers(rules, base).tab_color)
    }

    fn window(&self) -> Appearance {
        Appearance {
            palette: Arc::clone(&self.global),
            font: PaneFont::default(),
            tab_color: None,
        }
    }

    /// The profiles `names` merged, the first one winning; one that cannot be read
    /// changes nothing.
    fn load(&self, names: &[&str]) -> Appearance {
        let Some(dir) = self.config_dir.as_deref() else {
            return self.window();
        };
        let mut theme = None;
        let mut colors = Vec::new();
        let mut font = ProfileFont::default();
        let mut tab_color = None;
        for &name in names {
            let Some((profile, _)) = profiles::load(dir, name, self.home.as_deref()) else {
                continue;
            };
            tab_color = tab_color.or(profile.tab_color);
            theme = theme.or_else(|| profile.theme.as_deref().and_then(|name| self.theme(name)));
            for (key, color) in profile.colors {
                if !colors.iter().any(|&(set, _)| set == key) {
                    colors.push((key, color));
                }
            }
            font.family = font.family.or(profile.font.family);
            font.size = font.size.or(profile.font.size);
            font.line_height = font.line_height.or(profile.font.line_height);
            font.letter_spacing = font.letter_spacing.or(profile.font.letter_spacing);
            font.fallback = font.fallback.or(profile.font.fallback);
            font.faces = font.faces.or(&profile.font.faces);
        }
        Appearance {
            palette: resolve(&self.global, theme.as_ref(), &colors),
            font: font.into(),
            tab_color,
        }
    }

    /// The theme `name`; `None` when there is no such theme, so that the window's
    /// colors stay.
    fn theme(&self, name: &str) -> Option<Arc<Palette>> {
        if let Some(palette) = self.themes.borrow().get(name) {
            return Some(Arc::clone(palette));
        }
        let dir = self.config_dir.as_deref();
        if !theme::exists(name, dir) {
            return None;
        }
        // The errors of the file are reported with those of the configuration.
        let palette = Arc::new(theme::load(name, dir).0);
        self.themes
            .borrow_mut()
            .insert(name.to_owned(), Arc::clone(&palette));
        Some(palette)
    }
}

#[cfg(test)]
mod tests;
