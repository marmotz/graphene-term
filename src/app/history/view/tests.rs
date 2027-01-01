use egui::{Event, PointerButton, Pos2, Rect, pos2};

use super::*;
use crate::app::compare::Source;
use crate::app::export::view::Piece;
use crate::app::history::Shown;
use crate::app::history::tests::{preview, row, window};
use crate::state::history::reader::Listing;
use crate::state::history::store::Filter;
use crate::state::history::writer::Erasure;
use crate::terminal::PaneId;
use crate::timeline::BlockId;

struct Drawn {
    asked: Option<Ask>,
    texts: Vec<(String, Rect)>,
    bounds: Vec<Rect>,
}

fn frame(
    ctx: &egui::Context,
    screen: egui::Vec2,
    events: Vec<Event>,
    window: &mut HistoryWindow,
) -> Drawn {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
        events,
        ..Default::default()
    };
    let mut asked = None;
    let mut output = ctx.run_ui(input, |ui| {
        asked = asked.take().or(show(ui, window, Lang::EnUs, None).asked);
    });
    output.textures_delta.clear();
    let mut texts = Vec::new();
    let mut bounds = Vec::new();
    for clipped in &output.shapes {
        let rect = clipped
            .shape
            .visual_bounding_rect()
            .intersect(clipped.clip_rect);
        if !rect.is_positive() {
            continue;
        }
        if let egui::Shape::Text(text) = &clipped.shape {
            texts.push((text.galley.text().to_owned(), rect));
        }
        bounds.push(rect);
    }
    Drawn {
        asked,
        texts,
        bounds,
    }
}

/// Frames until the box is shown: its first pass only measures it.
fn settled(ctx: &egui::Context, screen: egui::Vec2, window: &mut HistoryWindow) -> Drawn {
    for _ in 0..3 {
        frame(ctx, screen, Vec::new(), window);
    }
    frame(ctx, screen, Vec::new(), window)
}

fn find(drawn: &Drawn, text: &str) -> Rect {
    drawn
        .texts
        .iter()
        .find(|(shown, _)| shown.contains(text))
        .unwrap_or_else(|| panic!("{text} not drawn in {:?}", drawn.texts))
        .1
}

fn click(
    ctx: &egui::Context,
    screen: egui::Vec2,
    window: &mut HistoryWindow,
    at: Pos2,
) -> Option<Ask> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    [
        vec![Event::PointerMoved(at), button(true)],
        vec![button(false)],
    ]
    .into_iter()
    .fold(None, |asked, events| {
        asked.or(frame(ctx, screen, events, window).asked)
    })
}

/// A window listing `count` blocks, the first one previewed.
fn listed(count: i64, more: bool) -> HistoryWindow {
    let (mut window, _reader) = window(State::Active, true);
    let rows: Vec<_> = (0..count)
        .map(|n| row(n + 1, &format!("command {}", n + 1)))
        .collect();
    window.loaded = true;
    window.selected = rows.first().map(|row| row.id);
    window.shown = rows.first().map(|first| {
        let preview = preview(first, "the output");
        let lines = preview
            .header
            .iter()
            .chain(&preview.output)
            .map(|line| {
                line.iter()
                    .map(|span| crate::app::export::view::Piece {
                        text: span.text.clone(),
                        fg: egui::Color32::WHITE,
                        bg: egui::Color32::TRANSPARENT,
                        italic: false,
                        underline: false,
                        strikethrough: false,
                    })
                    .collect()
            })
            .collect();
        Shown {
            preview,
            lines,
            wrapped: Default::default(),
        }
    });
    window.listing = Listing {
        rows,
        more,
        hosts: vec!["me@box".to_owned()],
    };
    window
}

const SCREEN: egui::Vec2 = egui::vec2(1200.0, 800.0);

