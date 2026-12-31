//! Compiles and runs the jq program of a step with `jaq`, on a stream of JSON values:
//! JSON as well as JSON Lines. The output is indented like that of `jq`. Pure.
//!
//! It runs in the process, so what it does is bounded: the number of values and the size
//! of the output, the nesting of the input, and recursive definitions are refused, as a
//! recursion which does not end would overflow the stack and abort the program. What
//! produces no value at all (`repeat(empty)`) or builds a huge one (`[range(1e12)]`)
//! cannot be interrupted: it keeps the `filter` thread of the window busy.

use std::io;
use std::panic::{self, AssertUnwindSafe};

use jaq_core::load::parse::{Def, Pattern, Term};
use jaq_core::load::{self, Arena, File, Loader, lex::StrPart};
use jaq_core::path::Part;
use jaq_core::{Compiler, Ctx, Vars, data};
use jaq_json::write::{self, Pp};
use jaq_json::{Val, read};
use serde::de::IgnoredAny;

/// Most values a program writes.
pub const MAX_VALUES: usize = 10_000;
/// Most bytes a program writes.
pub const MAX_BYTES: usize = 1 << 20;
/// Most lines a program writes.
pub const MAX_LINES: usize = 20_000;
/// Deepest nesting of the input, which `jaq` reads by recursion.
const MAX_DEPTH: usize = 256;
/// Longest message of an error, which may quote a whole value.
const MAX_MESSAGE: usize = 100;

/// What a program gives.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Done {
        /// The values written, each on its own lines.
        text: String,
        /// Some were left out, past a limit.
        truncated: bool,
        /// Why the program failed on a value.
        error: Option<String>,
    },
    /// The input ends in the middle of a value.
    Incomplete,
    /// The input is no stream of JSON values.
    NotJson,
    /// The program cannot be run.
    Invalid(String),
}

/// Runs `program` on each value of `input`.
pub fn run(program: &str, input: &str) -> Outcome {
    // `jaq` may panic on values it cannot hold: the thread must survive it.
    panic::catch_unwind(AssertUnwindSafe(|| evaluate(program, input)))
        .unwrap_or_else(|_| Outcome::Invalid("jq crashed on this input".to_owned()))
}

fn evaluate(program: &str, input: &str) -> Outcome {
    let defs = jaq_core::defs()
        .chain(jaq_std::defs())
        .chain(jaq_json::defs());
    let funs = jaq_core::funs()
        .chain(jaq_std::funs())
        .chain(jaq_json::funs());
    let arena = Arena::default();
    let file = File {
        code: program,
        path: (),
    };
    let modules = match Loader::new(defs).load(&arena, file) {
        Ok(modules) => modules,
        Err(errors) => {
            let message = errors.first().map(|(_, error)| load_message(error));
            return Outcome::Invalid(short(&message.unwrap_or_default()));
        }
    };
    let filter = match Compiler::default().with_funs(funs).compile(modules) {
        Ok(filter) => filter,
        Err(errors) => {
            let message = errors
                .first()
                .and_then(|(_, errors)| errors.first())
                .map(|(name, what)| format!("undefined {}: {name}", what.as_str()));
            return Outcome::Invalid(short(&message.unwrap_or_default()));
        }
    };
    // A program which is no single term holds module statements.
    let Some(term) = load::parse(program, |parser| parser.term()) else {
        return Outcome::Invalid("modules are not supported".to_owned());
    };
    if let Some(name) = recursive(&term) {
        return Outcome::Invalid(short(&format!(
            "recursive definition not supported: {name}"
        )));
    }

    if let Err(outcome) = check(input) {
        return outcome;
    }

    let pretty = Pp {
        indent: Some("  ".to_owned()),
        sep_space: true,
        ..Pp::default()
    };
    let mut output = Capped::default();
    let mut values = 0;
    let mut truncated = false;
    let mut failure = None;
    'inputs: for value in read::parse_many(input.as_bytes()) {
        let Ok(value) = value else {
            return Outcome::NotJson;
        };
        let ctx = Ctx::<data::JustLut<Val>>::new(&filter.lut, Vars::new([]));
        // Not `unwrap_valr`: it exits the process on `halt`.
        for result in filter.id.run((ctx, value)) {
            let value = match result {
                Ok(value) => value,
                Err(exception) => match exception.get_err() {
                    Ok(error) => {
                        failure.get_or_insert_with(|| short(&error.to_string()));
                        break;
                    }
                    // `halt`: the program is over.
                    Err(_) => break 'inputs,
                },
            };
            if values == MAX_VALUES
                || write::write(&mut output, &pretty, 0, &value)
                    .and_then(|()| io::Write::write_all(&mut output, b"\n"))
                    .is_err()
            {
                truncated = true;
                break 'inputs;
            }
            values += 1;
        }
    }
    let mut text = String::from_utf8_lossy(&output.bytes).into_owned();
    if truncated {
        // The line cut by the limit is left out.
        text.truncate(text.rfind('\n').map_or(0, |end| end + 1));
    }
    if let Some((end, _)) = text.match_indices('\n').nth(MAX_LINES - 1)
        && end + 1 < text.len()
    {
        text.truncate(end + 1);
        truncated = true;
    }
    Outcome::Done {
        text,
        truncated,
        error: failure,
    }
}

