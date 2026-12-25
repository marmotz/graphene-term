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

/// Writes `text` to the standard output. A reader that is gone (`| head`) wants no more
/// of it: that is no error.
pub fn write(text: &str) -> io::Result<()> {
    write_more(text).map(|_| ())
}

/// Writes `text` to the standard output at once, as [`write`] does, and tells whether its
/// reader may want more: `false` once it is gone.
pub fn write_more(text: &str) -> io::Result<bool> {
    let mut out = io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(false),
        Err(error) => Err(error),
    }
}

/// Writes the line `text` to the standard output.
pub fn println(text: fmt::Arguments<'_>) {
    println!("{text}");
}

/// Writes the line `text` to the standard error.
pub fn eprintln(text: fmt::Arguments<'_>) {
    eprintln!("{text}");
}
