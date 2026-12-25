//! A tmux pane shown in a pane of Graphene: its output and its captures, parsed into its
//! own terminal.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{MIN_COLUMNS, MIN_SCREEN_LINES, Term};

use super::command::{CapturePart, PaneState};
use super::{PaneSink, lock};
use crate::input::keyboard_protocol::ModifyOtherKeys;
use crate::renderer::graphics::ImageStore;
use crate::terminal::pty::{MAX_LOCKED_READ, OutputReader};
use crate::timeline::Timeline;

/// Most output kept until the UI thread resizes the terminal.
const MAX_HELD: usize = 0x10_0000;

/// The grid of a tmux pane of `columns` x `lines`: that of a terminal has a minimum size.
pub fn grid_size(columns: usize, lines: usize) -> (usize, usize) {
    (columns.max(MIN_COLUMNS), lines.max(MIN_SCREEN_LINES))
}

/// The programs tmux names for a pane at its prompt.
const SHELLS: [&str; 13] = [
    "ash", "bash", "csh", "dash", "elvish", "fish", "ksh", "mksh", "nu", "pwsh", "sh", "tcsh",
    "zsh",
];

/// Whether `command`, the current one of a pane, is a shell rather than a program it runs.
pub fn is_shell(command: &str) -> bool {
    // A login shell may be named `-zsh`.
    SHELLS.contains(&command.trim_start_matches('-'))
}

/// The parts of a capture received so far.
#[derive(Default)]
struct Capture {
    state: Option<PaneState>,
    history: Vec<Vec<u8>>,
    saved: Vec<Vec<u8>>,
}

/// What a tmux pane is parsed into. The replies its programs ask for are dropped: tmux
/// already answered them.
pub struct PaneOutput<L: EventListener> {
    term: Arc<FairMutex<Term<L>>>,
    timeline: Arc<Mutex<Timeline>>,
    images: Arc<Mutex<ImageStore>>,
    /// The modifyOtherKeys level set by the program.
    level: ModifyOtherKeys,
    /// Token no program knows: the shells of tmux have no command blocks.
    token: String,
    reader: OutputReader,
    /// Gets the `Wakeup` events.
    listener: L,
    /// Called when `tmux -CC` starts in the pane.
    nested: Box<dyn Fn() + Send>,
    /// The nested session was told and did not end yet.
    in_nested: bool,
    /// Size of the terminal.
    size: WindowSize,
    /// The size tmux gave the pane, until the UI thread gives it to the terminal.
    awaited: Option<(usize, usize)>,
    /// The output written for it.
    held: Vec<u8>,
    /// `None` once the pane shows its content: until then its output is dropped, which the
    /// capture holds.
    capture: Option<Capture>,
}

impl<L: EventListener> PaneOutput<L> {
    /// The pane waits for its first capture.
    pub fn new(
        term: Arc<FairMutex<Term<L>>>,
        timeline: Arc<Mutex<Timeline>>,
        images: Arc<Mutex<ImageStore>>,
        token: String,
        size: WindowSize,
        listener: L,
        nested: impl Fn() + Send + 'static,
    ) -> Self {
        let level = ModifyOtherKeys::default();
        Self {
            reader: OutputReader::new(&token, images.clone(), size)
                .with_modify_other_keys(level.clone()),
            term,
            timeline,
            images,
            level,
            token,
            listener,
            nested: Box::new(nested),
            in_nested: false,
            size,
            awaited: None,
            held: Vec::new(),
            capture: Some(Capture::default()),
        }
    }

    pub fn modify_other_keys(&self) -> ModifyOtherKeys {
        self.level.clone()
    }

    /// Resizes the terminal, on the UI thread, then shows the output that waited for it.
    pub fn resize(&mut self, size: WindowSize) {
        self.size = size;
        self.term.lock().resize(dimensions(size));
        self.reader.set_cell_size(size.cell_width, size.cell_height);
        self.release_held();
    }

