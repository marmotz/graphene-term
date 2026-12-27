use super::*;
use crate::snippets::{Origin, Param, Snippet};
use winit::keyboard::{Key, ModifiersState, NamedKey};

fn snippet(command: &str, params: &[(&str, &str, &str)]) -> Snippet {
    Snippet {
        name: "Checkout".into(),
        command: command.into(),
        description: "Switch\nbranch".into(),
        tags: Vec::new(),
        author: None,
        url: None,
        mail: None,
        updated: None,
        params: params
            .iter()
            .map(|(name, default, help)| Param {
                name: (*name).into(),
                default: (*default).into(),
                description: (*help).into(),
            })
            .collect(),
        origin: Origin::Global,
    }
}

fn fill() -> SnippetFill {
    SnippetFill::new(&snippet(
        "git checkout {{branch}} && git pull {{remote}}",
        &[
            ("branch", "main", "Branch to switch to"),
            ("remote", "", ""),
        ],
    ))
}

const METRICS: UiMetrics = UiMetrics {
    line_height: 18.0,
    scale: 1.0,
};
const WINDOW: fn() -> Rect = || Rect::from_size(1000, 600);

/// Every character is 8 pixels wide, a line is 16 pixels high.
fn laid_out(fill: &SnippetFill, composition: Option<&str>, window: Rect) -> SnippetPopupLayout {
    SnippetPopupLayout::new(
        fill,
        PopupText {
            composition,
            keys: "keys",
        },
        window,
        METRICS,
        LineHeights {
            mono: 16.0,
            hint: 14.0,
        },
        |_, text| text.chars().count() as f32 * 8.0,
    )
}

fn text_of(layout: &SnippetPopupLayout) -> Vec<String> {
    layout.runs.iter().map(|run| run.text.clone()).collect()
}

fn press(fill: &mut SnippetFill, key: NamedKey) {
    fill.key(
        &Key::Named(key),
        None,
        ModifiersState::empty(),
        crate::input::platform::Platform::Linux,
    );
}

fn type_text(fill: &mut SnippetFill, text: &str) {
    fill.key(
        &Key::Character(text.into()),
        Some(text),
        ModifiersState::empty(),
        crate::input::platform::Platform::Linux,
    );
}

#[test]
fn layout_is_centered_wider_than_the_palette_and_stacked() {
    let fill = fill();
    let layout = laid_out(&fill, None, WINDOW());
    assert_eq!(layout.rect.width, 760.0);
    assert_eq!(layout.rect.x, 120.0);
    assert_eq!(layout.rect.y, 90.0);
    assert_eq!(layout.title.text, "Checkout");
    let description = layout.description.as_ref().unwrap();
    assert_eq!(description.text, "Switch branch");
    assert!(layout.title.y < description.y);
    assert!(description.y < layout.command.y);
    let param = layout.param.as_ref().unwrap();
    assert_eq!(param.text, "branch");
    assert!(layout.command.y + layout.command.height <= param.y);
    let position = layout.position.as_ref().unwrap();
    assert_eq!(position.text, "1/2");
    assert_eq!(position.y, param.y);
    assert!(position.x > param.x + param.max_width - 1.0);
    let help = layout.help.as_ref().unwrap();
    assert_eq!(help.text, "Branch to switch to");
    assert!(param.y < help.y);
    assert!(help.y < layout.keys.y);
    assert_eq!(layout.keys.text, "keys");
    // Everything is inside the box, the keys above its bottom edge.
    let bottom = layout.rect.y + layout.rect.height;
    assert!(layout.keys.y + 14.0 < bottom);
    for line in [&layout.title, param, help, &layout.keys] {
        assert!(layout.rect.contains(line.x, line.y), "{}", line.text);
    }
    assert!(layout.rect.contains(layout.command.x, layout.command.y));
}

#[test]
fn the_command_is_drawn_in_place_with_its_values_apart() {
    let fill = fill();
    let layout = laid_out(&fill, None, WINDOW());
    assert_eq!(
        text_of(&layout),
        ["git checkout ", "main", " && git pull ", "{{remote}}"]
    );
    let styles: Vec<RunStyle> = layout.runs.iter().map(|run| run.style).collect();
    assert_eq!(styles[0], RunStyle::Plain);
    assert_eq!(
        styles[1],
        RunStyle::Value {
            active: true,
            placeholder: false,
            selected: true
        }
    );
    assert_eq!(
        styles[3],
        RunStyle::Value {
            active: false,
            placeholder: true,
            selected: false
        }
    );
    // The values are one after the other on the same line, 8 pixels per character.
    let first = &layout.runs[0];
    assert_eq!(first.x, layout.command.x + 12.0);
    assert_eq!(layout.runs[1].x, first.x + 13.0 * 8.0);
    assert!(layout.runs.iter().all(|run| run.y == first.y));
    assert_eq!(layout.chips.len(), 2);
    assert!(layout.chips[0].active && !layout.chips[1].active);
    assert_eq!(layout.chips[0].rect.x, layout.runs[1].x);
    assert_eq!(layout.chips[0].rect.width, 32.0);
    assert_eq!(
        layout.chips[1].rect.width, 80.0,
        "the name of a required value"
    );
}

