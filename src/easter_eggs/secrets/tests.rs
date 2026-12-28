use super::*;
use crate::i18n::LANGS;

#[test]
fn find_matches_a_keyword_exactly_trimmed_and_ignoring_case() {
    assert_eq!(find("42"), Some(Secret::Answer));
    assert_eq!(find("marmotz"), Some(Secret::Author));
    assert_eq!(find("graphene"), Some(Secret::Graphene));
    assert_eq!(find("  MarmotZ "), Some(Secret::Author));
    assert_eq!(find("GRAPHENE"), Some(Secret::Graphene));
}

#[test]
fn find_ignores_partial_or_longer_queries() {
    for query in ["", "4", "graph", "422", "marmot", "graphenes", "4 2"] {
        assert_eq!(find(query), None, "{query:?}");
    }
}

#[test]
fn answer_url_is_a_wikipedia_page_in_every_language() {
    for lang in LANGS {
        let url = answer_url(lang);
        assert!(url.starts_with("https://"), "{lang:?}");
        assert!(url.contains("wikipedia.org/wiki/"), "{lang:?}");
    }
    assert!(answer_url(Lang::Fr).starts_with("https://fr."));
    assert!(answer_url(Lang::EnUs).starts_with("https://en."));
}
