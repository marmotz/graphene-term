use super::*;
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::search::selection::ClickTracker;
use std::time::{Duration, Instant};

#[test]
fn a_double_click_on_a_tab_opens_its_rename_box() {
    let mut clicks = ClickTracker::<usize>::default();
    let start = Instant::now();
    assert!(!opens_rename(clicks.click(1, start)));
    assert!(opens_rename(
        clicks.click(1, start + Duration::from_millis(100))
    ));
    // A third click grabs the tab again.
    assert!(!opens_rename(
        clicks.click(1, start + Duration::from_millis(200))
    ));
    // Two clicks on different tabs are no double click.
    let mut clicks = ClickTracker::<usize>::default();
    clicks.click(0, start);
    assert!(!opens_rename(
        clicks.click(1, start + Duration::from_millis(100))
    ));
}

const METRICS: UiMetrics = UiMetrics {
    line_height: 18.0,
    scale: 1.0,
};

#[test]
fn the_icon_of_a_tmux_tab_takes_its_room_from_the_title() {
    for position in [TabBarPosition::Top, TabBarPosition::Left] {
        let plain = bar_at(position, 3);
        let mut bar = plain.clone();
        bar.set_tmux(&[false, true]);
        assert_eq!(bar.tabs[0], plain.tabs[0]);
        assert_eq!(bar.tabs[2], plain.tabs[2]);
        let (tab, before) = (&bar.tabs[1], &plain.tabs[1]);
        let icon = tab.tmux_icon.unwrap();
        assert_eq!((icon.width, icon.height), (11.0, 11.0));
        assert_eq!(icon.x, before.title_x);
        assert!(icon.x + icon.width < tab.title_x);
        // Centered on the line of the title.
        let middle = tab.title_y + METRICS.line_height / 2.0;
        assert!((icon.y + icon.height / 2.0 - middle).abs() <= 1.0);
        assert_eq!(
            tab.title_x + tab.title_width,
            before.title_x + before.title_width
        );
        assert_eq!(tab.close, before.close);
    }
}

#[test]
fn a_tmux_tab_keeps_its_icon_when_laid_out_again() {
    let mut bar = bar_at(TabBarPosition::Top, 3);
    bar.set_tmux(&[true]);
    let title_width = bar.tabs[0].title_width;
    bar.set_badges(&[3, 0, 0]);
    let tab = &bar.tabs[0];
    assert!(tab.pill.is_some() && tab.tmux_icon.is_some());
    assert!(tab.title_width < title_width);
    // Dragged last, it is drawn last with its icon.
    bar.dragged(0, 10_000.0);
    let moved = bar.tabs.last().unwrap();
    let icon = moved.tmux_icon.unwrap();
    assert!(moved.rect.contains(icon.x, icon.y));
    assert_eq!(bar.tabs.iter().filter(|t| t.tmux_icon.is_some()).count(), 1);
}

#[test]
fn a_tab_too_narrow_hides_its_icon() {
    let mut bar = top(300.0, &titles(10), 0, METRICS);
    bar.set_tmux(&[true]);
    assert_eq!(bar.tabs[0].tmux_icon.unwrap().width, 0.0);
    assert!(bar.tabs[0].title_width >= 0.0);
}

#[test]
fn a_tab_with_a_private_pane_has_a_lock_after_its_icon() {
    let plain = bar_at(TabBarPosition::Top, 3);
    let mut bar = plain.clone();
    bar.set_tmux(&[true]);
    bar.set_private(&[true, false, true]);
    assert_eq!(bar.tabs[1], plain.tabs[1]);
    let (icon, lock) = (bar.tabs[0].tmux_icon.unwrap(), bar.tabs[0].private.unwrap());
    assert!(icon.x + icon.width < lock.x);
    assert!(lock.x + lock.width < bar.tabs[0].title_x);
    let tab = &bar.tabs[2];
    let lock = tab.private.unwrap();
    assert_eq!(lock.x, plain.tabs[2].title_x);
    assert!(tab.title_width < plain.tabs[2].title_width);
    assert_eq!(tab.close, plain.tabs[2].close);
    // Kept when the tab is laid out again.
    bar.set_badges(&[3, 0, 0]);
    bar.dragged(2, 0.0);
    let moved = bar.tabs.last().unwrap();
    let lock = moved.private.unwrap();
    assert!(moved.rect.contains(lock.x, lock.y));
    assert_eq!(bar.tabs.iter().filter(|t| t.private.is_some()).count(), 2);
}

