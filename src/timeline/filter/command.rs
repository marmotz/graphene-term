//! The shell command which gives what a filter shows: the command of the block, piped
//! through one `grep` or `jq` per step. Pure.
//!
//! The patterns are those of the `regex` crate, whose syntax `grep -E` does not fully
//! share (`\d`, for one).

use crate::timeline::filter::{JqStep, Mode, Step, TextStep};

/// Largest number of context lines written: `grep` refuses the larger ones.
const MAX_CONTEXT: usize = i32::MAX as usize;

/// The syntax of the shell the command is written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    /// bash, zsh and the other shells of the Bourne family.
    Posix,
    Fish,
}

impl Shell {
    /// The syntax of the shell program `name`, POSIX when it is not known.
    pub fn of(name: Option<&str>) -> Self {
        match name {
            Some("fish") => Self::Fish,
            _ => Self::Posix,
        }
    }
}

/// `command` followed by what `steps` do to its output, the steps the filter ignores
/// left out: an empty pattern or program, or one of `errors`. `None` without a command.
pub fn equivalent(
    command: &str,
    steps: &[Step],
    errors: &[Option<String>],
    shell: Shell,
) -> Option<String> {
    let command = command.trim();
    if command.is_empty() {
        return None;
    }
    let pipes: Vec<String> = steps
        .iter()
        .enumerate()
        .filter(|(index, _)| errors.get(*index).is_none_or(Option::is_none))
        .filter_map(|(_, step)| match step {
            Step::Text(step) => grep(step, shell),
            Step::Jq(step) => jq(step, shell),
        })
        .collect();
    if pipes.is_empty() {
        return Some(command.to_owned());
    }
    Some(format!(
        "{} 2>&1 | {}",
        grouped(command, shell),
        pipes.join(" | ")
    ))
}

/// The `jq` of `step`, `None` for an empty program.
fn jq(step: &JqStep, shell: Shell) -> Option<String> {
    let program = step.program.text().trim();
    if program.is_empty() {
        return None;
    }
    // A program starting with a dash would be read as an option.
    let program = if program.starts_with('-') {
        format!("({program})")
    } else {
        program.to_owned()
    };
    Some(format!("jq {}", quoted(&program, shell)?))
}

/// The `grep` of `step`, `None` for an empty pattern.
fn grep(step: &TextStep, shell: Shell) -> Option<String> {
    let pattern = step.pattern.text();
    if pattern.is_empty() {
        return None;
    }
    let mut words = vec!["grep".to_owned()];
    words.push(if step.regex { "-E" } else { "-F" }.to_owned());
    if !step.case {
        words.push("-i".to_owned());
    }
    if step.mode == Mode::Exclude {
        words.push("-v".to_owned());
    }
    for (option, lines) in [("-B", step.before()), ("-A", step.after())] {
        if lines > 0 {
            words.push(format!("{option} {}", lines.min(MAX_CONTEXT)));
        }
    }
    // A pattern starting with a dash would be read as an option.
    if pattern.starts_with('-') {
        words.push("-e".to_owned());
    }
    words.push(quoted(pattern, shell)?);
    Some(words.join(" "))
}

/// `word` as one argument of `shell`. `None` for a word holding a nul byte, which no
/// argument can.
fn quoted(word: &str, shell: Shell) -> Option<String> {
    let posix = shlex::try_quote(word).ok()?;
    Some(match shell {
        Shell::Posix => posix.into_owned(),
        // A word which needs no quoting is the same in both. Between single quotes,
        // fish reads `\\` and `\'` as escapes.
        Shell::Fish if posix == word => posix.into_owned(),
        Shell::Fish => format!("'{}'", word.replace('\\', r"\\").replace('\'', r"\'")),
    })
}

/// What a command needs for all its output to reach the pipe.
#[derive(Debug, Default, PartialEq, Eq)]
struct Shape {
    /// Several commands: `;`, `&&`, `||` or `&`.
    compound: bool,
    /// Its end must stand on a line of its own: several lines, a comment or a trailing
    /// `&`.
    lines: bool,
}

/// Reads the operators of `command` outside its quotes.
fn shape(command: &str, shell: Shell) -> Shape {
    let mut shape = Shape::default();
    let mut quote = None;
    let mut previous = ' ';
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\n' {
            shape.lines = true;
        }
        match quote {
            Some(open) => {
                // POSIX single quotes hold no escape.
                if c == '\\' && (open == '"' || shell == Shell::Fish) {
                    chars.next();
                } else if c == open {
                    quote = None;
                }
            }
            None => match c {
                '\\' => {
                    chars.next();
                }
                '\'' | '"' => quote = Some(c),
                '#' if previous.is_whitespace() || previous == ';' => shape.lines = true,
                ';' => shape.compound = true,
                '|' if chars.peek() == Some(&'|') => shape.compound = true,
                // Not the `&` of a redirection (`2>&1`, `&>`) or of `|&`.
                '&' if !matches!(previous, '>' | '<' | '|') && chars.peek() != Some(&'>') => {
                    shape.compound = true;
                    if chars.peek() == Some(&'&') {
                        chars.next();
                    } else if chars.clone().all(char::is_whitespace) {
                        shape.lines = true;
                    }
                }
                _ => {}
            },
        }
        previous = c;
    }
    shape
}

/// `command`, grouped when it is more than one command, so that the redirection and the
/// pipe after it take the output of all of them.
fn grouped(command: &str, shell: Shell) -> String {
    let shape = shape(command, shell);
    if !shape.compound && !shape.lines {
        return command.to_owned();
    }
    let (open, close) = match shell {
        Shell::Posix => ("{", "}"),
        Shell::Fish => ("begin", "end"),
    };
    if shape.lines {
        return format!("{open}\n{command}\n{close}");
    }
    // A command closed by `;` already has its separator. fish wants none after `begin`.
    let command = command.strip_suffix(';').unwrap_or(command).trim_end();
    format!("{open} {command}; {close}")
}

#[cfg(test)]
mod tests;
