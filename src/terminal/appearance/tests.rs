use super::*;
use crate::config::{FaceStyle, FontFace};
use crate::theme::tab_color::NamedTabColor;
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
fn profile_colors_override_the_theme_or_the_window() {
    let dir = temp_dir("override");
    write_profile(
        &dir,
        "prod",
        "theme = \"gruvbox-dark\"\n[colors]\nbackground = \"#c80000\"\n[colors.normal]\nred = \"#c80000\"\n",
    );
    write_profile(&dir, "plain", "[colors]\nbackground = \"#c80000\"\n");
    let appearances = appearances(&dir);

    let mut expected = built_in("gruvbox-dark");
    expected.background = RED;
    expected.indexed[1] = RED;
    assert_eq!(*appearances.of(Some("prod")).palette, expected);

    let expected = Palette {
        background: RED,
        ..Palette::default()
    };
    assert_eq!(*appearances.of(Some("plain")).palette, expected);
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

#[test]
fn line_height_and_letter_spacing_come_from_the_first_profile_that_has_them() {
    let dir = temp_dir("spacing");
    write_profile(&dir, "wide", "[font]\nletter_spacing = 3\n");
    write_profile(
        &dir,
        "tall",
        "[font]\nline_height = 1.8\nletter_spacing = 1\n",
    );
    let appearances = appearances(&dir);
    let appearance = appearances.of_layers(&["wide".to_owned()], Some("tall"));
    let faces = appearance.font.faces();
    assert_eq!(faces.family, None);
    assert_eq!(faces.line_height, Some(1.8));
    assert_eq!(faces.letter_spacing, Some(3.0));
    assert_eq!(appearances.of(None).font.faces(), Default::default());
}

#[test]
fn the_fallback_list_of_the_first_profile_replaces_the_others() {
    let dir = temp_dir("fallback");
    write_profile(&dir, "symbols", "[font]\nfallback = [\"Symbols\"]\n");
    write_profile(&dir, "emoji", "[font]\nfallback = [\"Emoji\"]\n");
    let appearances = appearances(&dir);
    let appearance = appearances.of_layers(&["symbols".to_owned()], Some("emoji"));
    assert_eq!(
        appearance.font.faces().fallback,
        Some(["Symbols".to_owned()].as_slice())
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_bold_and_italic_keys_of_profiles_are_merged_key_by_key() {
    let dir = temp_dir("faces");
    write_profile(&dir, "rule", "[font]\nbold_family = \"Hack\"\n");
    write_profile(
        &dir,
        "base",
        "[font]\nbold_family = \"Other\"\nbold_style = \"Black\"\n",
    );
    let appearances = appearances(&dir);
    let appearance = appearances.of_layers(&["rule".to_owned()], Some("base"));
    let styled = appearance.font.faces().styled.expect("bold keys");
    assert_eq!(styled[FontFace::Bold].family.as_deref(), Some("Hack"));
    assert_eq!(styled[FontFace::Bold].style, FaceStyle::parse("Black"));
    assert_eq!(appearances.of(None).font.faces().styled, None);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_tab_color_is_the_manual_one_then_that_of_the_rules_then_of_the_profile() {
    let dir = temp_dir("tab-color");
    write_profile(&dir, "base", "tab_color = \"green\"\n");
    write_profile(&dir, "danger", "tab_color = \"#c80000\"\n");
    write_profile(&dir, "plain", "cwd = \"/tmp\"\n");
    let appearances = appearances(&dir);
    let green = Some(TabColor::Named(NamedTabColor::Green));
    let red = Some(TabColor::Custom(RED));
    let blue = Some(TabColor::Named(NamedTabColor::Blue));
    let rules = |names: &[&str]| -> Vec<String> { names.iter().map(|&n| n.to_owned()).collect() };

    assert_eq!(appearances.tab_color(None, &[], None), None);
    assert_eq!(appearances.tab_color(None, &[], Some("plain")), None);
    assert_eq!(appearances.tab_color(None, &[], Some("base")), green);
    assert_eq!(appearances.tab_color(blue, &[], Some("base")), blue);
    let danger = rules(&["danger"]);
    assert_eq!(appearances.tab_color(None, &danger, Some("base")), red);
    assert_eq!(appearances.tab_color(blue, &danger, Some("base")), blue);
    // A matching rule without a tab color leaves that of the profile of the pane.
    let plain = rules(&["plain"]);
    assert_eq!(appearances.tab_color(None, &plain, Some("base")), green);
    // The first matching rule with a color keeps it.
    let both = rules(&["plain", "danger", "base"]);
    assert_eq!(appearances.tab_color(None, &both, None), red);
    let _ignored = std::fs::remove_dir_all(dir);
}
