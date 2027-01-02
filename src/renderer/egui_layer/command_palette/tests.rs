use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Shape, pos2, vec2};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::*;
use crate::help::HelpTopic;
use crate::i18n::{self, UiText};
use crate::input::{Action, ActionGroup};
use crate::renderer::chrome::command_palette::{Command, Entry, MAX_WIDTH, host_entries};
use crate::renderer::egui_layer::fonts::{self, Faces};
use crate::renderer::frame::redact::Redactor;
use crate::renderer::frame::redact::ScreenMask;
use crate::theme::palette::Palette;
use std::cell::RefCell;

const WIDTH: f32 = 400.0;

fn colors() -> UiColors {
    let rgb = |r| Rgb { r, g: 0, b: 0 };
    UiColors {
        palette_text: rgb(1),
        tab_inactive_text: rgb(2),
        palette_match: rgb(3),
        palette_selection_background: rgb(4),
        pane_border: rgb(5),
        tab_bar_background: rgb(6),
        ..Palette::blank().ui
    }
}

fn red(r: u8) -> Color32 {
    Color32::from_rgb(r, 0, 0)
}

fn entry(label: &str, action: Action) -> Entry {
    Entry {
        command: Command::Action(action),
        group: PaletteGroup::Actions(action.group()),
        label: UiText::user(label),
        shortcut: None,
        keywords: String::new(),
        description: None,
        topic: Some(HelpTopic::Action(action)),
    }
}

fn split_entries() -> Vec<Entry> {
    vec![
        Entry {
            shortcut: Some("Ctrl+Shift+E".to_owned()),
            description: Some(UiText::user("Splits the pane")),
            ..entry("Split right", Action::SplitRight)
        },
        Entry {
            description: Some(UiText::user("Not selected: not shown")),
            ..entry("Split down", Action::SplitDown)
        },
    ]
}

fn palette(entries: Vec<Entry>) -> CommandPalette {
    CommandPalette::new(Lang::EnUs, entries, Vec::new())
}

fn many() -> CommandPalette {
    palette(
        Action::ALL
            .into_iter()
            .map(|action| entry(&action.id(), action))
            .collect(),
    )
}

struct Text {
    rect: Rect,
    text: String,
    colors: Vec<Color32>,
}

struct Drawn {
    frame: PaletteFrame,
    fills: Vec<(Rect, Color32)>,
    texts: Vec<Text>,
}

impl Drawn {
    fn text(&self, text: &str) -> &Text {
        self.texts
            .iter()
            .find(|drawn| drawn.text == text)
            .unwrap_or_else(|| panic!("{text} is not drawn"))
    }

    fn fills_of(&self, color: Color32) -> Vec<Rect> {
        self.fills
            .iter()
            .filter(|(_, fill)| *fill == color)
            .map(|(rect, _)| *rect)
            .collect()
    }
}

fn frame(
    ctx: &egui::Context,
    palette: &CommandPalette,
    preedit: Option<&str>,
    events: Vec<Event>,
) -> Drawn {
    frame_in(ctx, palette, preedit, events, Lang::EnUs, WIDTH)
}

/// [`frame`] in `lang`, in a window `width` points wide.
fn frame_in(
    ctx: &egui::Context,
    palette: &CommandPalette,
    preedit: Option<&str>,
    events: Vec<Event>,
    lang: Lang,
    width: f32,
) -> Drawn {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 800.0))),
        events,
        ..RawInput::default()
    };
    let mut shown = None;
    let colors = colors();
    let mut output = ctx.run_ui(input, |ui| {
        shown = Some(command_palette(
            ui,
            palette,
            preedit,
            lang,
            &colors,
            ScreenMask::default(),
        ));
    });
    output.textures_delta.clear();
    let (mut fills, mut texts) = (Vec::new(), Vec::new());
    for clipped in &output.shapes {
        match &clipped.shape {
            Shape::Rect(shape) => fills.push((shape.rect, shape.fill)),
            Shape::Text(shape) => texts.push(Text {
                rect: shape.galley.rect.translate(shape.pos.to_vec2()),
                text: shape.galley.job.text.clone(),
                colors: shape
                    .galley
                    .job
                    .sections
                    .iter()
                    .map(|section| section.format.color)
                    .collect(),
            }),
            _ => {}
        }
    }
    Drawn {
        frame: shown.unwrap(),
        fills,
        texts,
    }
}

