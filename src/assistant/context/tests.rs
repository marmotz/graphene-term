use super::*;
use crate::timeline::testing::Session;

fn render(context: &Context) -> String {
    context.render(
        &mut Masker::default(),
        &BTreeSet::new(),
        &mut BTreeSet::new(),
    )
}

fn numbered(lines: usize) -> String {
    (0..lines)
        .map(|line| format!("line {line:05}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_block_gives_its_command_output_and_status() {
    let mut session = Session::sized(20, 10, 100);
    session.command("make", &["boom"], 2);
    session.feed("$ ");
    let context = Context::block(&session.timeline, BlockId(0), Some("zsh".into()))
        .expect("the block has a command");
    let text = render(&context);
    assert!(text.starts_with("Shell: zsh\nSystem: "), "{text}");
    assert!(text.contains("Exit status: 2\n"), "{text}");
    assert!(text.contains("\nCommand:\n```\nmake\n```\n"), "{text}");
    assert!(text.contains("\nOutput:\n```\nboom\n```\n"), "{text}");
}

#[test]
fn a_block_without_text_gives_nothing() {
    let session = Session::sized(20, 10, 100);
    let current = session.timeline.current().id;
    assert!(Context::block(&session.timeline, current, None).is_none());
}

#[test]
fn a_selection_replaces_the_command_and_status() {
    let context = Context::selection("a ``` b".into(), Some("/tmp".into()), None);
    let text = render(&context);
    assert!(text.contains("Directory: /tmp\n"), "{text}");
    assert!(
        text.contains("Selected text:\n````\na ``` b\n````\n"),
        "{text}"
    );
    assert!(!text.contains("Exit status") && !text.contains("Shell:"));
}

#[test]
fn a_description_sends_only_the_place() {
    let context = Context::description(Some("/tmp".into()), Some("fish".into()));
    assert_eq!(
        render(&context),
        format!(
            "Shell: fish\nSystem: {}\nDirectory: /tmp\n",
            std::env::consts::OS
        )
    );
}

#[test]
fn the_directory_is_masked() {
    let context = Context::description(Some("/tmp/token=abcdef".into()), None);
    assert!(render(&context).contains("/tmp/token=[secret 1]"));
}

#[test]
fn a_short_text_is_not_cut() {
    let text = "a".repeat(LIMIT);
    assert_eq!(cut(&text), text);
}

#[test]
fn a_long_text_keeps_both_ends_at_line_ends() {
    // 11 bytes a line.
    let text = numbered(4000);
    let cut = cut(&text);
    let (head, rest) = cut.split_once("\n[... ").expect("cut");
    let (omitted, tail) = rest.split_once(" lines omitted ...]\n").expect("cut");
    assert!(head.len() <= HEAD && head.ends_with("line 00743"));
    assert!(tail.len() <= TAIL && tail.starts_with("line "));
    assert!(tail.ends_with("line 03999"));
    let kept = head.lines().count() + tail.lines().count();
    assert_eq!(omitted.parse::<usize>().ok(), Some(4000 - kept));
}

#[test]
fn a_single_long_line_is_cut_between_characters() {
    let cut = cut(&"é€".repeat(LIMIT));
    assert!(cut.contains("\n[... 1 line omitted ...]\n"));
    assert!(cut.len() <= LIMIT + 40);
}

#[test]
fn a_secret_across_the_cut_is_masked_first() {
    // The token starts before the end of the head and ends after it.
    let token = format!("ghp_{}", "a1B2".repeat(9));
    let text = format!(
        "{}{token} {}",
        "x ".repeat((HEAD - 10) / 2),
        "y ".repeat(LIMIT)
    );
    let context = Context::selection(text, None, None);
    let sent = render(&context);
    assert!(!sent.contains("ghp_"), "{sent}");
    assert!(sent.contains("[secret"), "{sent}");
}

fn ran(commands: &[(&str, &[&str], i32)]) -> Session {
    let mut session = Session::sized(20, 20, 100);
    for (command, output, status) in commands {
        session.command(command, output, *status);
    }
    session.feed("$ ");
    session
}

#[test]
fn without_a_selection_the_last_block_is_the_target() {
    let session = ran(&[("make", &["boom"], 2), ("ls", &["a"], 0)]);
    let none = BlockSelection::default();
    let ask = |action, clicked| target(&session.timeline, &none, false, action, clicked);
    assert_eq!(ask(Action::Explain, None), Some(Target::Block(BlockId(1))));
    // The last command succeeded: nothing to fix, unless the failed one is clicked.
    assert_eq!(ask(Action::Fix, None), None);
    assert_eq!(
        ask(Action::Fix, Some(BlockId(0))),
        Some(Target::Block(BlockId(0)))
    );
    assert_eq!(ask(Action::Fix, Some(BlockId(1))), None);
    assert_eq!(
        ask(Action::Ask, Some(BlockId(0))),
        Some(Target::Block(BlockId(0)))
    );
}

#[test]
fn a_selection_comes_before_the_last_block() {
    let session = ran(&[("make", &["boom"], 2), ("ls", &["a"], 0)]);
    let mut blocks = BlockSelection::default();
    let ask = |blocks: &BlockSelection, text, action, clicked| {
        target(&session.timeline, blocks, text, action, clicked)
    };
    assert_eq!(
        ask(&blocks, true, Action::Explain, Some(BlockId(0))),
        Some(Target::Selection)
    );
    // A fix takes the failed command, not the selected text.
    assert_eq!(
        ask(&blocks, true, Action::Fix, Some(BlockId(0))),
        Some(Target::Block(BlockId(0)))
    );
    assert_eq!(ask(&blocks, true, Action::Fix, None), None);
    blocks.press(&session.timeline, BlockId(0), false, false);
    assert_eq!(
        ask(&blocks, false, Action::Explain, None),
        Some(Target::Block(BlockId(0)))
    );
    assert_eq!(
        ask(&blocks, false, Action::Fix, None),
        Some(Target::Block(BlockId(0)))
    );
}

#[test]
fn nothing_ran_gives_nothing_to_ask_about() {
    let session = ran(&[]);
    let none = BlockSelection::default();
    for action in [Action::Explain, Action::Fix] {
        assert_eq!(target(&session.timeline, &none, false, action, None), None);
    }
}
