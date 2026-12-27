use std::path::PathBuf;

use alacritty_terminal::index::{Column, Line, Point};

use super::{Hover, HoveredLink, PathHover};
use crate::terminal::PaneId;
use crate::terminal::links::{Link, Target};
use crate::terminal::path_lookup::{FoundPath, PathKey};
use crate::timeline::view::RowSource;

fn key(pane: u64) -> PathKey {
    PathKey {
        pane: PaneId(pane),
        source: RowSource::Live,
        candidates: Vec::new(),
        directories: Vec::new(),
    }
}

fn point() -> Point {
    Point::new(Line(0), Column(0))
}

fn found() -> FoundPath {
    FoundPath {
        range: point()..=point(),
        path: PathBuf::from("/tmp/file"),
        line: None,
        column: None,
    }
}

fn looking_up(pane: u64) -> Hover {
    Hover {
        path: Some(PathHover {
            key: key(pane),
            found: None,
        }),
        ..Hover::default()
    }
}

#[test]
fn the_answer_of_the_hovered_lookup_is_kept() {
    let mut hover = looking_up(1);

    assert!(hover.answer_path(&key(1), Some(found())));
    assert_eq!(hover.path.and_then(|path| path.found), Some(found()));
}

#[test]
fn the_answer_of_another_lookup_is_dropped() {
    let mut hover = looking_up(1);

    assert!(!hover.answer_path(&key(2), Some(found())));
    assert_eq!(hover.path.and_then(|path| path.found), None);
    assert!(!Hover::default().answer_path(&key(1), Some(found())));
}

#[test]
fn forgetting_the_link_drops_the_cell_and_the_link_only() {
    let mut hover = Hover {
        cell: Some((PaneId(1), RowSource::Live, point())),
        link: Some(HoveredLink {
            pane: PaneId(1),
            source: RowSource::Live,
            link: Link {
                range: point()..=point(),
                target: Target::Uri("https://example.org".to_owned()),
                explicit: true,
            },
        }),
        tooltip_hidden: true,
        ..looking_up(1)
    };

    hover.forget_link();

    assert!(hover.cell.is_none());
    assert!(hover.link.is_none());
    assert!(hover.path.is_some());
    assert!(hover.tooltip_hidden);
}
