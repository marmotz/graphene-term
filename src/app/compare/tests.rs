use std::cell::RefCell;
use std::time::{Duration, UNIX_EPOCH};

use egui::{Event, PointerButton, Pos2, Rect, vec2};

use super::side as side_of;
use super::*;
use crate::i18n::Lang;
use crate::platform::clock;
use crate::renderer::frame::redact::{Redactor, ScreenMask};
use crate::state::compare::{CompareState, ViewMode};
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
fn a_block_is_compared_with_its_previous_run_in_the_pane() {
    let mut session = Session::new(100);
    session.command("make", &["one"], 0);
    session.command("ls", &[], 0);
    session.command("make", &["two"], 1);
    let ids: Vec<BlockId> = session.timeline.blocks().iter().map(|b| b.id).collect();

    let [old, new] = previous_sides(&session.timeline, PANE, ids[2]).expect("two sides");

    assert_eq!(old.lines, ["one"]);
    assert_eq!(new.lines, ["two"]);
    assert!(previous_sides(&session.timeline, PANE, ids[1]).is_none());
    assert!(previous_sides(&session.timeline, PANE, ids[0]).is_none());
}

#[test]
fn only_a_finished_command_gives_a_side() {
    let (session, ids) = three_commands();

    let first = side_of(&session.timeline, PANE, ids[0]).expect("a side");

    assert_eq!(
        first.source,
        Source::Block {
            pane: PANE,
            block: ids[0]
        }
    );
    assert_eq!(first.lines, ["one", "two"]);
    let running = session.timeline.current().id;
    assert!(side_of(&session.timeline, PANE, running).is_none());
}

#[test]
fn the_window_holds_one_mark_which_another_block_can_be_compared_with() {
    let source = |block| Source::Block {
        pane: PANE,
        block: BlockId(block),
    };
    let mut compares = Compares::default();
    assert_eq!(compares.marked_for(source(1), |_| true), None);

    compares.mark(source(1));
    compares.mark(source(2));

    assert_eq!(compares.marked_for(source(3), |_| true), Some(source(2)));
    assert_eq!(compares.marked_for(source(1), |_| true), Some(source(2)));
    assert_eq!(compares.marked_for(source(2), |_| true), None);
    // Its block is gone with its pane or out of the scrollback.
    assert_eq!(compares.marked_for(source(3), |_| false), None);
}

#[test]
fn the_older_side_is_on_the_left_whatever_the_order_given() {
    let at = |block, seconds: u64| Side {
        started_at: Some(UNIX_EPOCH + Duration::from_secs(seconds)),
        ..side(block, &[])
    };
    let mut sides = [at(1, 20), at(2, 10)];

    sides = older_first(sides);

    assert_eq!(sides[0].command.as_deref(), Some("run 2"));

    let mut unknown = [side(1, &[]), at(2, 10)];
    unknown = older_first(unknown);
    assert_eq!(unknown[0].command.as_deref(), Some("run 1"));
}

#[test]
fn asking_for_the_same_pair_again_shows_its_tab() {
    let mut compares = Compares::default();

    assert!(compares.open(pair(1, 2), None).is_some());
    assert!(compares.open(pair(1, 3), None).is_some());
    assert!(compares.open(pair(2, 1), None).is_none());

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

    compares.set_comparison(closed.id, 0, compare(&["a"], &["b"], false));
    assert!(compares.tabs()[0].comparison.is_none());
    compares.set_comparison(open.id, 0, compare(&["a"], &["b"], false));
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
    draw_as(ctx, tab, ViewMode::Unified, events, None).0
}