#[test]
fn a_text_is_allowed_the_full_width_of_its_cells_on_a_fractional_grid() {
    // Cells of 8.6 pixels: the positions rounded to the pixel must not cut a text.
    let fill = fill();
    let layout = SnippetPopupLayout::new(
        &fill,
        PopupText {
            composition: None,
            keys: "keys",
        },
        WINDOW(),
        METRICS,
        LineHeights {
            mono: 16.0,
            hint: 14.0,
        },
        |_, text| text.chars().count() as f32 * 8.6,
    );
    for run in &layout.runs {
        let needed = run.text.chars().count() as f32 * 8.6;
        assert!(
            run.max_width >= needed,
            "{:?} needs {needed}, has {}",
            run.text,
            run.max_width
        );
    }
}

#[test]
fn an_emptied_optional_value_keeps_one_blank_cell_to_click_and_type_in() {
    let mut fill = SnippetFill::new(&snippet("a {{x}} b", &[("x", "v", "")]));
    press(&mut fill, NamedKey::Backspace);
    let layout = laid_out(&fill, None, WINDOW());
    assert_eq!(text_of(&layout), ["a ", " ", " b"]);
    assert_eq!(layout.chips[0].rect.width, 8.0);
    assert_eq!(layout.caret.x, layout.chips[0].rect.x);
    assert!(layout.selection.is_empty());
}

#[test]
fn a_required_value_shows_its_name_until_typed() {
    let mut fill = SnippetFill::new(&snippet("ssh {{host}}", &[("host", "", "")]));
    let layout = laid_out(&fill, None, WINDOW());
    assert_eq!(text_of(&layout), ["ssh ", "{{host}}"]);
    assert_eq!(
        layout.runs[1].style,
        RunStyle::Value {
            active: true,
            placeholder: true,
            selected: false
        }
    );
    assert_eq!(layout.caret.x, layout.runs[1].x, "the caret is before it");
    type_text(&mut fill, "db");
    let layout = laid_out(&fill, None, WINDOW());
    assert_eq!(text_of(&layout), ["ssh ", "db"]);
    assert_eq!(layout.caret.x, layout.runs[1].x + 16.0);
}

#[test]
fn the_caret_follows_the_edited_value_and_the_selection_covers_it() {
    let mut fill = fill();
    let layout = laid_out(&fill, None, WINDOW());
    let value = layout.runs[1].clone();
    assert_eq!(layout.selection, vec![layout.chips[0].rect]);
    assert_eq!(layout.caret.x, value.x + 32.0, "after the selected default");
    assert_eq!(layout.caret.y, value.y);
    assert_eq!(layout.caret.height, 16.0);

    press(&mut fill, NamedKey::ArrowLeft);
    let layout = laid_out(&fill, None, WINDOW());
    assert!(layout.selection.is_empty());
    assert_eq!(layout.caret.x, value.x, "at the start");
    press(&mut fill, NamedKey::ArrowRight);
    let layout = laid_out(&fill, None, WINDOW());
    assert_eq!(layout.caret.x, value.x + 8.0, "one character in");

    fill.focus(1);
    let layout = laid_out(&fill, None, WINDOW());
    assert!(layout.chips[1].active);
    assert_eq!(layout.caret.x, layout.runs[3].x);
}

#[test]
fn a_name_used_twice_is_active_on_both_and_the_caret_on_the_first() {
    let fill = SnippetFill::new(&snippet("a {{x}} b {{x}}", &[("x", "v", "")]));
    let layout = laid_out(&fill, None, WINDOW());
    assert_eq!(layout.chips.len(), 2);
    assert!(layout.chips.iter().all(|chip| chip.active));
    assert_eq!(layout.selection.len(), 2);
    assert_eq!(layout.caret.x, layout.chips[0].rect.x + 8.0);
}

