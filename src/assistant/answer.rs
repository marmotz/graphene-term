//! The Markdown of an answer: the blocks the panel draws, the commands it proposes and
//! the conditions for inserting one at a prompt. Pure.
//!
//! The text comes from a model, which may repeat what a program printed: images and HTML
//! stay text, a link is only an address shown, and a command is inserted only when it
//! cannot run by itself.

use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};

use crate::input::hidden;

/// Deepest quotes and lists read as such: what is nested deeper stays at this level.
const MAX_DEPTH: usize = 8;

/// The languages of a code block holding a command.
const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "fish", "shell"];

/// A block of an answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(Inline),
    Paragraph(Inline),
    Code(Code),
    /// A list, numbered from `start` when it is ordered; each item is blocks.
    List {
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    Quote(Vec<Block>),
    Rule,
}

/// A code block.
#[derive(Debug, Clone, PartialEq)]
pub struct Code {
    pub text: String,
    /// A command to insert: a shell block, received whole. A block still open may be
    /// only the beginning of a command.
    pub command: bool,
}

/// The text of a block, in runs of one style.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inline {
    pub spans: Vec<Span>,
}

impl Inline {
    /// The addresses of the links, in order, each once.
    pub fn links(&self) -> Vec<&str> {
        let mut links: Vec<&str> = Vec::new();
        for link in self.spans.iter().filter_map(|span| span.link.as_deref()) {
            if !links.contains(&link) {
                links.push(link);
            }
        }
        links
    }
}

/// A run of text of one style.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    /// The address of the link it belongs to.
    pub link: Option<String>,
}

/// Whether `address` may be opened in the browser: a web page, nothing else.
pub fn openable(address: &str) -> bool {
    let address = address.to_ascii_lowercase();
    address.starts_with("https://") || address.starts_with("http://")
}

/// Reads `markdown`, an answer or its beginning.
pub fn parse(markdown: &str) -> Vec<Block> {
    let mut reader = Reader {
        source: markdown,
        events: Parser::new(markdown)
            .into_offset_iter()
            .collect::<Vec<_>>()
            .into_iter(),
        bold: 0,
        italic: 0,
        link: None,
        images: Vec::new(),
    };
    reader.blocks(None, 0)
}

struct Reader<'a> {
    source: &'a str,
    events: std::vec::IntoIter<(Event<'a>, std::ops::Range<usize>)>,
    bold: usize,
    italic: usize,
    link: Option<String>,
    /// The addresses of the images being read, shown after their text.
    images: Vec<String>,
}

impl Reader<'_> {
    /// The blocks up to the end event `end`, or the end of the text.
    fn blocks(&mut self, end: Option<TagEnd>, depth: usize) -> Vec<Block> {
        let mut blocks = Vec::new();
        // The text outside any paragraph: a tight list item, or HTML.
        let mut loose = Inline::default();
        // Quotes and lists opened past the deepest level.
        let mut flattened = 0_usize;
        while let Some((event, range)) = self.events.next() {
            let block = match event {
                Event::End(TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item)
                    if flattened > 0 =>
                {
                    flattened -= 1;
                    continue;
                }
                Event::End(found) if Some(found) == end => break,
                Event::Start(Tag::BlockQuote(_) | Tag::List(_) | Tag::Item)
                    if depth >= MAX_DEPTH =>
                {
                    flattened += 1;
                    continue;
                }
                Event::Start(Tag::Paragraph) => Block::Paragraph(self.inline(TagEnd::Paragraph)),
                Event::Start(Tag::Heading { level, .. }) => {
                    Block::Heading(self.inline(TagEnd::Heading(level)))
                }
                Event::Start(Tag::CodeBlock(kind)) => Block::Code(self.code(&kind, range)),
                Event::Start(Tag::BlockQuote(kind)) => {
                    Block::Quote(self.blocks(Some(TagEnd::BlockQuote(kind)), depth + 1))
                }
                Event::Start(Tag::List(start)) => self.list(start, depth),
                Event::Rule => Block::Rule,
                event => {
                    self.span(&mut loose, event);
                    continue;
                }
            };
            push_loose(&mut blocks, &mut loose);
            blocks.push(block);
        }
        push_loose(&mut blocks, &mut loose);
        blocks
    }

    /// The text up to the end event `end`.
    fn inline(&mut self, end: TagEnd) -> Inline {
        let mut inline = Inline::default();
        while let Some((event, _)) = self.events.next() {
            if event == Event::End(end) {
                break;
            }
            self.span(&mut inline, event);
        }
        inline
    }

    /// The code block of `kind` written at `range`, up to its end.
    fn code(&mut self, kind: &CodeBlockKind<'_>, range: std::ops::Range<usize>) -> Code {
        let mut text = String::new();
        for (event, _) in self.events.by_ref() {
            match event {
                Event::End(TagEnd::CodeBlock) => break,
                Event::Text(part) => text.push_str(&part),
                _ => {}
            }
        }
        // The last line break ends the block, it adds no line.
        if text.ends_with('\n') {
            text.pop();
        }
        let command = match kind {
            CodeBlockKind::Fenced(info) => {
                let language = info
                    .split(|c: char| c.is_whitespace() || c == ',')
                    .next()
                    .unwrap_or_default();
                SHELLS
                    .iter()
                    .any(|shell| language.eq_ignore_ascii_case(shell))
                    && closed(&self.source[range])
                    && !text.trim().is_empty()
            }
            CodeBlockKind::Indented => false,
        };
        Code { text, command }
    }

    /// A list, up to its end.
    fn list(&mut self, start: Option<u64>, depth: usize) -> Block {
        let mut items = Vec::new();
        while let Some((event, _)) = self.events.next() {
            match event {
                Event::End(TagEnd::List(_)) => break,
                Event::Start(Tag::Item) => {
                    items.push(self.blocks(Some(TagEnd::Item), depth + 1));
                }
                _ => {}
            }
        }
        Block::List { start, items }
    }

    /// Adds to `inline` the text of `event`, or takes the style it opens or closes.
    fn span(&mut self, inline: &mut Inline, event: Event<'_>) {
        let mut code = false;
        let text = match event {
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => text.to_string(),
            Event::Code(text) => {
                code = true;
                text.to_string()
            }
            Event::SoftBreak => " ".to_owned(),
            Event::HardBreak => "\n".to_owned(),
            Event::Start(Tag::Strong) => {
                self.bold += 1;
                return;
            }
            Event::End(TagEnd::Strong) => {
                self.bold = self.bold.saturating_sub(1);
                return;
            }
            Event::Start(Tag::Emphasis) => {
                self.italic += 1;
                return;
            }
            Event::End(TagEnd::Emphasis) => {
                self.italic = self.italic.saturating_sub(1);
                return;
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                self.link = Some(dest_url.to_string());
                return;
            }
            Event::End(TagEnd::Link) => {
                self.link = None;
                return;
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                self.images.push(dest_url.to_string());
                "![".to_owned()
            }
            Event::End(TagEnd::Image) => match self.images.pop() {
                Some(address) => format!("]({address})"),
                None => return,
            },
            _ => return,
        };
        inline.spans.push(Span {
            text,
            bold: self.bold > 0,
            italic: self.italic > 0,
            code,
            link: self.link.clone(),
        });
    }
}

