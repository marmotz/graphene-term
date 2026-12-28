use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::{Config, TermMode};
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use super::*;

/// Counts the redraws asked for.
#[derive(Clone, Default)]
struct Redraws(Arc<AtomicUsize>);

impl EventListener for Redraws {
    fn send_event(&self, event: Event) {
        if matches!(event, Event::Wakeup) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
}

struct Fixture {
    pane: PaneOutput<Redraws>,
    term: Arc<FairMutex<Term<Redraws>>>,
    redraws: Redraws,
    nested: Arc<AtomicUsize>,
}

fn size(columns: u16, lines: u16) -> WindowSize {
    WindowSize {
        num_cols: columns,
        num_lines: lines,
        cell_width: 8,
        cell_height: 16,
    }
}

impl Fixture {
    fn new(columns: u16, lines: u16) -> Self {
        let redraws = Redraws::default();
        let size = size(columns, lines);
        let term = Arc::new(FairMutex::new(Term::new(
            Config::default(),
            &dimensions(size),
            redraws.clone(),
        )));
        let nested = Arc::new(AtomicUsize::new(0));
        let count = nested.clone();
        let pane = PaneOutput::new(
            term.clone(),
            Arc::new(Mutex::new(Timeline::new(100))),
            Arc::default(),
            "token".into(),
            size,
            redraws.clone(),
            move || {
                count.fetch_add(1, Ordering::Relaxed);
            },
        );
        Self {
            pane,
            term,
            redraws,
            nested,
        }
    }

    /// A pane past its first capture, empty.
    fn live(columns: u16, lines: u16) -> Self {
        let mut f = Self::new(columns, lines);
        f.capture(&format!("{columns} {lines} 0 0 0"), &[], &[], &[""]);
        f
    }

    fn capture(&mut self, state: &str, history: &[&str], saved: &[&str], screen: &[&str]) {
        let lines = |lines: &[&str]| Some(lines.iter().map(|l| l.as_bytes().to_vec()).collect());
        // The fields left out are those of a pane at rest.
        let rest = "0 0 0 0 0 0 1 0 0 0 0 1 0 0 0 0 0 0";
        let missing = 22 - state.split(' ').count();
        let rest: Vec<_> = rest
            .split(' ')
            .skip(18usize.saturating_sub(missing))
            .collect();
        let state = format!("{state} {}", rest.join(" "));
        assert!(PaneState::parse(&state).is_some(), "{state}");
        self.pane.captured(CapturePart::State, lines(&[&state]));
        self.pane.captured(CapturePart::History, lines(history));
        self.pane.captured(CapturePart::Saved, lines(saved));
        self.pane.captured(CapturePart::Screen, lines(screen));
    }

    /// The history then the screen, without the trailing spaces.
    fn text(&self) -> Vec<String> {
        let term = self.term.lock();
        let grid = term.grid();
        (-(grid.history_size() as i32)..grid.screen_lines() as i32)
            .map(|line| {
                let row = &grid[Line(line)];
                let text: String = (0..grid.columns()).map(|c| row[Column(c)].c).collect();
                text.trim_end().to_owned()
            })
            .collect()
    }