#[test]
fn a_partial_selection_covers_its_cells_in_each_occurrence() {
    let mut fill = SnippetFill::new(&snippet("a {{x}} b {{x}}", &[("x", "main", "")]));
    press(&mut fill, NamedKey::End);
    press(&mut fill, NamedKey::ArrowLeft);
    for _ in 0..2 {
        fill.key(
            &Key::Named(NamedKey::ArrowLeft),
            None,
            ModifiersState::SHIFT,
            crate::input::platform::Platform::Linux,
        );
    }
    let layout = laid_out(&fill, None, WINDOW());
    assert_eq!(
        text_of(&layout),
        ["a ", "m", "ai", "n", " b ", "m", "ai", "n"]
    );
    let selected: Vec<bool> = layout
        .runs
        .iter()
        .map(|run| matches!(run.style, RunStyle::Value { selected: true, .. }))
        .collect();
    assert_eq!(
        selected,
        [false, false, true, false, false, false, true, false]
    );
    // One tag per occurrence, the selection on two of its cells.
    assert_eq!(layout.chips.len(), 2);
    assert_eq!(layout.selection.len(), 2);
    for (selection, chip) in layout.selection.iter().zip(&layout.chips) {
        assert_eq!(chip.rect.width, 32.0);
        assert_eq!(selection.x, chip.rect.x + 8.0);
        assert_eq!(selection.width, 16.0);
        assert_eq!(selection.y, chip.rect.y);
    }
    assert_eq!(layout.caret.x, layout.chips[0].rect.x + 8.0);

    // A composed text replaces the selection only.
    let composing = laid_out(&fill, Some("日"), WINDOW());
    assert_eq!(composing.runs[1].text, "m日n");
    assert!(composing.selection.is_empty());
    assert_eq!(composing.caret.x, composing.runs[1].x + 3.0 * 8.0);
}

#[test]
fn a_long_command_wraps_by_columns_and_keeps_its_line_breaks() {
    // Inside the box 760 - 40 - 24 = 696 pixels: 87 columns.
    let long = "x".repeat(100);
    let fill = SnippetFill::new(&snippet(
        &format!("{long}\nend {{{{p}}}}"),
        &[("p", "v", "")],
    ));
    let layout = laid_out(&fill, None, WINDOW());
    let lines: Vec<(f32, usize)> = layout
        .runs
        .iter()
        .filter(|run| run.style == RunStyle::Plain)
        .map(|run| (run.y, run.text.chars().count()))
        .collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].1, 87);
    assert_eq!(lines[1].1, 13, "the rest goes on the next line");
    assert!(lines[0].0 < lines[1].0 && lines[1].0 < lines[2].0);
    assert_eq!(layout.command.height, 3.0 * 16.0 + 8.0);
    // The value is on the third line.
    assert_eq!(layout.chips[0].rect.y, lines[2].0);
}

#[test]
fn wide_characters_take_two_columns() {
    // 87 columns: 43 wide characters fill a line, the 44th goes on the next one.
    let wide = "日".repeat(44);
    let fill = SnippetFill::new(&snippet(&wide, &[]));
    let layout = laid_out(&fill, None, WINDOW());
    assert_eq!(layout.runs.len(), 2);
    assert_eq!(layout.runs[0].text.chars().count(), 43);
    assert_eq!(layout.runs[1].text.chars().count(), 1);
}

#[test]
fn a_value_cut_by_the_wrapping_has_a_tag_on_each_line() {
    let fill = SnippetFill::new(&snippet(
        &format!("{} {{{{p}}}}", "x".repeat(83)),
        &[("p", "abcdefgh", "")],
    ));
    let layout = laid_out(&fill, None, WINDOW());
    let tags: Vec<&Chip> = layout.chips.iter().collect();
    assert_eq!(tags.len(), 2);
    assert!(tags[0].rect.y < tags[1].rect.y);
    assert_eq!(tags[0].param, tags[1].param);
    assert_eq!(layout.selection.len(), 2, "both parts are selected");
}

