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

/// The options the Markdown view parses a page with (`egui_commonmark`'s
/// `parser_options`, the anchors of the headings read): the search sees the blocks it
/// shows.
fn parser_options() -> Options {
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
mod tests {
    use super::*;

    fn index(markdown: &str) -> GuideIndex {
        GuideIndex {
            pages: vec![PageIndex::new("page.md", &guide::with_anchors(markdown))],
        }
    }

    /// The text of each match of `hit` in `markdown` with its anchors.
    fn matched(markdown: &str, hit: &Hit) -> Vec<String> {
        let markdown = guide::with_anchors(markdown);
        hit.ranges
            .iter()
            .map(|range| markdown[range.clone()].to_owned())
            .collect()
    }

    #[test]
    fn folding_drops_the_case_and_the_accents() {
        assert_eq!(fold("Éléphant"), "elephant");
        assert_eq!(fold("ÇA GÈRE"), "ca gere");
        assert_eq!(fold("Straße"), "straße");
        assert_eq!(fold("naïve façade"), "naive facade");
    }

    #[test]
    fn the_search_ignores_case_and_accents_both_ways() {
        let markdown = "# Titre\n\nLe Panneau d'aide s'ouvre à droite.\n";
        let guide = index(markdown);
        for query in ["panneau", "PANNEAU", "a droite", "À DROITE"] {
            let hits = guide.search(query);
            assert_eq!(hits.len(), 1, "{query}");
        }
        let hits = guide.search("a droite");
        assert_eq!(matched(markdown, &hits[0]), ["à droite"]);
        let accented = index("# T\n\nCafe\n").search("café");
        assert_eq!(accented.len(), 1);
        let plain = index("# T\n\nCafé\n").search("cafe");
        assert_eq!(plain.len(), 1);
    }

    #[test]
    fn a_match_belongs_to_the_heading_above_it() {
        let markdown = "# Guide\n\nIntro text.\n\n## Fonts\n\nPick a font.\n\n### Size\n\nThe font size.\n\n## Colors\n\nNo match here.\n";
        let hits = index(markdown).search("font");
        let sections: Vec<_> = hits
            .iter()
            .map(|hit| {
                (
                    hit.section.as_str(),
                    hit.anchor.as_deref(),
                    hit.ranges.len(),
                )
            })
            .collect();
        assert_eq!(
            sections,
            [("Fonts", Some("fonts"), 2), ("Size", Some("size"), 1)]
        );
        assert!(hits.iter().all(|hit| hit.page_title == "Guide"));
    }

    #[test]
    fn code_blocks_and_inline_code_are_searched() {
        let markdown = "# Config\n\n## Keys\n\nSet `font_size` in:\n\n```toml\n[font]\nfamily = \"Fira Code\"\n```\n";
        let index = index(markdown);
        let hits = index.search("font_size");
        assert_eq!(hits.len(), 1);
        // Placed from the backtick that opens the code, as the view does.
        let code = guide::with_anchors(markdown).find("`font_size`").unwrap();
        assert_eq!(hits[0].ranges, vec![code..code + "font_size".len()]);
        let hits = index.search("fira code");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].anchor.as_deref(), Some("keys"));
        assert_eq!(matched(markdown, &hits[0]), ["Fira Code"]);
    }

    #[test]
    fn a_match_runs_across_styles_and_line_breaks_but_not_across_blocks() {
        let markdown = "# T\n\nPress **Ctrl** then\nEnter.\n\nEnd one.\n\nTwo starts.\n";
        let index = index(markdown);
        assert_eq!(index.search("ctrl then enter").len(), 1);
        assert!(index.search("one. two").is_empty());
    }

    #[test]
    fn heading_text_is_searched_and_the_anchor_is_never_matched() {
        let markdown = "# Guide\n\n## Quick terminal\n\nText.\n";
        let index = index(markdown);
        let hits = index.search("quick terminal");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].section, "Quick terminal");
        // The anchor added to the heading is not shown, nor searched.
        assert!(index.search("quick-terminal").is_empty());
    }

    #[test]
    fn an_empty_query_finds_nothing() {
        let index = index("# T\n\nText.\n");
        assert!(index.search("").is_empty());
        assert!(index.search("   ").is_empty());
    }

    #[test]
    fn a_match_after_an_escape_falls_on_its_text() {
        // The parser gives the escaped `|` its own text: what follows keeps its bytes.
        let markdown = "# T\n\nA \\| pipe.\n";
        let hits = index(markdown).search("pipe");
        assert_eq!(hits.len(), 1);
        assert_eq!(matched(markdown, &hits[0]), ["pipe"]);
        assert_eq!(index(markdown).search("a | pipe").len(), 1);
    }

    #[test]
    fn every_language_of_the_guide_is_searched() {
        for lang in GuideLang::ALL {
            let index = GuideIndex::new(lang);
            assert_eq!(index.pages.len(), lang.pages().len());
            let hits = index.search("graphene");
            assert!(!hits.is_empty(), "{lang:?}");
            assert!(hits.iter().all(|hit| !hit.page_title.is_empty()));
        }
    }
}
