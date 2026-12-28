//! Markdown: a `console` code block per command, followed by its status and duration.

use crate::i18n::Lang;
use crate::timeline::export::{Document, ExportBlock};

pub fn render(document: &Document, lang: Lang) -> String {
    let blocks: Vec<String> = document
        .blocks
        .iter()
        .map(|block| render_block(block, lang))
        .collect();
    blocks.join("\n")
}

fn render_block(block: &ExportBlock, lang: Lang) -> String {
    let mut parts = Vec::new();
    let lines = block.text_lines();
    if !lines.is_empty() {
        let content = lines.join("\n");
        let fence = "`".repeat((longest_backtick_run(&content) + 1).max(3));
        parts.push(format!("{fence}console\n{content}\n{fence}\n"));
    }
    if let Some(status) = block.status_line(lang) {
        parts.push(format!("{status}\n"));
    }
    parts.join("\n")
}

fn longest_backtick_run(text: &str) -> usize {
    text.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

#[cfg(test)]
mod tests;
