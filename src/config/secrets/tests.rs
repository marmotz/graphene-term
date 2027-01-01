use super::*;
use crate::config::Config;

fn parse(text: &str) -> (Vec<SecretRule>, usize) {
    let (config, errors) = Config::parse(text, &Config::default(), std::path::Path::new("c.toml"));
    (config.secrets.rules, errors.len())
}

#[test]
fn every_built_in_rule_is_read_and_valid() {
    let rules = builtin_secret_rules();
    assert_eq!(
        rules.len(),
        DEFAULT_SECRETS.matches("\n[[secrets.rules]]").count()
    );
    assert_eq!(rules.len(), 18);
    for rule in rules {
        assert_eq!(check_secret_regex(&rule.regex), Ok(()), "{}", rule.name);
    }
}

#[test]
fn an_ignored_value_of_the_file_replaces_the_built_in_one() {
    let (rules, errors) = parse("[[secrets.rules]]\nname = \"assignment\"\nignore = \"\"\n");
    assert_eq!(errors, 0);
    let rule = rules.iter().find(|rule| rule.name == "assignment").unwrap();
    assert_eq!(rule.ignore, "");
    assert_ne!(builtin_secret_rule("assignment").unwrap().ignore, "");
    for rule in builtin_secret_rules() {
        assert!(check_secret_ignore(&rule.ignore), "{}", rule.name);
    }
}

#[test]
fn a_rule_of_the_file_changes_a_built_in_one_or_adds_one() {
    let (rules, errors) = parse(
        "[[secrets.rules]]\nname = \"jwt\"\nenabled = false\n\
         [[secrets.rules]]\nname = \"mine\"\nregex = \"MINE-[0-9]+\"\n",
    );
    assert_eq!(errors, 0);
    assert_eq!(rules.len(), builtin_secret_rules().len() + 1);
    let jwt = rules.iter().find(|rule| rule.name == "jwt").unwrap();
    assert!(!jwt.enabled);
    assert_eq!(jwt.regex, builtin_secret_rule("jwt").unwrap().regex);
    assert_eq!(rules.last().unwrap().name, "mine");
    let changed: Vec<&str> = secret_rule_changes(&rules)
        .iter()
        .map(|rule| rule.name.as_str())
        .collect();
    assert_eq!(changed, ["jwt", "mine"]);
}

#[test]
fn an_invalid_rule_is_reported_and_ignored() {
    for entry in [
        "regex = \"x\"",
        "name = \"mine\"",
        "name = \"mine\"\nregex = \"(\"",
        "name = \"mine\"\nregex = \"a*\"",
        "name = \"mine\"\nregex = \"x\"\nignore = \"(\"",
        "name = \"jwt\"\nenabled = \"no\"",
    ] {
        let (rules, errors) = parse(&format!("[[secrets.rules]]\n{entry}\n"));
        assert_eq!(errors, 1, "{entry}");
        assert_eq!(rules, builtin_secret_rules(), "{entry}");
    }
}