/// An egui context with the fonts of the layer, without the system faces.
fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(Faces::default()));
    ctx
}

/// The glyph of the icon of the rows of the panes group.
fn panes_icon() -> String {
    group_icon(PaletteGroup::Actions(ActionGroup::Panes)).to_string()
}

fn draw(palette: &CommandPalette) -> Drawn {
    let ctx = context();
    frame(&ctx, palette, None, Vec::new());
    frame(&ctx, palette, None, Vec::new())
}

fn click(ctx: &egui::Context, palette: &CommandPalette, at: Pos2) -> Option<PaletteClick> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        ctx,
        palette,
        None,
        vec![Event::PointerMoved(at), button(true)],
    );
    frame(ctx, palette, None, vec![button(false)]).frame.clicked
}

#[test]
fn the_empty_query_shows_the_hint_the_rows_and_the_foot() {
    let drawn = draw(
        &palette(split_entries()).with_placeholder(Msg::Action(ActionMsg::SnippetsPlaceholder)),
    );
    let texts: Vec<&str> = drawn.texts.iter().map(|text| text.text.as_str()).collect();
    let icon = panes_icon();
    assert_eq!(
        texts,
        [
            "Type a snippet",
            icon.as_str(),
            "Ctrl+Shift+E",
            "Split right",
            "Splits the pane",
            icon.as_str(),
            "Split down",
            "Help",
            "F1",
        ]
    );
    let line = drawn.fills_of(red(5))[0];
    assert_eq!((line.left(), line.width()), (0.0, WIDTH), "across the box");
    assert!(drawn.text("Split down").rect.bottom() < line.top());
    assert!(drawn.text("F1").rect.top() > line.bottom());
    assert!(drawn.text("F1").rect.right() < drawn.text("Help").rect.left());
    assert_eq!(
        drawn.text("Help").rect.right(),
        drawn.text("Ctrl+Shift+E").rect.right(),
        "the label ends where the shortcuts end"
    );
    // A row shows the icon of its group left of its label.
    let icon = drawn.text(&panes_icon()).rect;
    let label = drawn.text("Split right").rect;
    assert!(icon.right() <= label.left(), "{icon:?} vs {label:?}");
    assert_eq!(label.left() - PADDING - TEXT_PADDING, ICON_WIDTH);
    assert!((icon.center().y - label.center().y).abs() < 1.0);
}

#[test]
fn the_selected_row_has_its_background_marker_and_description() {
    let mut palette = palette(split_entries());
    let drawn = draw(&palette);
    let row = drawn.fills_of(red(4))[0];
    let marker = drawn.fills_of(red(3))[0];
    assert_eq!((row.left(), row.width()), (PADDING, WIDTH - 2.0 * PADDING));
    assert_eq!(marker.min, row.min);
    assert_eq!(marker.size(), vec2(MARKER_WIDTH, row.height()));
    let label = drawn.text("Split right");
    let description = drawn.text("Splits the pane");
    assert_eq!(description.rect.left(), label.rect.left());
    assert!(description.rect.top() >= label.rect.bottom() - 0.5);
    assert!(row.contains_rect(description.rect));
    assert_eq!(description.colors, [red(2)]);
    assert!(
        drawn
            .texts
            .iter()
            .all(|text| text.text != "Not selected: not shown")
    );

    palette.key(
        &Key::Named(NamedKey::ArrowDown),
        None,
        ModifiersState::empty(),
    );
    let moved = draw(&palette);
    let selected = moved.fills_of(red(4))[0];
    assert!(selected.top() < row.bottom(), "the first row lost its line");
    assert!(selected.contains_rect(moved.text("Split down").rect));
    assert!(selected.contains_rect(moved.text("Not selected: not shown").rect));
}

