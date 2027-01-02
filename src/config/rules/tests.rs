use super::*;

fn context() -> RuleContext {
    RuleContext {
        user: Some("me".into()),
        host: None,
        host_alias: None,
        dir: Some("/home/me/slides/2026/intro".into()),
        home: Some("/home/me".into()),
        command: Some("vim".into()),
    }
}

fn holds(when: &str) -> bool {
    Expr::parse(when).unwrap().evaluate(&context())
}

fn error(when: &str) -> (usize, RuleError) {
    let error = Expr::parse(when).unwrap_err();
    (error.column, error.reason)
}

#[test]
fn equality_is_exact() {
    assert!(holds(r#"user == "me""#));
    assert!(!holds(r#"user == "m""#));
    assert!(!holds(r#"user == "m*""#));
    assert!(holds(r#"user != "root""#));
}

#[test]
fn and_binds_tighter_than_or_and_not_than_and() {
    assert!(holds(r#"user == "me" || user == "x" && command == "x""#));
    assert!(!holds(r#"(user == "me" || user == "x") && command == "x""#));
    assert!(holds(r#"!(user == "x") && command == "vim""#));
    assert!(!holds(r#"!(user == "me" && command == "vim")"#));
    assert!(holds(r#"!!user=="me""#));
}

#[test]
fn globs_match_the_whole_value() {
    assert!(holds(r#"command ~ "v*""#));
    assert!(holds(r#"command ~ "v?m""#));
    assert!(!holds(r#"command ~ "v?""#));
    assert!(holds(r#"command !~ "em*""#));
}

#[test]
fn a_star_stays_in_one_directory_and_two_do_not() {
    assert!(!holds(r#"dir ~ "~/slides/*""#));
    assert!(holds(r#"dir ~ "~/slides/*/*""#));
    assert!(holds(r#"dir ~ "~/slides/**""#));
    assert!(holds(r#"dir ~ "~/slides/2026/intro/**""#));
    assert!(holds(r#"dir ~ "/home/**/intro""#));
    assert!(holds(r#"dir ~ "~/**/slides/2026/intro""#));
    assert!(holds(r#"dir ~ "**""#));
    assert!(!holds(r#"dir ~ "~/slide/**""#));
}

#[test]
fn the_tilde_is_the_home_of_the_context() {
    assert!(holds(r#"dir == "~/slides/2026/intro""#));
    let mut other = context();
    other.home = None;
    assert!(!Expr::parse(r#"dir ~ "~/**""#).unwrap().evaluate(&other));
}

#[test]
fn a_missing_value_matches_nothing() {
    assert!(!holds(r#"host == "prod""#));
    assert!(!holds(r#"host != "prod""#));
    assert!(!holds(r#"host ~ "*""#));
    assert!(holds(r#"!(host == "prod")"#));
}

#[test]
fn strings_keep_escaped_quotes_and_backslashes() {
    let mut context = context();
    context.command = Some(r#"a"b\c\d"#.into());
    let expr = Expr::parse(r#"command == "a\"b\\c\d""#).unwrap();
    assert!(expr.evaluate(&context));
}

#[test]
fn errors_tell_their_column() {
    assert_eq!(error(""), (1, RuleError::ExpectedCondition));
    assert_eq!(
        error(r#"uid == "0""#),
        (1, RuleError::UnknownField("uid".into()))
    );
    assert_eq!(error("user = \"a\""), (6, RuleError::ExpectedOperator));
    assert_eq!(error("user == a"), (9, RuleError::ExpectedString));
    assert_eq!(error("user == \"a"), (9, RuleError::UnterminatedString));
    assert_eq!(
        error("(user == \"a\""),
        (13, RuleError::ExpectedParenthesis)
    );
    assert_eq!(error("user == \"a\" x"), (13, RuleError::Unexpected('x')));
    assert_eq!(
        error("user == \"a\" &&"),
        (15, RuleError::ExpectedCondition)
    );
    let deep = "!".repeat(MAX_DEPTH + 1);
    assert_eq!(error(&deep).1, RuleError::TooDeep);
}

#[test]
fn matching_rules_keep_the_order_of_the_file() {
    let rules = [
        Rule::new("a".into(), r#"command == "vim""#.into()),
        Rule::new("b".into(), r#"command == "x""#.into()),
        Rule::new("broken".into(), "command ==".into()),
        Rule::new(String::new(), r#"command == "vim""#.into()),
        Rule::new("c".into(), r#"user == "me""#.into()),
    ];
    assert_eq!(matching_profiles(&rules, &context()), ["a", "c"]);
}

#[test]
fn a_host_test_holds_for_the_alias_or_the_host_name() {
    let mut context = context();
    context.host = Some("web-1.example.com".into());
    context.host_alias = Some("prod".into());
    let holds = |when: &str| Expr::parse(when).unwrap().evaluate(&context);
    assert!(holds(r#"host == "prod""#));
    assert!(holds(r#"host == "web-1.example.com""#));
    assert!(holds(r#"host ~ "pr*""#));
    assert!(holds(r#"host ~ "*.example.com""#));
    assert!(!holds(r#"host == "db""#));
    assert!(!holds(r#"host ~ "db*""#));
    // The negations hold only when neither matches.
    assert!(!holds(r#"host != "prod""#));
    assert!(!holds(r#"host != "web-1.example.com""#));
    assert!(!holds(r#"host !~ "pr*""#));
    assert!(!holds(r#"host !~ "web*""#));
    assert!(holds(r#"host != "db""#));
    assert!(holds(r#"host !~ "db*""#));
}
