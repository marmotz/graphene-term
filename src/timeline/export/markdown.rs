//! Markdown: a `console` code block per command, followed by its status and duration.

use crate::i18n::Lang;
use crate::timeline::export::{Document, ExportBlock};

#[cfg_attr(not(test), expect(dead_code, reason = "used by the export window"))]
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
mod tests {
    use super::*;
    use crate::timeline::export::testing::document;
    use crate::timeline::testing::Session;

    #[test]
    fn each_command_has_its_code_block_and_status() {
        let mut session = Session::new(1000);
        session.command("one", &["1"], 0);
        session.command("two", &[], 1);
        let mut document = document(&session);
        for block in &mut document.blocks {
            block.duration = None;
        }
        assert_eq!(
            render(&document, Lang::EnUs),
            "```console\n$ one\n1\n```\n\nSucceeded\n\n```console\n$ two\n```\n\nFailed (code 1)\n"
        );
    }

    #[test]
    fn the_fence_is_longer_than_the_backticks_of_the_content() {
        let mut session = Session::new(1000);
        session.command("cat a", &["````", "`x`"], 0);
        let markdown = render(&document(&session), Lang::EnUs);
        assert!(markdown.starts_with("`````console\n$ cat a\n````\n`x`\n`````\n"));
    }
}
