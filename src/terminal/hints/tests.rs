use super::*;
use crate::renderer::frame::redact::FrameText;
use crate::theme::palette::Palette;
use crate::timeline::block_selection::BlockSelection;
use crate::timeline::testing::{Session, start};
use crate::timeline::view;

const LINES: usize = 20;

fn session(columns: usize) -> Session {
    Session::sized(columns, LINES, 1000)
}

/// The targets without the paths.
fn targets<L>(
    timeline: &Timeline,
    live: &Term<L>,
    rows: &[ViewRow],
    patterns: &[HintPattern],
) -> Vec<Target> {
    detect(timeline, live, rows, patterns, |_, _| Vec::new()).targets(&[])
}

fn found_with(session: &Session, lines: usize, patterns: &[HintPattern]) -> Vec<Target> {
    let rows = view::rows(&session.timeline, &session.term, lines);
    targets(&session.timeline, &session.term, &rows, patterns)
}

fn found(session: &Session) -> Vec<Target> {
    found_with(session, LINES, &[])
}

fn texts(targets: &[Target]) -> Vec<&str> {
    targets.iter().map(|t| t.text.as_str()).collect()
}

/// Text and kind of the targets of one line of output.
fn line(text: &str) -> Vec<(String, Kind)> {
    let mut session = session(120);
    session.feed(&format!("{text}\r\n"));
    found(&session)
        .into_iter()
        .map(|t| (t.text, t.kind))
        .collect()
}

fn one(text: &str, kind: Kind) -> Vec<(String, Kind)> {
    vec![(text.to_owned(), kind)]
}

fn pattern(name: &str, regex: &str) -> HintPattern {
    HintPattern {
        name: name.to_owned(),
        regex: regex.to_owned(),
    }
}

#[test]
fn urls_are_trimmed_like_links() {
    assert_eq!(
        line("see (https://example.com/a)."),
        one("https://example.com/a", Kind::Url)
    );
    assert_eq!(line("see https://."), []);
}

#[test]
fn osc8_links_keep_their_uri_and_shown_text() {
    let kind = Kind::Explicit {
        uri: "https://example.com".to_owned(),
    };
    assert_eq!(
        line("a \x1b]8;;https://example.com\x1b\\the docs\x1b]8;;\x1b\\ b"),
        one("the docs", kind.clone())
    );
    // Over a URL of the same length, the OSC 8 link wins.
    assert_eq!(
        line("\x1b]8;;https://example.com\x1b\\http://x.io\x1b]8;;\x1b\\"),
        one("http://x.io", kind)
    );
}

#[test]
fn identifiers_and_numbers_are_whole_words() {
    let uuid = "123e4567-E89B-12d3-a456-426614174000";
    assert_eq!(line(uuid), one(uuid, Kind::Uuid));
    assert_eq!(line("commit 1a2b3c4."), one("1a2b3c4", Kind::Hash));
    assert_eq!(line("pid 4242,"), one("4242", Kind::Number));
    // A hash needs a letter.
    assert_eq!(line("1234567"), one("1234567", Kind::Number));
    assert_eq!(line("defaced"), one("defaced", Kind::Hash));
    assert_eq!(line("xyz4242 x1a2b3c4 1a2b3c4_ 123 1A2B3C4"), []);
    // Longer than a hash: none of its pieces is one.
    assert_eq!(line(&"a1".repeat(25)), []);
}

#[test]
fn ipv4_numbers_are_bytes() {
    assert_eq!(line("at 192.168.0.1."), one("192.168.0.1", Kind::Ip));
    assert_eq!(line("10.0.0.255:8080"), one("10.0.0.255:8080", Kind::Ip));
    assert_eq!(line("10.0.0.256"), []);
}

#[test]
fn ipv6_addresses_are_parsed() {
    for address in ["::1", "fe80::1", "2001:db8::", "::ffff:10.0.0.1"] {
        assert_eq!(line(&format!("at {address} up")), one(address, Kind::Ip));
    }
    assert_eq!(line("::1: refused"), one("::1", Kind::Ip));
    assert_eq!(line("12:30:45 aa:bb:cc:dd:ee:ff std::vector a :: b"), []);
}

