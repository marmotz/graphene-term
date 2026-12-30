use super::*;
use crate::timeline::testing::*;

fn query(text: &str) -> Query {
    Query {
        text: text.to_owned(),
        ..Query::default()
    }
}

fn search(session: &Session, query: Query) -> Matches {
    let mut searcher = Searcher::new();
    searcher.set_query(query).expect("valid query");
    searcher.search(&session.timeline, &session.term)
}

/// Source and start (line, column) of each match.
fn starts(matches: &Matches) -> Vec<(RowSource, i32, usize)> {
    matches
        .list
        .iter()
        .map(|m| (m.source, m.range.start().line.0, m.range.start().column.0))
        .collect()
}

/// Finished blocks `ls` (ok), `false` (fails), then a prompt being edited.
fn blocks() -> Session {
    let mut session = Session::new(100);
    session.command("ls", &["foo", "bar"], 0);
    session.command("false", &["foo failed"], 1);
    session.feed(&format!("{}$ foo", prompt()));
    session
}

#[test]
fn a_pattern_anchored_at_the_start_is_found_on_every_line() {
    let mut session = Session::new(100);
    session.feed("building\r\nDeployed a\r\nb\r\nDeployed c\r\n");
    let anchored = Query {
        regex: true,
        ..query("^Deployed")
    };
    assert_eq!(
        starts(&search(&session, anchored)),
        [(RowSource::Live, 1, 0), (RowSource::Live, 3, 0)]
    );
}

#[test]
fn a_wide_character_ending_a_line_is_found_once() {
    let mut session = Session::sized(4, 3, 100);
    session.feed("ab中\r\ncd\r\n");
    assert_eq!(starts(&search(&session, query("中"))).len(), 1);
}

#[test]
fn escape_makes_the_metacharacters_literal() {
    assert_eq!(escape("a.b*(c)"), r"a\.b\*\(c\)");
    let mut session = Session::new(100);
    session.feed("a.b axb\r\n");
    let matches = search(&session, query("a.b"));
    assert_eq!(starts(&matches), [(RowSource::Live, 0, 0)]);

    let regex = Query {
        regex: true,
        ..query("a.b")
    };
    assert_eq!(search(&session, regex).list.len(), 2);
}

#[test]
fn case_follows_the_toggle_not_the_text() {
    let mut session = Session::new(100);
    session.feed("Foo foo\r\n");
    // Insensitive even with an upper case letter in the text.
    assert_eq!(search(&session, query("Foo")).list.len(), 2);
    let sensitive = |text: &str| Query {
        case_sensitive: true,
        ..query(text)
    };
    assert_eq!(
        starts(&search(&session, sensitive("foo"))),
        [(RowSource::Live, 0, 4)]
    );
    assert_eq!(
        starts(&search(&session, sensitive("Foo"))),
        [(RowSource::Live, 0, 0)]
    );
}

#[test]
fn invalid_regex_is_an_error_and_finds_nothing() {
    let mut session = Session::new(100);
    session.feed("a(b\r\n");
    let mut searcher = Searcher::new();
    let invalid = Query {
        regex: true,
        ..query("a(b")
    };
    assert_eq!(searcher.set_query(invalid.clone()), Err(InvalidRegex));
    assert_eq!(searcher.set_query(invalid), Err(InvalidRegex));
    assert!(
        searcher
            .search(&session.timeline, &session.term)
            .list
            .is_empty()
    );
    // The same text, literal, is valid.
    assert_eq!(searcher.set_query(query("a(b")), Ok(()));
    assert_eq!(
        searcher.search(&session.timeline, &session.term).list.len(),
        1
    );
}

#[test]
fn empty_text_finds_nothing() {
    let mut session = Session::new(100);
    session.feed("abc\r\n");
    assert_eq!(search(&session, query("")), Matches::default());
}

