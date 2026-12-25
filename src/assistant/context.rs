//! What a request sends about the terminal: one block, a selection, or only where a
//! command is wanted. Every field is masked, then long outputs and selections are cut.
//! Pure.

use std::collections::BTreeSet;

use crate::assistant::Action;
use crate::assistant::secrets::Masker;
use crate::timeline::block_actions::{self, Part};
use crate::timeline::block_selection::BlockSelection;
use crate::timeline::{BlockId, Status, Timeline};

/// Length above which an output or a selection is cut.
const LIMIT: usize = 24 * 1024;
const HEAD: usize = 8 * 1024;
const TAIL: usize = 16 * 1024;

/// What the context is about.
#[derive(Clone, PartialEq, Eq)]
pub enum Source {
    Block {
        command: String,
        output: String,
        status: Status,
    },
    Selection(String),
    /// A command to propose from a description: nothing of the terminal's content.
    Description,
}

/// What an action asked about the terminal is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Block(BlockId),
    /// The text selection, or the selected blocks.
    Selection,
}

/// What `action` is about, when asked on the `clicked` block or, without one, from the
/// palette or a shortcut: the selection first, else the last finished block. A fix only
/// takes one failed command. `None` when there is nothing to ask about.
pub fn target(
    timeline: &Timeline,
    selection: &BlockSelection,
    has_text_selection: bool,
    action: Action,
    clicked: Option<BlockId>,
) -> Option<Target> {
    let selected = selection.present(timeline);
    let text = |id, part| block_actions::text(timeline, id, part);
    let filled = |id| text(id, Part::Command).is_some() || text(id, Part::Output).is_some();
    let last = || {
        let mut blocks = timeline.blocks().iter().rev();
        blocks.find(|block| filled(block.id)).map(|block| block.id)
    };
    if action == Action::Fix {
        let id = match (clicked, selected.as_slice()) {
            (Some(id), _) | (None, &[id]) => Some(id),
            (None, []) if !has_text_selection => last(),
            (None, _) => None,
        }?;
        let failed = timeline
            .block(id)
            .is_some_and(|block| matches!(block.status, Status::Failure(_)));
        return (failed && text(id, Part::Command).is_some()).then_some(Target::Block(id));
    }
    match clicked {
        Some(id) if selected.len() > 1 && selection.contains(id) => Some(Target::Selection),
        Some(_) if has_text_selection => Some(Target::Selection),
        Some(id) => filled(id).then_some(Target::Block(id)),
        None if has_text_selection || selected.len() > 1 => Some(Target::Selection),
        None => selected.first().copied().or_else(last).map(Target::Block),
    }
}

/// Not `Debug`: what it holds must not reach the logs.
#[derive(Clone, PartialEq, Eq)]
pub struct Context {
    pub source: Source,
    pub directory: Option<String>,
    pub shell: Option<String>,
    pub system: &'static str,
}

impl Context {
    /// The block `id`, `None` when it has neither command nor output.
    pub fn block(timeline: &Timeline, id: BlockId, shell: Option<String>) -> Option<Context> {
        let command = block_actions::text(timeline, id, Part::Command);
        let output = block_actions::text(timeline, id, Part::Output);
        if command.is_none() && output.is_none() {
            return None;
        }
        let (status, directory) = match timeline.block(id) {
            Some(block) => (block.status, block.directory.as_deref()),
            None => (Status::Running, timeline.current().directory.as_deref()),
        };
        Some(Self::new(
            Source::Block {
                command: command.unwrap_or_default(),
                output: output.unwrap_or_default(),
                status,
            },
            directory.map(|directory| directory.to_string_lossy().into_owned()),
            shell,
        ))
    }

    pub fn selection(text: String, directory: Option<String>, shell: Option<String>) -> Context {
        Self::new(Source::Selection(text), directory, shell)
    }

    pub fn description(directory: Option<String>, shell: Option<String>) -> Context {
        Self::new(Source::Description, directory, shell)
    }

    fn new(source: Source, directory: Option<String>, shell: Option<String>) -> Context {
        Context {
            source,
            directory,
            shell,
            system: std::env::consts::OS,
        }
    }

    /// The context as sent. The numbers of the secrets it holds are added to `found`,
    /// those in `restored` stay in clear.
    pub fn render(
        &self,
        masker: &mut Masker,
        restored: &BTreeSet<usize>,
        found: &mut BTreeSet<usize>,
    ) -> String {
        let mut mask = |text: &str| {
            let masked = masker.mask(text, restored);
            found.extend(masked.found);
            masked.text
        };
        let mut text = String::new();
        if let Some(shell) = &self.shell {
            text.push_str(&format!("Shell: {shell}\n"));
        }
        text.push_str(&format!("System: {}\n", self.system));
        if let Some(directory) = &self.directory {
            text.push_str(&format!("Directory: {}\n", mask(directory)));
        }
        match &self.source {
            Source::Block {
                command,
                output,
                status,
            } => {
                if let Some(status) = describe(*status) {
                    text.push_str(&format!("Exit status: {status}\n"));
                }
                if !command.is_empty() {
                    text.push_str(&fenced("Command", &mask(command)));
                }
                if !output.is_empty() {
                    text.push_str(&fenced("Output", &cut(&mask(output))));
                }
            }
            Source::Selection(selection) => {
                text.push_str(&fenced("Selected text", &cut(&mask(selection))));
            }
            Source::Description => {}
        }
        text
    }
}

fn describe(status: Status) -> Option<String> {
    match status {
        Status::Success => Some("0".to_owned()),
        Status::Failure(code) => Some(code.to_string()),
        Status::Running => Some("still running".to_owned()),
        Status::Cancelled => Some("cancelled before running".to_owned()),
        Status::Unknown | Status::Empty => None,
    }
}

/// `text` in a code fence longer than any run of backticks it holds.
fn fenced(title: &str, text: &str) -> String {
    let longest = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat((longest + 1).max(3));
    format!("\n{title}:\n{fence}\n{text}\n{fence}\n")
}

/// The first and last parts of a long `text`, cut at line ends when it has some.
fn cut(text: &str) -> String {
    if text.len() <= LIMIT {
        return text.to_owned();
    }
    let mut head = HEAD;
    while !text.is_char_boundary(head) {
        head -= 1;
    }
    if let Some(end) = text[..head].rfind('\n').filter(|end| *end > 0) {
        head = end;
    }
    let mut tail = text.len() - TAIL;
    while !text.is_char_boundary(tail) {
        tail += 1;
    }
    if !text[..tail].ends_with('\n')
        && let Some(end) = text[tail..].find('\n')
        && tail + end + 1 < text.len()
    {
        tail += end + 1;
    }
    let omitted = text[head..tail].trim_matches('\n').lines().count().max(1);
    let lines = if omitted == 1 { "line" } else { "lines" };
    format!(
        "{}\n[... {omitted} {lines} omitted ...]\n{}",
        &text[..head],
        &text[tail..]
    )
}

#[cfg(test)]
mod tests {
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
}
