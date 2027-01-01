//! Masking of the secrets and of the identity of the user in a [`Document`], with a mark for
//! each replaced part, which the preview and the picture are drawn from. Pure. Detection
//! cannot find everything.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::fmt;
use std::net::IpAddr;
use std::ops::Range;

use crate::timeline::export::{Document, ExportBlock, Span};
use crate::timeline::secrets::Masker;

/// Shortest user or machine name masked: a shorter one would mask too much.
const NAME_MIN: usize = 3;

/// What tells who the user is, here and on the remote machines of the exported blocks.
#[derive(Clone, Default)]
pub struct Identity {
    pub users: BTreeSet<String>,
    /// Full names, their short form is masked too.
    pub hosts: BTreeSet<String>,
    /// Home directories.
    pub homes: BTreeSet<String>,
}

/// What an export hides, and the corrections of the user. Values are compared whole: a
/// correction applies to every occurrence.
#[derive(Clone, Default)]
pub struct Redaction {
    /// Masks the detected secrets.
    pub secrets: bool,
    /// Masks the [`Identity`].
    pub identity: bool,
    /// Values left in clear. A caller masking one again removes it from here.
    pub restored: BTreeSet<String>,
    /// Values masked by hand, whatever `secrets` and `identity` say.
    pub added: BTreeSet<String>,
}

/// The part of one line a value takes.
///
/// `Debug` leaves the texts out: the values must not reach the logs.
#[derive(Clone, PartialEq, Eq)]
pub struct Mark {
    /// Characters of the original line, those of zero width counted.
    pub source: Range<usize>,
    /// Characters of the masked line, where `text` is.
    pub shown: Range<usize>,
    /// What the masked line shows instead of `source`: a placeholder, nothing on the
    /// next lines of a value spanning several, or the original when restored.
    pub text: String,
    /// The whole value, on all its lines: what to restore or to mask again.
    pub value: String,
    pub restored: bool,
}

impl fmt::Debug for Mark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mark")
            .field("source", &self.source)
            .field("shown", &self.shown)
            .field("restored", &self.restored)
            .finish_non_exhaustive()
    }
}

/// The marks of a block, by line of the block before masking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockMarks {
    /// Marks of the command, taken as one line even when it holds line breaks.
    pub command: Vec<Mark>,
    /// One entry per output line, in order. `None` for a line swallowed whole by a value
    /// started above: the masked block does not have it.
    pub lines: Vec<Option<Vec<Mark>>>,
}

/// A masked document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redacted {
    pub document: Document,
    /// One per block of the document.
    pub marks: Vec<BlockMarks>,
}

/// What a value is, from the one which wins over the others at the same place.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Secret,
    Home,
    Host,
    User,
}

/// A value at a byte range of the text of a block.
struct Found {
    range: Range<usize>,
    kind: Kind,
    value: String,
    /// What replaces it, `None` when restored.
    placeholder: Option<String>,
}

/// `document` with the values `redaction` hides replaced: secrets by `[secret N]`, the
/// same number for the same value, user names by `[user]`, machines by `[host]` and home
/// directories by `~`.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "called by the export window once it offers to mask"
    )
)]
pub fn redact(document: &Document, identity: &Identity, redaction: &Redaction) -> Redacted {
    let texts: Vec<String> = document.blocks.iter().map(joined).collect();
    // The values of the placeholders, apart from those of the detection: a value added by
    // hand must not change what is detected.
    let mut detector = Masker::default();
    let mut numbers = Masker::default();
    // A first reading of everything: a value recognised in one block is then masked in
    // the others, even the earlier ones.
    if redaction.secrets {
        for text in &texts {
            for (range, _) in detector.ranges(text) {
                numbers.register(&text[range]);
            }
        }
    }
    for value in &redaction.added {
        if !value.trim().is_empty() {
            numbers.register(value);
        }
    }
    let mut marks = Vec::with_capacity(texts.len());
    let blocks = document
        .blocks
        .iter()
        .zip(&texts)
        .map(|(block, text)| {
            let found = find(text, &mut detector, &mut numbers, identity, redaction);
            let (block, block_marks) = apply(block, &found);
            marks.push(block_marks);
            block
        })
        .collect();
    Redacted {
        document: Document { blocks },
        marks,
    }
}

