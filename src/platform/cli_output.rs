//! Output of the command-line options (`--help`, `--version`, `--prune-config`...), the
//! only place that writes to the standard streams: everything else goes through `log`.
#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "the single output point of the command line"
)]

use std::fmt;
use std::io::{self, Write};

/// Writes `text` to the standard output without a line break, and shows it at once: it
/// can be a question waiting for its answer.
pub fn print(text: fmt::Arguments<'_>) {
    print!("{text}");
    #[expect(
        clippy::let_underscore_must_use,
        reason = "the answer is read even when the question does not show"
    )]
    let _ = io::stdout().flush();
}

/// Writes the line `text` to the standard output.
pub fn println(text: fmt::Arguments<'_>) {
    println!("{text}");
}

/// Writes the line `text` to the standard error.
pub fn eprintln(text: fmt::Arguments<'_>) {
    eprintln!("{text}");
}
