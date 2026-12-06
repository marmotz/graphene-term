//! A page of the guide read into the blocks the help panel draws: headings,
//! paragraphs, lists, quotes, tables, code blocks and rules, their text in runs of one
//! style. Each run keeps the byte of the page its text starts at, as the search counts
//! them (`help::search`): the view highlights what the search found.

use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use super::search;

/// A page of the guide, read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    pub blocks: Vec<Block>,
    /// The addresses of the links, by their index in [`Span::link`].
    pub links: Vec<String>,
}

/// A block of a page.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// A heading of `level` (1 for `#`), with its anchor (`{#anchor}`) when it has one.
    Heading {
        level: u8,
        anchor: Option<String>,
        text: Inline,
    },
    Paragraph(Inline),
    /// A code block: its lines, in runs.
    Code(Inline),
    /// A list, numbered from `start` when it is ordered; each item is blocks.
    List {
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    Quote(Vec<Block>),
    /// A table: the cells of its header row, then of each row.
    Table {
        head: Vec<Inline>,
        rows: Vec<Vec<Inline>>,
    },
    Rule,
}

/// The text of a block, in runs of one style.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inline {
    pub spans: Vec<Span>,
}

impl Inline {
    /// The text, without its styles.
    pub fn text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }
}

/// A run of text of one style.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub style: Marks,
    /// The index of its link in [`Document::links`].
    pub link: Option<usize>,
    /// The byte of the page its first character stands for; the next characters follow
    /// it byte for byte, as the search counts them.
    pub source: usize,
}

impl Span {
    /// The bytes of the page the characters of the span stand for.
    pub fn bytes(&self) -> Range<usize> {
        self.source..self.source + self.text.len()
    }
}

/// The styles of a run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Marks {
    pub strong: bool,
    pub emphasis: bool,
    pub strike: bool,
    pub code: bool,
}

impl Document {
    /// Reads `markdown`, a page with its anchors (`guide::with_anchors`).
    pub fn parse(markdown: &str) -> Self {
        let mut reader = Reader {
            events: Parser::new_ext(markdown, search::parser_options())
                .into_offset_iter()
                .collect::<Vec<_>>()
                .into_iter(),
            links: Vec::new(),
            marks: Marks::default(),
            levels: Levels::default(),
            link: None,
        };
        let blocks = reader.blocks(&|_| false);
        Self {
            blocks,
            links: reader.links,
        }
    }

    /// Whether `block`, the first of a page, is the line of links to the page in the
    /// other languages: in the panel, the guide is in the language of the interface.
    pub fn is_language_line(&self, block: &Block) -> bool {
        let Block::Paragraph(inline) = block else {
            return false;
        };
        let mut links = inline.spans.iter().filter_map(|span| span.link).peekable();
        links.peek().is_some()
            && links.all(|link| {
                self.links
                    .get(link)
                    .is_some_and(|url| url.starts_with("../"))
            })
    }
}

/// How deep the styles are nested: `**a *b* c**` opens strong once, emphasis once.
#[derive(Debug, Default)]
struct Levels {
    strong: usize,
    emphasis: usize,
    strike: usize,
}

struct Reader<'a> {
    events: std::vec::IntoIter<(Event<'a>, Range<usize>)>,
    links: Vec<String>,
    marks: Marks,
    levels: Levels,
    link: Option<usize>,
}

