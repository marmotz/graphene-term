use super::*;

fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

#[test]
fn names_come_in_order_of_first_appearance() {
    assert_eq!(names("a {{b}} {{a}} {{b}} {{c}}"), ["b", "a", "c"]);
}

#[test]
fn blanks_around_the_name_are_allowed() {
    assert_eq!(names("{{ n }} {{\tm}} {{k  }}"), ["n", "m", "k"]);
}

#[test]
fn is_name_follows_the_identifier_syntax() {
    assert!(is_name("a-b_9"));
    assert!(!is_name("") && !is_name("9a") && !is_name("a b"));
}

#[test]
fn names_follow_the_identifier_syntax() {
    assert_eq!(names("{{_a-b9}}"), ["_a-b9"]);
    assert!(names("{{9a}} {{-a}} {{}} {{ }} {{a b}} {{a.b}} {{é}}").is_empty());
}

#[test]
fn other_double_braces_stay_text() {
    let command = "echo ${{ secrets.TOKEN }} {{ unclosed {{";
    assert!(names(command).is_empty());
    assert_eq!(fill(command, &values(&[])), command);
}

#[test]
fn a_parameter_follows_an_extra_brace() {
    assert_eq!(names("{{{x}}}"), ["x"]);
    assert_eq!(fill("{{{x}}}", &values(&[("x", "1")])), "{1}");
}

#[test]
fn fill_replaces_every_occurrence() {
    let filled = fill(
        "a {{x}} b {{ x }} {{y}}",
        &values(&[("x", "1"), ("y", "2")]),
    );
    assert_eq!(filled, "a 1 b 1 2");
}

#[test]
fn a_missing_value_becomes_empty() {
    assert_eq!(fill("a{{x}}b", &values(&[])), "ab");
}

#[test]
fn a_value_is_not_read_again_as_a_parameter() {
    assert_eq!(
        fill("{{x}}", &values(&[("x", "{{y}}"), ("y", "no")])),
        "{{y}}"
    );
}

#[test]
fn multi_line_and_non_ascii_text_is_kept() {
    assert_eq!(fill("é\n{{x}}\nü", &values(&[("x", "-")])), "é\n-\nü");
}

#[test]
fn a_command_without_parameters_is_unchanged() {
    assert!(names("ls -la").is_empty());
    assert_eq!(fill("ls -la", &values(&[])), "ls -la");
}