/// Whether `input` is a stream of complete JSON values, nested reasonably.
fn check(input: &str) -> Result<(), Outcome> {
    for value in serde_json::Deserializer::from_str(input).into_iter::<IgnoredAny>() {
        if let Err(error) = value {
            return Err(if error.is_eof() {
                Outcome::Incomplete
            } else {
                Outcome::NotJson
            });
        }
    }
    let (mut depth, mut string, mut escaped) = (0_usize, false, false);
    for byte in input.bytes() {
        if string {
            string = escaped || byte != b'"';
            escaped = !escaped && byte == b'\\';
            continue;
        }
        match byte {
            b'"' => string = true,
            b'[' | b'{' => depth += 1,
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth > MAX_DEPTH {
            return Err(Outcome::Invalid("input nested too deeply".to_owned()));
        }
    }
    Ok(())
}

/// The output of a program, which refuses to grow past [`MAX_BYTES`].
#[derive(Default)]
struct Capped {
    bytes: Vec<u8>,
}

impl io::Write for Capped {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let room = MAX_BYTES - self.bytes.len();
        if room == 0 && !data.is_empty() {
            return Err(io::Error::other("output too large"));
        }
        let written = data.len().min(room);
        self.bytes.extend_from_slice(&data[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// `message` on one line of at most [`MAX_MESSAGE`] characters.
fn short(message: &str) -> String {
    let line = message.lines().next().unwrap_or_default();
    match line.char_indices().nth(MAX_MESSAGE) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line.to_owned(),
    }
}

/// Why a program could not be read.
fn load_message(error: &load::Error<&str>) -> String {
    match error {
        load::Error::Lex(errors) => errors.first().map_or_else(String::new, |(expected, _)| {
            format!("expected {}", expected.as_str())
        }),
        load::Error::Parse(errors) => errors.first().map_or_else(String::new, |(expected, _)| {
            format!("expected {}", expected.as_str())
        }),
        load::Error::Io(_) => "modules are not supported".to_owned(),
    }
}

/// The name of a definition of `term` which calls itself. A definition only sees itself
/// and the ones before it, so this is the only way to recurse.
fn recursive<'a>(term: &Term<&'a str>) -> Option<&'a str> {
    if let Term::Def(defs, _) = term
        && let Some(def) = defs.iter().find(|def| calls(&def.body, def))
    {
        return Some(def.name);
    }
    children(term).into_iter().find_map(recursive)
}

/// Whether `term` calls `def`.
fn calls(term: &Term<&str>, def: &Def<&str, Term<&str>>) -> bool {
    matches!(term, Term::Call(name, args) if *name == def.name && args.len() == def.args.len())
        || children(term).into_iter().any(|child| calls(child, def))
}

/// The terms directly inside `term`.
fn children<'a, 's>(term: &'a Term<&'s str>) -> Vec<&'a Term<&'s str>> {
    let mut children: Vec<&'a Term<&'s str>> = Vec::new();
    match term {
        Term::Id | Term::Recurse | Term::Num(_) | Term::Break(_) | Term::Var(_) => {}
        Term::Str(_, parts) => {
            children.extend(parts.iter().filter_map(|part| match part {
                StrPart::Term(term) => Some(term),
                StrPart::Str(_) | StrPart::Char(_) => None,
            }));
        }
        Term::Arr(inner) => children.extend(inner.as_deref()),
        Term::Obj(entries) => {
            for (key, value) in entries {
                children.push(key);
                children.extend(value);
            }
        }
        Term::Neg(inner) | Term::Label(_, inner) => children.push(inner),
        Term::BinOp(left, _, right) => children.extend([&**left, &**right]),
        Term::Fold(_, source, pattern, args) => {
            children.push(source);
            pattern_terms(pattern, &mut children);
            children.extend(args);
        }
        Term::TryCatch(body, caught) => {
            children.push(body);
            children.extend(caught.as_deref());
        }
        Term::IfThenElse(branches, otherwise) => {
            for (condition, then) in branches {
                children.extend([condition, then]);
            }
            children.extend(otherwise.as_deref());
        }
        Term::Def(defs, body) => {
            children.extend(defs.iter().map(|def| &def.body));
            children.push(body);
        }
        Term::Call(_, args) => children.extend(args),
        Term::Path(head, path) => {
            children.push(head);
            for (part, _) in &path.0 {
                match part {
                    Part::Index(index) => children.push(index),
                    Part::Range(from, to) => children.extend(from.iter().chain(to)),
                }
            }
        }
    }
    children
}

/// The terms of the keys of a pattern.
fn pattern_terms<'a, 's>(pattern: &'a Pattern<&'s str>, terms: &mut Vec<&'a Term<&'s str>>) {
    match pattern {
        Pattern::Var(_) => {}
        Pattern::Arr(patterns) => {
            for pattern in patterns {
                pattern_terms(pattern, terms);
            }
        }
        Pattern::Obj(entries) => {
            for (key, pattern) in entries {
                terms.push(key);
                pattern_terms(pattern, terms);
            }
        }
    }
}

#[cfg(test)]
mod tests;
