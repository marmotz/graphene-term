use alacritty_terminal::index::Line;

use super::*;
use crate::timeline::testing::Session;

fn term(columns: usize, bytes: &str) -> Session {
    let mut session = Session::sized(columns, 4, 100);
    session.feed(bytes);
    session
}

fn p(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

fn osc8(id: &str, uri: &str, text: &str) -> String {
    let params = if id.is_empty() {
        String::new()
    } else {
        format!("id={id}")
    };
    format!("\x1b]8;{params};{uri}\x1b\\{text}\x1b]8;;\x1b\\")
}

#[test]
fn osc8_range_covers_the_adjacent_cells_of_the_link() {
    let s = term(20, &format!("ab {} cd", osc8("", "https://x.y/z", "link")));
    let link = link_at(&s.term, p(0, 4)).expect("link");
    assert_eq!(
        link,
        Link {
            range: p(0, 3)..=p(0, 6),
            target: Target::Uri("https://x.y/z".into()),
            explicit: true,
        }
    );
    assert_eq!(link_at(&s.term, p(0, 2)), None);
    assert_eq!(link_at(&s.term, p(0, 7)), None);
}

#[test]
fn osc8_with_any_scheme_is_kept_as_given() {
    let s = term(20, &osc8("", "ssh://host", "x"));
    assert_eq!(
        link_at(&s.term, p(0, 0)).expect("link").uri().expect("uri"),
        "ssh://host"
    );
}

#[test]
fn osc8_range_follows_wrapped_lines() {
    let s = term(5, &format!("abc{}", osc8("a", "file:///tmp", "0123456")));
    let link = link_at(&s.term, p(1, 2)).expect("link");
    assert_eq!(link.range, p(0, 3)..=p(1, 4));
    assert!(link.explicit);
}

#[test]
fn two_osc8_links_side_by_side_stay_apart() {
    let s = term(
        20,
        &format!(
            "{}{}",
            osc8("1", "https://a", "aa"),
            osc8("2", "https://b", "bb")
        ),
    );
    assert_eq!(
        link_at(&s.term, p(0, 1)).expect("a").range,
        p(0, 0)..=p(0, 1)
    );
    assert_eq!(
        link_at(&s.term, p(0, 2)).expect("b").range,
        p(0, 2)..=p(0, 3)
    );
}

#[test]
fn osc8_on_a_wide_character_includes_its_spacer() {
    let s = term(20, &osc8("", "https://w", "日本"));
    let link = link_at(&s.term, p(0, 1)).expect("link");
    assert_eq!(link.range, p(0, 0)..=p(0, 3));
}

#[test]
fn each_scheme_is_detected() {
    for url in [
        "http://example.com/a",
        "https://example.com/a?b=1&c=2#d",
        "file:///home/user/f.txt",
        "mailto:someone@example.com",
    ] {
        let s = term(60, &format!("see {url} now"));
        let link = link_at(&s.term, p(0, 6)).unwrap_or_else(|| panic!("{url}"));
        assert_eq!(link.uri().expect("uri"), url);
        assert_eq!(link.range, p(0, 4)..=p(0, 3 + url.len()));
        assert!(!link.explicit);
    }
}

#[test]
fn other_schemes_are_not_detected() {
    let s = term(40, "ftp://example.com ssh://host");
    assert_eq!(link_at(&s.term, p(0, 2)), None);
    assert_eq!(link_at(&s.term, p(0, 20)), None);
}

#[test]
fn trailing_punctuation_is_trimmed() {
    for (text, url) in [
        ("go to https://a.io/x.", "https://a.io/x"),
        ("(https://a.io/x)", "https://a.io/x"),
        ("'https://a.io/x',", "https://a.io/x"),
        ("https://a.io/x?", "https://a.io/x"),
        (
            "https://en.wikipedia.org/wiki/Rust_(language)",
            "https://en.wikipedia.org/wiki/Rust_(language)",
        ),
        ("[https://a.io/[1]]", "https://a.io/[1]"),
    ] {
        let s = term(80, text);
        let column = text.find("https").expect("url") + 2;
        assert_eq!(
            link_at(&s.term, p(0, column)).map(|link| link.uri().expect("uri").to_owned()),
            Some(url.to_owned()),
            "{text}"
        );
    }
}

#[test]
fn a_trimmed_character_is_not_part_of_the_link() {
    let s = term(40, "https://a.io/x.");
    assert!(link_at(&s.term, p(0, 13)).is_some());
    assert_eq!(link_at(&s.term, p(0, 14)), None);
}

#[test]
fn a_bare_scheme_is_no_link() {
    let s = term(40, "https://. mailto:");
    assert_eq!(link_at(&s.term, p(0, 2)), None);
    assert_eq!(link_at(&s.term, p(0, 11)), None);
}

#[test]
fn detected_url_follows_wrapped_lines() {
    let s = term(10, "x https://a.io/long/path y");
    let link = link_at(&s.term, p(1, 3)).expect("link");
    assert_eq!(link.uri().expect("uri"), "https://a.io/long/path");
    assert_eq!(link.range, p(0, 2)..=p(2, 3));
}

#[test]
fn the_url_under_the_point_is_chosen_among_several() {
    let s = term(60, "https://a.io and https://b.io");
    assert_eq!(
        link_at(&s.term, p(0, 20)).expect("b").uri().expect("uri"),
        "https://b.io"
    );
    assert_eq!(
        link_at(&s.term, p(0, 2)).expect("a").uri().expect("uri"),
        "https://a.io"
    );
    assert_eq!(link_at(&s.term, p(0, 14)), None);
}

#[test]
fn plain_text_has_no_link() {
    let s = term(20, "hello world");
    for column in 0..20 {
        assert_eq!(link_at(&s.term, p(0, column)), None);
    }
}

#[test]
fn a_point_outside_the_grid_has_no_link() {
    let s = term(20, "https://a.io");
    assert_eq!(link_at(&s.term, p(-1, 0)), None);
    assert_eq!(link_at(&s.term, p(4, 0)), None);
    assert_eq!(link_at(&s.term, p(0, 20)), None);
}

#[test]
fn links_in_the_history_are_found() {
    let mut s = term(20, "https://a.io\r\n");
    s.feed("1\r\n2\r\n3\r\n4");
    let link = link_at(&s.term, p(-1, 2)).expect("link");
    assert_eq!(link.range, p(-1, 0)..=p(-1, 11));
}

const NONE: ModifiersState = ModifiersState::empty();

fn press(clicks: u8, mods: ModifiersState, captured: bool) -> Press<u8> {
    Press {
        cell: 1,
        clicks,
        mods,
        captured,
    }
}

#[test]
fn click_decision_table() {
    let ctrl = ModifiersState::CONTROL;
    let shift = ModifiersState::SHIFT;
    // (press, release cell, same link, opens)
    let table = [
        (press(1, NONE, false), 1, true, true),
        (press(1, ctrl, false), 1, true, true),
        // Drag.
        (press(1, NONE, false), 2, true, false),
        // Double and triple-click select.
        (press(2, NONE, false), 1, true, false),
        (press(3, NONE, false), 1, true, false),
        // Shift extends the selection.
        (press(1, shift, false), 1, true, false),
        // The link changed under the pointer.
        (press(1, NONE, false), 1, false, false),
        // Mouse captured by the application: Ctrl + click only.
        (press(1, ctrl, true), 1, true, true),
        (press(1, NONE, true), 1, true, false),
        (press(1, ctrl, true), 2, true, false),
        (press(1, ctrl, true), 1, false, false),
    ];
    for (press, release, same, opens) in table {
        assert_eq!(
            click_opens(&press, &release, same, Platform::Linux),
            opens,
            "{press:?} -> {release}"
        );
    }
}

#[test]
fn a_link_is_active_unless_captured_without_ctrl() {
    let linux = Platform::Linux;
    assert!(active(false, NONE, linux));
    assert!(active(false, ModifiersState::CONTROL, linux));
    assert!(!active(true, NONE, linux));
    assert!(!active(true, ModifiersState::SHIFT, linux));
    assert!(!active(true, ModifiersState::SUPER, linux));
    assert!(active(true, ModifiersState::CONTROL, linux));
}

#[test]
fn on_mac_a_captured_link_is_active_with_cmd() {
    assert!(active(false, NONE, Platform::Mac));
    assert!(!active(true, ModifiersState::CONTROL, Platform::Mac));
    assert!(!active(true, ModifiersState::ALT, Platform::Mac));
    assert!(active(true, ModifiersState::SUPER, Platform::Mac));
}

#[test]
fn on_mac_a_captured_link_opens_on_cmd_click() {
    let press = |mods| Press {
        cell: 1,
        clicks: 1,
        mods,
        captured: true,
    };
    let cmd = press(ModifiersState::SUPER);
    assert!(click_opens(&cmd, &1, true, Platform::Mac));
    assert!(!click_opens(&cmd, &1, true, Platform::Linux));
    let ctrl = press(ModifiersState::CONTROL);
    assert!(!click_opens(&ctrl, &1, true, Platform::Mac));
}

fn link(uri: &str, explicit: bool) -> Link {
    Link {
        range: p(0, 0)..=p(0, 0),
        target: Target::Uri(uri.to_owned()),
        explicit,
    }
}

#[test]
fn file_links_open_on_this_machine_only() {
    for uri in [
        "file:///etc",
        "file://localhost/etc",
        "file://Box/etc",
        "file:/etc",
    ] {
        assert_eq!(
            may_open(&link(uri, true), Some("box")),
            Verdict::Open,
            "{uri}"
        );
    }
    let remote = Verdict::Refuse(Refusal::RemoteFile);
    assert_eq!(
        may_open(&link("file://other/etc", true), Some("box")),
        remote
    );
    assert_eq!(may_open(&link("FILE://box/etc", true), None), remote);
    assert_eq!(
        may_open(&link("file://other/etc", false), Some("box")),
        remote
    );
}

#[test]
fn the_four_trusted_schemes_open_whatever_their_case() {
    for explicit in [true, false] {
        for uri in ["http://a", "HTTPS://a", "Mailto:a@b", "file:///a"] {
            assert_eq!(may_open(&link(uri, explicit), None), Verdict::Open, "{uri}");
        }
    }
}

#[test]
fn another_scheme_asks_for_an_osc_8_link_and_is_refused_for_a_detected_one() {
    for uri in [
        "ssh://host",
        "vscode:x",
        "x-man-page://ls",
        "a+b.c:d",
        "C:x",
    ] {
        assert_eq!(may_open(&link(uri, true), None), Verdict::Confirm, "{uri}");
        assert_eq!(
            may_open(&link(uri, false), None),
            Verdict::Refuse(Refusal::Scheme),
            "{uri}"
        );
    }
}

#[test]
fn an_address_without_a_scheme_is_refused() {
    for uri in [
        "",
        "-a",
        "-a:Calculator",
        "--args",
        "/etc/passwd",
        "example.com",
        "1http://a",
        " http://a",
        "a b:c",
        "é:x",
        ":x",
    ] {
        for explicit in [true, false] {
            assert_eq!(
                may_open(&link(uri, explicit), None),
                Verdict::Refuse(Refusal::NoScheme),
                "{uri}"
            );
        }
    }
}

#[test]
fn links_followed_together_are_sorted_by_verdict() {
    let links = [
        "https://a",
        "ssh://b",
        "-c",
        "vscode:d",
        "file://elsewhere/e",
    ];
    let followed = follow(
        links
            .into_iter()
            .enumerate()
            .map(|(n, u)| (n, link(u, true))),
        Some("box"),
    );
    let opened: Vec<_> = followed.open.iter().map(|(n, l)| (*n, l.uri())).collect();
    assert_eq!(opened, [(0, Some("https://a"))]);
    assert_eq!(followed.confirm, ["ssh://b", "vscode:d"]);
    assert_eq!(
        followed.refused,
        [
            ("-c".to_owned(), Refusal::NoScheme),
            ("file://elsewhere/e".to_owned(), Refusal::RemoteFile),
        ]
    );
}