#[test]
fn many_lines_scroll_to_keep_the_active_value_shown() {
    let command = (0..12)
        .map(|i| format!("line{i} {{{{p{i}}}}}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut fill = SnippetFill::new(&snippet(&command, &[]));
    let layout = laid_out(&fill, None, Rect::from_size(1000, 900));
    assert_eq!(layout.command.height, 8.0 * 16.0 + 8.0);
    assert!(layout.runs[0].text.starts_with("line0"));
    assert!(layout.runs.iter().all(|run| !run.text.starts_with("line9")));
    fill.focus(11);
    let layout = laid_out(&fill, None, Rect::from_size(1000, 900));
    assert!(
        layout.runs[0].text.starts_with("line4"),
        "{:?}",
        text_of(&layout)
    );
    assert_eq!(layout.chips.len(), 8);
    assert!(layout.chips.last().unwrap().active);
    assert_eq!(layout.caret.y, layout.chips.last().unwrap().rect.y);
    let bottom = layout.command.y + layout.command.height;
    assert!(layout.caret.y + layout.caret.height <= bottom);
}

#[test]
fn a_click_finds_a_value_or_the_box() {
    let fill = fill();
    let layout = laid_out(&fill, None, WINDOW());
    let second = layout.chips[1].rect;
    assert_eq!(
        layout.hit(second.x + 1.0, second.y + 1.0),
        Some(PopupHit::Value {
            param: 1,
            offset: Some(0)
        })
    );
    let first = layout.chips[0].rect;
    assert_eq!(
        layout.hit(first.x + 1.0, first.y + 1.0),
        Some(PopupHit::Value {
            param: 0,
            offset: Some(0)
        })
    );
    assert_eq!(
        layout.hit(layout.rect.x + 1.0, layout.rect.y + 1.0),
        Some(PopupHit::Box)
    );
    assert_eq!(layout.hit(10.0, 10.0), None);
}

#[test]
fn a_click_in_a_value_gives_the_closest_boundary() {
    let fill = SnippetFill::new(&snippet("run {{p}} {{q}}", &[("p", "aé", "")]));
    let layout = laid_out(&fill, None, WINDOW());
    let offset = |x, rect: Rect| match layout.hit(x, rect.y + 1.0) {
        Some(PopupHit::Value { offset, .. }) => offset,
        other => panic!("{other:?}"),
    };
    let value = layout.chips[0].rect;
    let cell = value.width / 2.0;
    assert_eq!(offset(value.x + 1.0, value), Some(0));
    assert_eq!(offset(value.x + cell - 1.0, value), Some(1));
    assert_eq!(offset(value.x + value.width - 1.0, value), Some(3));
    // The name shown in a required value stands for its empty text.
    let missing = layout.chips[1].rect;
    assert_eq!(offset(missing.x + missing.width - 1.0, missing), Some(0));
    // No offset in the value a text is composed in.
    let composing = laid_out(&fill, Some("x"), WINDOW());
    let value = composing.chips[0].rect;
    assert_eq!(
        composing.hit(value.x + 1.0, value.y + 1.0),
        Some(PopupHit::Value {
            param: 0,
            offset: None
        })
    );
}

#[test]
fn composition_is_shown_at_the_caret() {
    let mut fill = fill();
    press(&mut fill, NamedKey::ArrowLeft);
    let plain = laid_out(&fill, None, WINDOW());
    assert_eq!(plain.composition, None);
    assert_eq!(plain.ime_area(), plain.caret);
    let composing = laid_out(&fill, Some("ab"), WINDOW());
    let line = composing.composition.expect("composition line");
    let value = &composing.runs[1];
    assert_eq!(value.text, "abmain", "spliced at the caret");
    assert_eq!(line.x, value.x);
    assert_eq!(line.width, 16.0);
    assert_eq!(composing.caret.x, value.x + 16.0, "after the composition");
    assert_eq!(composing.ime_area().x, line.x);
    assert_eq!(laid_out(&fill, Some(""), WINDOW()).composition, None);

    // Over a selected default, it replaces it.
    let selected = laid_out(&self::fill(), Some("日"), WINDOW());
    assert_eq!(selected.runs[1].text, "日");
    assert!(selected.selection.is_empty());
}

#[test]
fn a_narrow_window_keeps_the_margins() {
    let layout = laid_out(&fill(), None, Rect::from_size(300, 600));
    assert_eq!(layout.rect.width, 268.0);
    assert!(layout.command.width > 0.0);
    assert!(!layout.runs.is_empty());
}

#[test]
fn a_snippet_without_help_has_no_help_line() {
    let fill = SnippetFill::new(&snippet("a {{x}}", &[]));
    let layout = laid_out(&fill, None, WINDOW());
    assert_eq!(layout.help, None);
    assert_eq!(layout.param.as_ref().unwrap().text, "x");
    assert_eq!(layout.position.as_ref().unwrap().text, "1/1");
}

#[test]
fn the_variables_stand_out_on_every_built_in_theme() {
    use crate::theme::{BUILT_IN, HIDDEN};
    use std::path::Path;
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
    for (name, text) in BUILT_IN.iter().chain(HIDDEN) {
        let (palette, _) = crate::theme::parse(text, &Palette::blank(), Path::new(name));
        let ui = palette.ui;
        let colors = PopupColors::of(&palette);
        // The values read on their tag; some themes draw the tag in the very color of
        // the terminal, where the accent alone sets them apart from the text.
        let value = contrast(ui.palette_match, ui.palette_selection_background);
        assert!(value >= 3.0, "theme {name}: value on its tag {value:.2}");
        assert_ne!(
            ui.palette_match, colors.text,
            "theme {name}: values and text share a color"
        );
        let hint = contrast(ui.tab_inactive_text, ui.palette_selection_background);
        assert!(
            hint >= 1.5,
            "theme {name}: placeholder on its tag {hint:.2}"
        );
        // Selected, a value is drawn as the terminal draws selected text.
        let selected = contrast(colors.selected_text, colors.selection);
        assert!(
            selected >= 1.5,
            "theme {name}: selected value {selected:.2}"
        );
    }
}
