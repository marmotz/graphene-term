use std::time::{Duration, UNIX_EPOCH};

use egui::{Event, PointerButton, Pos2, Rect, pos2, vec2};

use super::*;
use crate::i18n::Lang;
use crate::theme::palette::Palette;
use crate::timeline::compare::compare;
use crate::timeline::testing::Session;

const PANE: PaneId = PaneId(1);

fn side(block: u64, lines: &[&str]) -> Side {
    Side {
        source: Source::Block {
            pane: PANE,
            block: BlockId(block),
        },
        command: Some(format!("run {block}")),
        lines: lines.iter().map(|&line| line.to_owned()).collect(),
        status: Status::Success,
        directory: Some("/srv/project".into()),
        host: None,
        started_at: None,
        duration: None,
    }
}

fn pair(a: u64, b: u64) -> [Side; 2] {
    [side(a, &["a"]), side(b, &["b"])]
}

/// A shell which ran `first`, `second` and `third`.
fn three_commands() -> (Session, Vec<BlockId>) {
    let mut session = Session::new(100);
    session.command("first", &["one", "two"], 0);
    session.command("second", &["one", "three"], 1);
    session.command("third", &[], 0);
    let ids = session.timeline.blocks().iter().map(|b| b.id).collect();
    (session, ids)
}

#[test]
fn two_finished_blocks_give_the_text_of_their_outputs() {
    let (session, ids) = three_commands();

    let [old, new] = sides(&session.timeline, PANE, &ids[..2]).expect("two sides");

    assert_eq!(old.command.as_deref(), Some("first"));
    assert_eq!(old.lines, ["one", "two"]);
    assert_eq!(new.lines, ["one", "three"]);
    assert_eq!(new.status, Status::Failure(1));
}

#[test]
fn anything_but_two_finished_blocks_is_not_compared() {
    let (session, ids) = three_commands();
    let running = session.timeline.current().id;

    for ids in [&ids[..1], &ids[..], &[ids[0], running], &[]] {
        assert!(sides(&session.timeline, PANE, ids).is_none(), "{ids:?}");
    }
}

#[test]
fn the_older_side_is_on_the_left_whatever_the_order_given() {
    let at = |block, seconds: u64| Side {
        started_at: Some(UNIX_EPOCH + Duration::from_secs(seconds)),
        ..side(block, &[])
    };
    let mut sides = [at(1, 20), at(2, 10)];

    older_first(&mut sides);

    assert_eq!(sides[0].command.as_deref(), Some("run 2"));

    let mut unknown = [side(1, &[]), at(2, 10)];
    older_first(&mut unknown);
    assert_eq!(unknown[0].command.as_deref(), Some("run 1"));
}

#[test]
fn asking_for_the_same_pair_again_shows_its_tab() {
    let mut compares = Compares::default();

    assert!(compares.open(pair(1, 2), None).is_some());
    assert!(compares.open(pair(1, 3), None).is_some());
    assert_eq!(compares.open(pair(2, 1), None), None);

    assert_eq!(compares.tabs().len(), 2);
    assert_eq!(compares.shown(), Some(0));
}

#[test]
fn closing_the_shown_tab_shows_a_neighbour_then_the_panes() {
    let mut compares = Compares::default();
    for block in 2..5 {
        compares.open(pair(1, block), None);
    }
    compares.show(1, None);

    compares.close(1);
    assert_eq!(compares.shown(), Some(1));
    compares.close(1);
    assert_eq!(compares.shown(), Some(0));
    compares.close(0);
    assert_eq!(compares.shown(), None);
}

#[test]
fn closing_another_tab_keeps_the_shown_one() {
    let mut compares = Compares::default();
    compares.open(pair(1, 2), None);
    compares.open(pair(1, 3), None);

    compares.close(0);

    assert_eq!(compares.shown(), Some(0));
    compares.leave();
    compares.close(0);
    assert_eq!(compares.shown(), None);
}

#[test]
fn a_result_goes_to_its_tab_and_is_dropped_once_it_is_closed() {
    let mut compares = Compares::default();
    let closed = compares.open(pair(1, 2), None).expect("new tab");
    compares.close(0);
    let open = compares.open(pair(1, 2), None).expect("new tab");

    compares.set_comparison(closed, compare(&["a"], &["b"]));
    assert!(compares.tabs()[0].comparison.is_none());
    compares.set_comparison(open, compare(&["a"], &["b"]));
    assert!(compares.tabs()[0].comparison.is_some());
}

#[test]
fn another_active_pane_brings_the_panes_back() {
    let mut compares = Compares::default();
    compares.open(pair(1, 2), Some(PANE));

    compares.follow(Some(PANE), |_| true);
    assert_eq!(compares.shown(), Some(0));
    // The covered pane closed on its own: another one is active, the view stays.
    compares.follow(Some(PaneId(2)), |_| false);
    assert_eq!(compares.shown(), Some(0));
    compares.follow(Some(PaneId(3)), |_| true);
    assert_eq!(compares.shown(), None);
    assert_eq!(compares.tabs().len(), 1);
}

const SCREEN: egui::Vec2 = vec2(900.0, 500.0);