/// The texts of [`draw`] laid out as `mode`, and what the buttons asked.
fn draw_as(
    ctx: &egui::Context,
    tab: &mut CompareTab,
    mode: ViewMode,
    events: Vec<Event>,
    redactor: Option<&RefCell<Redactor>>,
) -> (Vec<(String, Rect)>, Option<Ask>) {
    let screen = Rect::from_min_size(Pos2::ZERO, SCREEN);
    let mut events = Some(events);
    let mut texts = Vec::new();
    let mut asked = None;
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
        let shown = CompareState {
            view: mode,
            ignore_noise: tab.ignore_noise,
        };
        let mut output = ctx.run_ui(input, |ui| {
            asked = asked.or(show(
                ui,
                screen,
                tab,
                shown,
                Lang::EnUs,
                &Palette::default(),
                ScreenMask::new(redactor),
            ));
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
    (texts, asked)
}

/// The events of a click at the center of `rect`.
fn click(rect: Rect) -> Vec<Event> {
    let at = rect.center();
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    vec![Event::PointerMoved(at), button(true), button(false)]
}

fn tab(old: &[&str], new: &[&str]) -> CompareTab {
    let mut compares = Compares::default();
    let job = compares
        .open([side(1, old), side(2, new)], None)
        .expect("new tab");
    compares.set_comparison(job.id, job.generation, compare(old, new, false));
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

    draw(&ctx, &mut tab, click(fold));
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

#[test]
fn swapping_the_sides_computes_again_and_drops_the_outdated_result() {
    let mut compares = Compares::default();
    let first = compares.open(pair(1, 2), None).expect("new tab");
    compares.tabs[0].unfolded.insert(0);
    compares.tabs[0].current = Some(0);

    let job = compares.swap().expect("a shown tab");

    assert_eq!((job.id, job.generation), (first.id, 1));
    assert_eq!(compares.tabs()[0].old.command.as_deref(), Some("run 2"));
    assert!(compares.tabs()[0].swapped);
    assert_eq!(compares.tabs()[0].newer().command.as_deref(), Some("run 2"));
    assert!(compares.tabs()[0].unfolded.is_empty());
    assert_eq!(compares.tabs()[0].current, None);
    compares.set_comparison(first.id, first.generation, compare(&["a"], &["b"], false));
    assert!(compares.tabs()[0].comparison.is_none(), "outdated");
    compares.set_comparison(job.id, job.generation, compare(&["b"], &["a"], false));
    assert!(compares.tabs()[0].comparison.is_some());
    // Still the tab of this pair.
    assert!(compares.open(pair(1, 2), None).is_none());

    compares.leave();
    assert!(compares.swap().is_none(), "nothing shown");
}

#[test]
fn the_view_chosen_is_the_one_of_every_comparison() {
    let mut compares = Compares::default();
    assert_eq!(compares.view(), ViewMode::Unified);

    let remembered = compares.set_view(ViewMode::SideBySide);

    assert_eq!(remembered.view, ViewMode::SideBySide);
    assert_eq!(compares.view(), ViewMode::SideBySide);
    compares.remember(CompareState::default());
    assert_eq!(compares.view(), ViewMode::Unified);
}

#[test]
fn moving_between_differences_stops_at_both_ends() {
    assert_eq!(Jump::Next.from(None, 3), Some(0));
    assert_eq!(Jump::Previous.from(None, 3), Some(2));
    assert_eq!(Jump::Next.from(Some(0), 3), Some(1));
    assert_eq!(Jump::Next.from(Some(2), 3), Some(2));
    assert_eq!(Jump::Previous.from(Some(0), 3), Some(0));
    assert_eq!(Jump::Next.from(None, 0), None);
}

#[test]
fn side_by_side_puts_each_side_of_a_line_in_its_half() {
    let mut tab = tab(&["same", "old line"], &["same", "new line", "more"]);

    let (texts, _) = draw_as(
        &egui::Context::default(),
        &mut tab,
        ViewMode::SideBySide,
        Vec::new(),
        None,
    );

    let old = place(&texts, "old line");
    let new = place(&texts, "new line");
    assert!((old.top() - new.top()).abs() <= 1.0, "face to face");
    assert!(old.right() < SCREEN.x / 2.0);
    assert!(new.left() > SCREEN.x / 2.0);
    assert!(place(&texts, "more").left() > SCREEN.x / 2.0);
    assert_eq!(texts.iter().filter(|(text, _)| text == "same").count(), 2);
}

#[test]
fn a_sideways_scroll_moves_both_halves_which_stay_in_place() {
    let long = "x".repeat(200);
    let mut tab = tab(&["ab", &long], &["cd", &long]);
    let ctx = egui::Context::default();
    let mode = ViewMode::SideBySide;
    let signs = |texts: &[(String, Rect)]| [place(texts, "-"), place(texts, "+")];
    let (before, _) = draw_as(&ctx, &mut tab, mode, Vec::new(), None);

    tab.scroll = Some(Scroll::Sideways(8));
    draw_as(&ctx, &mut tab, mode, Vec::new(), None);
    let mut after = Vec::new();
    for _ in 0..30 {
        after = draw_as(&ctx, &mut tab, mode, Vec::new(), None).0;
    }

    assert_eq!(signs(&before), signs(&after));
    // The short texts went under the start of their half.
    for text in ["ab", "cd"] {
        place(&before, text);
        assert!(!after.iter().any(|(shown, _)| shown == text), "{text}");
    }
}

#[test]
fn the_buttons_ask_for_the_other_view_and_the_swap() {
    let mut tab = tab(&["a"], &["b"]);
    let ctx = egui::Context::default();
    let texts = draw(&ctx, &mut tab, Vec::new());
    let bar = [
        "Previous",
        "Next",
        "Unified",
        "Side by side",
        "Swap sides",
        "Copy the diff",
    ];
    let tops: Vec<f32> = bar
        .iter()
        .map(|text| place(&texts, text).center().y)
        .collect();
    assert!(
        tops.iter().all(|top| (top - tops[0]).abs() <= 1.0),
        "{tops:?}"
    );
    assert!(place(&texts, NOISE_LABEL).top() > place(&texts, "Copy the diff").bottom());

    let mode = ViewMode::Unified;
    let (_, asked) = draw_as(
        &ctx,
        &mut tab,
        mode,
        click(place(&texts, "Side by side")),
        None,
    );
    assert_eq!(asked, Some(Ask::View(ViewMode::SideBySide)));
    let (_, asked) = draw_as(
        &ctx,
        &mut tab,
        mode,
        click(place(&texts, "Swap sides")),
        None,
    );
    assert_eq!(asked, Some(Ask::Swap));
    let (_, asked) = draw_as(
        &ctx,
        &mut tab,
        mode,
        click(place(&texts, NOISE_LABEL)),
        None,
    );
    assert_eq!(asked, Some(Ask::IgnoreNoise(true)));
    let (_, asked) = draw_as(
        &ctx,
        &mut tab,
        mode,
        click(place(&texts, "Copy the diff")),
        None,
    );
    assert_eq!(asked, Some(Ask::Copy));
}

#[test]
fn identical_outputs_leave_nothing_to_copy() {
    let mut tab = tab(&["a"], &["a"]);
    let ctx = egui::Context::default();
    let texts = draw(&ctx, &mut tab, Vec::new());

    let mode = ViewMode::Unified;
    let (_, asked) = draw_as(
        &ctx,
        &mut tab,
        mode,
        click(place(&texts, "Copy the diff")),
        None,
    );

    assert_eq!(asked, None);
    assert_eq!(tab.diff(Lang::EnUs), None);
}

#[test]
fn the_diff_goes_from_the_left_side_to_the_right_one_with_command_and_time() {
    let mut tab = tab(&["a"], &["b"]);
    let started = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    tab.old.started_at = Some(started);
    tab.old.command = Some("make\ntest".to_owned());
    tab.new.command = None;

    let diff = tab.diff(Lang::EnUs).expect("a difference");

    let at = clock::local_datetime(started).expect("a local time");
    let header = format!(
        "--- make test\t{} {:02}:{:02}\n+++ No command\n",
        at.date.iso(),
        at.hour,
        at.minute
    );
    assert_eq!(diff, format!("{header}@@ -1 +1 @@\n-a\n+b\n"));
}

const NOISE_LABEL: &str = "Ignore dates, durations, identifiers";

#[test]
fn the_swapped_sides_keep_their_names() {
    let mut tab = tab(&["a"], &["b"]);
    tab.swapped = true;

    let texts = draw(&egui::Context::default(), &mut tab, Vec::new());

    assert!(place(&texts, "− Newer").right() < SCREEN.x / 2.0);
    assert!(place(&texts, "+ Older").left() > SCREEN.x / 2.0);
}

#[test]
fn the_next_and_previous_differences_are_brought_into_view() {
    let old: Vec<String> = (0..300).map(|i| format!("line {i}")).collect();
    let mut new = old.clone();
    new[100] = "first change".to_owned();
    new[250] = "second change".to_owned();
    let old: Vec<&str> = old.iter().map(String::as_str).collect();
    let new: Vec<&str> = new.iter().map(String::as_str).collect();
    for mode in [ViewMode::Unified, ViewMode::SideBySide] {
        let mut tab = tab(&old, &new);
        // Unfolded, the differences are far apart.
        tab.unfolded.extend(0..3);
        let ctx = egui::Context::default();
        let texts = draw_as(&ctx, &mut tab, mode, Vec::new(), None).0;
        assert!(!texts.iter().any(|(text, _)| text == "first change"));

        tab.jump = Some(Jump::Next);
        let texts = draw_as(&ctx, &mut tab, mode, Vec::new(), None).0;
        assert_eq!(tab.current, Some(0));
        place(&texts, "first change");
        place(&texts, "1/2");

        let texts = draw_as(&ctx, &mut tab, mode, click(place(&texts, "Next")), None).0;
        place(&texts, "second change");
        place(&texts, "2/2");

        tab.jump = Some(Jump::Previous);
        let texts = draw_as(&ctx, &mut tab, mode, Vec::new(), None).0;
        place(&texts, "first change");
        assert_eq!(tab.current, Some(0));
    }
}

#[test]
fn lines_differing_by_noise_show_the_newer_text_and_say_it_is_ignored() {
    let (old, new) = (["done in 1s"], ["done in 2s"]);
    let mut tab = tab(&old, &new);
    tab.ignore_noise = true;
    tab.comparison = Some(compare(&old, &new, true));

    let texts = draw(&egui::Context::default(), &mut tab, Vec::new());

    place(
        &texts,
        "The two outputs are identical, dates, durations and identifiers aside.",
    );
    place(&texts, "done in 2s");
    assert!(!texts.iter().any(|(text, _)| text == "done in 1s"));
}

#[test]
fn swapped_sides_still_show_the_newer_text_of_the_lines_differing_by_noise() {
    let mut tab = tab(&["done in 2s"], &["done in 1s"]);
    tab.swapped = true;
    tab.ignore_noise = true;
    tab.comparison = Some(compare(&["done in 2s"], &["done in 1s"], true));

    let texts = draw(&egui::Context::default(), &mut tab, Vec::new());

    place(&texts, "done in 2s");
    assert!(!texts.iter().any(|(text, _)| text == "done in 1s"));
}

#[test]
fn changing_the_noise_choice_computes_every_comparison_again() {
    let mut compares = Compares::default();
    let first = compares.open(pair(1, 2), None).expect("new tab");
    compares.open(pair(1, 3), None);
    assert!(!first.ignore_noise, "off the first time");
    compares.set_comparison(first.id, 0, compare(&["a"], &["b"], false));
    compares.tabs[0].current = Some(0);

    let remembered = compares.set_ignore_noise(true);
    let jobs = compares.refresh();

    assert!(remembered.ignore_noise);
    assert_eq!(jobs.len(), 2);
    assert!(jobs.iter().all(|job| job.ignore_noise));
    assert_eq!((jobs[0].id, jobs[0].generation), (first.id, 1));
    assert!(compares.tabs()[0].comparison.is_none());
    assert_eq!(compares.tabs()[0].current, None);
    assert!(compares.refresh().is_empty(), "up to date");
    let opened = compares.open(pair(2, 3), None).expect("new tab");
    assert!(opened.ignore_noise);
}

#[test]
fn a_comparison_with_the_history_says_secrets_are_masked_on_both_sides() {
    let mut tab = tab(&["a"], &["b"]);
    let note = "One side comes from the block history, which masks secrets: they are masked on both sides.";
    let texts = draw(&egui::Context::default(), &mut tab, Vec::new());
    assert!(!texts.iter().any(|(text, _)| text == note));

    tab.old.source = Source::History(crate::state::history::Fingerprint([1; 32]));
    let texts = draw(&egui::Context::default(), &mut tab, Vec::new());

    assert!(place(&texts, note).top() < place(&texts, "+1").top());
}

const TOKEN: &str = "ghp_0123456789abcdefghijklmnopqrstuvwxyz";

#[test]
fn the_comparison_shows_no_secret_while_they_are_masked() {
    let secret = format!("token {TOKEN}");
    let other = format!("token {TOKEN} kept");
    let mut tab = tab(&["same", &secret], &["same", &other]);
    tab.old.command = Some(format!("curl -H {TOKEN}"));
    let redactor = RefCell::new(Redactor::default());
    let ctx = egui::Context::default();

    for mode in [ViewMode::Unified, ViewMode::SideBySide] {
        let (texts, _) = draw_as(&ctx, &mut tab, mode, Vec::new(), Some(&redactor));

        assert!(
            texts.iter().all(|(text, _)| !text.contains("ghp_")),
            "{texts:?}"
        );
        assert!(
            texts.iter().any(|(text, _)| text.ends_with("• kept")),
            "{texts:?}"
        );
    }

    // Switched off, the lines are shown as they are.
    let (texts, _) = draw_as(&ctx, &mut tab, ViewMode::Unified, Vec::new(), None);
    assert!(texts.iter().any(|(text, _)| *text == other), "{texts:?}");
}