#[test]
fn whole_word_handles_accents_and_wrapped_lines() {
    let mut session = Session::new(100);
    // "déjà" is a word; "jà" inside it is not. The 20 columns wrap "xxxx...cat"
    // so that "cat" starts a wrapped line glued to the x before it.
    session.feed("déjà jà\r\n");
    session.feed(&format!("{}cat dog_cat cat\r\n", "x".repeat(20)));
    let whole = |text: &str| Query {
        whole_word: true,
        ..query(text)
    };
    assert_eq!(
        starts(&search(&session, whole("jà"))),
        [(RowSource::Live, 0, 5)]
    );
    assert_eq!(
        starts(&search(&session, whole("déjà"))),
        [(RowSource::Live, 0, 0)]
    );
    // The first "cat" follows the x of the wrapped line, the second an underscore.
    assert_eq!(
        starts(&search(&session, whole("cat"))),
        [(RowSource::Live, 2, 12)]
    );
    assert_eq!(search(&session, query("cat")).list.len(), 3);
}

#[test]
fn grids_are_searched_top_to_bottom_without_the_edited_prompt() {
    let session = blocks();
    let matches = search(&session, query("foo"));
    assert_eq!(
        starts(&matches),
        [
            (RowSource::Output(BlockId(0)), 0, 0),
            (RowSource::Output(BlockId(1)), 0, 0),
        ]
    );
    assert_eq!(matches.list[1].block, BlockId(1));
}

#[test]
fn without_shell_integration_the_live_grid_holds_everything() {
    let mut session = Session::new(100);
    for line in 0..8 {
        session.feed(&format!("$ echo {line}\r\nout {line}\r\n"));
    }
    assert!(!filters_available(&session.timeline));
    let matches = search(&session, query("out"));
    assert_eq!(matches.list.len(), 8);
    // Lines from the top of the history: the first output is on line 1.
    assert_eq!(
        *matches.list[0].range.start(),
        Point::new(Line(1), Column(0))
    );
    let history = session.term.grid().history_size() as i32;
    assert_eq!(
        *matches.list[0].grid_range(&session.term).start(),
        Point::new(Line(1 - history), Column(0))
    );
}

#[test]
fn running_output_is_searched() {
    let mut session = Session::new(100);
    session.command("ls", &["foo"], 0);
    session.feed(&format!("$ make\r\n{}foo building", start("make")));
    assert!(filters_available(&session.timeline));
    let matches = search(&session, query("foo"));
    assert_eq!(
        starts(&matches),
        [
            (RowSource::Output(BlockId(0)), 0, 0),
            (RowSource::Live, 0, 0),
        ]
    );
    assert_eq!(matches.list[1].block, BlockId(1));
    let output = Query {
        zone: Zone::Output,
        ..query("foo")
    };
    assert_eq!(search(&session, output).list.len(), 2);
}

#[test]
fn zone_filters_headers_and_outputs() {
    let mut session = Session::new(100);
    session.command("cat ls", &["ls"], 0);
    let zone = |zone| Query {
        zone,
        ..query("ls")
    };
    assert_eq!(
        starts(&search(&session, zone(Zone::Command))),
        [(RowSource::Header(BlockId(0)), 0, 6)]
    );
    assert_eq!(
        starts(&search(&session, zone(Zone::Output))),
        [(RowSource::Output(BlockId(0)), 0, 0)]
    );
    assert_eq!(search(&session, zone(Zone::Both)).list.len(), 2);
}

#[test]
fn command_part_leaves_the_prompt_out() {
    let mut session = Session::new(100);
    // The prompt holds "ls" too.
    session.command("ls", &[], 0);
    session.feed(&format!("ls@host$ ls\r\n{}{}", start("ls"), end(0)));
    let command = Query {
        zone: Zone::Command,
        ..query("ls")
    };
    assert_eq!(
        starts(&search(&session, command)),
        [
            (RowSource::Header(BlockId(0)), 0, 2),
            (RowSource::Header(BlockId(1)), 0, 9),
        ]
    );
}

#[test]
fn command_part_falls_back_to_the_whole_header() {
    let mut session = Session::new(100);
    // No command sent by the hook.
    session.command("", &[], 0);
    // A command not found in the header.
    session.feed(&format!("$ gs\r\n{}{}", start("git status"), end(0)));
    let command = |text: &str| Query {
        zone: Zone::Command,
        ..query(text)
    };
    assert_eq!(
        starts(&search(&session, command("$"))),
        [
            (RowSource::Header(BlockId(0)), 0, 0),
            (RowSource::Header(BlockId(1)), 0, 0),
        ]
    );
}

