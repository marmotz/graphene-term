//! A pane of a detached window, replayed without one: its journal parsed into a terminal
//! and its command blocks, as the window that takes it back would, then dropped once the
//! action is done.

use std::sync::{Arc, Mutex};

use alacritty_terminal::event::{VoidListener, WindowSize};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term};

use super::typing::key_presses;
use super::{Action, ControlError, Reply, text};
use crate::input::keyboard_protocol::ModifyOtherKeys;
use crate::mux::client::{PaneOutput, ReplayGate};
use crate::mux::journal::{JournalSlice, Segment};
use crate::mux::layout::PaneLayout;
use crate::mux::protocol::PtySize;
use crate::renderer::graphics::ImageStore;
use crate::terminal::pane::lock;
use crate::terminal::pty::OutputReader;
use crate::timeline::Timeline;

/// The size of a pane whose PTY does not tell its own.
const DEFAULT_SIZE: (u16, u16) = (80, 24);

/// What the server keeps of a pane, copied to be replayed.
#[derive(Debug, Clone)]
pub struct Recording {
    /// The ranges kept apart from the journal, oldest first.
    pub kept: Vec<Segment>,
    pub journal: JournalSlice,
    /// The size of the PTY, which the journal is replayed at: the sizes it had before are
    /// not recorded.
    pub size: PtySize,
    /// What the layout of the window keeps of the pane: the token of its block signals
    /// and its bookmarks, which hold on to their blocks.
    pub saved: PaneLayout,
}

/// What an action on a replayed pane comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The action is done.
    Answer(Reply),
    /// These bytes are to be written to the program of the pane.
    Type(Vec<u8>),
}

/// A pane as a window would show it.
struct Replayed {
    output: PaneOutput<VoidListener>,
    modify_other_keys: ModifyOtherKeys,
}

/// Replays `recording` in a terminal of `config`, then does `action` on it.
pub fn run(
    recording: &Recording,
    config: Config,
    action: &Action,
) -> Result<Outcome, ControlError> {
    let Replayed {
        output,
        modify_other_keys,
    } = replay(recording, config);
    // Lock order: the terminal, then the timeline.
    let term = output.term.lock();
    match action {
        Action::GetText { range, ansi } => {
            text::read(&lock(&output.timeline), &term, *range, *ansi).map(Outcome::Answer)
        }
        Action::SendKey { keys } => key_presses(keys, *term.mode(), modify_other_keys.level())
            .map(|presses| Outcome::Type(presses.concat())),
        _ => Err(ControlError::Unsupported),
    }
}

fn replay(recording: &Recording, config: Config) -> Replayed {
    let size = window_size(recording.size);
    let dims = TermSize::new(size.num_cols.into(), size.num_lines.into());
    let scrollback = config.scrolling_history;
    let images = Arc::new(Mutex::new(ImageStore::new()));
    let modify_other_keys = ModifyOtherKeys::default();
    let mut reader = OutputReader::new(&recording.saved.token, images, size)
        .with_modify_other_keys(modify_other_keys.clone());
    // The window that takes the pane back shows its images.
    reader.keep_image_sources();
    let mut output = PaneOutput {
        term: Arc::new(FairMutex::new(Term::new(config, &dims, VoidListener))),
        timeline: Arc::new(Mutex::new(Timeline::new(scrollback))),
        reader,
        listener: VoidListener,
        gate: ReplayGate::default(),
        size,
        recorded: None,
        folds: Vec::new(),
        bookmarks: recording.saved.bookmarks.clone(),
        tmux_control: recording.saved.tmux_control,
    };
    for segment in &recording.kept {
        output.replay_kept(segment.start, &segment.bytes);
    }
    let journal = &recording.journal;
    // What a window sends back to the server, about images and evicted blocks, is dropped:
    // the journal stays as it is.
    output.replay(journal.from_offset, journal.truncated, &journal.bytes);
    if output.reader.sync_deadline().is_some() {
        // A window shows what a synchronized update holds back once it times out.
        let mut term = output.term.lock();
        output
            .reader
            .stop_sync(&mut term, &mut lock(&output.timeline));
    }
    Replayed {
        output,
        modify_other_keys,
    }
}