#[test]
fn the_list_sits_beside_the_preview_under_the_filters() {
    let ctx = egui::Context::default();
    let mut window = listed(3, false);
    let drawn = settled(&ctx, SCREEN, &mut window);

    let title = find(&drawn, "Block history");
    let search = find(&drawn, "Search commands and output");
    let failed = find(&drawn, "Failed only");
    let first = find(&drawn, "command 1");
    let second = find(&drawn, "command 2");
    let output = find(&drawn, "the output");
    let close = find(&drawn, "Close");
    let count = find(&drawn, "3 blocks");
    assert!(title.bottom() <= search.top());
    assert!(search.bottom() <= failed.top());
    assert!(failed.bottom() <= first.top());
    assert!(first.bottom() <= second.top());
    assert!(output.left() > first.right(), "{output:?} {first:?}");
    assert!(close.top() > second.bottom());
    assert!(count.right() < close.left());
    for filter in ["This folder only", "All hosts", "Any time"] {
        let rect = find(&drawn, filter);
        assert!(
            (rect.center().y - failed.center().y).abs() < 6.0,
            "{filter}"
        );
    }
}

#[test]
fn a_small_window_keeps_everything_inside() {
    for screen in [egui::vec2(420.0, 320.0), egui::vec2(700.0, 480.0)] {
        let ctx = egui::Context::default();
        let mut window = listed(40, true);
        window.period = Period::Week;
        for confirm in [None, Some(Erasure::Matching(Filter::default()))] {
            window.confirm = confirm;
            check_inside(&ctx, screen, &mut window);
        }
    }
}

fn check_inside(ctx: &egui::Context, screen: egui::Vec2, window: &mut HistoryWindow) {
    let drawn = settled(ctx, screen, window);

    let close = find(&drawn, "Close");
    assert!(close.bottom() <= screen.y, "{close:?} in {screen:?}");
    let inside = Rect::from_min_size(Pos2::ZERO, screen).expand(1.0);
    for rect in &drawn.bounds {
        assert!(inside.contains_rect(*rect), "{rect:?} out of {screen:?}");
    }
}

#[test]
fn a_click_on_a_row_selects_it_and_close_closes() {
    let ctx = egui::Context::default();
    let mut window = listed(3, false);
    let drawn = settled(&ctx, SCREEN, &mut window);

    let second = find(&drawn, "command 2").center();
    assert_eq!(
        click(&ctx, SCREEN, &mut window, second),
        Some(Ask::Select(2))
    );
    let close = find(&drawn, "Close").center();
    assert_eq!(click(&ctx, SCREEN, &mut window, close), Some(Ask::Close));
    let failed = find(&drawn, "Failed only").center();
    assert_eq!(
        click(&ctx, SCREEN, &mut window, failed),
        Some(Ask::Failed(true))
    );
    assert_eq!(
        click(&ctx, SCREEN, &mut window, pos2(5.0, 5.0)),
        Some(Ask::Close)
    );
}

#[test]
fn a_history_turned_off_without_blocks_only_offers_to_turn_it_on() {
    let ctx = egui::Context::default();
    let (mut window, _reader) = window(State::Off, false);
    window.loaded = true;
    let drawn = settled(&ctx, SCREEN, &mut window);

    let title = find(&drawn, "Block history");
    let close = find(&drawn, "Close");
    assert!(close.bottom() - title.top() < 200.0, "{title:?} {close:?}");
    find(&drawn, "Off: nothing is recorded.");
    let button = find(&drawn, "Turn on").center();
    assert!(
        !drawn
            .texts
            .iter()
            .any(|(text, _)| text.contains("Search commands"))
    );
    assert_eq!(click(&ctx, SCREEN, &mut window, button), Some(Ask::Enable));
}

#[test]
fn a_missing_key_is_erased_only_once_confirmed() {
    let ctx = egui::Context::default();
    let (mut window, _reader) = window(State::Unavailable(Problem::KeyMissing), true);
    window.loaded = true;
    let drawn = settled(&ctx, SCREEN, &mut window);

    let start = find(&drawn, "Erase and start over…").center();
    assert_eq!(
        click(&ctx, SCREEN, &mut window, start),
        Some(Ask::StartOver)
    );
    window.ask(&Ask::StartOver);
    let drawn = settled(&ctx, SCREEN, &mut window);
    let confirm = drawn
        .texts
        .iter()
        .find(|(text, _)| text == "Erase and start over")
        .expect("the confirmation")
        .1
        .center();
    assert_eq!(
        click(&ctx, SCREEN, &mut window, confirm),
        Some(Ask::ConfirmStartOver)
    );
}