impl Reader<'_> {
    /// The blocks up to the end event `stop` accepts, or the end of the page.
    fn blocks(&mut self, stop: &dyn Fn(&TagEnd) -> bool) -> Vec<Block> {
        let mut blocks = Vec::new();
        // The text of a tight list item, outside any paragraph.
        let mut loose = Inline::default();
        while let Some((event, range)) = self.events.next() {
            let block = match event {
                Event::End(end) if stop(&end) => break,
                Event::Start(Tag::Paragraph) => Block::Paragraph(self.inline(&TagEnd::Paragraph)),
                Event::Start(Tag::Heading { level, id, .. }) => Block::Heading {
                    level: level as u8,
                    anchor: id.map(|id| id.to_string()),
                    text: self.inline(&TagEnd::Heading(level)),
                },
                Event::Start(Tag::CodeBlock(_)) => Block::Code(self.code()),
                Event::Start(Tag::BlockQuote(_)) => {
                    Block::Quote(self.blocks(&|end| matches!(end, TagEnd::BlockQuote(_))))
                }
                Event::Start(Tag::List(start)) => self.list(start),
                Event::Start(Tag::Table(_)) => self.table(),
                Event::Rule => Block::Rule,
                event => {
                    self.span(&mut loose, event, range);
                    continue;
                }
            };
            if !loose.is_empty() {
                blocks.push(Block::Paragraph(std::mem::take(&mut loose)));
            }
            blocks.push(block);
        }
        if !loose.is_empty() {
            blocks.push(Block::Paragraph(loose));
        }
        blocks
    }

    /// The text up to the end event `end`.
    fn inline(&mut self, end: &TagEnd) -> Inline {
        let mut inline = Inline::default();
        while let Some((event, range)) = self.events.next() {
            if matches!(&event, Event::End(other) if other == end) {
                break;
            }
            self.span(&mut inline, event, range);
        }
        inline
    }

    /// The text of a code block, up to its end.
    fn code(&mut self) -> Inline {
        let code = Marks {
            code: true,
            ..Marks::default()
        };
        let mut inline = Inline::default();
        for (event, range) in self.events.by_ref() {
            match event {
                Event::End(TagEnd::CodeBlock) => break,
                Event::Text(text) => inline.spans.push(Span {
                    text: text.to_string(),
                    style: code,
                    link: None,
                    source: range.start,
                }),
                _ => {}
            }
        }
        // The last line break ends the block, it adds no line.
        if let Some(last) = inline.spans.last_mut()
            && last.text.ends_with('\n')
        {
            last.text.pop();
        }
        inline
    }

    /// A list, up to its end.
    fn list(&mut self, start: Option<u64>) -> Block {
        let mut items = Vec::new();
        while let Some((event, _)) = self.events.next() {
            match event {
                Event::End(TagEnd::List(_)) => break,
                Event::Start(Tag::Item) => {
                    items.push(self.blocks(&|end| matches!(end, TagEnd::Item)));
                }
                _ => {}
            }
        }
        Block::List { start, items }
    }

    /// A table, up to its end.
    fn table(&mut self) -> Block {
        let mut head = Vec::new();
        let mut rows: Vec<Vec<Inline>> = Vec::new();
        let mut in_head = false;
        while let Some((event, _)) = self.events.next() {
            match event {
                Event::End(TagEnd::Table) => break,
                Event::Start(Tag::TableHead) => in_head = true,
                Event::End(TagEnd::TableHead) => in_head = false,
                Event::Start(Tag::TableRow) => rows.push(Vec::new()),
                Event::Start(Tag::TableCell) => {
                    let cell = self.inline(&TagEnd::TableCell);
                    if in_head {
                        head.push(cell);
                    } else if let Some(row) = rows.last_mut() {
                        row.push(cell);
                    }
                }
                _ => {}
            }
        }
        Block::Table { head, rows }
    }

    /// Adds to `inline` the text of `event`, read at `range` of the page, or takes the
    /// style it opens or closes.
    fn span(&mut self, inline: &mut Inline, event: Event<'_>, range: Range<usize>) {
        let (text, marks) = match event {
            Event::Text(text) => (text.to_string(), self.marks),
            Event::Code(text) => (
                text.to_string(),
                Marks {
                    code: true,
                    ..self.marks
                },
            ),
            Event::SoftBreak => (" ".to_owned(), self.marks),
            Event::HardBreak => ("\n".to_owned(), self.marks),
            Event::Start(tag) => {
                self.open(tag);
                return;
            }
            Event::End(end) => {
                self.close(&end);
                return;
            }
            _ => return,
        };
        inline.spans.push(Span {
            text,
            style: marks,
            link: self.link,
            source: range.start,
        });
    }

    fn open(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Strong => self.levels.strong += 1,
            Tag::Emphasis => self.levels.emphasis += 1,
            Tag::Strikethrough => self.levels.strike += 1,
            Tag::Link { dest_url, .. } => {
                self.link = Some(self.links.len());
                self.links.push(dest_url.to_string());
            }
            _ => {}
        }
        self.update_marks();
    }

    fn close(&mut self, end: &TagEnd) {
        match end {
            TagEnd::Strong => self.levels.strong = self.levels.strong.saturating_sub(1),
            TagEnd::Emphasis => self.levels.emphasis = self.levels.emphasis.saturating_sub(1),
            TagEnd::Strikethrough => self.levels.strike = self.levels.strike.saturating_sub(1),
            TagEnd::Link => self.link = None,
            _ => {}
        }
        self.update_marks();
    }

    fn update_marks(&mut self) {
        self.marks = Marks {
            strong: self.levels.strong > 0,
            emphasis: self.levels.emphasis > 0,
            strike: self.levels.strike > 0,
            code: false,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::help::guide::{self, GuideLang};

    fn text(block: &Block) -> String {
        match block {
            Block::Heading { text, .. } | Block::Paragraph(text) | Block::Code(text) => text.text(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn headings_keep_their_level_and_anchor() {
        let doc = Document::parse("# Title {#title}\n\n## Part two {#part-two}\n\nText.");
        assert_eq!(
            doc.blocks[0],
            Block::Heading {
                level: 1,
                anchor: Some("title".to_owned()),
                text: Inline {
                    spans: vec![Span {
                        text: "Title".to_owned(),
                        style: Marks::default(),
                        link: None,
                        source: 2,
                    }]
                }
            }
        );
        assert!(
            matches!(&doc.blocks[1], Block::Heading { level: 2, anchor: Some(a), .. } if a == "part-two")
        );
        assert_eq!(text(&doc.blocks[2]), "Text.");
    }

    #[test]
    fn a_paragraph_keeps_its_styles_and_links() {
        let doc = Document::parse("Some **bold *both*** and `code`, [a link](page.md#x)\nnext.");
        let Block::Paragraph(inline) = &doc.blocks[0] else {
            panic!("{:?}", doc.blocks);
        };
        let find = |needle: &str| {
            inline
                .spans
                .iter()
                .find(|span| span.text == needle)
                .unwrap_or_else(|| panic!("{needle}: {inline:?}"))
        };
        assert!(find("bold ").style.strong && !find("bold ").style.emphasis);
        assert!(find("both").style.strong && find("both").style.emphasis);
        assert!(!find(" and ").style.strong);
        assert!(find("code").style.code);
        let link = find("a link");
        assert_eq!(doc.links[link.link.unwrap()], "page.md#x");
        assert_eq!(find("next.").link, None);
        // A line break inside the paragraph is a space.
        assert_eq!(inline.text(), "Some bold both and code, a link next.");
    }

    #[test]
    fn the_runs_start_at_the_byte_the_search_counts() {
        let markdown = "Run `code` and *more*";
        let doc = Document::parse(markdown);
        let Block::Paragraph(inline) = &doc.blocks[0] else {
            panic!();
        };
        for span in &inline.spans {
            let at = &markdown[span.bytes()];
            if span.style.code {
                // The bytes of inline code start with its backtick, as for the search.
                assert_eq!(span.source, markdown.find('`').unwrap());
            } else {
                assert_eq!(at, span.text);
            }
        }
    }

    #[test]
    fn lists_nest_and_tight_items_are_paragraphs() {
        let doc = Document::parse("- one\n  - inner\n- two\n\n3. three\n4. four\n");
        let Block::List { start, items } = &doc.blocks[0] else {
            panic!("{:?}", doc.blocks);
        };
        assert_eq!(*start, None);
        assert_eq!(items.len(), 2);
        assert_eq!(text(&items[0][0]), "one");
        assert!(matches!(&items[0][1], Block::List { items, .. } if items.len() == 1));
        assert!(
            matches!(&doc.blocks[1], Block::List { start: Some(3), items } if items.len() == 2)
        );
    }

    #[test]
    fn code_blocks_keep_their_lines() {
        let doc = Document::parse("```toml\n[font]\nsize = 14\n```\n\n    indented\n");
        assert_eq!(text(&doc.blocks[0]), "[font]\nsize = 14");
        assert_eq!(text(&doc.blocks[1]), "indented");
        let Block::Code(inline) = &doc.blocks[0] else {
            panic!();
        };
        assert!(inline.spans.iter().all(|span| span.style.code));
    }

    #[test]
    fn tables_quotes_and_rules() {
        let doc = Document::parse(
            "| Key | Effect |\n|---|---|\n| `a` | first |\n| b | [second](x.md) |\n\n> Note\n> more\n\n---\n",
        );
        let Block::Table { head, rows } = &doc.blocks[0] else {
            panic!("{:?}", doc.blocks);
        };
        assert_eq!(head.len(), 2);
        assert_eq!(head[1].text(), "Effect");
        assert_eq!(rows.len(), 2);
        assert!(rows[0][0].spans[0].style.code);
        assert_eq!(rows[1][1].spans[0].link, Some(0));
        let Block::Quote(quote) = &doc.blocks[1] else {
            panic!();
        };
        assert_eq!(text(&quote[0]), "Note more");
        assert_eq!(doc.blocks[2], Block::Rule);
    }

    #[test]
    fn the_line_of_the_other_languages_is_found() {
        let doc = Document::parse(
            "[Français](../fr/README.md) · [Español](../es/README.md)\n\n# Guide\n\nSee [the page](page.md).",
        );
        assert!(doc.is_language_line(&doc.blocks[0]));
        assert!(!doc.is_language_line(&doc.blocks[1]));
        assert!(!doc.is_language_line(&doc.blocks[2]));
        assert!(!doc.is_language_line(&Block::Paragraph(Inline::default())));
    }

    #[test]
    fn every_page_of_the_guide_reads_into_blocks() {
        for lang in GuideLang::ALL {
            for &(page, markdown) in lang.pages() {
                let doc = Document::parse(&guide::with_anchors(markdown));
                assert!(
                    matches!(
                        doc.blocks
                            .iter()
                            .find(|block| matches!(block, Block::Heading { .. })),
                        Some(Block::Heading { level: 1, .. })
                    ),
                    "{lang:?} {page}"
                );
                assert!(doc.is_language_line(&doc.blocks[0]), "{lang:?} {page}");
            }
        }
    }
}
