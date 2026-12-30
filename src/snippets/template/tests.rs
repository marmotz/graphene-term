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
fn names_follow_the_identifier_syntax() {
    assert!(is_name("a-b_9"));
    assert!(!is_name("") && !is_name("9a") && !is_name("a b"));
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

/// Text, parameter values, filled text.
type FillCase = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static str,
);

#[test]
fn fill_replaces_the_parameters_and_keeps_the_rest() {
    let cases: [FillCase; 5] = [
        // Every occurrence.
        (
            "a {{x}} b {{ x }} {{y}}",
            &[("x", "1"), ("y", "2")],
            "a 1 b 1 2",
        ),
        // A missing value becomes empty.
        ("a{{x}}b", &[], "ab"),
        // A value is not read again as a parameter.
        ("{{x}}", &[("x", "{{y}}"), ("y", "no")], "{{y}}"),
        // Multi-line and non-ASCII text.
        ("é\n{{x}}\nü", &[("x", "-")], "é\n-\nü"),
        // No parameter.
        ("ls -la", &[], "ls -la"),
    ];
    for (command, pairs, expected) in cases {
        assert_eq!(fill(command, &values(pairs)), expected, "{command:?}");
    }
    assert!(names("ls -la").is_empty());
}
