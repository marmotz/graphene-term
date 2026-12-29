use egui::{Event, PointerButton, Pos2, Rect, pos2};

use super::*;
use crate::app::history::Shown;
use crate::app::history::tests::{preview, row, window};
use crate::state::history::reader::Listing;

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
        Shown { preview, lines }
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
        let drawn = settled(&ctx, screen, &mut window);

        let close = find(&drawn, "Close");
        assert!(close.bottom() <= screen.y, "{close:?} in {screen:?}");
        let inside = Rect::from_min_size(Pos2::ZERO, screen).expand(1.0);
        for rect in &drawn.bounds {
            assert!(inside.contains_rect(*rect), "{rect:?} out of {screen:?}");
        }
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
}