#[test]
fn the_end_of_a_partial_list_asks_for_more() {
    let ctx = egui::Context::default();
    let mut window = listed(3, true);
    window.limit = 3;

    let drawn = frame(&ctx, SCREEN, Vec::new(), &mut window);
    let asked = drawn
        .asked
        .or_else(|| frame(&ctx, SCREEN, Vec::new(), &mut window).asked);

    assert_eq!(asked, Some(Ask::More));
}

#[test]
fn a_row_tells_when_where_and_how_it_failed() {
    let mut failed_row = row(1, "false");
    failed_row.exit_code = Some(3);
    failed_row.host = Some("me@box".to_owned());

    let details = details(&failed_row, None, Lang::EnUs);

    assert!(details.starts_with("exit 3 · "), "{details}");
    assert!(details.contains("me@box"), "{details}");
    assert!(details.ends_with("2 s"), "{details}");
    assert_eq!(first_line("a\nb"), "a …");

    let mut interrupted = row(1, "make");
    interrupted.exit_code = None;
    interrupted.interrupted = true;
    let told = super::details(&interrupted, None, Lang::EnUs);
    assert!(told.starts_with("interrupted · "), "{told}");
    let done = super::details(&row(2, "ls"), None, Lang::EnUs);
    assert!(!done.contains("interrupted"), "{done}");
}

#[test]
fn the_list_and_the_preview_show_an_interrupted_command() {
    let ctx = egui::Context::default();
    let mut window = listed(3, false);
    window.listing.rows[0].interrupted = true;
    let Some(shown) = &mut window.shown else {
        panic!("no preview");
    };
    shown.preview.record.interrupted = true;

    let drawn = settled(&ctx, SCREEN, &mut window);

    let told = drawn
        .texts
        .iter()
        .filter(|(text, ..)| text.starts_with("interrupted · "))
        .count();
    assert_eq!(told, 2);
}

#[test]
fn the_actions_sit_between_the_preview_and_the_footer() {
    let ctx = egui::Context::default();
    let mut window = listed(3, false);
    let drawn = settled(&ctx, SCREEN, &mut window);

    let output = find(&drawn, "the output");
    let close = find(&drawn, "Close");
    for label in ["Reinsert", "Copy", "Export…", "Erase"] {
        let rect = find(&drawn, label);
        assert!(rect.top() > output.bottom(), "{label}");
        assert!(rect.bottom() < close.top(), "{label}");
    }
    let reinsert = find(&drawn, "Reinsert").center();
    assert_eq!(
        click(&ctx, SCREEN, &mut window, reinsert),
        Some(Ask::Reinsert)
    );
    let export = find(&drawn, "Export…").center();
    assert_eq!(click(&ctx, SCREEN, &mut window, export), Some(Ask::Export));
}

/// Opens the menu `menu` and clicks its `entry`.
fn pick(window: &mut HistoryWindow, menu: &str, entry: &str) -> Option<Ask> {
    let ctx = egui::Context::default();
    let drawn = settled(&ctx, SCREEN, window);
    let at = find(&drawn, menu).center();
    assert_eq!(click(&ctx, SCREEN, window, at), None);
    let drawn = settled(&ctx, SCREEN, window);
    let at = find(&drawn, entry).center();
    click(&ctx, SCREEN, window, at)
}

#[test]
fn the_menus_offer_the_copies_and_the_erasures() {
    let mut window = listed(3, false);
    window.shown.as_mut().unwrap().preview.record.text = "the output".to_owned();

    assert_eq!(
        pick(&mut window, "Copy", "Command and output"),
        Some(Ask::Copy(CopyPart::Both))
    );
    assert_eq!(
        pick(&mut window, "Erase", "This block…"),
        Some(Ask::Erase(EraseTarget::Block))
    );
    assert_eq!(
        pick(&mut window, "Erase", "Erase all…"),
        Some(Ask::Erase(EraseTarget::All))
    );
    window.period = Period::Week;
    assert_eq!(
        pick(&mut window, "Erase", "Blocks of this period…"),
        Some(Ask::Erase(EraseTarget::Period))
    );
}