fn titles(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("tab {i}")).collect()
}

/// The bar on top of a window `width` pixels wide.
fn top(width: f32, titles: &[String], active: usize, metrics: UiMetrics) -> TabBarLayout {
    let window = Rect {
        x: 0.0,
        y: 0.0,
        width,
        height: 600.0,
    };
    TabBarLayout::new(window, TabBarPosition::Top, titles, active, metrics)
}

fn window() -> Rect {
    Rect::from_size(1000, 600)
}

fn bar_at(position: TabBarPosition, count: usize) -> TabBarLayout {
    TabBarLayout::new(window(), position, &titles(count), 0, METRICS)
}

fn progress_colors() -> ProgressColors {
    let gray = |v| alacritty_terminal::vte::ansi::Rgb { r: v, g: v, b: v };
    ProgressColors {
        normal: gray(1),
        error: gray(2),
        paused: gray(3),
        track: gray(4),
    }
}

fn view(value: u8) -> ProgressView {
    ProgressView {
        state: crate::terminal::progress::ProgressState::Normal,
        value,
        offset: 0.0,
    }
}

#[test]
fn progress_sits_on_the_bottom_edge_of_its_tab() {
    for position in [TabBarPosition::Top, TabBarPosition::Left] {
        let mut bar = bar_at(position, 3);
        bar.set_progress(&[None, Some(view(40))], progress_colors());
        assert_eq!(bar.tabs[0].progress, None);
        assert_eq!(bar.tabs[2].progress, None);
        let tab = &bar.tabs[1];
        let progress = tab.progress.expect("a progress bar");
        assert_eq!(
            progress.rect,
            Rect {
                x: tab.rect.x,
                y: tab.rect.y + tab.rect.height - 2.0,
                width: tab.rect.width,
                height: 2.0,
            }
        );
        assert_eq!(progress.view, view(40));
        assert_eq!(progress.colors, progress_colors());
    }
    // It scales with the window.
    let hidpi = UiMetrics {
        line_height: 36.0,
        scale: 2.0,
    };
    let mut bar = TabBarLayout::new(window(), TabBarPosition::Top, &titles(2), 0, hidpi);
    bar.set_progress(&[Some(view(10))], progress_colors());
    assert_eq!(bar.tabs[0].progress.unwrap().rect.height, 4.0);
}

#[test]
fn progress_follows_its_tab_through_badges_and_drags() {
    let mut bar = bar_at(TabBarPosition::Top, 3);
    bar.set_progress(&[Some(view(40)), None, None], progress_colors());
    bar.set_badges(&[2, 0, 0]);
    let tab = &bar.tabs[0];
    assert_eq!(tab.progress.unwrap().rect.x, tab.rect.x);
    let drop = bar.dragged(0, bar.tab_width * 1.6);
    let dragged = bar.tabs.last().unwrap();
    assert_eq!(dragged.title, "tab 0");
    assert_ne!(drop, TabDrop::Place { to: 0, group: None });
    let progress = dragged
        .progress
        .expect("the dragged tab keeps its progress");
    assert_eq!(progress.rect.x, dragged.rect.x);
    assert_eq!(progress.rect.width, dragged.rect.width);
    assert!(bar.tabs[..2].iter().all(|tab| tab.progress.is_none()));
}