    fn cursor(&self) -> (usize, i32) {
        let point = self.term.lock().grid().cursor.point;
        (point.column.0, point.line.0)
    }
}

#[test]
fn a_capture_gives_the_history_the_screen_and_the_cursor() {
    let mut f = Fixture::new(10, 3);
    f.pane.output(b"dropped");
    f.capture("10 3 2 2 1", &["one", "two"], &[""], &["three", "$ ", ""]);
    assert_eq!(f.text(), ["one", "two", "three", "$", ""]);
    assert_eq!(f.cursor(), (2, 1));
    assert!(f.redraws.0.load(Ordering::Relaxed) > 0);
    f.pane.output(b"ls");
    assert_eq!(f.text(), ["one", "two", "three", "$ ls", ""]);
}

#[test]
fn the_output_during_a_capture_is_dropped() {
    let mut f = Fixture::live(10, 2);
    f.pane.output(b"old");
    f.pane
        .captured(CapturePart::State, Some(vec![b"10 2 0 1 0".to_vec()]));
    f.pane.output(b"twice");
    assert_eq!(f.text(), ["old", ""]);
    f.capture("10 2 0 1 0", &[], &[], &["a", ""]);
    f.pane.output(b"b");
    assert_eq!(f.text(), ["ab", ""]);
}

#[test]
fn a_capture_replaces_everything_and_can_come_again() {
    let mut f = Fixture::live(10, 2);
    f.pane.output(b"\x1b[31mred\x1b[?25l\r\n\r\n\r\n\x1b]0;");
    for _ in 0..2 {
        f.capture("10 2 1 0 1", &["h"], &[], &["a", "b"]);
        assert_eq!(f.text(), ["h", "a", "b"]);
    }
    f.pane.output(b"x");
    let term = f.term.lock();
    assert!(term.mode().contains(TermMode::SHOW_CURSOR));
    let cell = &term.grid()[Point::new(Line(1), Column(0))];
    assert_eq!(
        (cell.c, cell.fg),
        ('x', Color::Named(NamedColor::Foreground))
    );
}

#[test]
fn an_alternate_screen_keeps_the_normal_one_below() {
    let mut f = Fixture::new(10, 2);
    f.capture("10 2 1 3 1 1 2 0", &["h"], &["$ vi", ""], &["file", "~"]);
    assert!(f.term.lock().mode().contains(TermMode::ALT_SCREEN));
    assert_eq!(f.text(), ["file", "~"]);
    assert_eq!(f.cursor(), (3, 1));
    f.pane.output(b"\x1b[?1049l");
    assert_eq!(f.text(), ["h", "$ vi", ""]);
    assert_eq!(f.cursor(), (2, 0));
}

#[test]
fn a_capture_sets_the_modes_of_the_program() {
    let mut f = Fixture::new(10, 5);
    // Region from the second to the fourth line, hidden cursor, application keys, no
    // wrap, all the motions with SGR reports.
    f.capture(
        "10 5 0 0 3 0 0 0 1 3 0 0 1 1 0 0 0 0 1 1 0 1",
        &[],
        &[],
        &["a", "b", "c", "d", "e"],
    );
    let mode = *f.term.lock().mode();
    assert!(mode.contains(
        TermMode::APP_CURSOR
            | TermMode::APP_KEYPAD
            | TermMode::MOUSE_MOTION
            | TermMode::SGR_MOUSE
            | TermMode::BRACKETED_PASTE
    ));
    assert!(!mode.intersects(TermMode::SHOW_CURSOR | TermMode::LINE_WRAP));
    // Only the region scrolls.
    f.pane.output(b"\r\n");
    assert_eq!(f.text(), ["a", "c", "d", "", "e"]);
}

#[test]
fn a_cursor_past_the_last_column_wraps() {
    let mut f = Fixture::new(5, 2);
    f.capture("5 2 0 5 0", &[], &[], &["abcde", ""]);
    f.pane.output(b"f");
    assert_eq!(f.text(), ["abcde", "f"]);
}

#[test]
fn a_capture_draws_lines_and_does_not_spread_its_colors() {
    let mut f = Fixture::new(4, 2);
    // tmux carries the background over to the next line, and draws after a shift out.
    f.capture(
        "4 2 1 0 1",
        &["\x1b[41mab"],
        &[],
        &["cd\x1b[0m", "\x0eqx\x0f"],
    );
    assert_eq!(f.text(), ["ab", "cd", "─│"]);
    let term = f.term.lock();
    let bg = |line, column| term.grid()[Point::new(Line(line), Column(column))].bg;
    assert_eq!(bg(-1, 0), Color::Named(NamedColor::Red));
    assert_eq!(bg(-1, 3), Color::Named(NamedColor::Background));
    assert_eq!(bg(0, 3), Color::Named(NamedColor::Background));
}

#[test]
fn a_capture_of_another_size_ends_at_the_one_of_the_terminal() {
    let mut f = Fixture::new(10, 2);
    f.capture("4 2 0 0 1", &[], &[], &["abcdef"]);
    assert_eq!(f.term.lock().columns(), 10);
    assert_eq!(f.text(), ["abcdef", ""]);
}

#[test]
fn a_refused_capture_leaves_the_pane_live() {
    let mut f = Fixture::new(10, 1);
    f.pane.captured(CapturePart::State, None);
    f.pane.captured(CapturePart::Screen, None);
    f.pane.output(b"a");
    assert_eq!(f.text(), ["a"]);
}

#[test]
fn the_output_written_for_a_new_size_waits_for_it() {
    let mut f = Fixture::live(10, 2);
    f.pane.resized(20, 2);
    f.pane.output(b"0123456789abc");
    assert_eq!(f.text(), ["", ""]);
    f.pane.resize(size(20, 2));
    assert_eq!(f.text(), ["0123456789abc", ""]);
    // The size it already has: nothing to wait for.
    f.pane.resized(20, 2);
    f.pane.output(b"d");
    assert_eq!(f.text(), ["0123456789abcd", ""]);
}

#[test]
fn the_output_held_back_is_bounded() {
    let mut f = Fixture::live(10, 2);
    f.pane.resized(20, 2);
    f.pane.output(&vec![b'.'; MAX_HELD]);
    assert_eq!(f.text(), ["", ""]);
    f.pane.output(b"\r\nend");
    assert_eq!(f.text().last().unwrap(), "end");
}

#[test]
fn a_synchronized_update_ends_on_its_timeout() {
    let mut f = Fixture::live(10, 1);
    assert_eq!(f.pane.sync_deadline(), None);
    f.pane.output(b"\x1b[?2026ha");
    let deadline = f.pane.sync_deadline().unwrap();
    f.pane.end_sync(deadline - Duration::from_millis(1));
    assert_eq!(f.text(), [""]);
    f.pane.end_sync(deadline);
    assert_eq!(f.text(), ["a"]);
    assert_eq!(f.pane.sync_deadline(), None);
}

#[test]
fn a_nested_control_mode_is_told_once_and_never_shown() {
    let mut f = Fixture::live(20, 1);
    f.pane.output(b"$ \x1bP1000p%window-add @1\r\n");
    f.pane.output(b"%window-add @2\r\n");
    assert_eq!(f.nested.load(Ordering::Relaxed), 1);
    f.pane.output(b"%exit\r\n\x1b\\back");
    assert_eq!(f.text(), ["$ back"]);
    f.pane.output(b"\x1bP1000p");
    assert_eq!(f.nested.load(Ordering::Relaxed), 2);
}

#[test]
fn a_shell_is_not_a_running_program() {
    for shell in ["zsh", "-bash", "fish"] {
        assert!(is_shell(shell));
    }
    assert!(!is_shell("vim"));
}