#[test]
fn user_patterns_win_over_the_identifiers_in_their_order() {
    let mut session = session(80);
    session.feed("JIRA-1234 deadbeef1\r\n");
    let patterns = [
        pattern("ticket", "[A-Z]+-[0-9]+"),
        pattern("other", "[A-Z]+-[0-9]+"),
        pattern("dead", "deadbeef1"),
    ];
    let kinds: Vec<Kind> = found_with(&session, LINES, &patterns)
        .into_iter()
        .map(|t| t.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            Kind::Pattern("ticket".to_owned()),
            Kind::Pattern("dead".to_owned())
        ]
    );
}

#[test]
fn the_longest_of_overlapping_targets_wins() {
    assert_eq!(
        line("http://10.0.0.1/1234567a"),
        one("http://10.0.0.1/1234567a", Kind::Url)
    );
    let mut session = session(80);
    session.feed("id-4242\r\n");
    let patterns = [pattern("short", "id-4")];
    assert_eq!(texts(&found_with(&session, LINES, &patterns)), ["id-4"]);
    let patterns = [pattern("long", "id-[0-9]+")];
    assert_eq!(texts(&found_with(&session, LINES, &patterns)), ["id-4242"]);
}

#[test]
fn frozen_blocks_and_the_live_grid_are_scanned() {
    let mut session = session(40);
    session.command("echo 1111", &["2222"], 0);
    session.feed(&format!("$ tail 3333\r\n{}4444\r\n", start("tail 3333")));
    let targets = found(&session);
    assert_eq!(texts(&targets), ["1111", "2222", "3333", "4444"]);
    assert!(matches!(targets[0].source, RowSource::Header(_)));
    assert!(matches!(targets[1].source, RowSource::Output(_)));
    assert_eq!(targets[3].source, RowSource::Live);
}

#[test]
fn only_the_visible_lines_are_scanned() {
    let mut session = session(40);
    for number in 1000..1040 {
        session.feed(&format!("{number}\r\n"));
    }
    let targets = found_with(&session, 5, &[]);
    let rows = view::rows(&session.timeline, &session.term, 5);
    assert!(!targets.is_empty());
    assert!(targets.len() <= 5);
    for target in &targets {
        assert!(rows.iter().any(|row| row.line == target.range.start().line));
    }
}

#[test]
fn a_line_wrapped_over_the_view_edge_is_taken_whole() {
    let mut session = session(10);
    session.feed("http://example.com/path 1234\r\n");
    let mut rows = view::rows(&session.timeline, &session.term, LINES);
    // Only the second line of the three the output wraps on.
    rows.retain(|row| row.line == Line(1));
    let targets = targets(&session.timeline, &session.term, &rows, &[]);
    assert_eq!(texts(&targets), ["http://example.com/path"]);
    assert_eq!(*targets[0].range.start(), Point::new(Line(0), Column(0)));
}

#[test]
fn past_the_cap_the_lowest_targets_are_kept() {
    let mut session = Session::sized(100, 60, 1000);
    for line in 0..55 {
        let numbers: Vec<String> = (0..10)
            .map(|n| (10_000 + line * 10 + n).to_string())
            .collect();
        session.feed(&format!("{}\r\n", numbers.join(" ")));
    }
    let targets = found_with(&session, 60, &[]);
    assert_eq!(targets.len(), CAP);
    assert_eq!(targets[0].text, "10050");
    assert_eq!(targets[CAP - 1].text, "10549");
}

/// Three targets, `111111` at the top: labels `a`, `b`, `c` in reading order.
fn mode_of(output: &str) -> HintMode {
    let mut session = session(80);
    session.feed(output);
    let rows = view::rows(&session.timeline, &session.term, LINES);
    let frame = Frame::capture(
        &session.term,
        &session.timeline,
        &rows,
        &Palette::default(),
        true,
        true,
        &BlockSelection::default(),
    );
    let targets = targets(&session.timeline, &session.term, &rows, &[]);
    let text = FrameText::read(&rows, &session.timeline, &session.term);
    HintMode::new(frame, text, rows, targets)
}

fn mode() -> HintMode {
    mode_of("111111\r\n222222 333333\r\n")
}

fn typed(mode: &mut HintMode, letters: &str) -> HintOutcome {
    letters
        .chars()
        .map(|c| mode.key(HintKey::Char(c)))
        .last()
        .unwrap_or(HintOutcome::None)
}

fn opened(outcome: HintOutcome) -> Vec<String> {
    match outcome {
        HintOutcome::OpenMenu(targets) => targets.into_iter().map(|t| t.text).collect(),
        other => panic!("no menu: {other:?}"),
    }
}