    /// Shows the output held back, once the terminal has the size it was written for.
    fn release_held(&mut self) {
        let current = (self.size.num_cols as usize, self.size.num_lines as usize);
        if self.awaited.is_none_or(|awaited| awaited == current) {
            self.awaited = None;
            let held = std::mem::take(&mut self.held);
            self.parse(&held);
        }
    }

    fn parse(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(MAX_LOCKED_READ) {
            let mut term = self.term.lock();
            // Lock order: `Term`, then `Timeline`.
            let mut timeline = lock(&self.timeline);
            // The replies are dropped with what it returns.
            let _replies = self
                .reader
                .parse(&mut term, &mut timeline, chunk, Instant::now());
            drop(timeline);
            drop(term);
            self.reader.dispatch_tmux();
        }
        // The protocol of a nested session never shows, and what is typed would be its
        // commands: the UI thread leaves it.
        let in_nested = self.reader.in_tmux();
        if in_nested && !self.in_nested {
            (self.nested)();
        }
        self.in_nested = in_nested;
        if self.reader.shows(bytes.len()) {
            self.listener.send_event(Event::Wakeup);
        }
    }

    /// Replaces the content of the terminal with `capture`, whose screen is `screen`.
    fn show(&mut self, capture: &Capture, screen: &[Vec<u8>]) {
        let current = dimensions(self.size);
        let state = capture.state.unwrap_or(PaneState {
            columns: current.columns,
            lines: current.screen_lines,
            region: (0, current.screen_lines - 1),
            cursor_shown: true,
            wrap: true,
            ..PaneState::default()
        });
        // The last bytes parsed may have stopped in the middle of a sequence.
        self.reader = OutputReader::new(&self.token, self.images.clone(), self.size)
            .with_modify_other_keys(self.level.clone());
        self.in_nested = false;
        let term = self.term.clone();
        let mut term = term.lock();
        let timeline = self.timeline.clone();
        let mut timeline = lock(&timeline);
        // The lines are not new: no trigger, no notice.
        timeline.set_replaying(true);
        let mut writer = Writer {
            reader: &mut self.reader,
            term: &mut term,
            timeline: &mut timeline,
            now: Instant::now(),
        };
        writer.write(b"\x1bc");
        // The lines were wrapped for that size.
        let (columns, lines) = grid_size(state.columns, state.lines);
        writer.term.resize(TermSize::new(columns, lines));
        if state.history > 0 && !capture.history.is_empty() {
            writer.lines(&capture.history);
            writer.end_line();
        }
        if state.alternate {
            writer.lines(&capture.saved);
            writer.write(position(state.saved_cursor, 0).as_bytes());
            writer.write(b"\x1b[?1049h\x1b[H");
        }
        writer.lines(screen);
        writer.write(modes(&state).as_bytes());
        // tmux puts the cursor after the last column until the next character wraps.
        writer.term.grid_mut().cursor.input_needs_wrap = state.cursor.0 >= columns;
        writer.term.resize(current);
        timeline.set_replaying(false);
        timeline.take_notices();
        timeline.take_ssh_events();
        drop(timeline);
        drop(term);
        self.listener.send_event(Event::Wakeup);
    }
}

impl<L: EventListener + Send> PaneSink for PaneOutput<L> {
    fn output(&mut self, bytes: &[u8]) {
        if self.capture.is_some() {
            return;
        }
        if self.awaited.is_some() {
            self.held.extend_from_slice(bytes);
            if self.held.len() <= MAX_HELD {
                return;
            }
            // Better at the wrong size than lost.
            self.awaited = None;
            self.release_held();
            return;
        }
        self.parse(bytes);
    }

    fn captured(&mut self, part: CapturePart, lines: Option<Vec<Vec<u8>>>) {
        if part == CapturePart::State {
            let line = lines.as_ref().and_then(|lines| lines.first());
            let state = line.and_then(|line| PaneState::parse(&String::from_utf8_lossy(line)));
            self.held.clear();
            self.capture = Some(Capture {
                state,
                ..Capture::default()
            });
            return;
        }
        let Some(capture) = &mut self.capture else {
            return;
        };
        match part {
            CapturePart::State => {}
            CapturePart::History => capture.history = lines.unwrap_or_default(),
            CapturePart::Saved => capture.saved = lines.unwrap_or_default(),
            CapturePart::Screen => {
                let capture = std::mem::take(capture);
                self.capture = None;
                if let Some(screen) = lines {
                    self.show(&capture, &screen);
                }
            }
        }
    }

