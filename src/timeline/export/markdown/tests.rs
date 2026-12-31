use super::*;
use crate::timeline::export::testing::document;
use crate::timeline::testing::Session;

#[test]
fn each_command_has_its_code_block_alone() {
    let mut session = Session::new(1000);
    session.command("one", &["1"], 0);
    session.command("two", &[], 1);
    let document = document(&session);
    assert_eq!(
        render(&document),
        "```console\n$ one\n1\n```\n\n```console\n$ two\n```\n"
    );
}

#[test]
fn the_fence_is_longer_than_the_backticks_of_the_content() {
    let mut session = Session::new(1000);
    session.command("cat a", &["````", "`x`"], 0);
    let markdown = render(&document(&session));
    assert!(markdown.starts_with("`````console\n$ cat a\n````\n`x`\n`````\n"));
}