#[test]
fn an_erasure_is_confirmed_in_place_of_the_actions() {
    let ctx = egui::Context::default();
    let mut window = listed(3, false);
    window.ask(&Ask::Erase(EraseTarget::Block));
    let drawn = settled(&ctx, SCREEN, &mut window);

    find(&drawn, "Erase this block? This cannot be undone.");
    assert!(!drawn.texts.iter().any(|(text, _)| text == "Reinsert"));
    let erase = drawn
        .texts
        .iter()
        .find(|(text, _)| text == "Erase")
        .expect("the confirmation")
        .1
        .center();
    assert_eq!(
        click(&ctx, SCREEN, &mut window, erase),
        Some(Ask::ConfirmErase)
    );
    let cancel = find(&drawn, "Cancel").center();
    assert_eq!(
        click(&ctx, SCREEN, &mut window, cancel),
        Some(Ask::CancelErase)
    );
}

#[test]
fn why_an_action_failed_shows_in_the_footer() {
    let ctx = egui::Context::default();
    let mut window = listed(3, false);
    window.refused(crate::assistant::answer::Refusal::NotAtPrompt);
    let drawn = settled(&ctx, SCREEN, &mut window);

    let why = find(&drawn, "waiting at its prompt");
    assert!(why.right() < find(&drawn, "Close").left());
}

fn pieces(texts: &[&str]) -> Vec<Piece> {
    texts
        .iter()
        .map(|text| Piece {
            text: (*text).to_owned(),
            fg: egui::Color32::WHITE,
            bg: egui::Color32::TRANSPARENT,
            italic: false,
            underline: false,
            strikethrough: false,
        })
        .collect()
}

#[test]
fn long_lines_of_the_preview_wrap_without_splitting_a_character_and_empty_ones_keep_their_row() {
    let text = |lines: &[Vec<Piece>], columns| -> Vec<String> {
        wrap(lines, columns)
            .iter()
            .map(|row| row.iter().map(|piece| piece.text.as_str()).collect())
            .collect()
    };
    let lines = [pieces(&["abcde", "fg"]), Vec::new(), pieces(&["ab"])];
    assert_eq!(text(&lines, 3), ["abc", "def", "g", "", "ab"]);
    // A wide character is not split across rows.
    let wide = [pieces(&["a\u{4e16}\u{754c}"])];
    assert_eq!(text(&wide, 2), ["a", "\u{4e16}", "\u{754c}"]);
}

#[test]
fn a_long_output_line_stays_inside_the_preview() {
    let ctx = egui::Context::default();
    let mut window = listed(1, false);
    let long = "x".repeat(2000);
    window.shown.as_mut().unwrap().lines = vec![pieces(&[&long])];
    settled(&ctx, SCREEN, &mut window);
    let shown = window.shown.as_ref().unwrap();
    assert!(shown.wrapped.1.len() > 1, "{}", shown.wrapped.1.len());
    check_inside(&ctx, SCREEN, &mut window);
}

/// Right and bottom edges of what is drawn, the dimming of the window aside.
fn box_of(drawn: &Drawn, screen: egui::Vec2) -> Rect {
    drawn
        .bounds
        .iter()
        .filter(|rect| rect.width() < screen.x)
        .fold(Rect::NOTHING, |all, &rect| all.union(rect))
}

/// Drags the corner of the box by `delta` and returns the box then drawn.
fn drag_corner(
    ctx: &egui::Context,
    screen: egui::Vec2,
    window: &mut HistoryWindow,
    delta: egui::Vec2,
) -> Rect {
    settled(ctx, screen, window);
    let grip = ctx.read_response(egui::Id::unique("history grip"));
    let from = grip.expect("the grip").rect.center();
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    for events in [
        vec![Event::PointerMoved(from)],
        vec![button(from, true)],
        vec![Event::PointerMoved(from + delta)],
        vec![button(from + delta, false)],
    ] {
        frame(ctx, screen, events, window);
    }
    box_of(&settled(ctx, screen, window), screen)
}