#[test]
fn command_part_covers_a_multiline_command() {
    let mut session = Session::new(100);
    let command = "echo a \\\nb";
    session.feed(&format!(
        "$ echo a \\\r\n> b\r\n{}{}",
        start(command),
        end(0)
    ));
    let query = |text: &str| Query {
        zone: Zone::Command,
        ..query(text)
    };
    // The second line, after its own prompt, is part of the command.
    assert_eq!(
        starts(&search(&session, query("b"))),
        [(RowSource::Header(BlockId(0)), 1, 2)]
    );
    assert!(search(&session, query("$")).list.is_empty());
    assert_eq!(search(&session, query(">")).list.len(), 1);
}

#[test]
fn status_filter_keeps_finished_blocks_by_status() {
    let mut session = blocks();
    session.feed(&format!(" bar\r\n{}foo", start("foo bar")));
    let status = |status| Query {
        status,
        ..query("foo")
    };
    assert_eq!(
        starts(&search(&session, status(StatusFilter::Success))),
        [(RowSource::Output(BlockId(0)), 0, 0)]
    );
    assert_eq!(
        starts(&search(&session, status(StatusFilter::Failure))),
        [(RowSource::Output(BlockId(1)), 0, 0)]
    );
    // The running block is in with every status.
    let all = search(&session, status(StatusFilter::All));
    assert_eq!(all.list.len(), 4);
    assert_eq!(all.list[2].source, RowSource::Header(BlockId(2)));
    assert_eq!(all.list[3].source, RowSource::Live);
}

#[test]
fn cancelled_and_empty_blocks_are_left_out_by_a_status_filter() {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ foo\r\n{}{}$ ", prompt(), cancel(), prompt()));
    assert_eq!(session.timeline.blocks()[0].status, Status::Cancelled);
    assert_eq!(search(&session, query("foo")).list.len(), 1);
    let success = Query {
        status: StatusFilter::Success,
        ..query("foo")
    };
    assert!(search(&session, success).list.is_empty());
}

#[test]
fn collection_stops_at_the_cap_keeping_the_most_recent() {
    let mut session = Session::sized(200, 5, CAP);
    session.command("old", &["x"], 0);
    let line = "x ".repeat(100);
    session.feed(&format!("$ new\r\n{}", start("new")));
    for _ in 0..CAP / 100 + 1 {
        session.feed(&format!("{line}\r\n"));
    }
    let matches = search(&session, query("x"));
    assert!(matches.capped);
    assert_eq!(matches.list.len(), CAP);
    assert!(matches.list.iter().all(|m| m.source == RowSource::Live));
    // The oldest live line (line 0) is the one left out.
    assert_eq!(matches.list[0].range.start().line, Line(1));
}

#[test]
fn under_the_cap_nothing_is_left_out() {
    let session = blocks();
    assert!(!search(&session, query("foo")).capped);
}

#[test]
fn navigation_numbers_from_the_bottom_and_wraps() {
    assert_eq!(number(2, 3), 1);
    assert_eq!(number(0, 3), 3);
    assert_eq!(older(2, 3), 1);
    assert_eq!(older(0, 3), 2);
    assert_eq!(newer(1, 3), 2);
    assert_eq!(newer(2, 3), 0);
    assert_eq!(older(0, 1), 0);
    assert_eq!(newer(0, 1), 0);
}

#[test]
fn initial_match_is_the_most_recent_above_the_view_bottom() {
    let session = blocks();
    let matches = search(&session, query("foo")).list;
    let first_block = |m: &Match| m.block == BlockId(0);
    assert_eq!(initial(&matches, first_block), Some(0));
    assert_eq!(initial(&matches, |_| false), Some(1));
    assert_eq!(initial(&[], |_| true), None);
}