#[test]
fn the_matching_characters_are_in_the_accent_color() {
    let mut palette = palette(split_entries());
    palette.insert("sr");
    let drawn = draw(&palette);
    let label = drawn.text("Split right");
    assert_eq!(label.colors, [red(3), red(1), red(3), red(1)]);
}

#[test]
fn only_the_visible_rows_are_drawn_from_the_scroll() {
    let mut palette = many();
    palette.scroll_by(2);
    let drawn = draw(&palette);
    let labels: Vec<String> = drawn
        .texts
        .iter()
        .map(|text| text.text.clone())
        .filter(|text| Action::ALL.iter().any(|action| action.id() == *text))
        .collect();
    let expected: Vec<String> = Action::ALL
        .into_iter()
        .skip(2)
        .take(VISIBLE_ROWS)
        .map(|action| action.id())
        .collect();
    assert_eq!(labels, expected);
}

#[test]
fn a_long_label_stops_before_the_shortcut() {
    let drawn = draw(&palette(vec![Entry {
        shortcut: Some("Ctrl+Shift+E".to_owned()),
        ..entry(&"long ".repeat(40), Action::Copy)
    }]));
    let label = &drawn.texts[3];
    let shortcut = drawn.text("Ctrl+Shift+E");
    assert!(label.rect.right() <= shortcut.rect.left() - SHORTCUT_GAP + 0.5);
}

#[test]
fn clicks_give_the_row_the_help_and_the_offset_in_the_query() {
    let ctx = context();
    let mut palette = palette(split_entries());
    palette.insert("split");
    frame(&ctx, &palette, None, Vec::new());
    let drawn = frame(&ctx, &palette, None, Vec::new());
    assert_eq!(drawn.frame.clicked, None);
    let row = drawn.text("Split down").rect.center();
    assert_eq!(click(&ctx, &palette, row), Some(PaletteClick::Row(1)));
    let help = drawn.text("Help").rect.center();
    assert_eq!(click(&ctx, &palette, help), Some(PaletteClick::Help));
    let key = drawn.text("F1").rect.center();
    assert_eq!(click(&ctx, &palette, key), Some(PaletteClick::Help));
    let query = drawn.text("split").rect;
    let start = pos2(query.left() + 0.5, query.center().y);
    assert_eq!(click(&ctx, &palette, start), Some(PaletteClick::Caret(0)));
    assert_eq!(click(&ctx, &palette, pos2(5.0, 700.0)), None);
    // Egui does not take the keyboard.
    assert!(ctx.memory(|memory| memory.focused().is_none()));
}