#[test]
fn dragging_the_corner_resizes_the_box_and_the_size_is_kept() {
    let ctx = egui::Context::default();
    let screen = egui::vec2(1600.0, 1000.0);
    let mut window = listed(3, false);
    let before = box_of(&settled(&ctx, screen, &mut window), screen);
    let after = drag_corner(&ctx, screen, &mut window, egui::vec2(100.0, 50.0));
    assert!(
        (after.width() - before.width() - 200.0).abs() < 3.0,
        "{before:?} {after:?}"
    );
    assert!(
        (after.height() - before.height() - 100.0).abs() < 3.0,
        "{before:?} {after:?}"
    );

    // Another opening of the window, in the same egui context.
    let mut again = listed(3, false);
    let reopened = box_of(&settled(&ctx, screen, &mut again), screen);
    assert!(
        (reopened.width() - after.width()).abs() < 1.0,
        "{reopened:?}"
    );
}

#[test]
fn the_box_cannot_be_dragged_past_the_window_or_below_its_smallest_size() {
    let ctx = egui::Context::default();
    let mut window = listed(3, false);
    let big = drag_corner(&ctx, SCREEN, &mut window, egui::vec2(900.0, 900.0));
    assert!(
        Rect::from_min_size(Pos2::ZERO, SCREEN).contains_rect(big),
        "{big:?}"
    );
    let small = drag_corner(&ctx, SCREEN, &mut window, egui::vec2(-900.0, -900.0));
    assert!(
        small.width() >= 300.0 && small.height() >= 220.0,
        "{small:?}"
    );
    check_inside(&ctx, SCREEN, &mut window);
}

/// The entry `entry` of the **Compare** menu of `window`, clicked.
fn compare_menu(window: &mut HistoryWindow, entry: &str) -> Option<Ask> {
    let ctx = egui::Context::default();
    let drawn = settled(&ctx, SCREEN, window);
    let at = find(&drawn, "Compare").center();
    click(&ctx, SCREEN, window, at);
    let drawn = settled(&ctx, SCREEN, window);
    let at = find(&drawn, entry).center();
    click(&ctx, SCREEN, window, at)
}

#[test]
fn the_compare_menu_marks_the_selected_block() {
    let mut window = listed(2, false);

    let asked = compare_menu(&mut window, "Mark for comparison");

    assert_eq!(asked, Some(Ask::Mark));
}

#[test]
fn the_selected_block_is_compared_with_another_marked_one_only() {
    let mut window = listed(2, false);
    assert_eq!(compare_menu(&mut window, "Compare with marked block"), None);

    let mut window = listed(2, false);
    window.marked = window.compared_side().map(|side| side.source);
    assert_eq!(compare_menu(&mut window, "Compare with marked block"), None);

    let mut window = listed(2, false);
    window.marked = Some(Source::Block {
        pane: PaneId(1),
        block: BlockId(1),
    });
    assert_eq!(
        compare_menu(&mut window, "Compare with marked block"),
        Some(Ask::CompareWithMarked)
    );
}

#[test]
fn the_footer_tells_that_the_selected_block_is_marked() {
    let mut window = listed(2, false);
    let ctx = egui::Context::default();
    let marked = "Block marked for comparison.";
    let drawn = settled(&ctx, SCREEN, &mut window);
    assert!(!drawn.texts.iter().any(|(text, _)| text == marked));

    window.marked = window.compared_side().map(|side| side.source);
    let drawn = settled(&ctx, SCREEN, &mut window);

    find(&drawn, marked);
}

#[test]
fn an_interrupted_command_is_not_compared() {
    let mut window = listed(1, false);
    window.shown.as_mut().unwrap().preview.record.interrupted = true;

    assert!(window.compared_side().is_none());
}
