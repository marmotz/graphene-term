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
fn theme_menu_writes_the_appearance_key_only_when_following_system() {
    let theme = |light: Option<&str>, dark: Option<&str>| ThemeConfig {
        name: "base".to_owned(),
        light: light.map(str::to_owned),
        dark: dark.map(str::to_owned),
        unlocked: Vec::new(),
        minimum_contrast: MinimumContrast::Off,
    };
    let following = theme(Some("day"), Some("night"));
    assert_eq!(following.active_key(Appearance::LIGHT), &["theme", "light"]);
    assert_eq!(following.active_key(Appearance::DARK), &["theme", "dark"]);
    for (light, dark) in [(None, None), (Some("day"), None), (None, Some("night"))] {
        for appearance in [Appearance::LIGHT, Appearance::DARK] {
            assert_eq!(
                theme(light, dark).active_key(appearance),
                &["theme", "name"],
                "{light:?} {dark:?}"
            );
        }
    }
}