/// The text read in a block: its command then its output lines, as a secret such as a
/// private key spans several.
fn joined(block: &ExportBlock) -> String {
    let lines = block.lines.iter().map(|spans| line_text(spans));
    let lines: Vec<String> = block.command.clone().into_iter().chain(lines).collect();
    lines.join("\n")
}

fn line_text(spans: &[Span]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

/// The values of `text` to mark, in order and apart.
fn find(
    text: &str,
    detector: &mut Masker,
    numbers: &mut Masker,
    identity: &Identity,
    redaction: &Redaction,
) -> Vec<Found> {
    let mut candidates: Vec<(Range<usize>, Kind)> = Vec::new();
    if redaction.secrets {
        candidates.extend(
            detector
                .ranges(text)
                .into_iter()
                .map(|(range, _)| (range, Kind::Secret)),
        );
    }
    for value in &redaction.added {
        if !value.trim().is_empty() {
            candidates.extend(occurrences(text, value).map(|range| (range, Kind::Secret)));
        }
    }
    if redaction.identity {
        identity_candidates(text, identity, &mut candidates);
    }
    candidates.sort_by_key(|(range, kind)| (range.start, Reverse(range.end), *kind));
    let (restored, hidden): (Vec<_>, Vec<_>) = candidates
        .into_iter()
        .partition(|(range, _)| redaction.restored.contains(&text[range.clone()]));

    // Overlapping values are hidden as one, so that no part of either shows.
    let mut clusters: Vec<(Range<usize>, Option<Kind>)> = Vec::new();
    for (range, kind) in hidden {
        match clusters.last_mut() {
            Some((cluster, covering)) if range.start < cluster.end => {
                if range.end > cluster.end {
                    cluster.end = range.end;
                    // No value covers the whole any more.
                    *covering = None;
                }
            }
            _ => clusters.push((range, Some(kind))),
        }
    }
    let mut found: Vec<Found> = clusters
        .into_iter()
        .map(|(range, covering)| {
            let kind = covering.unwrap_or(Kind::Secret);
            let value = text[range.clone()].to_owned();
            let placeholder = (!redaction.restored.contains(&value)).then(|| match kind {
                Kind::Secret => format!("[secret {}]", numbers.register(&value)),
                Kind::Home => "~".to_owned(),
                Kind::Host => "[host]".to_owned(),
                Kind::User => "[user]".to_owned(),
            });
            Found {
                range,
                kind,
                value,
                placeholder,
            }
        })
        .collect();
    // A restored value stays marked where nothing else hides it.
    for (range, kind) in restored {
        let free = found
            .iter()
            .all(|other| range.end <= other.range.start || other.range.end <= range.start);
        if free {
            found.push(Found {
                value: text[range.clone()].to_owned(),
                range,
                kind,
                placeholder: None,
            });
        }
    }
    found.sort_by_key(|found| (found.range.start, found.kind));
    found
}

fn occurrences<'a>(text: &'a str, value: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
    text.match_indices(value)
        .map(|(start, value)| start..start + value.len())
}

fn identity_candidates(
    text: &str,
    identity: &Identity,
    candidates: &mut Vec<(Range<usize>, Kind)>,
) {
    for home in &identity.homes {
        let home = home.trim_end_matches('/');
        if !home.is_empty() {
            candidates.extend(
                occurrences(text, home)
                    .filter(|range| ends_a_path(&text[range.end..]))
                    .map(|range| (range, Kind::Home)),
            );
        }
    }
    let short_hosts = identity
        .hosts
        .iter()
        // The first part of an address is only a number.
        .filter(|host| host.parse::<IpAddr>().is_err())
        .filter_map(|host| host.split('.').next());
    let hosts = identity.hosts.iter().map(String::as_str).chain(short_hosts);
    let users = identity.users.iter().map(String::as_str);
    let names = hosts
        .map(|name| (name, Kind::Host))
        .chain(users.map(|name| (name, Kind::User)));
    for (name, kind) in names {
        if name == "root" || name.chars().count() < NAME_MIN {
            continue;
        }
        candidates.extend(
            occurrences(text, name)
                .filter(|range| {
                    !text[..range.start].ends_with(in_word)
                        && !text[range.end..].starts_with(in_word)
                })
                .map(|range| (range, kind)),
        );
    }
}