#[test]
fn the_settings_button_is_a_square_before_the_tabs() {
    let bar = top(2000.0, &titles(2), 1, METRICS);
    assert_eq!(
        bar.settings,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 30.0,
            height: 30.0
        }
    );
    assert!(!bar.settings_hovered);
    assert_eq!(bar.tabs[0].rect.x, bar.settings.width);
    // A single tab still gets the bar, the settings button first.
    let single = top(2000.0, &titles(1), 0, METRICS);
    assert_eq!(single.tabs.len(), 1);
    assert_eq!(single.hit(5.0, 15.0), Some(TabBarHit::Settings));
}

#[test]
fn tabs_share_the_width_up_to_a_maximum() {
    let wide = top(2000.0, &titles(3), 0, METRICS);
    assert_eq!(wide.tab_width, TAB_MAX_WIDTH);
    let xs: Vec<f32> = wide.tabs.iter().map(|t| t.rect.x).collect();
    // After the square settings tab.
    assert_eq!(xs, [30.0, 250.0, 470.0]);
    // The `+` button follows the last tab.
    assert_eq!(wide.new_tab.x, 690.0);
    assert_eq!(wide.new_tab.width, wide.rect.height);

    // Shrunk to fit: the settings tab, 4 tabs, the button and its chevron in 460 px.
    let narrow = top(460.0, &titles(4), 0, METRICS);
    assert_eq!(narrow.tab_width, 94.0);
    assert!(narrow.new_tab.x + narrow.new_tab.width <= 460.0);
}

#[test]
fn titles_get_the_room_left_by_the_padding_and_the_close_button() {
    let bar = top(2000.0, &titles(2), 1, METRICS);
    let tab = &bar.tabs[1];
    assert!(tab.active && !bar.tabs[0].active);
    assert_eq!(tab.title_x, tab.rect.x + 10.0);
    assert!(tab.title_x + tab.title_width <= tab.close.x);
    assert!(tab.close.x + tab.close.width <= tab.rect.x + tab.rect.width);
    assert_eq!(tab.title, "tab 1");
    // Shrunk tabs leave less room to their title, never a negative one.
    let narrow = top(130.0, &titles(4), 0, METRICS);
    assert!(narrow.tabs[0].title_width < tab.title_width);
    assert!(narrow.tabs.iter().all(|t| t.title_width >= 0.0));
}

#[test]
fn a_badge_takes_its_room_from_the_title() {
    let plain = top(2000.0, &titles(3), 0, METRICS);
    let mut bar = plain.clone();
    bar.set_badges(&[0, 5, 1000]);
    // No badge: the tab is unchanged.
    assert_eq!(bar.tabs[0], plain.tabs[0]);
    assert_eq!(bar.tabs[0].badge, 0);
    let tab = &bar.tabs[1];
    let pill = tab.pill.as_ref().unwrap();
    assert_eq!(tab.badge, 5);
    assert_eq!(pill.label, "5");
    assert_eq!(
        tab.title_width,
        plain.tabs[1].title_width - pill.room(METRICS)
    );
    assert!(tab.title_x + tab.title_width < pill.rect.x);
    assert!(pill.rect.x + pill.rect.width < tab.close.x);
    assert_eq!(bar.tabs[2].pill.as_ref().unwrap().label, "99+");
    // A missing count is 0.
    bar.set_badges(&[]);
    assert_eq!(bar.tabs, plain.tabs);
}

#[test]
fn hit_finds_the_settings_the_tab_its_close_button_and_the_new_tab_button() {
    let bar = top(2000.0, &titles(2), 0, METRICS);
    assert_eq!(bar.hit(5.0, 15.0), Some(TabBarHit::Settings));
    assert_eq!(bar.hit(35.0, 15.0), Some(TabBarHit::Tab(0)));
    assert_eq!(bar.hit(255.0, 15.0), Some(TabBarHit::Tab(1)));
    let close = bar.tabs[1].close;
    assert_eq!(
        bar.hit(close.x + 1.0, close.y + 1.0),
        Some(TabBarHit::Close(1))
    );
    assert_eq!(bar.hit(475.0, 15.0), Some(TabBarHit::NewTab));
    // Past the button, and below the bar: nothing.
    assert_eq!(bar.hit(1000.0, 15.0), None);
    assert_eq!(bar.hit(5.0, 30.0), None);
}

