use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::Rgb;

use super::*;

fn progress(state: ProgressState, value: u8, updated: Instant) -> Progress {
    Progress {
        state,
        value,
        updated,
    }
}

#[test]
fn shown_drops_the_timestamp_and_the_indeterminate_value() {
    let now = Instant::now();
    assert_eq!(
        Shown::from(progress(ProgressState::Paused, 40, now)),
        Shown {
            state: ProgressState::Paused,
            value: 40
        }
    );
    assert_eq!(
        Shown::from(progress(ProgressState::Indeterminate, 40, now)),
        Shown {
            state: ProgressState::Indeterminate,
            value: 0
        }
    );
}

#[test]
fn only_a_change_reaches_the_backend() {
    let (mut taskbar, receiver) = Taskbar::channel();
    let now = Instant::now();
    let later = now + Duration::from_secs(1);

    // Nothing shown yet: no progress is no change.
    taskbar.set_progress(None);
    assert!(receiver.try_recv().is_err());

    taskbar.set_progress(Some(progress(ProgressState::Normal, 10, now)));
    // The same state and value received again.
    taskbar.set_progress(Some(progress(ProgressState::Normal, 10, later)));
    taskbar.set_progress(Some(progress(ProgressState::Normal, 20, later)));
    // An indeterminate value is meaningless: still no change.
    taskbar.set_progress(Some(progress(ProgressState::Indeterminate, 20, later)));
    taskbar.set_progress(Some(progress(ProgressState::Indeterminate, 30, later)));
    taskbar.set_progress(None);
    taskbar.set_progress(None);

    let normal = |value| {
        Some(Shown {
            state: ProgressState::Normal,
            value,
        })
    };
    let indeterminate = Some(Shown {
        state: ProgressState::Indeterminate,
        value: 0,
    });
    let sent: Vec<_> = receiver.try_iter().collect();
    assert_eq!(sent, vec![normal(10), normal(20), indeterminate, None]);
}

#[test]
fn colors_do_not_reach_a_backend_without_its_own_bar() {
    let (mut taskbar, receiver) = Taskbar::channel();
    let now = Instant::now();
    let colors = |r| ProgressColors {
        normal: Rgb { r, g: 0, b: 0 },
        error: Rgb { r, g: 0, b: 0 },
        paused: Rgb { r, g: 0, b: 0 },
        track: Rgb { r, g: 0, b: 0 },
    };
    taskbar.set_colors(colors(1));
    taskbar.set_progress(Some(progress(ProgressState::Normal, 10, now)));
    taskbar.set_colors(colors(2));
    taskbar.set_colors(colors(2));
    let sent: Vec<_> = receiver.try_iter().collect();
    assert_eq!(
        sent,
        vec![Some(Shown {
            state: ProgressState::Normal,
            value: 10
        })]
    );
    assert!(!taskbar.draws_colors());
}

#[test]
fn a_stopped_backend_or_none_is_ignored() {
    let now = Instant::now();
    Taskbar::null().set_progress(Some(progress(ProgressState::Normal, 1, now)));
    let (mut taskbar, receiver) = Taskbar::channel();
    drop(receiver);
    taskbar.set_progress(Some(progress(ProgressState::Normal, 1, now)));
}
