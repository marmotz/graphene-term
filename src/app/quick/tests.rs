use super::*;

#[test]
fn placement_keeps_physical_pixels_on_linux_and_points_on_macos() {
    let frame = PixelRect {
        x: 2880,
        y: 0,
        width: 2880,
        height: 720,
    };
    let placement = Placement::new(frame, 2.0);
    assert_eq!(placement.logical, LogicalSize::new(1440, 360));
    let position = placement.position.to_physical::<i32>(2.0);
    let size = placement.size.to_physical::<u32>(2.0);
    assert_eq!(position, PhysicalPosition::new(2880, 0));
    assert_eq!(size, PhysicalSize::new(2880, 720));
    assert_eq!(
        matches!(placement.position, Position::Logical(_)),
        cfg!(target_os = "macos")
    );
}

#[test]
fn showing_or_hiding_twice_never_toggles() {
    use QuickCommand::{Hide, Quit, Show, Toggle};
    let steps = |shown| [Show, Hide, Toggle, Quit].map(|command| QuickStep::of(command, shown));
    assert_eq!(
        steps(false),
        [
            QuickStep::Appear,
            QuickStep::Stay,
            QuickStep::Appear,
            QuickStep::Quit
        ]
    );
    assert_eq!(
        steps(true),
        [
            QuickStep::Raise,
            QuickStep::Leave,
            QuickStep::Leave,
            QuickStep::Quit
        ]
    );
}

fn shown() -> QuickState {
    QuickState {
        shown: true,
        ..QuickState::new(false)
    }
}

#[test]
fn focus_loss_arms_the_deadline_only_when_asked_and_shown() {
    let now = Instant::now();
    let mut state = shown();
    state.focus_changed(false, now, true);
    assert_eq!(state.blur_deadline, Some(now + BLUR_DELAY));
    assert!(!state.blur_due(now + BLUR_DELAY / 2));
    assert!(state.blur_due(now + BLUR_DELAY));
    // Spent once due.
    assert_eq!(state.blur_deadline, None);
    assert!(!state.blur_due(now + BLUR_DELAY * 2));

    let mut state = shown();
    state.focus_changed(false, now, false);
    assert_eq!(state.blur_deadline, None);

    let mut state = QuickState::new(false);
    state.focus_changed(false, now, true);
    assert_eq!(state.blur_deadline, None);
}

#[test]
fn focus_back_cancels_the_deadline() {
    let now = Instant::now();
    let mut state = shown();
    state.focus_changed(false, now, true);
    state.focus_changed(true, now + BLUR_DELAY / 3, true);
    assert_eq!(state.blur_deadline, None);
    assert!(!state.blur_due(now + BLUR_DELAY * 2));
}

#[test]
fn focus_is_asked_until_the_window_has_it_or_for_the_wait_at_most() {
    let now = Instant::now();
    let mut state = shown();
    state.ask_focus(now);
    assert!(state.focus_due(now));
    assert!(state.focus_due(now + FOCUS_WAIT / 2));
    state.focus_changed(true, now + FOCUS_WAIT / 2, true);
    assert!(state.focused);
    assert!(!state.focus_due(now + FOCUS_WAIT / 2));

    let mut state = shown();
    state.ask_focus(now);
    assert!(!state.focus_due(now + FOCUS_WAIT));
    // Dropped once past the wait.
    assert_eq!(state.focus_until, None);
}

#[test]
fn a_click_asks_the_focus_only_for_a_shown_window_without_it() {
    let now = Instant::now();
    let mut state = shown();
    state.focus_changed(false, now, false);
    state.clicked(now);
    assert!(state.focus_due(now));

    let mut state = shown();
    state.focus_changed(true, now, false);
    state.clicked(now);
    assert!(!state.focus_due(now));

    let mut state = QuickState::new(false);
    state.clicked(now);
    assert!(!state.focus_due(now));
}

#[test]
fn closing_the_window_exits_except_for_the_quick_terminal() {
    assert_eq!(WindowEnd::of(false), WindowEnd::Exit);
    assert_eq!(WindowEnd::of(true), WindowEnd::HideAndReset);
}

#[test]
fn last_pane_closed_in_quick_mode_starts_over_with_a_fresh_tab() {
    let mut workspace = Workspace::<&str>::new();
    let first = workspace.allocate_id();
    workspace.new_tab(first, "old");
    assert!(workspace.close_pane(first).is_err());
    assert_eq!(WindowEnd::of(true), WindowEnd::HideAndReset);
    assert!(reset_workspace(&mut workspace, |_| Some("fresh")));
    assert_eq!(workspace.tabs().len(), 1);
    let id = workspace.active_pane_id().unwrap();
    assert_ne!(id, first);
    assert_eq!(workspace.active_pane(), Some(&"fresh"));
}