/// Moves the text gathered outside any paragraph to a paragraph of its own.
fn push_loose(blocks: &mut Vec<Block>, loose: &mut Inline) {
    if let Some(last) = loose.spans.last_mut() {
        last.text.truncate(last.text.trim_end_matches('\n').len());
    }
    if !loose.spans.is_empty() {
        blocks.push(Block::Paragraph(std::mem::take(loose)));
    }
}

/// Whether the fenced block written as `block` has its closing fence.
fn closed(block: &str) -> bool {
    let mut lines = block.trim_end().lines();
    let Some(opening) = lines.next() else {
        return false;
    };
    let Some(fence) = opening.chars().next() else {
        return false;
    };
    let length = opening.chars().take_while(|&c| c == fence).count();
    lines.next_back().is_some_and(|line| {
        // Inside a quote, the line keeps its marker.
        let line = line.trim_start_matches([' ', '>']);
        line.len() >= length && line.chars().all(|c| c == fence)
    })
}

/// What the shell of a pane can receive.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Prompt {
    /// The shell reads a command line, as told by its integration.
    pub editing: bool,
    /// The pane takes a paste as text, line breaks included.
    pub bracketed: bool,
    /// Its integration puts the typed line aside, so a command can run alone.
    pub runnable: bool,
}

/// Why a command cannot be inserted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The command does not read as it is: bidirectional or invisible characters.
    HiddenCharacter,
    NotAtPrompt,
    ControlCharacter,
    /// A line break would run the command.
    SeveralLines,
    /// The integration cannot put the typed line aside: it would run with the command.
    CannotKeepLine,
}

/// The text to paste to insert `command` at `prompt`, without running it.
pub fn insertion(command: &str, prompt: Prompt) -> Result<String, Refusal> {
    // First, so that the reason shown does not depend on the state of the shell.
    if !hidden::find(command).is_empty() {
        return Err(Refusal::HiddenCharacter);
    }
    if !prompt.editing {
        return Err(Refusal::NotAtPrompt);
    }
    let text = command.replace("\r\n", "\n");
    let text = text.trim_end_matches('\n');
    if text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(Refusal::ControlCharacter);
    }
    if text.contains('\n') && !prompt.bracketed {
        return Err(Refusal::SeveralLines);
    }
    Ok(text.to_owned())
}

/// The text to run at `prompt` as `command`, what is typed there being put aside: the
/// conditions of [`insertion`], and a shell able to do so.
pub fn execution(command: &str, prompt: Prompt) -> Result<String, Refusal> {
    let text = insertion(command, prompt)?;
    if !prompt.runnable {
        return Err(Refusal::CannotKeepLine);
    }
    Ok(text)
}

#[cfg(test)]
mod tests;
