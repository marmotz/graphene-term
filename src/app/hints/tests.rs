use std::path::PathBuf;

use alacritty_terminal::index::{Column, Line, Point};

use super::*;
use crate::terminal::layout::CellSize;
use crate::timeline::view::RowSource;

fn target(text: &str, kind: Kind) -> Target {
    Target {
        source: RowSource::Live,
        range: Point::new(Line(0), Column(3))..=Point::new(Line(1), Column(5)),
        text: text.to_owned(),
        kind,
    }
}

fn url(text: &str) -> Target {
    target(text, Kind::Url)
}

fn labels(items: &[Item]) -> Vec<(String, Option<char>)> {
    items
        .iter()
        .filter_map(|item| match item {
            Item::Entry {
                label, accelerator, ..
            } => Some((label.to_string(), *accelerator)),
            _ => None,
        })
        .collect()
}

fn actions(targets: &[Target]) -> Vec<Command> {
    menu_items(targets, Some("here"), |_, _| false, false, Lang::EnUs)
        .into_iter()
        .filter_map(|item| match item {
            Item::Entry { command, .. } => Some(command),
            _ => None,
        })
        .collect()
}

const ALL: [Command; 3] = [
    Command::Hint(HintAction::Copy),
    Command::Hint(HintAction::Open),
    Command::Hint(HintAction::Insert),
];
const NO_OPEN: [Command; 2] = [
    Command::Hint(HintAction::Copy),
    Command::Hint(HintAction::Insert),
];

#[test]
fn a_labelled_target_can_be_checked_from_the_menu() {
    let items = menu_items(&[url("a")], None, |_, _| false, true, Lang::EnUs);
    assert!(matches!(
        items.last(),
        Some(Item::Entry {
            command: Command::Hint(HintAction::Check),
            ..
        })
    ));
}

#[test]
fn open_is_offered_only_when_every_target_can_be_opened() {
    let explicit = |uri: &str| {
        target(
            "text",
            Kind::Explicit {
                uri: uri.to_owned(),
            },
        )
    };
    let web = || url("https://example.com");
    for (targets, expected) in [
        (vec![web(), explicit("https://example.com")], &ALL[..]),
        (vec![web(), target("4242", Kind::Number)], &NO_OPEN[..]),
        (vec![explicit("file://elsewhere/etc/passwd")], &NO_OPEN[..]),
        // A link which asks first is still offered.
        (vec![web(), explicit("ssh://host")], &ALL[..]),
        (vec![explicit("-a")], &NO_OPEN[..]),
    ] {
        assert_eq!(actions(&targets), expected, "{targets:?}");
    }
}

#[test]
fn paths_are_offered_to_open_with_their_position() {
    let path = target(
        "src/main.rs:12",
        Kind::Path {
            path: PathBuf::from("/work/src/main.rs"),
            line: Some(12),
            column: None,
        },
    );
    assert_eq!(actions(std::slice::from_ref(&path)), ALL);
    assert_eq!(
        link_of(&path).map(|link| link.target),
        Some(links::Target::File {
            path: PathBuf::from("/work/src/main.rs"),
            line: Some(12),
            column: None,
        })
    );
}

#[test]
fn several_texts_are_joined_with_a_space() {
    assert_eq!(joined_text(&[url("a"), url("b")]), "a b");
    assert_eq!(joined_text(&[url("a")]), "a");
}

#[test]
fn keys_are_read_without_their_shortcuts() {
    let letter = Key::Character("A".into());
    let none = ModifiersState::empty();
    assert_eq!(hint_key(&letter, none), Some(HintKey::Char('A')));
    assert_eq!(
        hint_key(&letter, ModifiersState::SHIFT),
        Some(HintKey::Char('A'))
    );
    assert_eq!(hint_key(&letter, ModifiersState::CONTROL), None);
    assert_eq!(
        hint_key(&Key::Named(NamedKey::Space), none),
        Some(HintKey::Space)
    );
    assert_eq!(
        hint_key(&Key::Named(NamedKey::Backspace), none),
        Some(HintKey::Backspace)
    );
    assert_eq!(
        hint_key(&Key::Named(NamedKey::Enter), none),
        Some(HintKey::Enter)
    );
    assert_eq!(
        hint_key(&Key::Named(NamedKey::Escape), ModifiersState::CONTROL),
        Some(HintKey::Escape)
    );
    assert_eq!(hint_key(&Key::Named(NamedKey::F1), none), None);
}

#[test]
fn the_menu_goes_under_the_first_visible_cell_of_the_target() {
    let cell = CellSize {
        width: 10.0,
        height: 20.0,
    };
    let layout = GridLayout::new(Rect::from_size(400, 300), cell, 8.0);
    let row = |line: i32, top: u32| ViewRow {
        source: RowSource::Live,
        block: None,
        line: Line(line),
        hidden: 0,
        top,
        gap_before: false,
    };
    let both = [row(0, 0), row(1, 2)];
    assert_eq!(
        menu_anchor(&layout, &both, &url("a")),
        (layout.cell_x(3), layout.row_top(0) + 20.0)
    );
    // The start of a wrapped target is above the view.
    assert_eq!(
        menu_anchor(&layout, &both[1..], &url("a")),
        (layout.cell_x(0), layout.row_top(2) + 20.0)
    );
}

#[test]
fn a_target_blocked_where_it_is_shown_is_not_offered_to_open() {
    let entries = |target: Target, blocked: bool| {
        labels(&menu_items(
            &[target],
            None,
            |_, _| blocked,
            false,
            Lang::EnUs,
        ))
    };
    let entry = |label: &str, key| (label.to_owned(), Some(key));
    assert_eq!(
        entries(url("http://a.example"), false),
        [entry("Copy", 'c'), entry("Open", 'o'), entry("Insert", 'i')]
    );
    assert_eq!(
        entries(url("file:///etc/passwd"), true),
        [entry("Copy", 'c'), entry("Insert", 'i')]
    );
}

#[test]
fn each_entry_in_the_mode_has_its_own_lookup_key_not_waited_for_yet() {
    let mut state = HintState::new(HintsConfig::default());
    let first = state.next_key(PaneId(1));
    let second = state.next_key(PaneId(1));
    assert_eq!((first.pane, first.entry), (PaneId(1), 1));
    assert_eq!((second.pane, second.entry), (PaneId(1), 2));
    // No lookup is waited for before one is started.
    assert!(!state.waits_for(second));
}