/// Label, typed letters and checked state of each target drawn.
fn drawn(mode: &HintMode) -> Vec<(Option<String>, usize, bool)> {
    mode.view()
        .labels
        .into_iter()
        .map(|l| (l.label, l.typed, l.checked))
        .collect()
}

fn shown(label: &str, typed: usize, checked: bool) -> (Option<String>, usize, bool) {
    (Some(label.to_owned()), typed, checked)
}

#[test]
fn the_last_letters_open_two_then_three_letter_labels() {
    // Single letters while there are enough.
    assert_eq!(labels_of(0, "asdf"), Vec::<String>::new());
    assert_eq!(labels_of(1, "asdf"), ["a"]);
    assert_eq!(labels_of(4, "asdf"), ["a", "s", "d", "f"]);
    assert_eq!(labels_of(5, "asdf"), ["a", "s", "d", "fa", "fs"]);
    let sixteen = labels_of(16, "asdf");
    assert!(sixteen.iter().all(|label| label.len() == 2));
    let seventeen = labels_of(17, "asdf");
    assert_eq!(seventeen.iter().filter(|l| l.len() == 3).count(), 2);
    for count in [1, 4, 5, 17, 100, CAP] {
        for alphabet in ["as", "asdf", ALPHABET] {
            let labels = labels_of(count, alphabet);
            assert_eq!(labels.len(), count);
            if alphabet == ALPHABET {
                assert!(labels.is_sorted());
            }
            for (i, a) in labels.iter().enumerate() {
                for (j, b) in labels.iter().enumerate() {
                    assert!(i == j || !b.starts_with(a.as_str()), "{a} opens {b}");
                }
            }
        }
    }
}

#[test]
fn the_targets_get_their_labels_in_reading_order() {
    let mode = mode();
    assert_eq!(
        drawn(&mode),
        [
            shown("a", 0, false),
            shown("b", 0, false),
            shown("c", 0, false)
        ]
    );
    assert_eq!(texts(mode.targets()), ["111111", "222222", "333333"]);
}

#[test]
fn a_full_label_opens_the_menu_and_escape_returns() {
    let mut mode = mode();
    assert_eq!(opened(mode.key(HintKey::Char('C'))), ["333333"]);
    assert_eq!(mode.phase(), Phase::Menu);
    assert_eq!(mode.key(HintKey::Char('s')), HintOutcome::None);
    assert_eq!(mode.key(HintKey::Escape), HintOutcome::CloseMenu);
    assert_eq!(mode.phase(), Phase::Labels);
    assert_eq!(drawn(&mode).len(), 3);
    assert_eq!(mode.key(HintKey::Escape), HintOutcome::Close);
}

#[test]
fn a_space_checks_the_labelled_target() {
    let mut mode = mode();
    assert_eq!(mode.key(HintKey::Enter), HintOutcome::None);
    assert_eq!(mode.key(HintKey::Space), HintOutcome::None);
    typed(&mut mode, "c");
    assert_eq!(mode.key(HintKey::Space), HintOutcome::CloseMenu);
    assert_eq!(drawn(&mode)[2], shown("c", 0, true));
    // A label typed with others checked acts on all of them, top to bottom.
    assert_eq!(opened(typed(&mut mode, "a")), ["111111", "333333"]);
    mode.back();
    assert_eq!(opened(mode.key(HintKey::Enter)), ["333333"]);
    mode.back();
    typed(&mut mode, "c");
    mode.key(HintKey::Space);
    assert_eq!(mode.key(HintKey::Enter), HintOutcome::None);
}

#[test]
fn a_typed_target_is_taken_at_once_and_marked_with_others_checked() {
    let mut mode = mode();
    let states = |mode: &HintMode| {
        mode.view()
            .labels
            .iter()
            .map(|l| (l.checked, l.marked))
            .collect::<Vec<_>>()
    };
    typed(&mut mode, "c");
    assert_eq!(states(&mode), [(true, false)]);
    assert_eq!(mode.chosen().map(|t| t.text.as_str()), Some("333333"));
    mode.key(HintKey::Space);
    typed(&mut mode, "b");
    assert_eq!(states(&mode), [(true, true), (true, true)]);
    assert_eq!(mode.chosen().map(|t| t.text.as_str()), Some("222222"));
}