#[test]
fn a_dragged_tab_takes_the_slot_under_its_center() {
    let bar = top(2000.0, &titles(3), 0, METRICS);
    let to = |start: f32| match bar.clone().dragged(0, start) {
        TabDrop::Place { to, group: None } => to,
        drop => panic!("unexpected drop {drop:?}"),
    };
    assert_eq!(to(-50.0), 0);
    assert_eq!(to(139.0), 0);
    assert_eq!(to(141.0), 1);
    assert_eq!(to(361.0), 2);
    assert_eq!(to(5000.0), 2);
}

#[test]
fn dragged_tab_follows_the_mouse_with_its_badge_and_the_others_shift() {
    let mut bar = top(2000.0, &titles(3), 0, METRICS);
    bar.set_badges(&[4, 0, 0]);
    // Tab 0 dragged right, its center over the last slot.
    let drop = bar.dragged(0, 400.0);
    assert_eq!(drop, TabDrop::Place { to: 2, group: None });
    let placed: Vec<(&str, f32)> = bar
        .tabs
        .iter()
        .map(|t| (t.title.as_str(), t.rect.x))
        .collect();
    assert_eq!(
        placed,
        [("tab 1", 30.0), ("tab 2", 250.0), ("tab 0", 400.0)]
    );
    assert!(bar.tabs[2].active);
    let dragged = bar.tabs.last().unwrap();
    assert_eq!(dragged.badge, 4);
    assert!(dragged.pill.is_some());
    assert!(bar.tabs[..2].iter().all(|t| t.pill.is_none()));
}

#[test]
fn dragged_tab_stays_inside_the_tabs() {
    let mut bar = top(2000.0, &titles(2), 0, METRICS);
    // Never over the settings tab.
    assert_eq!(
        bar.dragged(1, -100.0),
        TabDrop::Place { to: 0, group: None }
    );
    assert_eq!(bar.tabs.last().unwrap().rect.x, 30.0);
    let mut bar = top(2000.0, &titles(2), 0, METRICS);
    assert_eq!(
        bar.dragged(0, 1500.0),
        TabDrop::Place { to: 1, group: None }
    );
    assert_eq!(bar.tabs.last().unwrap().rect.x, 250.0);
}

#[test]
fn thickness_is_a_line_high_or_a_tab_wide() {
    assert_eq!(thickness(TabBarPosition::Top, 1000.0, METRICS), 30.0);
    assert_eq!(thickness(TabBarPosition::Bottom, 1000.0, METRICS), 30.0);
    assert_eq!(
        thickness(TabBarPosition::Left, 1000.0, METRICS),
        TAB_MAX_WIDTH
    );
    assert_eq!(
        thickness(TabBarPosition::Right, 1000.0, METRICS),
        TAB_MAX_WIDTH
    );
    // A side bar never takes more than a third of a narrow window.
    assert_eq!(thickness(TabBarPosition::Left, 300.0, METRICS), 100.0);
    // A line and its padding follow the scale factor.
    let hidpi = UiMetrics {
        line_height: 36.0,
        scale: 2.0,
    };
    assert_eq!(METRICS.bar_height(), 30.0);
    assert_eq!(hidpi.bar_height(), 60.0);
}