#[test]
fn current_match_is_kept_when_output_arrives() {
    let mut session = Session::new(100);
    session.feed(&format!("$ tail\r\n{}foo 1\r\nfoo 2\r\n", start("tail")));
    let mut searcher = Searcher::new();
    searcher.set_query(query("foo")).unwrap();
    let before = searcher.search(&session.timeline, &session.term).list;
    let current = before[0].clone();

    // Enough output to scroll the first match into the history.
    session.feed("foo 3\r\nfoo 4\r\nfoo 5\r\nfoo 6\r\n");
    let after = searcher.search(&session.timeline, &session.term).list;
    assert_eq!(after.len(), 6);
    assert_eq!(retain(&current, &after), Some(0));
    assert_eq!(after[0], current);

    // Gone: the next one going to the oldest, the most recent when none is older.
    let gone = Match {
        range: Point::new(Line(1), Column(3))..=Point::new(Line(1), Column(5)),
        ..current.clone()
    };
    assert_eq!(retain(&gone, &after), Some(1));
    let oldest = Match {
        block: BlockId(0),
        source: RowSource::Header(BlockId(0)),
        ..current
    };
    assert_eq!(retain(&oldest, &after), Some(5));
    assert_eq!(retain(&gone, &[]), None);
}

#[test]
fn frozen_matches_come_from_the_cache_until_the_columns_change() {
    let mut session = Session::new(100);
    session.command("echo", &["0123456789abcdefghij0123456789"], 0);
    let mut searcher = Searcher::new();
    searcher.set_query(query("a")).unwrap();
    let wide = searcher.search(&session.timeline, &session.term).list;
    assert_eq!(
        starts(&Matches {
            list: wide,
            capped: false
        }),
        [(RowSource::Output(BlockId(0)), 0, 10)]
    );

    session.timeline.reflow(BlockId(0), 10);
    let narrow = searcher.search(&session.timeline, &session.term).list;
    assert_eq!(narrow[0].range.start(), &Point::new(Line(1), Column(0)));
}

#[test]
fn evicted_blocks_leave_the_cache() {
    let mut session = Session::new(6);
    let mut searcher = Searcher::new();
    searcher.set_query(query("x")).unwrap();
    session.command("a", &["x"], 0);
    searcher.search(&session.timeline, &session.term);
    assert!(searcher.cache.contains_key(&(BlockId(0), Part::Output)));
    for name in ["b", "c", "d"] {
        session.command(name, &["x"], 0);
    }
    searcher.search(&session.timeline, &session.term);
    assert!(!searcher.cache.keys().any(|(id, _)| *id == BlockId(0)));
}

#[test]
fn alternate_screen_finds_nothing() {
    let mut session = Session::new(100);
    session.command("ls", &["foo"], 0);
    session.feed("\x1b[?1049hfoo");
    assert!(search(&session, query("foo")).list.is_empty());
}

/// The rows of the matches of `text`: their block and source.
fn found_in(session: &Session, text: &str) -> Vec<(BlockId, RowSource)> {
    search(session, query(text))
        .list
        .iter()
        .map(|m| (m.block, m.source))
        .collect()
}

#[test]
fn a_frozen_view_is_searched_without_what_came_after() {
    let mut session = Session::sized(20, 10, 100);
    session.command("a", &["needle 1"], 0);
    session.feed(&format!("$ make\r\n{}needle 2\r\n", start("make")));
    let id = session.timeline.current().id;
    session.timeline.freeze_view(&session.term);
    let before = found_in(&session, "needle");
    assert_eq!(
        before,
        [
            (BlockId(0), RowSource::Output(BlockId(0))),
            (id, RowSource::Live)
        ]
    );

    // The running command goes on, ends, and others follow.
    session.feed("needle 3\r\n");
    session.feed(&end(0));
    session.command("needle", &["needle 4"], 0);
    session.feed("needle 5\r\n");
    assert_eq!(found_in(&session, "needle"), before);

    session.timeline.unfreeze_view();
    assert!(found_in(&session, "needle").len() > before.len());
}

#[test]
fn a_frozen_view_of_a_full_screen_program_is_not_searched() {
    let mut session = Session::sized(20, 10, 100);
    session.command("a", &["needle"], 0);
    session.feed("\x1b[?1049h");
    session.timeline.freeze_view(&session.term);
    session.feed("\x1b[?1049l");
    assert!(found_in(&session, "needle").is_empty());
}
