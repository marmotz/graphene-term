//! Markdown: a `console` code block per command, holding its output.

use crate::timeline::export::lines::{Source, block_sources};
use crate::timeline::export::redact::BlockMarks;
use crate::timeline::export::{Document, ExportBlock};

pub fn render(document: &Document) -> String {
    let blocks: Vec<String> = document.blocks.iter().map(render_block).collect();
    blocks.join("\n")
}

fn render_block(block: &ExportBlock) -> String {
    let lines = block.text_lines();
    if lines.is_empty() {
        return String::new();
    }
    let content = lines.join("\n");
    let fence = "`".repeat((longest_backtick_run(&content) + 1).max(3));
    format!("{fence}console\n{content}\n{fence}\n")
}

/// Where each line of [`render`] comes from, `document` being the one before masking
/// with `marks`: `None` for the fences and the blank lines between blocks.
pub fn sources(document: &Document, marks: &[BlockMarks]) -> Vec<Option<Source>> {
    let mut lines = Vec::new();
    for (index, (block, marks)) in document.blocks.iter().zip(marks).enumerate() {
        if index > 0 {
            lines.push(None);
        }
        // As the text of the block, its output lines lose their blanks at their end.
        let sources = block_sources(index, block, marks, |line| line.trim_end().chars().count());
        if sources.is_empty() {
            continue;
        }
        lines.push(None);
        lines.extend(sources.into_iter().map(Some));
        lines.push(None);
    }
    lines
}

fn longest_backtick_run(text: &str) -> usize {
    text.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

#[cfg(test)]
mod tests;