#[test]
fn bar_sits_on_its_edge_and_shares_the_window_with_the_content() {
    let rect = |x, y, width, height| Rect {
        x,
        y,
        width,
        height,
    };
    for (position, expected) in [
        (TabBarPosition::Top, rect(0.0, 0.0, 1000.0, 30.0)),
        (TabBarPosition::Bottom, rect(0.0, 570.0, 1000.0, 30.0)),
        (TabBarPosition::Left, rect(0.0, 0.0, 220.0, 600.0)),
        (TabBarPosition::Right, rect(780.0, 0.0, 220.0, 600.0)),
    ] {
        let bar = bar_at(position, 2);
        assert_eq!(bar.rect, expected, "{position:?}");
        let area = position.content_area(window(), thickness(position, 1000.0, METRICS));
        assert_eq!(
            bar.rect.width * bar.rect.height + area.width * area.height,
            1000.0 * 600.0,
            "{position:?}"
        );
        // The area starts where the bar ends, or ends where it starts.
        let touches = area.x + area.width == bar.rect.x
            || bar.rect.x + bar.rect.width == area.x
            || area.y + area.height == bar.rect.y
            || bar.rect.y + bar.rect.height == area.y;
        assert!(touches, "{position:?}");
    }
}

#[test]
fn bottom_tabs_are_side_by_side_on_the_bottom_edge() {
    let bar = bar_at(TabBarPosition::Bottom, 2);
    assert!(bar.tabs.iter().all(|t| t.rect.y == 570.0));
    assert_eq!(bar.tabs[1].rect.x, 250.0);
    assert_eq!(bar.new_tab.y, 570.0);
    assert_eq!(bar.settings.y, 570.0);
    assert_eq!(bar.tabs[0].title_y, 576.0);
    assert_eq!(bar.hit(5.0, 580.0), Some(TabBarHit::Settings));
    assert_eq!(bar.hit(35.0, 580.0), Some(TabBarHit::Tab(0)));
    assert_eq!(bar.hit(5.0, 10.0), None);
}

#[test]
fn side_tabs_are_stacked_one_line_high() {
    for (position, x) in [(TabBarPosition::Left, 0.0), (TabBarPosition::Right, 780.0)] {
        let bar = bar_at(position, 3);
        assert_eq!((bar.tab_width, bar.tab_height), (220.0, 30.0));
        let corners: Vec<(f32, f32)> = bar.tabs.iter().map(|t| (t.rect.x, t.rect.y)).collect();
        // Below the settings tab, a line high and as wide as the bar.
        assert_eq!(
            bar.settings,
            Rect {
                x,
                y: 0.0,
                width: 220.0,
                height: 30.0
            }
        );
        assert_eq!(corners, [(x, 30.0), (x, 60.0), (x, 90.0)]);
        // The `+` button follows the last tab, as wide as the bar.
        assert_eq!(
            bar.new_tab,
            Rect {
                x,
                y: 120.0,
                width: 220.0,
                height: 30.0
            }
        );
        let tab = &bar.tabs[2];
        assert_eq!((tab.title_x, tab.title_y), (x + 10.0, 96.0));
        assert_eq!(tab.close.y, 96.0);
        assert!(tab.close.x + tab.close.width <= x + 220.0);
        assert_eq!(bar.hit(x + 5.0, 5.0), Some(TabBarHit::Settings));
        assert_eq!(bar.hit(x + 5.0, 75.0), Some(TabBarHit::Tab(1)));
        assert_eq!(bar.hit(x + 5.0, 125.0), Some(TabBarHit::NewTab));
        assert_eq!(bar.hit(x + 5.0, 300.0), None);
    }
}

#[test]
fn side_tabs_shrink_to_fit_the_height() {
    let window = Rect::from_size(1000, 360);
    let bar = TabBarLayout::new(window, TabBarPosition::Left, &titles(20), 0, METRICS);
    assert_eq!(bar.tab_height, 13.0);
    assert!(bar.new_tab.y + bar.new_tab.height <= 360.0);
}

