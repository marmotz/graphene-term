//! Full-text search of the guide: the pages of a language read once into their text,
//! as the Markdown view shows it, and searched without regard to case or accents.
//!
//! A match is given as bytes of the page with its anchors (`guide::with_anchors`), the
//! text the view is given: the view highlights them.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use unicode_normalization::char::{decompose_canonical, is_combining_mark};

use super::guide::{self, GuideLang};

/// `text` as the search compares it: lowercase, without accents.
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars() {
        fold_char(c, |c| folded.push(c));
    }
    folded
}

/// Gives `push` the characters `c` is compared as: lowercase, its accents dropped.
fn fold_char(c: char, mut push: impl FnMut(char)) {
    for lower in c.to_lowercase() {
        decompose_canonical(lower, |part| {
            if !is_combining_mark(part) {
                push(part);
            }
        });
    }
}

/// A run of text shown in one block (a paragraph, a heading, a cell, a code block):
/// its folded characters, each with the bytes of the page it comes from.
type Run = Vec<(char, Range<usize>)>;

/// A section of a page: the text under a heading, up to the next one.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Section {
    /// The text of its heading; empty before the first heading.
    title: String,
    /// The anchor of its heading, `None` before the first heading.
    anchor: Option<String>,
}

/// A page read for the search.
#[derive(Debug, Clone)]
struct PageIndex {
    page: &'static str,
    /// The text of its first top-level heading, or its file name.
    title: String,
    sections: Vec<Section>,
    /// The runs of text, each with the index of its section.
    runs: Vec<(usize, Run)>,
}

/// The options the Markdown view parses a page with (`markdown::Document::parse`, the
/// anchors of the headings read): the search sees the blocks it shows.
pub(super) fn parser_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_DEFINITION_LIST
        | Options::ENABLE_HEADING_ATTRIBUTES
}

/// Whether `tag` lies inside a run of text: a style or a link does not break it.
fn inline(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. }
    )
}

/// Whether the end `tag` lies inside a run of text, as [`inline`].
fn inline_end(tag: &TagEnd) -> bool {
    matches!(
        tag,
        TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link | TagEnd::Image
    )
}

impl PageIndex {
    /// Reads `markdown`, the page `page` with its anchors, as the view parses it.
    fn new(page: &'static str, markdown: &str) -> Self {
        let mut index = PageIndex {
            page,
            title: String::new(),
            sections: vec![Section {
                title: String::new(),
                anchor: None,
            }],
            runs: Vec::new(),
        };
        let mut run = Run::new();
        let mut heading: Option<String> = None;
        for (event, range) in Parser::new_ext(markdown, parser_options()).into_offset_iter() {
            match event {
                Event::Text(text) | Event::Code(text) => {
                    if let Some(title) = heading.as_mut() {
                        title.push_str(&text);
                    }
                    Self::push(&mut run, &text, &range);
                }
                Event::SoftBreak | Event::HardBreak => {
                    run.push((' ', range));
                    if let Some(title) = heading.as_mut() {
                        title.push(' ');
                    }
                }
                Event::Start(tag) if inline(&tag) => {}
                Event::End(tag) if inline_end(&tag) => {}
                Event::Start(Tag::Heading { id, .. }) => {
                    index.flush(&mut run);
                    index.sections.push(Section {
                        title: String::new(),
                        anchor: id.map(|id| id.to_string()),
                    });
                    heading = Some(String::new());
                }
                Event::End(TagEnd::Heading(level)) => {
                    index.flush(&mut run);
                    let title = heading.take().unwrap_or_default();
                    if level == pulldown_cmark::HeadingLevel::H1 && index.title.is_empty() {
                        index.title.clone_from(&title);
                    }
                    if let Some(section) = index.sections.last_mut() {
                        section.title = title;
                    }
                }
                _ => index.flush(&mut run),
            }
        }
        index.flush(&mut run);
        if index.title.is_empty() {
            index.title = page.to_owned();
        }
        index
    }

    /// Adds `text`, shown for the bytes `range` of `markdown`, to `run`. Each character
    /// is placed at its offset in `text` from the start of `range`, as the view places
    /// the matches it highlights: the bytes of inline code start with its backtick, and
    /// the view still highlights the code itself.
    fn push(run: &mut Run, text: &str, range: &Range<usize>) {
        for (offset, c) in text.char_indices() {
            let start = range.start + offset;
            let span = start..start + c.len_utf8();
            fold_char(c, |folded| run.push((folded, span.clone())));
        }
    }

    /// Ends `run`: it belongs to the section being read.
    fn flush(&mut self, run: &mut Run) {
        if !run.is_empty() {
            self.runs
                .push((self.sections.len() - 1, std::mem::take(run)));
        }
    }

    /// The matches of `query`, folded, by section: the index of the section and the
    /// bytes of the match, in the order of the page.
    fn find(&self, query: &[char]) -> Vec<(usize, Range<usize>)> {
        let mut found = Vec::new();
        if query.is_empty() {
            return found;
        }
        for (section, run) in &self.runs {
            let mut start = 0;
            while start + query.len() <= run.len() {
                let candidate = &run[start..start + query.len()];
                if candidate.iter().map(|(c, _)| c).eq(query.iter()) {
                    let first = &candidate[0].1;
                    let last = &candidate[query.len() - 1].1;
                    found.push((*section, first.start..last.end.max(first.start)));
                    start += query.len();
                } else {
                    start += 1;
                }
            }
        }
        found
    }
}

/// The sections of the guide where a search found its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The file of the page.
    pub page: &'static str,
    /// The title of the page.
    pub page_title: String,
    /// The text of the heading of the section; empty before the first heading.
    pub section: String,
    /// The anchor of the heading, `None` before the first heading.
    pub anchor: Option<String>,
    /// The matches in the section, as bytes of the page with its anchors.
    pub ranges: Vec<Range<usize>>,
    /// The index of the section in its page.
    index: usize,
}

/// The pages of a language of the guide, read for the search.
#[derive(Debug, Clone)]
pub struct GuideIndex {
    pages: Vec<PageIndex>,
}

impl GuideIndex {
    /// Reads the pages of `lang`.
    pub fn new(lang: GuideLang) -> Self {
        let pages = lang
            .pages()
            .iter()
            .map(|&(page, markdown)| PageIndex::new(page, &guide::with_anchors(markdown)))
            .collect();
        Self { pages }
    }

    /// The sections where `query` is found, case and accents aside, in the order of
    /// the guide. Nothing for a query of spaces only.
    pub fn search(&self, query: &str) -> Vec<Hit> {
        let query: Vec<char> = fold(query.trim()).chars().collect();
        let mut hits: Vec<Hit> = Vec::new();
        for page in &self.pages {
            for (section, range) in page.find(&query) {
                let last = hits
                    .last_mut()
                    .filter(|hit| hit.page == page.page && hit.index == section);
                match last {
                    Some(hit) => hit.ranges.push(range),
                    None => {
                        let Section { title, anchor } = page.sections[section].clone();
                        hits.push(Hit {
                            page: page.page,
                            page_title: page.title.clone(),
                            section: title,
                            anchor,
                            ranges: vec![range],
                            index: section,
                        });
                    }
                }
            }
        }
        hits
    }
}

#[cfg(test)]
mod tests;
