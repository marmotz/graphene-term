use super::*;

fn snippet(command: &str) -> Snippet {
    Snippet {
        name: "s".into(),
        command: command.into(),
        description: String::new(),
        tags: Vec::new(),
        author: None,
        url: None,
        mail: None,
        updated: None,
        params: Vec::new(),
        origin: Origin::Global,
    }
}

#[test]
fn only_a_snippet_without_parameter_is_inserted_without_the_form() {
    assert_eq!(
        snippet("ls -la\ndf").insertion().as_deref(),
        Some("ls -la\ndf")
    );
    assert_eq!(
        snippet("echo {{ }}").insertion().as_deref(),
        Some("echo {{ }}")
    );
    assert_eq!(snippet("git checkout {{branch}}").insertion(), None);
}
