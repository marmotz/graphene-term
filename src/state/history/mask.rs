//! Masking of the secrets of a block before it is written. Secrets are looked for in the
//! text, where no color change cuts them, then replaced in the styled lines. Pure.
//! Detection cannot find everything.

use std::collections::BTreeSet;
use std::ops::Range;

use crate::state::history::Finished;
use crate::timeline::export::Span;
use crate::timeline::secrets::Masker;

/// Replaces the secrets of the command, header and output of `block` by `[secret N]`, the
/// same number for the same value.
pub fn mask(block: &mut Finished) {
    let mut masker = Masker::default();
    let header = joined(&block.header);
    let output = joined(&block.output);
    // A first reading of everything: a value recognised in one part is then masked in the
    // others, even where nothing around it tells it is a secret.
    for text in [&block.command, &header, &output] {
        masker.ranges(text);
    }
    block.command = masker.mask(&block.command, &BTreeSet::new()).text;
    let ranges = masker.ranges(&header);
    replace(&mut block.header, &ranges);
    let ranges = masker.ranges(&output);
    replace(&mut block.output, &ranges);
}

/// The command and output of a block which is not from the history, masked as a recorded
/// one is, so that the two compare without every secret being a difference. A secret over
/// several lines leaves one, and blank lines at the end are left out, as when recording.
pub fn mask_text(command: &str, output: &[String]) -> (String, Vec<String>) {
    let mut masker = Masker::default();
    let mut output = output.to_vec();
    while output.last().is_some_and(|line| line.trim_end().is_empty()) {
        output.pop();
    }
    let lines = output.len();
    let output = output.join("\n");
    // As in [`mask`]: the values of both parts are known before either is masked.
    masker.ranges(command);
    masker.ranges(&output);
    let command = masker.mask(command, &BTreeSet::new()).text;
    let output = masker.mask(&output, &BTreeSet::new()).text;
    let output = if lines == 0 {
        Vec::new()
    } else {
        output.split('\n').map(str::to_owned).collect()
    };
    (command, output)
}

/// The text of `lines`: a secret may span several of them, such as a private key.
fn joined(lines: &[Vec<Span>]) -> String {
    let lines: Vec<String> = lines
        .iter()
        .map(|line| line.iter().map(|span| span.text.as_str()).collect())
        .collect();
    lines.join("\n")
}

/// Replaces the `ranges` of the joined text of `lines`, in order and apart. A placeholder
/// takes the style of the first character it hides; the lines a secret spans become one.
fn replace(lines: &mut Vec<Vec<Span>>, ranges: &[(Range<usize>, usize)]) {
    if ranges.is_empty() {
        return;
    }
    let mut masked = Vec::with_capacity(lines.len());
    let mut current = Vec::new();
    let mut ranges = ranges.iter().peekable();
    // Position in the joined text of what comes next.
    let mut offset = 0;
    let count = lines.len();
    for (index, line) in std::mem::take(lines).into_iter().enumerate() {
        for span in line {
            let start = offset;
            offset += span.text.len();
            let mut text = String::new();
            let mut at = start;
            while at < offset {
                while ranges.next_if(|(range, _)| range.end <= at).is_some() {}
                let next = match ranges.peek() {
                    Some((range, number)) if range.start <= at => {
                        if range.start == at {
                            text.push_str(&placeholder(*number));
                        }
                        range.end.min(offset)
                    }
                    found => {
                        let end = found.map_or(offset, |(range, _)| range.start.min(offset));
                        text.push_str(&span.text[at - start..end - start]);
                        end
                    }
                };
                at = next;
            }
            if !text.is_empty() {
                current.push(Span { text, ..span });
            }
        }
        if index + 1 == count {
            break;
        }
        // The line break, hidden when it is part of a secret.
        while ranges.next_if(|(range, _)| range.end <= offset).is_some() {}
        if !ranges
            .peek()
            .is_some_and(|(range, _)| range.start <= offset)
        {
            masked.push(std::mem::take(&mut current));
        }
        offset += 1;
    }
    if count > 0 {
        masked.push(current);
    }
    *lines = masked;
}

fn placeholder(number: usize) -> String {
    format!("[secret {number}]")
}

#[cfg(test)]
mod tests;
