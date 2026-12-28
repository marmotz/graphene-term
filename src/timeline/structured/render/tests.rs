use super::*;
use crate::timeline::structured::detect::detect;

fn data(text: &str) -> Data {
    detect(text).expect("structured").1
}

fn lines(drawing: &Drawing) -> Vec<String> {
    let grid = &drawing.grid;
    (0..grid.screen_lines())
        .map(|line| {
            (0..grid.columns())
                .map(|column| &grid.grid()[Line(line as i32)][Column(column)])
                .filter(|cell| !cell.flags.contains(Flags::WIDE_CHAR_SPACER))
                .map(|cell| cell.c)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn opened(data: &Data, columns: usize) -> Drawing {
    draw(data, &ViewState::new(data), columns, "Filter:", false)
}

fn color(drawing: &Drawing, line: i32, column: usize) -> Color {
    drawing.grid.grid()[Line(line)][Column(column)].fg
}

#[test]
fn a_tree_opens_on_its_first_level() {
    let data = data(r#"{"a": "x\ny", "b": {"c": {"d": 1}}, "e": [true, null], "f": []}"#);
    let drawing = opened(&data, 30);
    assert_eq!(
        lines(&drawing),
        [
            "Filter:",
            "▾",
            "    a: \"x\\ny\"",
            "  ▾ b:",
            "    ▸ c: {1}",
            "  ▾ e:",
            "      0: true",
            "      1: null",
            "    f: []",
        ]
    );
}

#[test]
fn a_tree_is_colored_and_has_toggle_zones() {
    let data = data(r#"{"n": 1, "s": "x", "b": false, "o": {"k": {"z": 1}}}"#);
    let drawing = opened(&data, 30);
    let named = Color::Named;
    assert_eq!(color(&drawing, 2, 4), named(NamedColor::Blue));
    assert_eq!(color(&drawing, 2, 7), named(NamedColor::Yellow));
    assert_eq!(color(&drawing, 3, 7), named(NamedColor::Green));
    assert_eq!(color(&drawing, 4, 7), named(NamedColor::Magenta));
    assert_eq!(drawing.rows.len(), drawing.grid.screen_lines());
    assert_eq!(drawing.rows[0].zones[0].action, Action::Filter);
    assert_eq!(drawing.rows[2].zones, []);
    let path = vec![PathStep::Key("o".to_owned()), PathStep::Key("k".to_owned())];
    assert_eq!(drawing.rows[6].kind, RowKind::Node(path.clone()));
    assert_eq!(drawing.rows[6].zones[0].action, Action::Toggle(path));
    assert_eq!(drawing.rows[6].zones[0].columns.start, 4);
}

#[test]
fn a_long_tree_line_wraps_and_keeps_its_meaning() {
    let data = data(r#"{"k": "abcdefghij"}"#);
    let drawing = opened(&data, 10);
    let shown = lines(&drawing);
    assert_eq!(&shown[2..], ["    k: \"ab", "cdefghij\""]);
    assert_eq!(drawing.rows[2], drawing.rows[3]);
    assert!(
        drawing.grid.grid()[Line(2)][Column(9)]
            .flags
            .contains(Flags::WRAPLINE)
    );
}

#[test]
fn a_table_aligns_numbers_and_cuts_wide_columns() {
    let data = data("name,size\nalpha,5\nbeta,1200\n");
    let drawing = opened(&data, 40);
    assert_eq!(
        lines(&drawing)[1..],
        ["name   size", "alpha     5", "beta   1200"]
    );
    let header = &drawing.grid.grid()[Line(1)][Column(0)];
    assert!(header.flags.contains(Flags::BOLD));
    assert_eq!(color(&drawing, 2, 10), Color::Named(NamedColor::Yellow));
    assert_eq!(drawing.rows[1].kind, RowKind::Header);
    assert_eq!(drawing.rows[1].zones[1].action, Action::Sort(1));
    assert_eq!(drawing.rows[1].zones[1].columns, 7..11);
    assert_eq!(drawing.rows[3].kind, RowKind::Row(1));

    let narrow = opened(&data, 8);
    assert_eq!(lines(&narrow)[1..], ["na…  s…", "al…   5", "be…  1…"]);
}

#[test]
fn a_sorted_column_shows_its_order_and_wide_characters_keep_two_cells() {
    let data = data("name,size\n東京,5\n");
    let mut state = ViewState::new(&data);
    state.sort = Some((1, Order::Descending));
    state.filter = LineEdit::new("京");
    let drawing = draw(&data, &state, 40, "Filtre :", false);
    assert_eq!(
        lines(&drawing),
        ["Filtre : 京", "name  size ▼", "東京       5"]
    );
}

#[test]
fn a_filtered_table_shows_the_matching_rows_in_order() {
    let data = data("name,size\nalpha,5\nbeta,1200\ngamma,7\n");
    let mut state = ViewState::new(&data);
    state.sort = Some((1, Order::Ascending));
    state.filter = LineEdit::new("MM");
    let drawing = draw(&data, &state, 40, "Filter:", false);
    assert_eq!(
        lines(&drawing),
        ["Filter: MM", "name   size ▲", "gamma       7"]
    );
    assert_eq!(drawing.rows[2].kind, RowKind::Row(2));
}

#[test]
fn a_filtered_tree_shows_the_matches_under_their_parents() {
    let data = data(r#"{"a": {"b": {"c": "hit", "d": 1}}, "e": {"hit": {"f": 2}}, "g": 3}"#);
    let mut state = ViewState::new(&data);
    state.filter = LineEdit::new("hit");
    let drawing = draw(&data, &state, 40, "Filter:", false);
    assert_eq!(
        lines(&drawing)[1..],
        [
            "▾",
            "  ▾ a:",
            "    ▾ b:",
            "        c: \"hit\"",
            "  ▾ e:",
            "    ▸ hit: {1}",
        ]
    );
    // The parents of a match have no toggle, the match itself does.
    assert!(drawing.rows[3].zones.is_empty());
    assert_eq!(drawing.rows[6].zones.len(), 1);
    // Unfolding a match shows what it holds.
    state.toggle(&[
        PathStep::Key("e".to_owned()),
        PathStep::Key("hit".to_owned()),
    ]);
    let drawing = draw(&data, &state, 40, "Filter:", false);
    assert_eq!(
        lines(&drawing).last().map(String::as_str),
        Some("        f: 2")
    );

    state.filter = LineEdit::new("absent");
    let drawing = draw(&data, &state, 40, "Filter:", false);
    assert_eq!(lines(&drawing), ["Filter: absent"]);
}

#[test]
fn a_focused_filter_shows_its_caret_and_selection() {
    let data = data("name,size\nalpha,5\n");
    let mut state = ViewState::new(&data);
    let inverse = |drawing: &Drawing| -> Vec<usize> {
        (0..drawing.grid.columns())
            .filter(|&column| {
                drawing.grid.grid()[Line(0)][Column(column)]
                    .flags
                    .contains(Flags::INVERSE)
            })
            .collect()
    };
    let drawn = |state: &ViewState, focused| draw(&data, state, 20, "Filter:", focused);
    assert!(inverse(&drawn(&state, false)).is_empty());
    assert_eq!(inverse(&drawn(&state, true)), [8]);
    state.filter = LineEdit::new("ab");
    assert_eq!(inverse(&drawn(&state, true)), [10]);
    state.filter.click(0);
    assert_eq!(inverse(&drawn(&state, true)), [8]);
    state.filter.select_all();
    assert_eq!(inverse(&drawn(&state, true)), [8, 9]);
}

#[test]
fn a_cell_of_the_field_gives_its_byte_offset() {
    assert_eq!(filter_start("Filter:"), 8);
    assert_eq!(filter_offset("a東b", 0), 0);
    assert_eq!(filter_offset("a東b", 2), 1);
    assert_eq!(filter_offset("a東b", 3), 4);
    assert_eq!(filter_offset("a東b", 9), 5);
}

#[test]
fn column_widths_shrink_to_the_pane() {
    assert_eq!(column_widths(&[3, 4], 20), [3, 4]);
    assert_eq!(column_widths(&[10, 30], 22), [5, 15]);
    // Too many columns for the pane: one cell each.
    assert_eq!(column_widths(&[5, 5, 5], 4), [1, 1, 1]);
}