#[test]
fn closed_quick_window_drops_every_tab_for_a_fresh_one() {
    let mut workspace = Workspace::<&str>::new();
    for name in ["one", "two", "three"] {
        let id = workspace.allocate_id();
        workspace.new_tab(id, name);
    }
    assert!(reset_workspace(&mut workspace, |_| Some("fresh")));
    assert_eq!(workspace.tabs().len(), 1);
    assert_eq!(workspace.panes().count(), 1);
    assert_eq!(workspace.active_pane(), Some(&"fresh"));
    // A shell that cannot start leaves no pane.
    assert!(!reset_workspace(&mut workspace, |_| None));
    assert!(workspace.tabs().is_empty());
}

/// A pane of a test workspace, in the directory it was opened in.
struct InDir(PathBuf);

impl crate::workspace::TitleSource for InDir {
    fn osc_title(&self) -> Option<&str> {
        None
    }
    fn current_dir(&self) -> Option<PathBuf> {
        Some(self.0.clone())
    }
    fn shell_name(&self) -> Option<String> {
        None
    }
}

impl crate::workspace::ProfileSource for InDir {}

impl crate::workspace::FontOffsetSource for InDir {
    fn font_offset(&self) -> f32 {
        0.0
    }
}

#[test]
fn the_session_saved_after_a_reset_has_a_single_tab() {
    let mut workspace = Workspace::<InDir>::new();
    for dir in ["/one", "/two", "/three"] {
        let id = workspace.allocate_id();
        workspace.new_tab(id, InDir(PathBuf::from(dir)));
    }
    assert!(reset_workspace(&mut workspace, |_| Some(InDir(
        PathBuf::from("/home")
    ))));
    let (tabs, active) = workspace.snapshot();
    assert_eq!(active, 0);
    assert_eq!(tabs.len(), 1);
    assert_eq!(
        tabs[0].tree,
        crate::state::session::NodeSnapshot::Pane {
            cwd: Some(PathBuf::from("/home")),
            font_offset: 0.0,
            profile: None,
            private: false,
        }
    );
}

#[test]
fn platform_position_is_physical_on_linux_and_points_on_macos() {
    let position = platform_position((-2880, 0), 2.0);
    assert_eq!(
        position.to_physical::<i32>(2.0),
        PhysicalPosition::new(-2880, 0)
    );
    assert_eq!(
        matches!(position, Position::Logical(_)),
        cfg!(target_os = "macos")
    );
}

#[test]
fn slide_moves_once_per_frame_and_always_ends() {
    let start = Instant::now();
    let full = Duration::from_millis(100);
    let (hidden, shown) = ((0, -400), (0, 0));
    let mut state = QuickState::new(false);
    assert_eq!(state.slide_step(start), SlideStep::Idle);
    state.set_slide(Some(Slide::new(
        hidden,
        shown,
        start,
        full,
        (hidden, shown),
        false,
    )));
    let first = start + Duration::from_millis(1);
    assert!(matches!(
        state.slide_step(first),
        SlideStep::Move { over: false, .. }
    ));
    // Woken again by the move itself: too early.
    assert_eq!(
        state.slide_step(first + Duration::from_millis(5)),
        SlideStep::Wait(first + SLIDE_FRAME)
    );
    assert!(matches!(
        state.slide_step(first + SLIDE_FRAME),
        SlideStep::Move { over: false, .. }
    ));
    // The end is never put off.
    let end = start + full;
    assert_eq!(
        state.slide_step(end),
        SlideStep::Move {
            to: shown,
            over: true,
            hiding: false
        }
    );
    assert_eq!(state.slide, None);
    assert_eq!(state.slide_step(end), SlideStep::Idle);
}

#[test]
fn a_full_screen_window_is_neither_placed_nor_slid() {
    assert_eq!(unless_fullscreen(Some(1), false), Some(1));
    assert_eq!(unless_fullscreen(Some(1), true), None);
    assert_eq!(unless_fullscreen(None::<u8>, false), None);
}

#[test]
fn the_focus_of_the_settings_keeps_the_window_shown() {
    let now = Instant::now();
    let mut state = QuickState::new(false);
    state.shown = true;
    state.focus_changed(true, now, true);
    state.focus_changed(false, now, true);

    state.settings_focus_changed(true, now, true);
    assert!(!state.blur_due(now + BLUR_DELAY));

    state.settings_focus_changed(false, now, true);
    assert!(state.blur_due(now + BLUR_DELAY));
}

#[test]
fn the_end_of_the_settings_focus_leaves_a_focused_window() {
    let now = Instant::now();
    let mut state = QuickState::new(false);
    state.shown = true;
    state.focus_changed(true, now, true);

    state.settings_focus_changed(false, now, true);

    assert!(!state.blur_due(now + BLUR_DELAY));
}