/// The size of the grid of a PTY of `size`.
fn window_size(size: PtySize) -> WindowSize {
    let (num_cols, num_lines) = match (size.cols, size.rows) {
        (0, _) | (_, 0) => DEFAULT_SIZE,
        // The smallest grid of `alacritty_terminal`.
        (cols, rows) => (cols.max(2), rows),
    };
    WindowSize {
        num_lines,
        num_cols,
        cell_width: size.cell_width,
        cell_height: size.cell_height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mux::control::{BlockStatus, BlockText, TextRange};
    use crate::mux::journal::Journal;
    use crate::mux::layout::BookmarkLayout;
    use crate::timeline::testing::{Session, TOKEN, end, prompt, start};

    const SIZE: PtySize = PtySize {
        cols: 20,
        rows: 5,
        cell_width: 8,
        cell_height: 16,
    };

    fn recording(journal: &Journal) -> Recording {
        Recording {
            kept: journal.kept().cloned().collect(),
            journal: journal.replay(),
            size: SIZE,
            saved: PaneLayout {
                token: TOKEN.into(),
                ..PaneLayout::default()
            },
        }
    }

    fn journal(bytes: &str) -> Journal {
        let mut journal = Journal::new();
        journal.append(bytes.as_bytes());
        journal
    }

    fn config() -> Config {
        Config {
            scrolling_history: 100,
            kitty_keyboard: true,
            ..Config::default()
        }
    }

    fn get(recording: &Recording, range: TextRange, ansi: bool) -> Result<Reply, ControlError> {
        match run(recording, config(), &Action::GetText { range, ansi })? {
            Outcome::Answer(reply) => Ok(reply),
            other => panic!("expected an answer, got {other:?}"),
        }
    }

    fn text(recording: &Recording, range: TextRange) -> String {
        match get(recording, range, false) {
            Ok(Reply::Text { text }) => text,
            other => panic!("expected a text, got {other:?}"),
        }
    }

    fn press(bytes: &str, keys: &[&str]) -> Result<Outcome, ControlError> {
        let keys = keys.iter().map(|key| (*key).to_owned()).collect();
        run(
            &recording(&journal(bytes)),
            config(),
            &Action::SendKey { keys },
        )
    }

    /// A command and its output, as the shell integration marks them.
    fn command(name: &str, output: &str, status: i32) -> String {
        format!(
            "{}$ {name}\r\n{}{output}{}",
            prompt(),
            start(name),
            end(status)
        )
    }

    #[test]
    fn a_replayed_pane_reads_as_the_one_of_a_window() {
        let stream = [
            command(
                "ls",
                "\x1b[31mred\x1b[0m\r\na line longer than the grid\r\n",
                0,
            ),
            command("make", "failed\r\n", 2),
            format!("{}$ typ", prompt()),
        ]
        .concat();
        let mut shown = Session::sized(SIZE.cols.into(), SIZE.rows.into(), 100);
        shown.feed(&stream);
        let recording = recording(&journal(&stream));
        for range in [
            TextRange::Screen,
            TextRange::History,
            TextRange::Block { number: 1 },
            TextRange::Block { number: 2 },
            TextRange::Block { number: 3 },
        ] {
            for ansi in [false, true] {
                assert_eq!(
                    get(&recording, range, ansi),
                    text::read(&shown.timeline, &shown.term, range, ansi),
                    "{range:?} {ansi}"
                );
            }
        }
        assert_eq!(
            get(&recording, TextRange::Block { number: 1 }, false),
            Ok(Reply::Block(BlockText {
                command: Some("make".into()),
                output: "failed".into(),
                status: BlockStatus::Failure,
                exit_code: Some(2),
            }))
        );
    }

    #[test]
    fn a_pane_whose_token_is_lost_has_no_block() {
        let mut recording = recording(&journal(&command("ls", "file\r\n", 0)));
        recording.saved = PaneLayout::default();
        assert_eq!(
            get(&recording, TextRange::Block { number: 1 }, false),
            Err(ControlError::NoBlock { count: 0 })
        );
        assert!(text(&recording, TextRange::History).contains("file"));
    }

    #[test]
    fn a_journal_cut_at_its_start_is_read_from_there() {
        let mut journal = Journal::with_cap(64);
        for line in 0..30 {
            journal.append(format!("line {line}\r\n").as_bytes());
        }
        assert!(journal.is_truncated());
        let text = text(&recording(&journal), TextRange::History);
        assert!(!text.contains("line 1\n"), "{text}");
        assert!(text.starts_with("line 2"), "{text}");
        assert!(text.ends_with("line 28\nline 29"), "{text}");
    }

    #[test]
    fn a_bookmarked_block_kept_apart_is_read_before_the_journal() {
        let kept = command("first", "one\r\n", 0);
        let mut journal = journal(&kept);
        let cut = journal.end();
        journal.keep(vec![(0, cut)]);
        journal.append(command("lost", "two\r\n", 0).as_bytes());
        let end = journal.end();
        journal.append(command("last", "three\r\n", 0).as_bytes());
        journal.trim(end);
        let mut recording = recording(&journal);
        assert_eq!(recording.kept.len(), 1);
        recording.saved.bookmarks = vec![BookmarkLayout {
            opened: 0,
            name: None,
        }];
        let text = text(&recording, TextRange::History);
        assert!(text.contains("one") && text.contains("three"), "{text}");
        assert!(!text.contains("two"), "{text}");
        assert!(matches!(
            get(&recording, TextRange::Block { number: 2 }, false),
            Ok(Reply::Block(block)) if block.command.as_deref() == Some("first")
        ));
    }

    #[test]
    fn the_size_of_the_pane_is_the_one_of_its_screen() {
        let mut recording = recording(&journal("1\r\n2\r\n3\r\n4"));
        recording.size.rows = 2;
        assert_eq!(text(&recording, TextRange::Screen), "3\n4");
        // Unknown, or too small for a grid.
        recording.size = PtySize::default();
        assert_eq!(text(&recording, TextRange::Screen), "1\n2\n3\n4");
        recording.size = PtySize {
            cols: 1,
            rows: 1,
            ..PtySize::default()
        };
        assert_eq!(text(&recording, TextRange::Screen), "4");
    }

    #[test]
    fn what_a_synchronized_update_holds_back_is_read() {
        let recording = recording(&journal("before\r\n\x1b[?2026hheld"));
        assert_eq!(text(&recording, TextRange::Screen), "before\nheld");
    }

    #[test]
    fn keys_are_pressed_for_the_mode_the_program_left() {
        let typed = |bytes: &[u8]| Ok(Outcome::Type(bytes.to_vec()));
        assert_eq!(press("", &["up", "enter"]), typed(b"\x1b[A\r"));
        assert_eq!(press("\x1b[?1h", &["up"]), typed(b"\x1bOA"));
        assert_eq!(press("\x1b[>1u", &["ctrl+c"]), typed(b"\x1b[99;5u"));
        assert_eq!(press("\x1b[?1h\x1b[?1l", &["up"]), typed(b"\x1b[A"));
        assert_ne!(
            press("\x1b[>4;2m", &["ctrl+enter"]),
            press("", &["ctrl+enter"])
        );
        assert_eq!(
            press("", &["a", "copy"]),
            Err(ControlError::InvalidKey { key: "copy".into() })
        );
    }

    #[test]
    fn an_image_is_left_for_the_window() {
        let (path, name) = crate::renderer::graphics::testing::temp_image_file("headless", &[0; 4]);
        let stream = format!("a\x1b_Ga=T,f=32,s=1,v=1,t=t;{name}\x1b\\b");
        assert_eq!(text(&recording(&journal(&stream)), TextRange::Screen), "ab");
        assert!(path.exists());
        std::fs::remove_file(&path).unwrap();
    }
}