#[test]
fn side_tabs_are_dragged_along_the_height() {
    let mut bar = bar_at(TabBarPosition::Left, 3);
    assert_eq!(bar.along(5.0, 45.0), 45.0);
    let drop = bar.dragged(0, 80.0);
    assert_eq!(drop, TabDrop::Place { to: 2, group: None });
    let placed: Vec<(&str, f32)> = bar
        .tabs
        .iter()
        .map(|t| (t.title.as_str(), t.rect.y))
        .collect();
    assert_eq!(placed, [("tab 1", 30.0), ("tab 2", 60.0), ("tab 0", 80.0)]);
    assert!(bar.tabs.iter().all(|t| t.rect.x == 0.0));
}

#[test]
fn bar_starts_below_the_banner() {
    // The window below a 40 px banner strip.
    let window = Rect {
        x: 0.0,
        y: 40.0,
        width: 1000.0,
        height: 560.0,
    };
    for position in [
        TabBarPosition::Top,
        TabBarPosition::Bottom,
        TabBarPosition::Left,
        TabBarPosition::Right,
    ] {
        let bar = TabBarLayout::new(window, position, &titles(3), 0, METRICS);
        assert!(bar.rect.y >= 40.0, "{position:?}: bar at {}", bar.rect.y);
        assert!(
            bar.rect.y + bar.rect.height <= 600.0,
            "{position:?}: bar past the window bottom"
        );
        for tab in &bar.tabs {
            assert!(tab.rect.y >= 40.0, "{position:?}: tab at {}", tab.rect.y);
        }
    }
    let top = TabBarLayout::new(window, TabBarPosition::Top, &titles(3), 0, METRICS);
    assert_eq!(top.rect.y, 40.0);
    let left = TabBarLayout::new(window, TabBarPosition::Left, &titles(3), 0, METRICS);
    assert_eq!(left.rect.y, 40.0);
    assert_eq!(left.rect.height, 560.0);
    assert_eq!(left.settings.y, 40.0);
    assert_eq!(left.tabs[0].rect.y, 70.0);
}

#[test]
fn the_chevron_follows_the_new_tab_button() {
    let bar = top(800.0, &titles(2), 0, METRICS);
    let (plus, chevron) = (bar.new_tab, bar.new_tab_menu);
    assert_eq!((chevron.x, chevron.y), (plus.x + plus.width, plus.y));
    assert_eq!(chevron.height, plus.height);
    assert!(chevron.width > 0.0 && chevron.width < plus.width);
    let middle = |r: Rect| (r.x + r.width / 2.0, r.y + r.height / 2.0);
    let (x, y) = middle(chevron);
    assert_eq!(bar.hit(x, y), Some(TabBarHit::NewTabMenu));
    // Full of tabs, it stays in the bar.
    let bar = top(460.0, &titles(20), 0, METRICS);
    assert!(bar.new_tab_menu.x + bar.new_tab_menu.width <= 460.0);
    // In a side bar, it sits under the button.
    let bar = bar_at(TabBarPosition::Left, 2);
    let (plus, chevron) = (bar.new_tab, bar.new_tab_menu);
    assert_eq!((chevron.x, chevron.y), (plus.x, plus.y + plus.height));
    assert_eq!(chevron.width, plus.width);
    let (x, y) = middle(chevron);
    assert_eq!(bar.hit(x, y), Some(TabBarHit::NewTabMenu));
}

#[test]
fn a_tab_dropped_on_the_bar_goes_between_the_tabs_under_it() {
    let bar = bar_at(TabBarPosition::Top, 3);
    let at = |tabs: f32| bar.insertion_index(bar.tabs[0].rect.x + tabs * bar.tab_width);
    assert_eq!(at(-1.0), 0);
    assert_eq!(at(0.4), 0);
    assert_eq!(at(0.6), 1);
    assert_eq!(at(1.6), 2);
    assert_eq!(at(2.9), 3);
    assert_eq!(at(10.0), 3);
}

