use std::sync::mpsc::{self, Receiver, Sender};
use std::time::UNIX_EPOCH;

use super::view::{Ask, CopyPart, EraseTarget, notice};
use super::*;
use crate::i18n::{Msg, TerminalMsg};
use crate::state::history::{Fingerprint, Record};
use crate::theme::palette::Palette;

/// The other ends of the channels of a window.
pub(super) struct Reader {
    requests: Receiver<Request>,
    replies: Sender<Reply>,
}

impl Reader {
    fn requests(&self) -> Vec<Request> {
        self.requests.try_iter().collect()
    }

    /// The number and limit of the last listing asked for.
    fn listing_asked(&self) -> (u64, Filter, usize) {
        self.requests()
            .into_iter()
            .rev()
            .find_map(|request| match request {
                Request::List { seq, filter, limit } => Some((seq, filter, limit)),
                Request::Preview { .. } | Request::Previous { .. } => None,
            })
            .expect("no listing asked")
    }
}

pub(super) fn status(state: State) -> Status {
    Status {
        state,
        ..Status::default()
    }
}

pub(super) fn window(state: State, enabled: bool) -> (HistoryWindow, Reader) {
    let (requests, received) = mpsc::channel();
    let (replies, answered) = mpsc::channel();
    let window = HistoryWindow::new(
        Some((requests, answered)),
        status(state),
        enabled,
        Some(PathBuf::from("/srv/app")),
        Arc::new(Palette::default()),
        Colors::default(),
    );
    (
        window,
        Reader {
            requests: received,
            replies,
        },
    )
}

pub(super) fn row(id: i64, command: &str) -> Summary {
    Summary {
        id,
        date: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        duration: Some(Duration::from_secs(2)),
        exit_code: Some(0),
        interrupted: false,
        command: command.to_owned(),
        directory: Some(PathBuf::from("/srv/app")),
        host: None,
    }
}

fn rows(ids: &[i64]) -> Vec<Summary> {
    ids.iter()
        .map(|&id| row(id, &format!("cmd {id}")))
        .collect()
}

fn answer(window: &mut HistoryWindow, reader: &Reader, rows: Vec<Summary>, more: bool) {
    reader
        .replies
        .send(Reply::List {
            seq: window.list_seq,
            listing: Ok(Listing {
                rows,
                more,
                hosts: Vec::new(),
            }),
        })
        .unwrap();
    window.drain();
}

pub(super) fn preview(row: &Summary, output: &str) -> Box<Preview> {
    let record = Record {
        fingerprint: Fingerprint([0; 32]),
        date: row.date,
        duration: row.duration,
        exit_code: row.exit_code,
        interrupted: row.interrupted,
        command: row.command.clone(),
        directory: row.directory.clone(),
        host: None,
        header: String::new(),
        output: String::new(),
        text: String::new(),
    };
    let plain = |text: &str| {
        vec![crate::timeline::export::Span {
            text: text.to_owned(),
            fg: Color::Named(NamedColor::Foreground),
            bg: Color::Named(NamedColor::Background),
            flags: alacritty_terminal::term::cell::Flags::empty(),
        }]
    };
    Box::new(Preview {
        record,
        header: vec![plain(&format!("$ {}", row.command))],
        output: output.lines().map(plain).collect(),
    })
}

fn answer_preview(window: &mut HistoryWindow, reader: &Reader, output: &str) {
    let row = window.selected_summary().unwrap().clone();
    reader
        .replies
        .send(Reply::Preview {
            seq: window.preview_seq,
            preview: Ok(Some(preview(&row, output))),
        })
        .unwrap();
    window.drain();
}

fn press(window: &mut HistoryWindow, key: NamedKey) -> Option<Ask> {
    window.key(
        &Key::Named(key),
        None,
        ModifiersState::empty(),
        Platform::Linux,
    )
}

fn type_text(window: &mut HistoryWindow, text: &str) {
    for c in text.chars() {
        let c = c.to_string();
        window.key(
            &Key::Character(c.as_str().into()),
            Some(&c),
            ModifiersState::empty(),
            Platform::Linux,
        );
    }
}

#[test]
fn opening_lists_the_blocks_and_previews_the_most_recent() {
    let (mut window, reader) = window(State::Active, true);
    let (_, filter, limit) = reader.listing_asked();
    assert_eq!(filter, Filter::default());
    assert_eq!(limit, PAGE);

    answer(&mut window, &reader, rows(&[3, 2, 1]), false);

    assert_eq!(window.selected, Some(3));
    assert!(matches!(
        reader.requests()[..],
        [Request::Preview { id: 3, .. }]
    ));
    answer_preview(&mut window, &reader, "out");
    let lines = &window.shown.as_ref().unwrap().lines;
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1][0].text, "out");
}

