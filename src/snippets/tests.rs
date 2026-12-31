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

#[test]
fn names_are_ordered_by_name_and_number() {
    let mut names = ["b", "Step 10", "A", "step 2", "Step 1", "a"];
    names.sort_by(|a, b| compare_names(a, b));
    assert_eq!(names, ["A", "a", "b", "Step 1", "step 2", "Step 10"]);
}