    fn resized(&mut self, columns: usize, lines: usize) {
        self.awaited = Some(grid_size(columns, lines));
        self.release_held();
    }

    fn sync_deadline(&self) -> Option<Instant> {
        self.reader.sync_deadline()
    }

    fn end_sync(&mut self, now: Instant) {
        if self.sync_deadline().is_some_and(|deadline| deadline <= now) {
            let mut term = self.term.lock();
            self.reader.stop_sync(&mut term, &mut lock(&self.timeline));
            drop(term);
            self.listener.send_event(Event::Wakeup);
        }
    }
}

fn dimensions(size: WindowSize) -> TermSize {
    TermSize::new(size.num_cols as usize, size.num_lines as usize)
}

/// Writes a capture in a terminal.
struct Writer<'a, L: EventListener> {
    reader: &'a mut OutputReader,
    term: &'a mut Term<L>,
    timeline: &'a mut Timeline,
    now: Instant,
}

impl<L: EventListener> Writer<'_, L> {
    fn write(&mut self, bytes: &[u8]) {
        // A capture asks for no reply.
        let _replies = self.reader.parse(self.term, self.timeline, bytes, self.now);
    }

    /// Goes to the next line. The colors go on in the next line of a capture, but must not
    /// fill the one a scroll brings.
    fn end_line(&mut self) {
        let template = std::mem::take(&mut self.term.grid_mut().cursor.template);
        self.write(b"\r\n");
        self.term.grid_mut().cursor.template = template;
    }

    /// Writes the lines of one capture. tmux writes the line drawing characters after a
    /// shift out, for the `G1` set.
    fn lines(&mut self, lines: &[Vec<u8>]) {
        self.write(b"\x1b[0m\x1b)0\x0f");
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                self.end_line();
            }
            self.write(line);
        }
        self.write(b"\x1b[0m\x0f\x1b)B");
    }
}

/// Puts the cursor at `(column, line)`, the first line being `top`.
fn position((column, line): (usize, usize), top: usize) -> String {
    format!("\x1b[{};{}H", line.saturating_sub(top) + 1, column + 1)
}

/// The sequences setting the modes, scroll region and cursor of `state` in a terminal just
/// reset.
fn modes(state: &PaneState) -> String {
    let mut out = String::new();
    let (top, bottom) = state.region;
    if top < bottom && (top, bottom + 1) != (0, state.lines) {
        out.push_str(&format!("\x1b[{};{}r", top + 1, bottom + 1));
    }
    for (on, sequence) in [
        (!state.cursor_shown, "\x1b[?25l"),
        (state.insert, "\x1b[4h"),
        (state.cursor_keys, "\x1b[?1h"),
        (state.keypad, "\x1b="),
        (!state.wrap, "\x1b[?7l"),
        (state.mouse_click, "\x1b[?1000h"),
        (state.mouse_drag, "\x1b[?1002h"),
        (state.mouse_motion, "\x1b[?1003h"),
        (state.mouse_utf8, "\x1b[?1005h"),
        (state.mouse_sgr, "\x1b[?1006h"),
        (state.bracketed_paste, "\x1b[?2004h"),
        (state.origin, "\x1b[?6h"),
    ] {
        if on {
            out.push_str(sequence);
        }
    }
    // With the origin mode, the lines are counted from the region.
    let top = if state.origin { top } else { 0 };
    out.push_str(&position(state.cursor, top));
    out
}

#[cfg(test)]
mod tests {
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
            let lines =
                |lines: &[&str]| Some(lines.iter().map(|l| l.as_bytes().to_vec()).collect());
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
}
