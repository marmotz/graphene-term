use crate::config::Config;
use crate::config::rules::Rule;
use std::path::Path;

/// The line and key of an error.
type Place = (Option<usize>, Option<String>);

/// The rules read from `text`, and where the errors are.
fn read(text: &str) -> (Vec<Rule>, Vec<Place>) {
    let (config, errors) = Config::parse(text, &Config::default(), Path::new("config.toml"));
    let errors = errors
        .into_iter()
        .map(|error| (error.line, error.key))
        .collect();
    (config.profiles.rules, errors)
}

#[test]
fn rules_keep_their_order_and_a_broken_one_is_reported() {
    let (rules, errors) = read(
        "[[profiles.rules]]\nprofile = \"danger\"\nwhen = 'user == \"root\"'\n\n\
             [[profiles.rules]]\nprofile = \"big\"\nwhen = \"dir ~\"\n",
    );
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0].profile, "danger");
    assert!(rules[0].expr.is_ok());
    assert!(rules[1].expr.is_err());
    assert_eq!(
        errors,
        [(Some(7), Some("profiles.rules[1].when".to_owned()))]
    );
}

#[test]
fn a_rule_needs_its_two_keys_as_strings() {
    let (rules, errors) = read("[[profiles.rules]]\nprofile = \"a\"\n");
    assert!(rules.is_empty());
    assert_eq!(errors, [(Some(1), Some("profiles.rules[0]".to_owned()))]);
    let (rules, errors) = read("[profiles]\nrules = 3\n");
    assert!(rules.is_empty());
    assert_eq!(errors, [(Some(2), Some("profiles.rules".to_owned()))]);
}
