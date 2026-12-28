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
fn a_snippet_without_parameter_is_inserted_as_written() {
    assert_eq!(
        snippet("ls -la\ndf").insertion().as_deref(),
        Some("ls -la\ndf")
    );
    assert_eq!(
        snippet("echo {{ }}").insertion().as_deref(),
        Some("echo {{ }}")
    );
}

#[test]
fn a_snippet_with_parameters_waits_for_the_form() {
    assert_eq!(snippet("git checkout {{branch}}").insertion(), None);
}