#[test]
fn the_wheel_gives_the_rows_to_scroll_by() {
    let ctx = context();
    let palette = many();
    frame(&ctx, &palette, None, Vec::new());
    let wheel = |unit, y| Event::MouseWheel {
        unit,
        delta: vec2(0.0, y),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    let scrolled = |event| frame(&ctx, &palette, None, vec![event]).frame.scroll;
    assert_eq!(scrolled(wheel(MouseWheelUnit::Line, -3.0)), 3);
    assert_eq!(scrolled(wheel(MouseWheelUnit::Line, 1.0)), -1);
    assert!(scrolled(wheel(MouseWheelUnit::Point, -100.0)) > 1);
    assert_eq!(frame(&ctx, &palette, None, Vec::new()).frame.scroll, 0);
}

#[test]
fn the_composition_is_shown_in_the_field_without_filtering() {
    let ctx = context();
    let mut palette = palette(split_entries());
    palette.insert("s");
    frame(&ctx, &palette, None, Vec::new());
    let drawn = frame(&ctx, &palette, Some("にほ"), Vec::new());
    assert_eq!(drawn.texts[0].text, "sにほ");
    drawn.text("Split down");
    assert!(drawn.frame.ime_area.left() > drawn.texts[0].rect.left());
}

#[test]
fn an_empty_list_leaves_the_field_and_the_foot() {
    let mut palette = palette(split_entries());
    palette.insert("zzz");
    let drawn = draw(&palette);
    let texts: Vec<&str> = drawn.texts.iter().map(|text| text.text.as_str()).collect();
    assert_eq!(texts, ["zzz", "Help", "F1"]);
    assert!(drawn.fills_of(red(4)).is_empty());
}

#[test]
fn each_group_has_its_own_glyph_in_the_icon_font() {
    let ctx = context();
    let mut output = ctx.run_ui(RawInput::default(), |_| {});
    output.textures_delta.clear();
    let font = FontId::new(14.0, FontFamily::Name(fonts::ICONS.into()));
    let groups: Vec<PaletteGroup> = [PaletteGroup::Recent]
        .into_iter()
        .chain(ActionGroup::ALL.map(PaletteGroup::Actions))
        .chain([
            PaletteGroup::Snippets,
            PaletteGroup::Launch,
            PaletteGroup::Hosts,
            PaletteGroup::Modes,
            PaletteGroup::Bookmarks,
        ])
        .collect();
    let icons: std::collections::BTreeSet<char> =
        groups.iter().map(|&group| group_icon(group)).collect();
    assert_eq!(icons.len(), groups.len());
    for icon in icons {
        assert!(ctx.fonts_mut(|f| f.has_glyph(&font, icon)), "{icon:?}");
    }
}

fn grouped() -> CommandPalette {
    let entries = vec![
        entry("Split right", Action::SplitRight),
        entry("Copy", Action::Copy),
    ];
    CommandPalette::new(Lang::EnUs, entries, vec![Action::Copy.id()]).grouped()
}

#[test]
fn a_grouped_palette_titles_its_groups_and_the_titles_are_not_clickable() {
    let ctx = context();
    let palette = grouped();
    frame(&ctx, &palette, None, Vec::new());
    let drawn = frame(&ctx, &palette, None, Vec::new());
    let top = |text: &str| drawn.text(text).rect.top();
    assert!(top("Recent") < top("Panes"));
    assert!(top("Panes") < top("Split right"));
    assert!(top("Split right") < top("Clipboard"));
    assert_eq!(drawn.text("Recent").colors, [red(2)]);
    // The recent row has the icon of the recent group.
    drawn.text(&group_icon(PaletteGroup::Recent).to_string());
    let title = drawn.text("Panes").rect.center();
    assert_eq!(click(&ctx, &palette, title), None);
    let selected = drawn.fills_of(red(4))[0];
    assert!(selected.top() > drawn.text("Recent").rect.bottom() - 0.5);
}

#[test]
fn a_group_scrolled_into_keeps_its_title() {
    let entries = Action::ALL
        .into_iter()
        .map(|action| entry(&action.id(), action))
        .collect();
    let mut palette = CommandPalette::new(Lang::EnUs, entries, Vec::new()).grouped();
    palette.scroll_by(2);
    let drawn = draw(&palette);
    let first = &palette.matches()[2];
    let label = palette.entry(first).label.to_string();
    assert!(drawn.text("Tabs").rect.bottom() <= drawn.text(&label).rect.top() + 0.5);
}

#[test]
fn a_flat_list_has_no_title() {
    let mut palette = grouped();
    palette.insert("c");
    let drawn = draw(&palette);
    for title in ["Recent", "Panes", "Clipboard"] {
        assert!(drawn.texts.iter().all(|text| text.text != title));
    }
}

/// The height of the window of [`frame`] made short, and the frame drawn in it.
fn short(ctx: &egui::Context, palette: &CommandPalette, height: f32) -> Rect {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, height))),
        ..RawInput::default()
    };
    let mut drawn = Rect::NOTHING;
    let mut output = ctx.run_ui(input, |ui| {
        command_palette(
            ui,
            palette,
            None,
            Lang::EnUs,
            &colors(),
            ScreenMask::default(),
        );
        drawn = ui.min_rect();
    });
    output.textures_delta.clear();
    drawn
}

