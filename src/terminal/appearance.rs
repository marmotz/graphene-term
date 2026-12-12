//! Appearance of a pane: the colors and the font of the profiles that apply to it, those
//! of the matching rules then its own, over those of the window.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use alacritty_terminal::vte::ansi::Rgb;

use crate::config::profiles::{self, FontSize, ProfileFont};
use crate::config::{MAX_FONT_SIZE, MIN_FONT_SIZE};
use crate::theme::palette::Palette;
use crate::theme::{self, ColorKey};

/// How a pane looks.
#[derive(Debug, Clone)]
pub struct Appearance {
    /// Colors of the grid and of the title bar of the pane. A pane that changes none of
    /// them shares the `Arc` of the window.
    pub palette: Arc<Palette>,
    pub font: PaneFont,
}

/// The grid font of a pane, where it differs from that of the window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaneFont {
    /// `None` is the family of `config.toml`.
    pub family: Option<Arc<str>>,
    size: Option<FontSize>,
}

impl PaneFont {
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

    fn window(&self) -> Appearance {
        Appearance {
            palette: Arc::clone(&self.global),
            font: PaneFont::default(),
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
        for &name in names {
            let Some((profile, _)) = profiles::load(dir, name, self.home.as_deref()) else {
                continue;
            };
            theme = theme.or_else(|| profile.theme.as_deref().and_then(|name| self.theme(name)));
            for (key, color) in profile.colors {
                if !colors.iter().any(|&(set, _)| set == key) {
                    colors.push((key, color));
                }
            }
            font.family = font.family.or(profile.font.family);
            font.size = font.size.or(profile.font.size);
        }
        Appearance {
            palette: resolve(&self.global, theme.as_ref(), &colors),
            font: font.into(),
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
mod tests {
    use super::*;
    use std::path::Path;

    const RED: Rgb = Rgb { r: 200, g: 0, b: 0 };

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("graphene-appearance-{name}-{}", std::process::id()));
        let _ignored = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("profiles")).unwrap();
        dir
    }

    fn write_profile(dir: &Path, name: &str, text: &str) {
        std::fs::write(dir.join("profiles").join(format!("{name}.toml")), text).unwrap();
    }

    fn appearances(dir: &Path) -> Appearances {
        Appearances::new(Palette::default(), Some(dir.to_path_buf()), None)
    }

    fn built_in(name: &str) -> Palette {
        theme::load(name, None).0
    }

    #[test]
    fn a_pane_without_profile_shares_the_palette_of_the_window() {
        let dir = temp_dir("none");
        let appearances = appearances(&dir);
        let window = appearances.of(None).palette;
        assert!(Arc::ptr_eq(&window, &appearances.of(None).palette));
        assert!(Arc::ptr_eq(
            &window,
            &appearances.of(Some("absent")).palette
        ));
        write_profile(&dir, "plain", "cwd = \"/tmp\"\n");
        assert!(Arc::ptr_eq(&window, &appearances.of(Some("plain")).palette));
    }

    #[test]
    fn a_profile_theme_replaces_the_colors_of_the_window() {
        let dir = temp_dir("theme");
        write_profile(&dir, "prod", "theme = \"gruvbox-dark\"\n");
        let palette = appearances(&dir).of(Some("prod")).palette;
        assert_eq!(*palette, built_in("gruvbox-dark"));
    }

    #[test]
    fn profile_colors_override_the_theme() {
        let dir = temp_dir("override");
        write_profile(
            &dir,
            "prod",
            "theme = \"gruvbox-dark\"\n[colors]\nbackground = \"#c80000\"\n[colors.normal]\nred = \"#c80000\"\n",
        );
        let palette = appearances(&dir).of(Some("prod")).palette;
        let mut expected = built_in("gruvbox-dark");
        expected.background = RED;
        expected.indexed[1] = RED;
        assert_eq!(*palette, expected);
    }

    #[test]
    fn profile_colors_override_the_window_without_a_theme() {
        let dir = temp_dir("colors");
        write_profile(&dir, "prod", "[colors]\nbackground = \"#c80000\"\n");
        let palette = appearances(&dir).of(Some("prod")).palette;
        let expected = Palette {
            background: RED,
            ..Palette::default()
        };
        assert_eq!(*palette, expected);
    }

    #[test]
    fn an_unknown_theme_keeps_the_colors_of_the_window() {
        let dir = temp_dir("unknown");
        write_profile(&dir, "prod", "theme = \"nope\"\n");
        let appearances = appearances(&dir);
        assert!(Arc::ptr_eq(
            &appearances.of(None).palette,
            &appearances.of(Some("prod")).palette
        ));
    }

    #[test]
    fn a_pane_without_a_profile_font_has_the_font_of_the_window() {
        let dir = temp_dir("font-none");
        write_profile(&dir, "prod", "theme = \"gruvbox-dark\"\n");
        let font = appearances(&dir).of(Some("prod")).font;
        assert_eq!(font, PaneFont::default());
        assert_eq!(font.base_size(14.0), 14.0);
    }

    #[test]
    fn a_profile_gives_a_family_and_an_absolute_size() {
        let dir = temp_dir("font-absolute");
        write_profile(&dir, "prod", "[font]\nfamily = \"Iosevka\"\nsize = 18\n");
        let font = appearances(&dir).of(Some("prod")).font;
        assert_eq!(font.family.as_deref(), Some("Iosevka"));
        assert_eq!(font.base_size(14.0), 18.0);
        assert_eq!(font.base_size(30.0), 18.0);
    }

    #[test]
    fn a_relative_size_is_added_to_the_configured_one_within_bounds() {
        let dir = temp_dir("font-relative");
        write_profile(&dir, "prod", "[font]\nsize = \"+2\"\n");
        let font = appearances(&dir).of(Some("prod")).font;
        assert_eq!(font.base_size(14.0), 16.0);
        assert_eq!(font.base_size(20.0), 22.0);
        assert_eq!(font.base_size(MAX_FONT_SIZE), MAX_FONT_SIZE);
    }

    #[test]
    fn each_setting_comes_from_the_first_layer_that_has_it() {
        let dir = temp_dir("layers");
        write_profile(&dir, "danger", "[colors]\nbackground = \"#c80000\"\n");
        write_profile(
            &dir,
            "big",
            "[colors]\nbackground = \"#000000\"\nforeground = \"#c80000\"\n[font]\nsize = 20\n",
        );
        write_profile(
            &dir,
            "base",
            "theme = \"gruvbox-dark\"\n[font]\nfamily = \"Iosevka\"\nsize = 9\n",
        );
        let appearances = appearances(&dir);
        let rules = ["danger".to_owned(), "big".to_owned()];
        let appearance = appearances.of_layers(&rules, Some("base"));
        let mut expected = built_in("gruvbox-dark");
        expected.background = RED;
        expected.foreground = RED;
        assert_eq!(*appearance.palette, expected);
        assert_eq!(appearance.font.family.as_deref(), Some("Iosevka"));
        assert_eq!(appearance.font.base_size(14.0), 20.0);
    }

    #[test]
    fn without_a_matching_rule_the_pane_is_back_to_its_profile() {
        let dir = temp_dir("back");
        write_profile(&dir, "danger", "[colors]\nbackground = \"#c80000\"\n");
        let appearances = appearances(&dir);
        let rules = ["danger".to_owned()];
        assert_eq!(appearances.of_layers(&rules, None).palette.background, RED);
        assert!(Arc::ptr_eq(
            &appearances.of(None).palette,
            &appearances.of_layers(&[], None).palette
        ));
    }

    #[test]
    fn reset_reads_profiles_and_themes_again() {
        let dir = temp_dir("reset");
        write_profile(&dir, "prod", "theme = \"gruvbox-dark\"\n");
        let mut appearances = appearances(&dir);
        assert_eq!(
            *appearances.of(Some("prod")).palette,
            built_in("gruvbox-dark")
        );
        write_profile(&dir, "prod", "[colors]\nbackground = \"#c80000\"\n");
        assert_eq!(
            *appearances.of(Some("prod")).palette,
            built_in("gruvbox-dark")
        );
        let global = Palette {
            foreground: RED,
            ..Palette::default()
        };
        appearances.reset(global);
        let palette = appearances.of(Some("prod")).palette;
        assert_eq!(palette.background, RED);
        assert_eq!(palette.foreground, RED);
    }
}
