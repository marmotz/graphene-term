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
