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
    assert!(matches!(&doc.blocks[1], Block::List { start: Some(3), items } if items.len() == 2));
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
