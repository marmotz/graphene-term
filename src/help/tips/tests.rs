use super::*;

fn tips() -> Tips {
    Tips::new(true, &[])
}

fn nothing_elsewhere() -> BTreeSet<String> {
    BTreeSet::new()
}

/// The tip shown next, then the bubble closed.
fn show(tips: &mut Tips) -> Option<Tip> {
    let tip = tips.next(false, nothing_elsewhere);
    tips.close();
    tip
}

#[test]
fn ids_read_back() {
    for tip in Tip::ALL {
        assert_eq!(Tip::from_id(tip.id()), Some(tip));
    }
    assert_eq!(Tip::from_id("nope"), None);
}

#[test]
fn every_tip_shows_at_least_one_action() {
    for tip in Tip::ALL {
        assert!(!tip.actions().is_empty(), "{tip:?}");
    }
}

#[test]
fn the_tip_on_splits_shows_after_its_delay_with_single_panes() {
    let mut tips = tips();
    let start = Instant::now();
    tips.appear(start);
    let due = start + CREATE_SPLIT_DELAY;
    assert_eq!(tips.tick(start, true), Some(due));
    assert_eq!(show(&mut tips), None);
    assert_eq!(tips.tick(due, true), None);
    assert_eq!(show(&mut tips), Some(Tip::CreateSplit));
    assert_eq!(tips.tick(due + CREATE_SPLIT_DELAY, true), None);
    assert_eq!(show(&mut tips), None, "once");
}

#[test]
fn the_tip_on_splits_does_not_show_once_a_tab_has_several_panes() {
    let mut tips = tips();
    let start = Instant::now();
    tips.appear(start);
    assert_eq!(tips.tick(start + CREATE_SPLIT_DELAY, false), None);
    assert_eq!(show(&mut tips), None);
}

#[test]
fn a_split_cancels_the_tip_on_splits_and_shows_the_one_on_panes() {
    let mut tips = tips();
    let start = Instant::now();
    tips.appear(start);
    assert_eq!(tips.split(), vec![Tip::CreateSplit]);
    assert_eq!(tips.tick(start + CREATE_SPLIT_DELAY, true), None);
    assert_eq!(show(&mut tips), Some(Tip::Split));
    assert_eq!(tips.split(), Vec::new(), "already noted");
    assert_eq!(show(&mut tips), None, "once");
}

#[test]
fn a_split_waiting_behind_the_tip_on_splits_replaces_it() {
    let mut tips = tips();
    let start = Instant::now();
    tips.appear(start);
    tips.tick(start + CREATE_SPLIT_DELAY, true);
    // Blocked by the palette, then split.
    assert_eq!(tips.next(true, nothing_elsewhere), None);
    tips.split();
    assert_eq!(show(&mut tips), Some(Tip::Split));
    assert_eq!(show(&mut tips), None);
}

#[test]
fn the_tip_on_tabs_shows_at_the_third_tab() {
    let mut tips = tips();
    tips.tab_opened(2);
    assert_eq!(show(&mut tips), None);
    tips.tab_opened(3);
    assert_eq!(show(&mut tips), Some(Tip::Tabs));
    tips.tab_opened(4);
    assert_eq!(show(&mut tips), None, "once");
}

#[test]
fn the_tip_on_blocks_shows_after_a_long_command() {
    let mut tips = tips();
    let threshold = Duration::from_secs(10);
    tips.command_finished(Duration::from_secs(9), threshold);
    assert_eq!(show(&mut tips), None);
    tips.command_finished(threshold, threshold);
    assert_eq!(show(&mut tips), Some(Tip::Long));
    tips.command_finished(threshold * 2, threshold);
    assert_eq!(show(&mut tips), None, "once");
}

#[test]
fn the_tip_on_the_search_shows_past_three_pages_up_in_a_row() {
    let mut tips = tips();
    tips.scrolled(30, 24);
    tips.scrolled(42, 24);
    assert_eq!(show(&mut tips), None, "exactly three pages");
    tips.scrolled(-1, 24);
    tips.scrolled(72, 24);
    assert_eq!(show(&mut tips), None, "a scroll down starts over");
    tips.scrolled(1, 24);
    assert_eq!(show(&mut tips), Some(Tip::Search));
    tips.scrolled(1000, 24);
    assert_eq!(show(&mut tips), None, "once");
}

#[test]
fn the_tip_on_the_palette_shows_at_the_tenth_shortcut() {
    let mut tips = tips();
    for _ in 1..SHORTCUTS_COUNT {
        tips.shortcut_used(Action::NewTab);
    }
    assert_eq!(show(&mut tips), None);
    tips.shortcut_used(Action::Copy);
    assert_eq!(show(&mut tips), Some(Tip::Palette));
    tips.shortcut_used(Action::Copy);
    assert_eq!(show(&mut tips), None, "once");
}

#[test]
fn no_tip_on_the_palette_once_it_was_opened() {
    let mut tips = tips();
    tips.shortcut_used(Action::CommandPalette);
    for _ in 0..SHORTCUTS_COUNT * 2 {
        tips.shortcut_used(Action::NewTab);
    }
    assert_eq!(show(&mut tips), None);
}

#[test]
fn one_tip_at_a_time() {
    let mut tips = tips();
    tips.tab_opened(3);
    tips.command_finished(Duration::from_secs(60), Duration::from_secs(10));
    assert_eq!(tips.next(false, nothing_elsewhere), Some(Tip::Tabs));
    assert_eq!(tips.shown(), Some(Tip::Tabs));
    assert_eq!(tips.next(false, nothing_elsewhere), None, "one shown");
    tips.close();
    assert_eq!(tips.next(false, nothing_elsewhere), Some(Tip::Long));
}

#[test]
fn no_tip_while_the_window_is_blocked() {
    let mut tips = tips();
    tips.tab_opened(3);
    assert_eq!(tips.next(true, nothing_elsewhere), None);
    assert_eq!(tips.shown(), None);
    assert_eq!(
        tips.next(false, nothing_elsewhere),
        Some(Tip::Tabs),
        "shown once the palette closes"
    );
}

#[test]
fn no_tip_with_the_tips_off() {
    let mut off = Tips::new(false, &[]);
    off.tab_opened(3);
    assert_eq!(show(&mut off), None);
    let mut tips = tips();
    tips.tab_opened(3);
    tips.next(false, nothing_elsewhere);
    tips.set_enabled(false);
    assert_eq!(tips.shown(), None, "turned off, the bubble goes");
}

#[test]
fn a_tip_seen_before_does_not_show() {
    let seen = ["tabs".to_owned(), "unknown".to_owned()];
    let mut tips = Tips::new(true, &seen);
    tips.tab_opened(3);
    assert_eq!(show(&mut tips), None);
}

#[test]
fn a_tip_seen_in_another_window_does_not_show() {
    let mut tips = tips();
    tips.tab_opened(3);
    let elsewhere = || BTreeSet::from(["tabs".to_owned()]);
    assert_eq!(tips.next(false, elsewhere), None);
    assert_eq!(tips.shown(), None);
}

#[test]
fn help_json_is_read_only_when_a_tip_waits() {
    let mut tips = tips();
    let mut read = false;
    tips.next(false, || {
        read = true;
        BTreeSet::new()
    });
    assert!(!read);
}