/// The texts drawn by frames of `tab`, with their rectangles; `events` go to the last.
fn draw(ctx: &egui::Context, tab: &mut CompareTab, events: Vec<Event>) -> Vec<(String, Rect)> {
    let screen = Rect::from_min_size(Pos2::ZERO, SCREEN);
    let mut events = Some(events);
    let mut texts = Vec::new();
    for frame in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events: if frame == 1 {
                events.take().unwrap_or_default()
            } else {
                Vec::new()
            },
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            show(ui, screen, tab, Lang::EnUs, &Palette::default());
        });
        output.textures_delta.clear();
        texts = output
            .shapes
            .iter()
            .filter_map(|clipped| {
                let egui::Shape::Text(text) = &clipped.shape else {
                    return None;
                };
                let rect = clipped
                    .shape
                    .visual_bounding_rect()
                    .intersect(clipped.clip_rect);
                rect.is_positive()
                    .then(|| (text.galley.text().to_owned(), rect))
            })
            .collect();
    }
    texts
}

fn tab(old: &[&str], new: &[&str]) -> CompareTab {
    let mut compares = Compares::default();
    let id = compares
        .open([side(1, old), side(2, new)], None)
        .expect("new tab");
    compares.set_comparison(id, compare(old, new));
    compares.tabs.remove(0)
}

fn place(texts: &[(String, Rect)], wanted: &str) -> Rect {
    texts
        .iter()
        .find(|(text, _)| text == wanted)
        .unwrap_or_else(|| panic!("no `{wanted}` in {texts:?}"))
        .1
}

#[test]
fn the_header_puts_each_side_in_its_column_above_the_counter() {
    let mut tab = tab(&["same", "old"], &["same", "new", "more"]);

    let texts = draw(&egui::Context::default(), &mut tab, Vec::new());

    let older = place(&texts, "− Older");
    let newer = place(&texts, "+ Newer");
    assert!(older.right() < SCREEN.x / 2.0);
    assert!(newer.left() > SCREEN.x / 2.0);
    // The glyphs of the two signs do not have the same height.
    assert!((older.top() - newer.top()).abs() <= 1.0);
    assert!(place(&texts, "run 1").right() < newer.left());
    assert!(place(&texts, "+2").top() > place(&texts, "run 2").bottom());
    place(&texts, "−1");
}

#[test]
fn the_removed_lines_are_drawn_above_the_added_ones_with_their_signs() {
    let mut tab = tab(&["same", "old"], &["same", "new"]);

    let texts = draw(&egui::Context::default(), &mut tab, Vec::new());

    assert!(place(&texts, "same").top() < place(&texts, "old").top());
    assert!(place(&texts, "old").top() < place(&texts, "new").top());
    assert!(place(&texts, "-").left() < place(&texts, "old").left());
    place(&texts, "+");
}

#[test]
fn a_click_unfolds_the_identical_lines() {
    let old: Vec<String> = (0..10).map(|i| format!("line {i}")).collect();
    let old: Vec<&str> = old.iter().map(String::as_str).collect();
    let mut new = old.clone();
    new.push("added");
    let mut tab = tab(&old, &new);
    let ctx = egui::Context::default();

    let texts = draw(&ctx, &mut tab, Vec::new());
    let fold = texts
        .iter()
        .find(|(text, _)| text.ends_with("identical lines"))
        .expect("a fold")
        .1;
    assert!(!texts.iter().any(|(text, _)| text == "line 0"));

    let at = pos2(fold.center().x, fold.center().y);
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    draw(
        &ctx,
        &mut tab,
        vec![Event::PointerMoved(at), button(true), button(false)],
    );
    let texts = draw(&ctx, &mut tab, Vec::new());

    assert_eq!(tab.unfolded.len(), 1);
    place(&texts, "line 0");
}

#[test]
fn identical_outputs_say_so() {
    let mut tab = tab(&["a", "b"], &["a", "b"]);

    let texts = draw(&egui::Context::default(), &mut tab, Vec::new());

    place(&texts, "The two outputs are identical.");
    place(&texts, "+0");
}

#[test]
fn a_comparison_still_computed_says_so() {
    let mut tab = tab(&["a"], &["b"]);
    tab.comparison = None;

    let texts = draw(&egui::Context::default(), &mut tab, Vec::new());

    place(&texts, "Comparing…");
}

#[test]
fn a_scroll_key_moves_the_lines() {
    let old: Vec<String> = (0..200).map(|i| format!("line {i}")).collect();
    let old: Vec<&str> = old.iter().map(String::as_str).collect();
    let mut tab = tab(&old, &[]);
    let ctx = egui::Context::default();
    place(&draw(&ctx, &mut tab, Vec::new()), "line 0");

    tab.scroll = Some(Scroll::Bottom);
    draw(&ctx, &mut tab, Vec::new());
    // egui animates the scroll it is asked.
    let mut texts = Vec::new();
    for _ in 0..30 {
        texts = draw(&ctx, &mut tab, Vec::new());
    }

    assert!(tab.scroll.is_none());
    place(&texts, "line 199");
}
