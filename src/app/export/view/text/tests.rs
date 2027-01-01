use super::*;

#[test]
fn a_word_is_taken_from_any_of_its_characters_and_its_right_edge() {
    let line = "ls a_b, done";
    for column in [3, 4, 6] {
        assert_eq!(word_at(line, column), 3..6, "{column}");
    }
    // Between two blanks or marks, the character there.
    assert_eq!(word_at(line, 7), 7..8);
    assert_eq!(word_at(line, 20), 8..12);
    assert_eq!(word_at("", 0), 0..0);
}

#[test]
fn a_long_value_is_cut_in_its_tooltip() {
    let long = "x".repeat(TOOLTIP_COLUMNS + 1);
    assert_eq!(excerpt(&long), format!("{}…", "x".repeat(TOOLTIP_COLUMNS)));
    let tall = ["y"; TOOLTIP_LINES + 3].join("\n");
    let cut = excerpt(&tall);
    assert_eq!(cut.lines().count(), TOOLTIP_LINES + 1);
    assert!(cut.ends_with('…'));
}