#[test]
fn typing_searches_and_an_outdated_answer_is_ignored() {
    let (mut window, reader) = window(State::Active, true);
    let (first, ..) = reader.listing_asked();
    type_text(&mut window, "car");

    let (seq, filter, _) = reader.listing_asked();
    assert_eq!(filter.search, "car");
    reader
        .replies
        .send(Reply::List {
            seq: first,
            listing: Ok(Listing {
                rows: rows(&[1]),
                ..Listing::default()
            }),
        })
        .unwrap();
    window.drain();
    assert!(window.listing.rows.is_empty());
    assert_ne!(seq, first);
}

#[test]
fn the_filters_are_what_is_asked_for() {
    let (mut window, reader) = window(State::Active, true);
    window.ask(&Ask::Failed(true));
    window.ask(&Ask::Here(true));
    window.ask(&Ask::Host(Some(HostFilter::Local)));
    window.ask(&Ask::Period(Period::Week));

    let (_, filter, _) = reader.listing_asked();
    assert!(filter.failed);
    assert_eq!(filter.directory, Some(PathBuf::from("/srv/app")));
    assert_eq!(filter.host, Some(HostFilter::Local));
    let age = SystemTime::now()
        .duration_since(filter.since.unwrap())
        .unwrap();
    assert!(age >= Duration::from_secs(7 * DAY) && age < Duration::from_secs(7 * DAY + 60));
    assert!(window.filtering());
}

#[test]
fn the_arrows_move_the_selection_and_the_end_asks_for_more() {
    let (mut window, reader) = window(State::Active, true);
    window.limit = 3;
    answer(&mut window, &reader, rows(&[3, 2, 1]), true);
    reader.requests();

    press(&mut window, NamedKey::ArrowUp);
    assert_eq!(window.selected, Some(3));
    assert!(reader.requests().is_empty());

    press(&mut window, NamedKey::ArrowDown);
    assert_eq!(window.selected, Some(2));
    press(&mut window, NamedKey::PageDown);
    assert_eq!(window.selected, Some(1));
    let (_, _, limit) = reader.listing_asked();
    assert_eq!(limit, 3 + PAGE);
    // Not asked twice while the first answer is awaited.
    window.more();
    assert!(reader.requests().is_empty());
}

#[test]
fn a_new_block_keeps_the_selection() {
    let (mut window, reader) = window(State::Active, true);
    answer(&mut window, &reader, rows(&[2, 1]), false);
    press(&mut window, NamedKey::ArrowDown);
    reader.requests();

    window.set_status(status(State::Active), true);
    answer(&mut window, &reader, rows(&[3, 2, 1]), false);

    assert_eq!(window.selected, Some(1));
    assert_eq!(reader.requests().len(), 1, "the listing, no new preview");
}

#[test]
fn an_erased_history_drops_the_preview() {
    let (mut window, reader) = window(State::Active, true);
    answer(&mut window, &reader, rows(&[1]), false);
    answer_preview(&mut window, &reader, "out");

    answer(&mut window, &reader, Vec::new(), false);
    assert!(window.shown.is_none());
    reader.requests();

    // A new database numbers its blocks again from 1.
    answer(&mut window, &reader, rows(&[1]), false);
    assert!(matches!(
        reader.requests()[..],
        [Request::Preview { id: 1, .. }]
    ));
}

#[test]
fn escape_closes_after_the_popup_and_the_confirmation() {
    let (mut window, _reader) = window(State::Active, true);
    window.popup_open = true;
    assert_eq!(press(&mut window, NamedKey::Escape), None);
    assert!(window.close_popup);
    window.ask(&Ask::StartOver);
    assert_eq!(press(&mut window, NamedKey::Escape), None);
    assert!(!window.confirm_start_over);
    assert_eq!(press(&mut window, NamedKey::Escape), Some(Ask::Close));
}

#[test]
fn a_paused_history_is_not_read_until_it_is_unlocked() {
    let (mut window, reader) = window(State::Paused, true);
    assert!(reader.requests().is_empty());
    assert_eq!(notice(&window).unwrap().action, Some(Ask::Unlock));

    window.set_status(status(State::Starting), true);
    assert_eq!(reader.requests().len(), 1);
}

#[test]
fn every_state_explains_itself_with_its_way_out() {
    let action = |state: State, enabled: bool, problem: Option<Problem>| {
        let (mut window, _reader) = window(state, enabled);
        window.problem = problem;
        notice(&window).map(|notice| notice.action)
    };
    let failed = |problem| State::Unavailable(problem);

    assert_eq!(action(State::Active, true, None), None);
    assert_eq!(action(State::Off, false, None), Some(Some(Ask::Enable)));
    assert_eq!(action(State::Starting, true, None), Some(None));
    assert_eq!(
        action(failed(Problem::NoKeychain), false, None),
        Some(Some(Ask::Enable))
    );
    assert_eq!(
        action(failed(Problem::NoKeychain), true, None),
        Some(Some(Ask::Retry))
    );
    assert_eq!(
        action(failed(Problem::KeyMissing), true, None),
        Some(Some(Ask::StartOver))
    );
    assert_eq!(
        action(State::Off, false, Some(Problem::KeyMissing)),
        Some(Some(Ask::StartOver))
    );
    assert_eq!(
        action(State::Off, false, Some(Problem::Locked)),
        Some(Some(Ask::Unlock))
    );
    assert_eq!(
        action(State::Active, true, Some(Problem::Failed("disk".into()))),
        Some(Some(Ask::Retry))
    );
}

