use super::*;

fn rgb(value: u32) -> Rgb {
    Rgb {
        r: (value >> 16) as u8,
        g: (value >> 8) as u8,
        b: value as u8,
    }
}

fn source(background: u32, foreground: u32) -> Source {
    Source {
        background: Some(rgb(background)),
        foreground: Some(rgb(foreground)),
        ..Source::default()
    }
}

#[test]
fn a_dark_theme_derives_every_missing_color() {
    let mut source = source(0x101010, 0xe0e0e0);
    source.ansi[1] = Some(rgb(0x800000));
    source.ansi[11] = Some(rgb(0xffff00));
    let palette = palette(&source).unwrap();
    let night = theme::default_palette();
    let mix = |amount| blend(rgb(0x101010), rgb(0xe0e0e0), amount);

    assert_eq!(palette.cursor, rgb(0xe0e0e0));
    assert_eq!(palette.cursor_text, rgb(0x101010));
    assert_eq!(palette.selection_background, mix(0.25));
    assert_eq!(palette.selection_foreground, None);
    assert_eq!(palette.indexed[2], night.indexed[2]);
    assert_eq!(palette.indexed[9], rgb(0x800000));
    assert_eq!(palette.indexed[10], night.indexed[2]);

    let ui = palette.ui;
    assert_eq!(ui.tab_bar_background, rgb(0x0d0d0d));
    assert_eq!(ui.tab_active_background, mix(0.12));
    assert_eq!(ui.tab_active_text, rgb(0xe0e0e0));
    assert_eq!(ui.tab_inactive_text, mix(0.65));
    assert_eq!(ui.pane_border, mix(0.25));
    assert_eq!(ui.pane_broadcast, palette.indexed[14]);
    assert_eq!(ui.palette_background, mix(0.08));
    assert_eq!(ui.palette_text, rgb(0xe0e0e0));
    assert_eq!(ui.palette_match, rgb(0xffff00));
    assert_eq!(ui.palette_selection_background, mix(0.18));
    assert_eq!(ui.banner_background, rgb(0x800000));
    assert_eq!(ui.banner_text, WHITE);
    let yellow = palette.indexed[3];
    assert_eq!(
        ui.search_match_background,
        blend(rgb(0x101010), yellow, 0.3)
    );
    assert_eq!(
        ui.search_current_background,
        blend(rgb(0x101010), yellow, 0.55)
    );
    assert_eq!(ui.hint_checked_background, palette.selection_background);
}

#[test]
fn a_light_theme_borrows_from_the_light_theme() {
    let mut source = source(0xfafafa, 0x202020);
    source.ansi[1] = Some(rgb(0xffa0a0));
    let palette = palette(&source).unwrap();
    let day = base(false);

    assert_eq!(palette.indexed[2], day.indexed[2]);
    assert_ne!(day.indexed[2], theme::default_palette().indexed[2]);
    assert_eq!(
        palette.ui.tab_bar_background,
        blend(rgb(0xfafafa), rgb(0x202020), 0.08)
    );
    assert_eq!(palette.ui.palette_match, palette.indexed[3]);
    assert_eq!(palette.ui.banner_text, BLACK);
}

#[test]
fn a_single_base_color_takes_the_other_from_the_matching_theme() {
    let light = Source {
        foreground: Some(rgb(0x202020)),
        ..Source::default()
    };
    assert_eq!(palette(&light).unwrap().background, base(false).background);
    let dark = Source {
        background: Some(rgb(0x000000)),
        ..Source::default()
    };
    assert_eq!(
        palette(&dark).unwrap().foreground,
        theme::default_palette().foreground
    );
    assert!(palette(&Source::default()).is_none());
}
