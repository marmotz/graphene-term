//! Markdown: a `console` code block per command, holding its output.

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

fn longest_backtick_run(text: &str) -> usize {
    text.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

#[cfg(test)]
mod tests;
