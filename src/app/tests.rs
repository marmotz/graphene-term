#[test]
fn the_menu_theme_is_shown_then_restored() {
    use super::{MenuThemeStep, menu_theme_step};
    assert_eq!(menu_theme_step(None, None), MenuThemeStep::Keep);
    assert_eq!(
        menu_theme_step(None, Some("dark")),
        MenuThemeStep::Show("dark")
    );
    assert_eq!(
        menu_theme_step(Some("dark"), Some("dark")),
        MenuThemeStep::Keep
    );
    assert_eq!(
        menu_theme_step(Some("dark"), Some("light")),
        MenuThemeStep::Show("light")
    );
    assert_eq!(menu_theme_step(Some("dark"), None), MenuThemeStep::Restore);
}

use super::*;
use crate::config::MinimumContrast;

#[test]
fn theme_menu_writes_the_matching_appearance_key_when_following_system() {
    let theme = ThemeConfig {
        name: "base".to_owned(),
        light: Some("day".to_owned()),
        dark: Some("night".to_owned()),
        unlocked: Vec::new(),
        minimum_contrast: MinimumContrast::Off,
    };
    assert_eq!(theme.active_key(Appearance::LIGHT), &["theme", "light"]);
    assert_eq!(theme.active_key(Appearance::DARK), &["theme", "dark"]);
}

#[test]
fn theme_menu_writes_name_when_not_following_system_appearance() {
    for theme in [
        ThemeConfig {
            name: "base".to_owned(),
            light: None,
            dark: None,
            unlocked: Vec::new(),
            minimum_contrast: MinimumContrast::Off,
        },
        ThemeConfig {
            name: "base".to_owned(),
            light: Some("day".to_owned()),
            dark: None,
            unlocked: Vec::new(),
            minimum_contrast: MinimumContrast::Off,
        },
        ThemeConfig {
            name: "base".to_owned(),
            light: None,
            dark: Some("night".to_owned()),
            unlocked: Vec::new(),
            minimum_contrast: MinimumContrast::Off,
        },
    ] {
        for appearance in [Appearance::LIGHT, Appearance::DARK] {
            assert_eq!(theme.active_key(appearance), &["theme", "name"]);
        }
    }
}
