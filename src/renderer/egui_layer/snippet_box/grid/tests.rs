use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::*;
use crate::snippets::{Origin, Param, Snippet};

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

const CELL: Vec2 = Vec2::new(8.0, 16.0);
/// Columns of the box at its widest.
const COLUMNS: usize = 87;

/// The command on cells of 8 by 16, the first one at the origin.
fn laid_out(fill: &SnippetFill, composition: Option<&str>) -> Placed {
    CommandGrid::new(fill, composition, COLUMNS).place(Pos2::ZERO, CELL)
}

fn text_of(placed: &Placed) -> Vec<String> {
    placed.runs.iter().map(|run| run.text.clone()).collect()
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
fn the_command_is_placed_with_its_values_apart() {
    let placed = laid_out(&fill(), None);
    assert_eq!(
        text_of(&placed),
        ["git checkout ", "main", " && git pull ", "{{remote}}"]
    );
    let styles: Vec<RunStyle> = placed.runs.iter().map(|run| run.style).collect();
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
    assert_eq!(placed.runs[1].pos, pos2(13.0 * 8.0, 0.0));
    assert!(placed.runs.iter().all(|run| run.pos.y == 0.0));
    assert_eq!(placed.chips.len(), 2);
    assert!(placed.chips[0].active && !placed.chips[1].active);
    assert_eq!(placed.chips[0].rect.min, placed.runs[1].pos);
    assert_eq!(placed.chips[0].rect.width(), 32.0);
    assert_eq!(
        placed.chips[1].rect.width(),
        80.0,
        "the name of a required value"
    );
}

#[test]
fn an_emptied_optional_value_keeps_one_blank_cell_to_click_and_type_in() {
    let mut fill = SnippetFill::new(&snippet("a {{x}} b", &[("x", "v", "")]));
    press(&mut fill, NamedKey::Backspace);
    let placed = laid_out(&fill, None);
    assert_eq!(text_of(&placed), ["a ", " ", " b"]);
    assert_eq!(placed.chips[0].rect.width(), 8.0);
    assert_eq!(placed.caret.min.x, placed.chips[0].rect.min.x);
    assert!(placed.selection.is_empty());
}

#[test]
fn a_required_value_shows_its_name_until_typed() {
    let mut fill = SnippetFill::new(&snippet("ssh {{host}}", &[("host", "", "")]));
    let placed = laid_out(&fill, None);
    assert_eq!(text_of(&placed), ["ssh ", "{{host}}"]);
    assert_eq!(
        placed.caret.min, placed.runs[1].pos,
        "the caret is before it"
    );
    type_text(&mut fill, "db");
    let placed = laid_out(&fill, None);
    assert_eq!(text_of(&placed), ["ssh ", "db"]);
    assert_eq!(placed.caret.min.x, placed.runs[1].pos.x + 16.0);
}

#[test]
fn the_caret_follows_the_edited_value_and_the_selection_covers_it() {
    let mut fill = fill();
    let placed = laid_out(&fill, None);
    let value = placed.runs[1].pos;
    assert_eq!(placed.selection, vec![placed.chips[0].rect]);
    assert_eq!(placed.caret.min, pos2(value.x + 32.0, value.y));
    assert_eq!(placed.caret.height(), 16.0);

    press(&mut fill, NamedKey::ArrowLeft);
    let placed = laid_out(&fill, None);
    assert!(placed.selection.is_empty());
    assert_eq!(placed.caret.min.x, value.x, "at the start");
    press(&mut fill, NamedKey::ArrowRight);
    assert_eq!(laid_out(&fill, None).caret.min.x, value.x + 8.0);

    fill.focus(1);
    let placed = laid_out(&fill, None);
    assert!(placed.chips[1].active);
    assert_eq!(placed.caret.min.x, placed.runs[3].pos.x);
}

#[test]
fn a_name_used_twice_is_active_on_both_and_the_caret_on_the_first() {
    let fill = SnippetFill::new(&snippet("a {{x}} b {{x}}", &[("x", "v", "")]));
    let placed = laid_out(&fill, None);
    assert_eq!(placed.chips.len(), 2);
    assert!(placed.chips.iter().all(|chip| chip.active));
    assert_eq!(placed.selection.len(), 2);
    assert_eq!(placed.caret.min.x, placed.chips[0].rect.min.x + 8.0);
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
    let placed = laid_out(&fill, None);
    assert_eq!(
        text_of(&placed),
        ["a ", "m", "ai", "n", " b ", "m", "ai", "n"]
    );
    assert_eq!(placed.chips.len(), 2);
    assert_eq!(placed.selection.len(), 2);
    for (selection, chip) in placed.selection.iter().zip(&placed.chips) {
        assert_eq!(chip.rect.width(), 32.0);
        assert_eq!(selection.min, chip.rect.min + vec2(8.0, 0.0));
        assert_eq!(selection.width(), 16.0);
    }
    assert_eq!(placed.caret.min.x, placed.chips[0].rect.min.x + 8.0);

    // A composed text replaces the selection only, its wide character on two columns.
    let composing = laid_out(&fill, Some("日"));
    assert_eq!(text_of(&composing)[1..4], ["m", "日", "n"]);
    assert!(composing.selection.is_empty());
    assert_eq!(composing.caret.min.x, composing.runs[1].pos.x + 3.0 * 8.0);
}

#[test]
fn a_long_command_wraps_by_columns_and_keeps_its_line_breaks() {
    let long = "x".repeat(100);
    let fill = SnippetFill::new(&snippet(
        &format!("{long}\nend {{{{p}}}}"),
        &[("p", "v", "")],
    ));
    let grid = CommandGrid::new(&fill, None, COLUMNS);
    assert_eq!(grid.rows(), 3);
    let placed = grid.place(Pos2::ZERO, CELL);
    let lines: Vec<(f32, usize)> = placed
        .runs
        .iter()
        .filter(|run| run.style == RunStyle::Plain)
        .map(|run| (run.pos.y, run.text.len()))
        .collect();
    assert_eq!(lines, [(0.0, 87), (16.0, 13), (32.0, 4)]);
    assert_eq!(placed.chips[0].rect.min.y, 32.0);
}

#[test]
fn wide_characters_take_two_columns_each_in_its_own_cells() {
    // 87 columns: 43 wide characters fill a line, the 44th goes on the next one.
    let fill = SnippetFill::new(&snippet(&"日".repeat(44), &[]));
    let placed = laid_out(&fill, None);
    assert_eq!(placed.runs.len(), 44);
    for (index, run) in placed.runs.iter().take(43).enumerate() {
        assert_eq!(run.pos, pos2(index as f32 * 16.0, 0.0));
    }
    assert_eq!(placed.runs[43].pos, pos2(0.0, 16.0));
    // A narrow character after a wide one starts where its cells end.
    let mixed = laid_out(&SnippetFill::new(&snippet("a日bc", &[])), None);
    assert_eq!(text_of(&mixed), ["a", "日", "bc"]);
    assert_eq!(mixed.runs[2].pos.x, 3.0 * 8.0);
}

#[test]
fn a_value_cut_by_the_wrapping_has_a_tag_on_each_line() {
    let fill = SnippetFill::new(&snippet(
        &format!("{} {{{{p}}}}", "x".repeat(83)),
        &[("p", "abcdefgh", "")],
    ));
    let placed = laid_out(&fill, None);
    assert_eq!(placed.chips.len(), 2);
    assert!(placed.chips[0].rect.min.y < placed.chips[1].rect.min.y);
    assert_eq!(placed.chips[0].param, placed.chips[1].param);
    assert_eq!(placed.selection.len(), 2, "both parts are selected");
}

#[test]
fn many_lines_scroll_to_keep_the_active_value_shown() {
    let command = (0..12)
        .map(|i| format!("line{i} {{{{p{i}}}}}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut fill = SnippetFill::new(&snippet(&command, &[]));
    let grid = CommandGrid::new(&fill, None, COLUMNS);
    assert_eq!(grid.rows(), MAX_ROWS);
    let placed = grid.place(Pos2::ZERO, CELL);
    assert!(placed.runs[0].text.starts_with("line0"));
    assert!(placed.runs.iter().all(|run| !run.text.starts_with("line9")));
    fill.focus(11);
    let placed = laid_out(&fill, None);
    assert!(
        placed.runs[0].text.starts_with("line4"),
        "{:?}",
        text_of(&placed)
    );
    assert_eq!(placed.chips.len(), 8);
    assert!(placed.chips.last().unwrap().active);
    assert_eq!(placed.caret.min.y, placed.chips.last().unwrap().rect.min.y);
}

#[test]
fn a_click_in_a_value_gives_the_closest_boundary() {
    let fill = SnippetFill::new(&snippet("run {{p}} {{q}}", &[("p", "aé", "")]));
    let placed = laid_out(&fill, None);
    let value = placed.chips[0].rect;
    let at = |x| placed.hit(pos2(x, value.center().y));
    assert_eq!(at(value.min.x + 1.0), Some((0, Some(0))));
    assert_eq!(at(value.min.x + 7.0), Some((0, Some(1))));
    assert_eq!(at(value.max.x - 1.0), Some((0, Some(3))));
    // Outside of the values.
    assert_eq!(at(1.0), None);
    // The name shown in a required value stands for its empty text.
    let missing = placed.chips[1].rect;
    assert_eq!(
        placed.hit(pos2(missing.max.x - 1.0, missing.center().y)),
        Some((1, Some(0)))
    );
    // No offset in the value a text is composed in.
    let composing = laid_out(&fill, Some("x"));
    let value = composing.chips[0].rect;
    assert_eq!(composing.hit(value.center()), Some((0, None)));
}

#[test]
fn composition_is_shown_at_the_caret() {
    let mut fill = fill();
    press(&mut fill, NamedKey::ArrowLeft);
    let plain = laid_out(&fill, None);
    assert_eq!(plain.composition, None);
    assert_eq!(plain.ime_area(), plain.caret);
    let composing = laid_out(&fill, Some("ab"));
    let line = composing.composition.expect("composition line");
    let value = &composing.runs[1];
    assert_eq!(value.text, "abmain", "spliced at the caret");
    assert_eq!(line.min.x, value.pos.x);
    assert_eq!(line.width(), 16.0);
    assert_eq!(composing.caret.min.x, value.pos.x + 16.0);
    assert_eq!(composing.ime_area().min.x, line.min.x);
    assert_eq!(laid_out(&fill, Some("")).composition, None);

    // Over a selected default, it replaces it.
    let selected = laid_out(&self::fill(), Some("日"));
    assert_eq!(selected.runs[1].text, "日");
    assert!(selected.selection.is_empty());
}
