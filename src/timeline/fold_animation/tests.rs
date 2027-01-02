use super::*;
use alacritty_terminal::index::Line;

use crate::timeline::view::RowSource;

fn view() -> Vec<ViewRow> {
    (0..2)
        .map(|i| ViewRow {
            source: RowSource::Live,
            block: Some(BlockId(i)),
            line: Line(0),
            hidden: 0,
            top: 2 * i as u32,
            gap_before: false,
        })
        .collect()
}

fn cards(first: Fold, second: Fold) -> Vec<Card> {
    [first, second]
        .into_iter()
        .enumerate()
        .map(|(i, fold)| Card {
            rows: i..i + 1,
            clipped_top: false,
            bar: None,
            buttons: None,
            checkbox: None,
            status: None,
            chevron: Some(fold),
            bookmark: None,
            assistant: None,
            reconnect: None,
            fold_progress: 1.0,
            selected: false,
            status_bar_hovered: false,
            scroll: None,
            progress: None,
            host: None,
        })
        .collect()
}

fn progress(cards: &[Card]) -> Vec<f32> {
    cards.iter().map(|card| card.fold_progress).collect()
}

#[test]
fn a_fold_change_animates_its_chevron_only() {
    let mut animations = FoldAnimations::default();
    let start = Instant::now();
    let mut shown = cards(Fold::Unfolded, Fold::Unfolded);
    animations.apply(&mut shown, &view(), start);
    // Shown for the first time: settled, nothing runs.
    assert_eq!(progress(&shown), [1.0, 1.0]);
    assert_eq!(animations.deadline(start), None);

    let mut shown = cards(Fold::Folded, Fold::Unfolded);
    animations.apply(&mut shown, &view(), start);
    assert_eq!(progress(&shown), [0.0, 1.0]);
    assert_eq!(animations.deadline(start), Some(start + FRAME));

    let half = start + DURATION / 2;
    let mut shown = cards(Fold::Folded, Fold::Unfolded);
    animations.apply(&mut shown, &view(), half);
    assert!((shown[0].fold_progress - 0.5).abs() < 1e-3);
    assert_eq!(animations.deadline(half), Some(half + FRAME));

    let end = start + DURATION;
    let mut shown = cards(Fold::Folded, Fold::Unfolded);
    animations.apply(&mut shown, &view(), end);
    assert_eq!(progress(&shown), [1.0, 1.0]);
    assert_eq!(animations.deadline(end), None);
}

#[test]
fn a_chevron_back_in_the_view_does_not_animate() {
    let mut animations = FoldAnimations::default();
    let now = Instant::now();
    animations.apply(&mut cards(Fold::Unfolded, Fold::Unfolded), &view(), now);
    // Block 0 leaves the view, is folded meanwhile, then comes back.
    let mut only_second = cards(Fold::Unfolded, Fold::Unfolded);
    only_second[0].chevron = None;
    animations.apply(&mut only_second, &view(), now);
    let mut shown = cards(Fold::Folded, Fold::Unfolded);
    animations.apply(&mut shown, &view(), now);
    assert_eq!(progress(&shown), [1.0, 1.0]);
}

#[test]
fn bend_goes_through_a_straight_line() {
    assert_eq!(bend(Fold::Unfolded, 1.0), 1.0);
    assert_eq!(bend(Fold::Folded, 1.0), -1.0);
    // Just changed: still the other fold's V.
    assert_eq!(bend(Fold::Folded, 0.0), 1.0);
    assert_eq!(bend(Fold::Unfolded, 0.0), -1.0);
    assert_eq!(bend(Fold::Folded, 0.5), 0.0);
    assert_eq!(bend(Fold::Unfolded, 0.5), 0.0);
    assert!(bend(Fold::Folded, 0.25) > 0.0);
    assert!(bend(Fold::Folded, 0.75) < 0.0);
}
