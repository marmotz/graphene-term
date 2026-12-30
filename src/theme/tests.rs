use super::*;
use crate::i18n::Lang;
use crate::theme::contrast::{STRONG, contrast_ratio};
use crate::theme::palette::UiColors;

fn rgb(hex: u32) -> Rgb {
    Rgb {
        r: (hex >> 16) as u8,
        g: (hex >> 8) as u8,
        b: hex as u8,
    }
}

fn parse_on_default(text: &str) -> (Palette, Vec<ConfigError>) {
    parse(text, default_palette(), Path::new("test.toml"))
}

/// WCAG contrast ratio between two colors: 1 for identical colors, 21 for black
/// on white.
fn contrast(a: Rgb, b: Rgb) -> f64 {
    fn luminance(color: Rgb) -> f64 {
        let channel = |value: u8| {
            let c = f64::from(value) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
    }
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn contrast_ratio_matches_wcag() {
    assert!((contrast(rgb(0x000000), rgb(0xffffff)) - 21.0).abs() < 1e-9);
    assert!((contrast(rgb(0x1c1f26), rgb(0x1c1f26)) - 1.0).abs() < 1e-9);
    assert_eq!(
        contrast(rgb(0x123456), rgb(0xabcdef)),
        contrast(rgb(0xabcdef), rgb(0x123456))
    );
}

#[test]
fn every_built_in_theme_keeps_the_palette_readable() {
    for (name, text) in BUILT_IN.iter().chain(HIDDEN) {
        let (palette, _) = parse(text, &Palette::blank(), Path::new(name));
        let ui = palette.ui;
        let selection = contrast(ui.palette_background, ui.palette_selection_background);
        assert!(
            selection >= 1.1,
            "theme {name}: selected row contrast {selection:.2}"
        );
        let border = contrast(ui.palette_background, ui.pane_border);
        assert!(
            border >= 1.1,
            "theme {name}: palette border contrast {border:.2}"
        );
        let text = contrast(ui.palette_text, ui.palette_selection_background);
        assert!(
            text >= 4.5,
            "theme {name}: selected row text contrast {text:.2}"
        );
    }
}

#[test]
fn the_high_contrast_themes_reach_the_strong_ratio() {
    // Programs draw black on a dark theme, and white on a light one, as backgrounds.
    for (name, exempt) in [
        ("graphene-contrast-dark", [ColorKey::NormalBlack].as_slice()),
        (
            "graphene-contrast-light",
            [ColorKey::NormalWhite, ColorKey::BrightWhite].as_slice(),
        ),
    ] {
        let text = built_in(name).expect(name);
        let (palette, errors) = parse(text, &Palette::blank(), Path::new(name));
        assert_eq!(errors, Vec::new(), "theme {name}");
        let checked = [ColorKey::Foreground]
            .into_iter()
            .chain(ColorGroup::Normal.keys())
            .chain(ColorGroup::Bright.keys())
            .filter(|key| !exempt.contains(key));
        for key in checked {
            let color = key.get(&palette).expect("a color is set");
            let ratio = contrast_ratio(color, palette.background);
            assert!(ratio >= STRONG, "theme {name}: {key:?} contrast {ratio:.2}");
        }
    }
}

#[test]
fn the_high_contrast_themes_keep_selected_and_matched_text_contrasted() {
    for name in ["graphene-contrast-dark", "graphene-contrast-light"] {
        let text = built_in(name).expect(name);
        let (palette, _) = parse(text, &Palette::blank(), Path::new(name));
        let ui = palette.ui;
        let selected = palette.selection_foreground.expect("a selected text color");
        for (label, text, background) in [
            ("selection", selected, palette.selection_background),
            ("match", palette.foreground, ui.search_match_background),
            ("current", palette.foreground, ui.search_current_background),
            ("palette", ui.palette_text, ui.palette_background),
            ("banner", ui.banner_text, ui.banner_background),
            ("active tab", ui.tab_active_text, ui.tab_active_background),
            ("inactive tab", ui.tab_inactive_text, ui.tab_bar_background),
        ] {
            let ratio = contrast_ratio(text, background);
            assert!(ratio >= STRONG, "theme {name}: {label} contrast {ratio:.2}");
        }
    }
}

#[test]
fn every_built_in_theme_keeps_the_pane_bars_readable() {
    use crate::renderer::chrome::scene::pane_bar_colors;
    for (name, text) in BUILT_IN.iter().chain(HIDDEN) {
        let (palette, _) = parse(text, &Palette::blank(), Path::new(name));
        for active in [true, false] {
            for broadcast in [true, false] {
                let (background, text) =
                    pane_bar_colors(&palette.ui, palette.background, active, broadcast);
                let ratio = contrast(text, background);
                assert!(
                    ratio >= 4.5,
                    "theme {name}: pane bar text contrast {ratio:.2} (active: {active}, broadcast: {broadcast})"
                );
            }
        }
    }
}

#[test]
fn every_built_in_theme_keeps_the_search_matches_readable() {
    // A match keeps its text color, so the terminal foreground must stay readable
    // on both match backgrounds. The floor is WCAG's 3:1 rather than 4.5:1: the
    // solarized foregrounds barely reach 4.5:1 on their own background.
    for (name, text) in BUILT_IN.iter().chain(HIDDEN) {
        assert!(
            text.contains("\nsearch_match_background = \"#"),
            "theme {name}"
        );
        assert!(
            text.contains("\nsearch_current_background = \"#"),
            "theme {name}"
        );
        let (palette, _) = parse(text, &Palette::blank(), Path::new(name));
        let ui = palette.ui;
        for (label, background) in [
            ("match", ui.search_match_background),
            ("current", ui.search_current_background),
        ] {
            let text = contrast(palette.foreground, background);
            assert!(text >= 3.0, "theme {name}: {label} text contrast {text:.2}");
            let visible = contrast(palette.background, background);
            assert!(
                visible >= 1.1,
                "theme {name}: {label} background contrast {visible:.2}"
            );
        }
        assert_ne!(
            ui.search_match_background, ui.search_current_background,
            "theme {name}"
        );
    }
}

#[test]
fn every_built_in_theme_defines_a_distinct_broadcast_color() {
    for (name, text) in BUILT_IN.iter().chain(HIDDEN) {
        assert!(text.contains("\npane_broadcast = \"#"), "theme {name}");
        let (palette, _) = parse(text, &Palette::blank(), Path::new(name));
        assert_ne!(
            palette.ui.pane_broadcast, palette.ui.palette_match,
            "theme {name}"
        );
    }
}

#[test]
fn every_built_in_theme_parses_without_error() {
    for (name, text) in BUILT_IN.iter().chain(HIDDEN) {
        let (_, errors) = parse(text, &Palette::blank(), Path::new(name));
        assert_eq!(errors, Vec::new(), "theme {name}");
    }
}

#[test]
fn every_built_in_theme_sets_every_color() {
    // Parsed on two different bases, a complete theme gives the same palette.
    let white = {
        let mut p = Palette::blank();
        let white = rgb(0xffffff);
        p.indexed = build_indexed([white; 16]);
        p.foreground = white;
        p.background = white;
        p.cursor = white;
        p.cursor_text = white;
        p.selection_background = white;
        p.selection_foreground = Some(white);
        p.ui = UiColors::uniform(white);
        p
    };
    for (name, text) in BUILT_IN.iter().chain(HIDDEN) {
        let (on_blank, _) = parse(text, &Palette::blank(), Path::new(name));
        let (on_white, _) = parse(text, &white, Path::new(name));
        assert_eq!(on_blank, on_white, "theme {name}");
    }
}

#[test]
fn third_party_themes_carry_their_licence() {
    for (name, text) in BUILT_IN {
        if !name.starts_with("graphene-") {
            assert!(text.contains("Copyright (c)"), "theme {name}");
            assert!(
                text.contains("Permission is hereby granted"),
                "theme {name}"
            );
        }
    }
}

#[test]
fn graphene_night_matches_the_original_palette() {
    let p = default_palette();
    let ansi = [
        0x1c1f26, 0xf0717b, 0x9ed072, 0xe7c664, 0x6cb6ff, 0xc792ea, 0x5fd7d7, 0xc8ccd4, 0x5c6370,
        0xff8b92, 0xb5e890, 0xffd982, 0x8ecaff, 0xdcb0ff, 0x82eaea, 0xf2f4f8,
    ]
    .map(rgb);
    assert_eq!(p.indexed, build_indexed(ansi));
    assert_eq!(p.foreground, rgb(0xd7dae0));
    assert_eq!(p.background, rgb(0x14161b));
    assert_eq!(p.cursor, rgb(0x82aaff));
    assert_eq!(p.cursor_text, rgb(0x14161b));
    assert_eq!(p.selection_background, rgb(0x33508a));
    assert_eq!(p.selection_foreground, None);
}

#[test]
fn partial_theme_falls_back_to_graphene_night() {
    let (p, errors) = parse_on_default(
        r##"
[colors]
background = "#000000"
selection_foreground = "#ffffff"

[colors.bright]
red = "#ff0000"

[ui]
banner_background = "#123456"
"##,
    );
    assert_eq!(errors, Vec::new());
    let night = default_palette();
    assert_eq!(p.background, rgb(0x000000));
    assert_eq!(p.foreground, night.foreground);
    assert_eq!(p.selection_foreground, Some(rgb(0xffffff)));
    assert_eq!(p.indexed[9], rgb(0xff0000));
    assert_eq!(p.indexed[1], night.indexed[1]);
    assert_eq!(p.indexed[16..], night.indexed[16..]);
    assert_eq!(p.ui.banner_background, rgb(0x123456));
    assert_eq!(p.ui.banner_text, night.ui.banner_text);
}

#[test]
fn search_match_colors_are_read_from_the_ui_table() {
    let (p, errors) = parse_on_default(
        "[ui]\nsearch_match_background = \"#112233\"\nsearch_current_background = \"#445566\"\n",
    );
    assert_eq!(errors, Vec::new());
    assert_eq!(p.ui.search_match_background, rgb(0x112233));
    assert_eq!(p.ui.search_current_background, rgb(0x445566));
    assert_eq!(
        ColorKey::from_path(&["ui", "search_match_background"]),
        Some(ColorKey::SearchMatchBackground)
    );
    assert_eq!(
        ColorKey::from_path(&["ui", "search_current_background"]),
        Some(ColorKey::SearchCurrentBackground)
    );
    assert_eq!(
        ColorKey::SearchMatchBackground.group(),
        ColorGroup::Interface
    );
}

#[test]
fn hint_colors_are_read_from_the_ui_table() {
    let (p, errors) = parse_on_default(
        "[ui]\nhint_label_foreground = \"#010203\"\nhint_label_background = \"#040506\"\n\
             hint_target_background = \"#070809\"\nhint_checked_background = \"#0a0b0c\"\n",
    );
    assert_eq!(errors, Vec::new());
    assert_eq!(p.ui.hint_label_foreground, rgb(0x010203));
    assert_eq!(p.ui.hint_label_background, rgb(0x040506));
    assert_eq!(p.ui.hint_target_background, rgb(0x070809));
    assert_eq!(p.ui.hint_checked_background, rgb(0x0a0b0c));
    assert_eq!(
        ColorKey::HintCheckedBackground.group(),
        ColorGroup::Interface
    );
}

#[test]
fn a_theme_without_hint_colors_gets_readable_labels() {
    let (p, errors) = parse_on_default(
        "[colors]\nforeground = \"#111111\"\nselection_background = \"#222222\"\n\
             [ui]\nsearch_match_background = \"#333333\"\n\
             search_current_background = \"#444444\"\n",
    );
    assert_eq!(errors, Vec::new());
    assert_eq!(p.ui.hint_label_foreground, HINT_LABEL_FOREGROUND);
    assert_eq!(p.ui.hint_label_background, HINT_LABEL_BACKGROUND);
    assert_eq!(
        p.ui.hint_target_background,
        blend(p.background, HINT_LABEL_BACKGROUND, HINT_TARGET_TINT)
    );
    assert_eq!(p.ui.hint_checked_background, rgb(0x222222));
}

#[test]
fn theme_without_search_colors_keeps_the_base_ones() {
    let (p, errors) = parse_on_default("[ui]\nbanner_text = \"#123456\"\n");
    assert_eq!(errors, Vec::new());
    let night = default_palette();
    assert_eq!(
        p.ui.search_match_background,
        night.ui.search_match_background
    );
    assert_eq!(
        p.ui.search_current_background,
        night.ui.search_current_background
    );
}

#[test]
fn invalid_colors_and_unknown_keys_are_reported_with_their_line() {
    let (p, errors) = parse_on_default(
        r##"[colors]
foreground = "red"
background = 12
cursor = "#82aaff"
glow = "#ffffff"
selection_foreground = "#12"

[colors.normal]
orange = "#ff8800"

[ui]
banner = "#000000"

[extra]
"##,
    );
    let night = default_palette();
    assert_eq!(p.foreground, night.foreground);
    assert_eq!(p.background, night.background);
    assert_eq!(p.selection_foreground, None);
    let lines: Vec<_> = errors
        .iter()
        .map(|e| (e.line, String::from(e.message(Lang::EnUs))))
        .collect();
    assert_eq!(
        lines,
        vec![
            (
                Some(2),
                "invalid value for `colors.foreground`: `red` is not a \"#rrggbb\" color"
                    .to_owned()
            ),
            (
                Some(3),
                "invalid value for `colors.background`: expected a \"#rrggbb\" string".to_owned()
            ),
            (Some(5), "unknown key `colors.glow`".to_owned()),
            (
                Some(6),
                "invalid value for `colors.selection_foreground`: `#12` is not a \"#rrggbb\" color"
                    .to_owned()
            ),
            (Some(9), "unknown key `colors.normal.orange`".to_owned()),
            (Some(12), "unknown key `ui.banner`".to_owned()),
            (Some(14), "unknown key `extra`".to_owned()),
        ]
    );
    assert!(errors.iter().all(|e| e.file == Path::new("test.toml")));
}

#[test]
fn theme_errors_carry_the_key_path_of_the_faulty_color() {
    let (_, errors) = parse_on_default(
        "[colors]\nforeground = \"red\"\nglow = \"#ffffff\"\n[colors.normal]\nred = 1\n[ui]\nbanner = \"#000000\"\n",
    );
    let keys: Vec<_> = errors.iter().map(|e| (e.key.as_deref(), e.kind)).collect();
    assert_eq!(
        keys,
        vec![
            (Some("colors.foreground"), ConfigErrorKind::InvalidValue),
            (Some("colors.glow"), ConfigErrorKind::UnknownKey),
            (Some("colors.normal.red"), ConfigErrorKind::InvalidValue),
            (Some("ui.banner"), ConfigErrorKind::UnknownKey),
        ]
    );
}

#[test]
fn theme_syntax_error_has_no_key_path() {
    let (_, errors) = parse_on_default("[colors\n");
    assert_eq!(errors[0].key, None);
    assert_eq!(errors[0].kind, ConfigErrorKind::Syntax);
}

#[test]
fn section_that_is_not_a_table_is_reported() {
    let (_, errors) = parse_on_default("colors = 1\n[ui]\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message(Lang::EnUs), "`colors` must be a table");
}

#[test]
fn syntax_error_keeps_the_base_palette() {
    let (p, errors) = parse_on_default("[colors\nforeground = \"#000000\"\n");
    assert_eq!(&p, default_palette());
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].line, Some(1));
}

#[test]
fn empty_selection_foreground_clears_it() {
    let mut base = default_palette().clone();
    base.selection_foreground = Some(rgb(0x010203));
    let (p, errors) = parse(
        "[colors]\nselection_foreground = \"\"\n",
        &base,
        Path::new("t"),
    );
    assert_eq!(errors, Vec::new());
    assert_eq!(p.selection_foreground, None);
}

#[test]
fn parse_color_accepts_only_hash_rrggbb() {
    assert_eq!(parse_color("#a1B2c3"), Some(rgb(0xa1b2c3)));
    for text in ["a1b2c3", "#a1b2c", "#a1b2c3d", "#gggggg", "", "#"] {
        assert_eq!(parse_color(text), None, "{text}");
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("graphene-theme-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(THEMES_DIR)).unwrap();
    dir
}

#[test]
fn available_lists_sorted_user_themes_before_built_ins() {
    let dir = temp_dir("available-sorted");
    let themes_dir = dir.join(THEMES_DIR);
    std::fs::write(themes_dir.join("zebra.toml"), "").unwrap();
    std::fs::write(themes_dir.join("amber.toml"), "").unwrap();

    let available = available(Some(&dir), &[]);
    assert_eq!(&available[..2], ["amber", "zebra"]);
    assert_eq!(
        &available[2..],
        BUILT_IN.iter().map(|(name, _)| *name).collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn available_deduplicates_user_themes_that_shadow_built_ins() {
    let dir = temp_dir("available-collision");
    std::fs::write(dir.join(THEMES_DIR).join("gruvbox-dark.toml"), "").unwrap();

    let available = available(Some(&dir), &[]);
    assert_eq!(
        available
            .iter()
            .filter(|name| *name == "gruvbox-dark")
            .count(),
        1
    );
    assert_eq!(available[0], "gruvbox-dark");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn available_ignores_non_toml_files_and_directories() {
    let dir = temp_dir("available-file-types");
    let themes_dir = dir.join(THEMES_DIR);
    std::fs::write(themes_dir.join("readme.txt"), "").unwrap();
    std::fs::write(themes_dir.join("backup.toml.bak"), "").unwrap();
    std::fs::create_dir(themes_dir.join("folder.toml")).unwrap();
    std::fs::write(themes_dir.join("mine.toml"), "").unwrap();

    let available = available(Some(&dir), &[]);
    assert_eq!(available[0], "mine");
    assert!(
        !available
            .iter()
            .any(|name| { ["readme", "backup", "folder"].contains(&name.as_str()) })
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn available_without_a_config_directory_returns_built_ins() {
    assert_eq!(
        available(None, &[]),
        BUILT_IN
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect::<Vec<_>>()
    );
}

#[test]
fn available_with_a_missing_themes_directory_returns_built_ins() {
    let dir = std::env::temp_dir().join(format!(
        "graphene-theme-available-missing-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        available(Some(&dir), &[]),
        BUILT_IN
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect::<Vec<_>>()
    );
}

#[test]
fn available_with_an_unreadable_themes_directory_returns_built_ins() {
    let dir = temp_dir("available-unreadable");
    let themes_dir = dir.join(THEMES_DIR);
    std::fs::remove_dir(&themes_dir).unwrap();
    std::fs::write(&themes_dir, "").unwrap();
    assert_eq!(available(Some(&dir), &[]), available(None, &[]));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn available_lists_a_hidden_theme_only_once_unlocked() {
    assert!(
        !available(None, &[])
            .iter()
            .any(|name| name == "phosphor-crt")
    );
    let unlocked = ["phosphor-crt".to_owned(), "nonexistent".to_owned()];
    let themes = available(None, &unlocked);
    assert_eq!(themes.last().map(String::as_str), Some("phosphor-crt"));
    assert!(!themes.iter().any(|name| name == "nonexistent"));
}

#[test]
fn a_hidden_theme_loads_whether_unlocked_or_not() {
    let (palette, errors) = load("phosphor-crt", None);
    assert_eq!(errors, Vec::new());
    assert_eq!(palette.background, rgb(0x0a120c));
}

#[test]
fn a_hidden_theme_name_is_taken() {
    assert_eq!(valid_name("phosphor-crt", None), Err(NameError::Taken));
}

#[test]
fn load_finds_built_in_themes() {
    let (p, errors) = load("gruvbox-dark", None);
    assert_eq!(errors, Vec::new());
    assert_eq!(p.background, rgb(0x282828));
}

#[test]
fn user_theme_overrides_built_in() {
    let dir = temp_dir("override");
    std::fs::write(
        dir.join(THEMES_DIR).join("gruvbox-dark.toml"),
        "[colors]\nbackground = \"#010203\"\n",
    )
    .unwrap();
    let (p, errors) = load("gruvbox-dark", Some(&dir));
    assert_eq!(errors, Vec::new());
    assert_eq!(p.background, rgb(0x010203));
    // The rest comes from graphene-night, not from the built-in gruvbox.
    assert_eq!(p.foreground, default_palette().foreground);

    let (p, _) = load("graphene-day", Some(&dir));
    assert_eq!(p.background, rgb(0xf6f7f9));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn user_theme_errors_point_at_its_file() {
    let dir = temp_dir("errors");
    let file = dir.join(THEMES_DIR).join("mine.toml");
    std::fs::write(&file, "[colors]\nforeground = \"nope\"\n").unwrap();
    let (_, errors) = load("mine", Some(&dir));
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].file, file);
    assert_eq!(errors[0].line, Some(2));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unknown_theme_falls_back_with_an_error() {
    let dir = temp_dir("unknown");
    for name in ["no-such-theme", "../config", ".hidden", ""] {
        let (p, errors) = load(name, Some(&dir));
        assert_eq!(&p, default_palette(), "{name}");
        assert_eq!(errors.len(), 1, "{name}");
        assert_eq!(errors[0].file, dir.join(CONFIG_FILE));
        assert_eq!(
            errors[0].message(Lang::EnUs),
            format!("unknown theme `{name}`, using `graphene-night`")
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn color_groups_split_every_key_once_in_file_order() {
    let grouped: Vec<ColorKey> = ColorGroup::ALL
        .into_iter()
        .flat_map(ColorGroup::keys)
        .collect();
    assert_eq!(grouped, ColorKey::ALL);
    let count = |group: ColorGroup| group.keys().count();
    assert_eq!(count(ColorGroup::Terminal), 6);
    assert_eq!(count(ColorGroup::Normal), 8);
    assert_eq!(count(ColorGroup::Bright), 8);
    assert_eq!(count(ColorGroup::Interface), 18);
    assert_eq!(ColorKey::BrightRed.group(), ColorGroup::Bright);
    assert_eq!(ColorKey::SelectionForeground.group(), ColorGroup::Terminal);
}

#[test]
fn color_keys_are_distinct_and_cover_every_palette_color() {
    let paths: std::collections::HashSet<_> = ColorKey::ALL.iter().map(|key| key.path()).collect();
    assert_eq!(paths.len(), ColorKey::ALL.len());

    // Setting every key to white on a blank palette yields an all-white palette.
    let white = rgb(0xffffff);
    let mut palette = Palette::blank();
    for key in ColorKey::ALL {
        key.set(&mut palette, Some(white));
    }
    assert_eq!(&palette.indexed[..16], &[white; 16]);
    assert_eq!(palette.ui, UiColors::uniform(white));
    for color in [
        palette.foreground,
        palette.background,
        palette.cursor,
        palette.cursor_text,
        palette.selection_background,
    ] {
        assert_eq!(color, white);
    }
    assert_eq!(palette.selection_foreground, Some(white));
}

#[test]
fn color_key_get_set_and_path_round_trip() {
    for (i, key) in ColorKey::ALL.into_iter().enumerate() {
        assert_eq!(ColorKey::from_path(key.path()), Some(key));

        let mut palette = default_palette().clone();
        let color = rgb(0x010203 + i as u32);
        key.set(&mut palette, Some(color));
        assert_eq!(key.get(&palette), Some(color), "{key:?}");
        // Only this key changed.
        for other in ColorKey::ALL.into_iter().filter(|other| *other != key) {
            assert_eq!(other.get(&palette), other.get(default_palette()), "{key:?}");
        }

        // The parser reads the key at its path.
        let (table, name) = key.path().split_at(key.path().len() - 1);
        let text = format!(
            "[{}]\n{} = \"{}\"\n",
            table.join("."),
            name[0],
            format_color(color)
        );
        let (parsed, errors) = parse_on_default(&text);
        assert_eq!(errors, Vec::new(), "{key:?}");
        assert_eq!(key.get(&parsed), Some(color), "{key:?}");
    }
    assert_eq!(ColorKey::from_path(&["colors", "normal", "orange"]), None);
    assert_eq!(ColorKey::from_path(&["ui"]), None);
}

#[test]
fn none_only_clears_the_selection_foreground() {
    let mut palette = default_palette().clone();
    ColorKey::SelectionForeground.set(&mut palette, None);
    assert_eq!(ColorKey::SelectionForeground.get(&palette), None);
    ColorKey::Foreground.set(&mut palette, None);
    assert_eq!(palette.foreground, default_palette().foreground);
}

#[test]
fn format_color_is_the_inverse_of_parse_color() {
    for hex in [0x000000, 0xffffff, 0x0a0b0c, 0x1c1f26, 0xabcdef] {
        let color = rgb(hex);
        let text = format_color(color);
        assert_eq!(text, format!("#{hex:06x}"));
        assert_eq!(parse_color(&text), Some(color));
    }
}

#[test]
fn user_file_points_inside_the_themes_directory() {
    let dir = Path::new("/config");
    assert_eq!(
        user_file(dir, "mine"),
        Some(dir.join(THEMES_DIR).join("mine.toml"))
    );
    for name in ["", "a/b", "a\\b", ".hidden", "../config"] {
        assert_eq!(user_file(dir, name), None, "{name}");
    }
}

#[test]
fn valid_name_rejects_empty_invalid_and_taken_names() {
    let dir = temp_dir("valid-name");
    std::fs::write(dir.join(THEMES_DIR).join("mine.toml"), "").unwrap();

    assert_eq!(valid_name("fresh", Some(&dir)), Ok(()));
    assert_eq!(valid_name("my theme", None), Ok(()));
    assert_eq!(valid_name("", Some(&dir)), Err(NameError::Empty));
    for name in ["a/b", "a\\b", ".hidden", "../x"] {
        assert_eq!(
            valid_name(name, Some(&dir)),
            Err(NameError::Invalid),
            "{name}"
        );
    }
    assert_eq!(valid_name("mine", Some(&dir)), Err(NameError::Taken));
    assert_eq!(
        valid_name("graphene-night", Some(&dir)),
        Err(NameError::Taken)
    );
    assert_eq!(valid_name("solarized-dark", None), Err(NameError::Taken));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_high_contrast_names_are_built_in_themes() {
    for name in [HIGH_CONTRAST_DARK, HIGH_CONTRAST_LIGHT] {
        assert!(BUILT_IN.iter().any(|(built_in, _)| *built_in == name));
    }
}
