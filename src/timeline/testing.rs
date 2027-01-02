use super::*;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

use crate::timeline::signals::Scanner;

pub const TOKEN: &str = "0123456789abcdef0123456789abcdef";
/// Tokens of two `ssh` connections.
pub const TOKEN_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub const TOKEN_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
pub const COLUMNS: usize = 20;
pub const LINES: usize = 5;

pub struct Session {
    pub term: Term<VoidListener>,
    pub timeline: Timeline,
    scanner: Scanner,
    parser: Processor<StdSyncHandler>,
    /// Time passed to the timeline with each chunk; tests move it forward.
    pub now: Instant,
}

impl Session {
    pub fn new(scrollback: usize) -> Self {
        Self::sized(COLUMNS, LINES, scrollback)
    }

    pub fn sized(columns: usize, lines: usize, scrollback: usize) -> Self {
        let config = Config {
            scrolling_history: scrollback,
            ..Config::default()
        };
        Session {
            term: Term::new(config, &TermSize::new(columns, lines), VoidListener),
            timeline: Timeline::new(scrollback),
            scanner: Scanner::new(TOKEN),
            parser: Processor::new(),
            now: Instant::now(),
        }
    }

    pub fn feed(&mut self, bytes: &str) {
        self.feed_bytes(bytes.as_bytes());
    }

    /// [`Self::feed`] for the output of a program, which a read may cut anywhere.
    pub fn feed_bytes(&mut self, bytes: &[u8]) {
        let chunks: Vec<Chunk<'_>> = self.scanner.split(bytes).collect();
        for chunk in chunks {
            if let Chunk::Bytes(bytes) = chunk {
                self.parser.advance(&mut self.term, bytes);
            }
            self.timeline.apply(&mut self.term, chunk, self.now);
        }
    }

    /// Prompt, typed command, its output lines, then its end.
    pub fn command(&mut self, name: &str, output: &[&str], status: i32) {
        self.feed(&format!("$ {name}\r\n{}", start(name)));
        for line in output {
            self.feed(&format!("{line}\r\n"));
        }
        self.feed(&end(status));
    }

    pub fn live(&self) -> Vec<String> {
        texts(&self.term)
    }
}

pub fn start(command: &str) -> String {
    format!("\x1b]6973;{TOKEN};start;{}\x07", base64(command.as_bytes()))
}

pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for group in bytes.chunks(3) {
        let n = group
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..4 {
            if i <= group.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub fn end(status: i32) -> String {
    format!("\x1b]6973;{TOKEN};end;{status}\x07")
}

pub fn prompt() -> String {
    format!("\x1b]6973;{TOKEN};prompt\x07")
}

/// The `prompt` signal of fish: the next lines of a command are indented by the
/// width of the prompt.
pub fn prompt_indented() -> String {
    format!("\x1b]6973;{TOKEN};prompt;indented\x07")
}

pub fn signal(fields: &str) -> String {
    signal_from(TOKEN, fields)
}

/// The signal `fields` sent with `token`.
pub fn signal_from(token: &str, fields: &str) -> String {
    format!("\x1b]6973;{token};{fields}\x07")
}

pub fn enter(id: u64, host: &str) -> String {
    signal(&format!(
        "enter;{id};{};{}",
        base64(host.as_bytes()),
        base64(b"/home/me")
    ))
}

pub fn leave(id: u64, status: i32) -> String {
    signal(&format!("leave;{id};{status}"))
}

pub fn cancel() -> String {
    format!("\x1b]6973;{TOKEN};cancel\x07")
}

/// Every row of `term`, history first, trailing spaces trimmed.
pub fn texts<L>(term: &Term<L>) -> Vec<String> {
    let grid = term.grid();
    let top = -(grid.history_size() as i32);
    (top..grid.screen_lines() as i32)
        .map(|line| {
            let row = &grid[Line(line)];
            (0..grid.columns())
                .map(|column| row[Column(column)].c)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}