fn in_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether a path can end before `rest`: `/home/bob` is not in `/home/bobby`.
fn ends_a_path(rest: &str) -> bool {
    let in_name = |c: char| in_word(c) || matches!(c, '-' | '+' | '~');
    let mut chars = rest.chars();
    match chars.next() {
        // A dot may only end the sentence.
        Some('.') => !chars.next().is_some_and(|c| in_name(c) || c == '.'),
        Some(c) => !in_name(c),
        None => true,
    }
}

/// `block` with the `found` values of its joined text replaced, and their marks.
fn apply(block: &ExportBlock, found: &[Found]) -> (ExportBlock, BlockMarks) {
    // Whether the placeholder of each value is written: it goes on its first line only.
    let mut written = vec![false; found.len()];
    // Position in the joined text of the next line.
    let mut offset = 0;
    let mut command_marks = Vec::new();
    let command = block.command.as_ref().map(|command| {
        let marks = line_marks(command, offset, found, &mut written).unwrap_or_default();
        offset += command.len() + 1;
        let masked = replaced(command, &marks);
        command_marks = marks;
        masked
    });
    let mut lines = Vec::with_capacity(block.lines.len());
    let mut line_marks_list = Vec::with_capacity(block.lines.len());
    for spans in &block.lines {
        let text = line_text(spans);
        let marks = line_marks(&text, offset, found, &mut written);
        offset += text.len() + 1;
        if let Some(marks) = &marks {
            lines.push(masked_spans(spans, marks));
        }
        line_marks_list.push(marks);
    }
    let block = ExportBlock {
        id: block.id,
        command,
        status: block.status,
        lines,
    };
    let marks = BlockMarks {
        command: command_marks,
        lines: line_marks_list,
    };
    (block, marks)
}

/// The marks of the `line` starting at `start` in the joined text, `None` when a value
/// started above swallows it whole.
fn line_marks(
    line: &str,
    start: usize,
    found: &[Found],
    written: &mut [bool],
) -> Option<Vec<Mark>> {
    let end = start + line.len();
    let chars = |bytes: usize| line[..bytes].chars().count();
    let mut marks = Vec::new();
    // Characters added to the masked line by the marks so far, over those they replaced.
    let (mut added, mut removed) = (0, 0);
    for (value, written) in found.iter().zip(written) {
        let from = value.range.start.max(start);
        let to = value.range.end.min(end);
        let swallowed = value.placeholder.is_some()
            && *written
            && value.range.start < start
            && (value.range.end > end || (value.range.end == end && !line.is_empty()));
        if swallowed {
            return None;
        }
        if from >= to {
            continue;
        }
        let source = chars(from - start)..chars(to - start);
        let text = match &value.placeholder {
            None => line[from - start..to - start].to_owned(),
            Some(placeholder) if !*written => placeholder.clone(),
            Some(_) => String::new(),
        };
        *written = true;
        let shown_start = source.start + added - removed;
        let length = text.chars().count();
        added += length;
        removed += source.len();
        marks.push(Mark {
            shown: shown_start..shown_start + length,
            source,
            text,
            value: value.value.clone(),
            restored: value.placeholder.is_none(),
        });
    }
    Some(marks)
}

/// `line` with the text of each of its `marks` in place of the characters it takes.
pub(crate) fn replaced(line: &str, marks: &[Mark]) -> String {
    let mut chars = line.chars();
    let mut masked = String::with_capacity(line.len());
    let mut at = 0;
    for mark in marks {
        masked.extend(chars.by_ref().take(mark.source.start - at));
        masked.push_str(&mark.text);
        chars.by_ref().take(mark.source.len()).for_each(drop);
        at = mark.source.end;
    }
    masked.extend(chars);
    masked
}

/// [`replaced`] for a styled line: a text takes the style of the first character it hides.
fn masked_spans(spans: &[Span], marks: &[Mark]) -> Vec<Span> {
    let mut marks = marks.iter().peekable();
    let mut masked = Vec::with_capacity(spans.len());
    let mut at = 0;
    for span in spans {
        let mut text = String::new();
        for c in span.text.chars() {
            while marks.next_if(|mark| mark.source.end <= at).is_some() {}
            match marks.peek() {
                Some(mark) if mark.source.start <= at => {
                    if mark.source.start == at {
                        text.push_str(&mark.text);
                    }
                }
                _ => text.push(c),
            }
            at += 1;
        }
        if !text.is_empty() {
            masked.push(Span {
                text,
                ..span.clone()
            });
        }
    }
    masked
}

#[cfg(test)]
mod tests;