#[test]
fn typing_narrows_the_labels_and_backspace_widens_them() {
    // Three targets over two letters: "a", "sa" and "ss".
    let mut mode = mode();
    mode.labels = labels_of(3, "as");
    typed(&mut mode, "a");
    mode.key(HintKey::Space);
    let revision = mode.revision();
    assert_eq!(typed(&mut mode, "x"), HintOutcome::None);
    assert_eq!(mode.revision(), revision);
    assert_eq!(typed(&mut mode, "s"), HintOutcome::None);
    assert_eq!(
        drawn(&mode),
        [
            (None, 0, true),
            shown("sa", 1, false),
            shown("ss", 1, false)
        ]
    );
    assert_eq!(mode.key(HintKey::Enter), HintOutcome::None);
    assert!(mode.revision() > revision);
    mode.key(HintKey::Backspace);
    assert_eq!(drawn(&mode)[0], shown("a", 0, true));
}

#[test]
fn keys_pressed_while_waiting_are_replayed() {
    let ready = mode();
    let targets = ready.targets().to_vec();
    let deadline = Instant::now();
    let waiting = || {
        let (base, text) = (ready.base.clone(), ready.text.clone());
        HintMode::waiting(base, text, ready.rows.clone(), Vec::new(), deadline)
    };

    let mut mode = waiting();
    assert_eq!(mode.phase(), Phase::Waiting { deadline });
    assert_eq!(typed(&mut mode, "c"), HintOutcome::None);
    assert_eq!(mode.key(HintKey::Space), HintOutcome::None);
    assert_eq!(typed(&mut mode, "b"), HintOutcome::None);
    assert_eq!(mode.view(), HintView::default());
    assert_eq!(opened(mode.resolve(targets.clone())), ["222222", "333333"]);
    // A late answer changes nothing.
    assert_eq!(mode.resolve(Vec::new()), HintOutcome::None);
    assert_eq!(mode.targets().len(), 3);

    assert_eq!(waiting().key(HintKey::Escape), HintOutcome::Close);
    assert_eq!(waiting().resolve(Vec::new()), HintOutcome::Close);
}

#[test]
fn only_the_typed_command_of_a_prompt_has_targets() {
    let prompt = crate::timeline::testing::prompt();
    let run = start("echo 1234");
    let cases: [(&str, String, &[&str]); 3] = [
        (
            "the header keeps its command only",
            format!("{prompt}~/a 5489 at 12:00 $ echo 1234{run}\r\n5678\r\n"),
            &["1234", "5678"],
        ),
        (
            "a right prompt is left out",
            format!("{prompt}$ echo 1234      at 5489{run}\r\n"),
            &["1234"],
        ),
        (
            "the prompt being edited has none",
            format!("5678\r\n{prompt}~/a 5489 $ echo 1234"),
            &["5678"],
        ),
    ];
    for (name, bytes, expected) in cases {
        let mut session = session(80);
        session.feed(&bytes);
        assert_eq!(texts(&found(&session)), expected, "{name}");
    }
}

#[test]
fn existing_paths_become_targets_ranked_after_urls() {
    let mut session = session(80);
    session.feed("src/main.rs:12 1234 http://a.io/x\r\n");
    let rows = view::rows(&session.timeline, &session.term, LINES);
    let detection = detect(
        &session.timeline,
        &session.term,
        &rows,
        &[],
        |source, (first, last)| {
            crate::terminal::paths::candidates_in(&session.term, first, last)
                .into_iter()
                .map(|candidates| PathWord {
                    source,
                    candidates,
                    directories: Vec::new(),
                })
                .collect()
        },
    );
    // Every word answered as a file, its longest candidate.
    let files: Vec<(RowSource, FoundPath)> = detection
        .words()
        .iter()
        .map(|word| {
            let candidate = &word.candidates[0];
            let found = FoundPath {
                range: candidate.range.clone(),
                path: PathBuf::from("/work").join(&candidate.path),
                line: candidate.line,
                column: candidate.column,
            };
            (word.source, found)
        })
        .collect();
    let without: Vec<Kind> = detection.targets(&[]).into_iter().map(|t| t.kind).collect();
    assert_eq!(without, [Kind::Number, Kind::Url]);

    let targets = detection.targets(&files);
    assert_eq!(texts(&targets), ["src/main.rs:12", "1234", "http://a.io/x"]);
    assert!(matches!(&targets[0].kind, Kind::Path { .. }));
    // A file named like a number wins over it, not over a URL.
    assert!(matches!(&targets[1].kind, Kind::Path { .. }));
    assert_eq!(targets[2].kind, Kind::Url);
}
