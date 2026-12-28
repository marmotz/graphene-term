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
mod tests;