#[test]
fn a_short_window_shows_fewer_rows_and_keeps_the_selection_in_view() {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(Faces::default()));
    let mut palette = many();
    for _ in 0..VISIBLE_ROWS {
        palette.key(
            &Key::Named(NamedKey::ArrowDown),
            None,
            ModifiersState::empty(),
        );
        let drawn = short(&ctx, &palette, 400.0);
        assert!(drawn.bottom() <= 400.0 * (1.0 - TOP), "{drawn:?}");
        assert!(palette.scroll() <= palette.selected());
    }
    assert!(palette.scroll() > 0);
}

fn hosts(splits: HostSplits) -> CommandPalette {
    let entries = host_entries(Lang::EnUs, vec!["prod".to_owned()]);
    palette(entries).with_hosts(splits)
}

#[test]
fn a_selected_host_shows_its_keys_at_the_left_of_the_foot() {
    let drawn = draw(&hosts(HostSplits {
        right: true,
        down: true,
    }));
    let help = drawn.text("F1").rect;
    let mut left = 0.0;
    for text in ["Enter", "New tab", "Shift+Enter", "Right"] {
        let rect = drawn.text(text).rect;
        assert!(rect.left() > left, "{text}");
        assert!((rect.center().y - help.center().y).abs() < 1.0, "{text}");
        assert!(rect.right() < help.left(), "{text}");
        left = rect.right();
    }
}

#[test]
fn a_refused_split_and_another_entry_show_no_key() {
    let drawn = draw(&hosts(HostSplits::default()));
    let texts: Vec<&str> = drawn.texts.iter().map(|text| text.text.as_str()).collect();
    assert!(texts.contains(&"Enter"));
    assert!(!texts.contains(&"Shift+Enter"));
    assert!(!texts.contains(&"Below"));
    let drawn = draw(&palette(split_entries()));
    assert!(drawn.texts.iter().all(|text| text.text != "Enter"));
}

#[test]
fn the_widest_box_has_room_for_every_key_in_every_language() {
    let palette = hosts(HostSplits {
        right: true,
        down: true,
    });
    for lang in [
        Lang::EnUs,
        Lang::EnGb,
        Lang::Fr,
        Lang::FrCa,
        Lang::Es,
        Lang::De,
        Lang::It,
    ] {
        let ctx = context();
        let draw = || frame_in(&ctx, &palette, None, Vec::new(), lang, MAX_WIDTH);
        draw();
        let drawn = draw();
        for place in [
            ActionMsg::PaletteHostTab,
            ActionMsg::PaletteHostRight,
            ActionMsg::PaletteHostDown,
        ] {
            drawn.text(&i18n::text(lang, &Msg::Action(place)));
        }
    }
}

#[test]
fn a_secret_in_a_label_or_its_description_is_drawn_as_bullets() {
    let token = "ghp_0123456789abcdefghijklmnopqrstuvwxyz";
    let described = Entry {
        description: Some(UiText::user(format!("push {token}"))),
        ..entry(&format!("export T={token}"), Action::SplitRight)
    };
    let mut palette = palette(vec![described]);
    // Matched characters, which would show which bullets they hide.
    palette.insert("ghp");
    let redactor = RefCell::new(Redactor::default());
    let colors = colors();
    let ctx = context();

    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        command_palette(
            ui,
            &palette,
            None,
            Lang::EnUs,
            &colors,
            ScreenMask::new(Some(&redactor)),
        );
    });
    output.textures_delta.clear();

    let texts: Vec<&str> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(shape) => Some(shape.galley.job.text.as_str()),
            _ => None,
        })
        .collect();
    let bullets = "•".repeat(token.len());
    let label = format!("export T={bullets}");
    assert!(texts.contains(&label.as_str()), "{texts:?}");
    assert!(
        texts.contains(&format!("push {bullets}").as_str()),
        "{texts:?}"
    );
    // The query field alone shows what was typed.
    assert!(texts.iter().all(|text| !text.contains(token)), "{texts:?}");
}