#[test]
fn a_tab_keeps_its_color_when_laid_out_again() {
    let red = Rgb { r: 200, g: 0, b: 0 };
    let mut bar = bar_at(TabBarPosition::Top, 3);
    bar.set_colors(&[Some(red), None, None]);
    let colors = |bar: &TabBarLayout| bar.tabs.iter().map(|tab| tab.color).collect::<Vec<_>>();
    assert_eq!(colors(&bar), [Some(red), None, None]);
    bar.set_badges(&[1, 0, 0]);
    assert_eq!(colors(&bar), [Some(red), None, None]);
    // Dragged to the end, the color follows its tab.
    bar.dragged(0, 10_000.0);
    assert_eq!(colors(&bar), [None, None, Some(red)]);
}

#[test]
fn a_tab_icon_takes_its_room_before_the_title() {
    let mut bar = bar_at(TabBarPosition::Top, 3);
    let plain = bar.clone();
    bar.set_icons(&[Some(TabIcon::Git), None, None]);
    let (tab, before) = (&bar.tabs[0], &plain.tabs[0]);
    let (icon, rect) = tab.icon.unwrap();
    assert_eq!(icon, TabIcon::Git);
    assert!(rect.width > 0.0 && rect.x + rect.width <= tab.title_x);
    assert!(tab.title_width < before.title_width);
    assert_eq!(bar.tabs[1], plain.tabs[1]);
    // It follows its tab when laid out again.
    bar.set_badges(&[1, 0, 0]);
    assert_eq!(bar.tabs[0].icon.map(|(icon, _)| icon), Some(TabIcon::Git));
    bar.dragged(0, 10_000.0);
    assert_eq!(bar.tabs[2].icon.map(|(icon, _)| icon), Some(TabIcon::Git));
    assert!(bar.tabs[0].icon.is_none());
}

#[test]
fn a_tmux_mark_and_a_lock_stand_beside_the_tab_icon() {
    let mut bar = bar_at(TabBarPosition::Top, 1);
    bar.set_tmux(&[true]);
    bar.set_icons(&[Some(TabIcon::Git)]);
    bar.set_private(&[true]);
    let tab = &bar.tabs[0];
    let (tmux, (_, icon)) = (tab.tmux_icon.unwrap(), tab.icon.unwrap());
    let lock = tab.private.unwrap();
    assert!(tmux.x + tmux.width <= icon.x);
    assert!(icon.x + icon.width <= lock.x);
    assert!(lock.x + lock.width <= tab.title_x);
}

#[test]
fn a_tab_too_narrow_for_its_icon_draws_none() {
    let mut bar = top(120.0, &titles(4), 0, METRICS);
    bar.set_icons(&[Some(TabIcon::Git); 4]);
    assert!(bar.tabs.iter().all(|tab| tab.icon.unwrap().1.width == 0.0));
}

#[test]
fn the_slots_after_the_tabs_are_comparisons() {
    let mut bar = bar_at(TabBarPosition::Top, 3);
    bar.set_comparisons(1);
    let slot = bar.comparison(0).expect("a comparison slot").clone();

    assert_eq!(slot.index, 2);
    assert_eq!(
        bar.hit(slot.rect.x + 1.0, slot.rect.y + 1.0),
        Some(TabBarHit::Comparison(0))
    );
    assert_eq!(
        bar.hit(slot.close.x + 1.0, slot.close.y + 1.0),
        Some(TabBarHit::CloseComparison(0))
    );
}

#[test]
fn a_dragged_tab_and_a_tab_of_another_window_stop_before_the_comparisons() {
    let mut bar = bar_at(TabBarPosition::Top, 3);
    bar.set_comparisons(1);
    let comparison = bar.comparison(0).expect("a comparison slot").rect;
    assert_eq!(bar.insertion_index(bar.rect.width), 2);

    let drop = bar.dragged(0, bar.rect.width);

    assert_eq!(drop, TabDrop::Place { to: 1, group: None });
    assert_eq!(bar.comparison(0).expect("still there").rect, comparison);
}