#[test]
fn without_a_history_folder_the_window_is_empty() {
    let window = HistoryWindow::new(
        None,
        status(State::Off),
        false,
        None,
        Arc::new(Palette::default()),
        Colors::default(),
    );
    assert!(window.loaded);
    assert!(window.listing.rows.is_empty());
}

fn listed_with_preview() -> (HistoryWindow, Reader) {
    let (mut window, reader) = window(State::Active, true);
    answer(&mut window, &reader, rows(&[3, 2, 1]), false);
    answer_preview(&mut window, &reader, "out");
    window.shown.as_mut().unwrap().preview.record.text = "out".to_owned();
    (window, reader)
}

#[test]
fn each_part_of_the_selected_block_can_be_copied() {
    let (mut window, _reader) = listed_with_preview();

    assert_eq!(
        window.copy_text(CopyPart::Command).as_deref(),
        Some("cmd 3")
    );
    assert_eq!(window.copy_text(CopyPart::Output).as_deref(), Some("out"));
    assert_eq!(
        window.copy_text(CopyPart::Both).as_deref(),
        Some("cmd 3\nout")
    );

    window.shown.as_mut().unwrap().preview.record.text = String::new();
    assert_eq!(window.copy_text(CopyPart::Output), None);
    assert_eq!(window.copy_text(CopyPart::Both), None);
}

#[test]
fn the_export_takes_the_selected_block_once_read() {
    let (mut window, _reader) = listed_with_preview();

    let (block, _) = window.export_block().unwrap();
    assert_eq!(block.command.as_deref(), Some("cmd 3"));
    assert_eq!(block.lines.len(), 1);

    window.step(1);
    assert!(window.export_block().is_none(), "the preview is awaited");
}

#[test]
fn enter_reinserts_unless_an_erasure_waits() {
    let (mut window, _reader) = listed_with_preview();

    assert_eq!(press(&mut window, NamedKey::Enter), Some(Ask::Reinsert));
    window.ask(&Ask::Erase(EraseTarget::All));
    assert_eq!(press(&mut window, NamedKey::Enter), None);
    assert_eq!(window.confirm, Some(Erasure::All));
    assert_eq!(press(&mut window, NamedKey::Escape), None);
    assert_eq!(window.confirm, None);
    assert_eq!(press(&mut window, NamedKey::Escape), Some(Ask::Close));
}

#[test]
fn a_confirmed_block_leaves_the_selection_to_its_neighbor() {
    let (mut window, _reader) = listed_with_preview();
    window.ask(&Ask::Erase(EraseTarget::Block));

    assert_eq!(window.confirmed(), Some(Erasure::Block(3)));
    assert_eq!(window.selected, Some(2));
    assert_eq!(window.confirmed(), None);

    window.step(1);
    window.ask(&Ask::Erase(EraseTarget::Block));
    assert_eq!(window.confirmed(), Some(Erasure::Block(1)));
    assert_eq!(window.selected, Some(2));
}

#[test]
fn moving_or_searching_drops_the_confirmation() {
    let (mut window, _reader) = listed_with_preview();

    window.ask(&Ask::Erase(EraseTarget::Block));
    window.step(1);
    assert_eq!(window.confirm, None);

    window.ask(&Ask::Erase(EraseTarget::All));
    type_text(&mut window, "a");
    assert_eq!(window.confirm, None);
}

#[test]
fn a_period_erasure_takes_what_is_listed() {
    let (mut window, _reader) = listed_with_preview();
    window.ask(&Ask::Erase(EraseTarget::Period));
    assert_eq!(window.confirm, None, "no period chosen");

    window.ask(&Ask::Period(Period::Week));
    window.ask(&Ask::Failed(true));
    window.ask(&Ask::Erase(EraseTarget::Period));

    let Some(Erasure::Matching(filter)) = &window.confirm else {
        panic!("{:?}", window.confirm);
    };
    assert!(filter.failed && filter.since.is_some());
}

#[test]
fn an_erasure_lists_again_and_tells_when_it_failed() {
    let (mut window, reader) = listed_with_preview();
    reader.requests();

    window.erased(status(State::Active), true);
    assert_eq!(window.message, None);
    reader.listing_asked();

    window.erased(status(State::Active), false);
    assert_eq!(
        window.message,
        Some(Msg::Terminal(TerminalMsg::HistoryWindowEraseFailed))
    );
    window.ask(&Ask::Failed(true));
    assert_eq!(window.message, None);
}
