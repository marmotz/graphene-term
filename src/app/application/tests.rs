use super::*;
use crate::config::FontFeatureList;
use std::path::Path;
use std::time::Duration;

#[test]
fn a_disabled_quick_terminal_process_exits_with_its_code() {
    let mut config = Config::default();
    assert_eq!(
        quick_allowed(&config),
        Some(crate::quick_terminal::control::DISABLED_EXIT_CODE)
    );
    config.quick_terminal.enabled = true;
    assert_eq!(quick_allowed(&config), None);
}

#[test]
fn the_quick_terminal_only_takes_back_the_window_it_is_given() {
    let quick = WindowMode::Quick(QuickState::new(true));
    let given = || Restore {
        attach: Some(crate::mux::protocol::WindowId(4)),
        ..Restore::default()
    };
    assert!(!takes_back_detached(&quick, false, &Restore::default()));
    assert!(takes_back_detached(&quick, false, &given()));
    assert!(takes_back_detached(
        &WindowMode::Normal,
        false,
        &Restore::default()
    ));
    assert!(takes_back_detached(&WindowMode::Normal, false, &given()));
    assert!(!takes_back_detached(&WindowMode::Normal, true, &given()));
    let saved = Restore {
        handed_over: Some("/state/sessions/pending-0.json".into()),
        ..Restore::default()
    };
    assert!(!takes_back_detached(&WindowMode::Normal, false, &saved));
    assert!(!takes_back_detached(&quick, false, &saved));
    // `graphene ctl` waits for a new window.
    let asked = Restore {
        control: ControlLaunch::parse("00000000-0000-0000-0000-000000000007", None).ok(),
        ..Restore::default()
    };
    assert!(asked.control.is_some());
    assert!(!takes_back_detached(&WindowMode::Normal, false, &asked));
}

#[test]
fn a_window_opened_by_ctl_does_not_restore_the_saved_session() {
    let saved = |restore: &Restore| {
        saved_session(
            WindowStartup::Session,
            false,
            GridSize::default(),
            restore,
            false,
        )
    };
    assert_eq!(
        saved(&Restore::default()),
        SavedSession::Kept { reopen: true }
    );
    let asked = Restore {
        control: ControlLaunch::parse("00000000-0000-0000-0000-000000000007", None).ok(),
        ..Restore::default()
    };
    assert!(asked.control.is_some());
    assert_eq!(saved(&asked), SavedSession::Outside);
}

#[test]
fn the_layout_comes_from_the_command_line_or_from_ctl() {
    let by_ctl = |start| Restore {
        control: ControlLaunch::parse("00000000-0000-0000-0000-000000000007", start).ok(),
        ..Restore::default()
    };
    assert_eq!(Restore::default().requested_layout(), None);
    assert_eq!(by_ctl(None).requested_layout(), None);
    let asked = by_ctl(Some(r#"{"layout":"my dev"}"#));
    assert_eq!(asked.requested_layout().as_deref(), Some("my dev"));
    let launched = Restore {
        layout: Some("ops".into()),
        ..Restore::default()
    };
    assert_eq!(launched.requested_layout().as_deref(), Some("ops"));
}

#[test]
fn a_launch_that_opens_something_else_leaves_the_saved_session_alone() {
    let saved = |startup, program, layout: Option<&str>, taken_back| {
        let restore = Restore {
            layout: layout.map(str::to_owned),
            ..Restore::default()
        };
        saved_session(startup, program, GridSize::default(), &restore, taken_back)
    };
    let session = WindowStartup::Session;
    assert_eq!(saved(session, true, None, false), SavedSession::Outside);
    for (startup, layout, taken_back) in [
        (session, Some("dev"), false),
        (session, None, true),
        (WindowStartup::Fresh, None, false),
    ] {
        assert_eq!(
            saved(startup, false, layout, taken_back),
            SavedSession::Kept { reopen: false }
        );
    }
}

#[test]
fn grid_size_gives_the_window_size_holding_that_grid() {
    let cell = CellSize {
        width: 9.0,
        height: 19.0,
    };
    let current = PhysicalSize::new(1000, 700);
    let grid = GridSize {
        columns: Some(100),
        lines: Some(30),
    };
    let size = window_size_for_grid(grid, current, cell, 8.0, 30.5);
    let content = Rect {
        x: 0.0,
        y: 30.5,
        width: size.width as f32,
        height: size.height as f32 - 30.5,
    };
    let layout = GridLayout::new(content, cell, 8.0);
    assert_eq!((layout.columns, layout.lines), (100, 30));
}

#[test]
fn grid_size_keeps_the_dimension_it_leaves_unset() {
    let cell = CellSize {
        width: 9.0,
        height: 19.0,
    };
    let current = PhysicalSize::new(1000, 700);
    let only_lines = GridSize {
        columns: None,
        lines: Some(30),
    };
    let size = window_size_for_grid(only_lines, current, cell, 8.0, 30.0);
    assert_eq!(size.width, 1000);
    assert_ne!(size.height, 700);
    let only_columns = GridSize {
        columns: Some(100),
        lines: None,
    };
    let size = window_size_for_grid(only_columns, current, cell, 8.0, 30.0);
    assert_ne!(size.width, 1000);
    assert_eq!(size.height, 700);
    assert!(!GridSize::default().is_set());
}

#[test]
fn macos_window_transparent_only_below_full_opacity() {
    assert!(!window_transparent(1.0, true));
    assert!(window_transparent(0.9, true));
    assert!(window_transparent(1.0, false));
    assert!(window_transparent(0.9, false));
}

#[test]
fn events_of_the_terminal_window_go_to_the_session() {
    let terminal = WindowId::from(1);
    assert_eq!(route(terminal, Some(terminal)), Route::Session);
}

#[test]
fn events_of_an_unknown_window_are_dropped() {
    let terminal = WindowId::from(1);
    assert_eq!(route(WindowId::from(2), Some(terminal)), Route::Unknown);
    assert_eq!(route(terminal, None), Route::Unknown);
}

#[test]
fn synthetic_focus_keys_are_not_forwarded() {
    assert_eq!(key_route(ElementState::Pressed, false), KeyRoute::Press);
    assert_eq!(key_route(ElementState::Released, false), KeyRoute::Release);
    assert_eq!(key_route(ElementState::Pressed, true), KeyRoute::Synthetic);
    assert_eq!(key_route(ElementState::Released, true), KeyRoute::Synthetic);
}

#[test]
fn earliest_keeps_the_sooner_deadline() {
    let now = Instant::now();
    let later = now + Duration::from_millis(5);
    assert_eq!(earliest(Some(later), Some(now)), Some(now));
    assert_eq!(earliest(None, Some(later)), Some(later));
    assert_eq!(earliest(Some(now), None), Some(now));
    assert_eq!(earliest(None, None), None);
}

fn font(family: Option<&str>, size: f32) -> FontConfig {
    FontConfig {
        family: family.map(str::to_owned),
        size,
        ..Config::default().font
    }
}

#[test]
fn font_is_reloaded_when_family_ligatures_or_features_change() {
    let base = font(None, 14.0);
    assert!(!font_changed(&base, &base));
    assert!(!font_changed(&base, &font(None, 12.0)));
    assert!(font_changed(&base, &font(Some("Fira Code"), 14.0)));
    let no_ligatures = FontConfig {
        ligatures: false,
        ..base.clone()
    };
    assert!(font_changed(&base, &no_ligatures));
    let features = FontConfig {
        features: FontFeatureList::parse("zero").unwrap(),
        ..base.clone()
    };
    assert!(font_changed(&base, &features));
    let taller = FontConfig {
        line_height: 1.5,
        ..base.clone()
    };
    assert!(font_changed(&base, &taller));
    let wider = FontConfig {
        letter_spacing: 2.0,
        ..base.clone()
    };
    assert!(font_changed(&base, &wider));
    let fallback = FontConfig {
        fallback: vec!["Symbols".to_owned()],
        ..base.clone()
    };
    assert!(font_changed(&base, &fallback));
}

#[test]
fn font_options_carry_the_configured_font() {
    let config = FontConfig {
        family: Some("Fira Code".to_owned()),
        ligatures: false,
        features: FontFeatureList::parse("ss01 -calt").unwrap(),
        line_height: 1.6,
        letter_spacing: -1.0,
        fallback: vec!["Symbols".to_owned()],
        ..Config::default().font
    };
    let options = font_options(&config);
    assert_eq!(options.family.as_deref(), Some("Fira Code"));
    assert!(!options.ligatures);
    assert_eq!(options.line_height, 1.6);
    assert_eq!(options.letter_spacing, -1.0);
    assert_eq!(options.fallback, ["Symbols"]);
    assert_eq!(options.features, config.features.font_features());
}

fn window_config(startup_mode: StartupMode) -> WindowConfig {
    WindowConfig {
        startup_mode,
        width: 960,
        height: 600,
        padding: 8.0,
        background_opacity: 1.0,
        progress: true,
        startup: Default::default(),
        on_close: crate::config::OnClose::Ask,
        remote_control: true,
    }
}

const REMEMBERED: WindowState = WindowState {
    width: 1280,
    height: 720,
    maximized: true,
};

#[test]
fn default_mode_uses_the_configured_size() {
    let config = window_config(StartupMode::Default);
    let expected = (LogicalSize::new(960, 600), false);
    assert_eq!(initial_window(&config, None), expected);
    assert_eq!(initial_window(&config, Some(REMEMBERED)), expected);
}

#[test]
fn maximized_mode_keeps_the_configured_size_for_unmaximizing() {
    let config = window_config(StartupMode::Maximized);
    let expected = (LogicalSize::new(960, 600), true);
    assert_eq!(initial_window(&config, None), expected);
    assert_eq!(initial_window(&config, Some(REMEMBERED)), expected);
}

#[test]
fn remember_mode_restores_the_last_window() {
    let config = window_config(StartupMode::Remember);
    assert_eq!(
        initial_window(&config, Some(REMEMBERED)),
        (LogicalSize::new(1280, 720), true)
    );
    let unmaximized = WindowState {
        maximized: false,
        ..REMEMBERED
    };
    assert_eq!(
        initial_window(&config, Some(unmaximized)),
        (LogicalSize::new(1280, 720), false)
    );
}

#[test]
fn a_reopened_window_keeps_its_size_whatever_the_startup_mode() {
    let restored = WindowState {
        width: 800,
        height: 500,
        maximized: false,
    };
    for mode in [
        StartupMode::Default,
        StartupMode::Maximized,
        StartupMode::Remember,
    ] {
        let config = window_config(mode);
        assert_eq!(
            launch_window(&config, Some(REMEMBERED), Some(restored)),
            (LogicalSize::new(800, 500), false),
            "{mode:?}"
        );
        assert_eq!(
            launch_window(&config, Some(REMEMBERED), None),
            initial_window(&config, Some(REMEMBERED))
        );
    }
}

#[test]
fn remember_mode_without_state_is_the_default() {
    let config = window_config(StartupMode::Remember);
    assert_eq!(
        initial_window(&config, None),
        (LogicalSize::new(960, 600), false)
    );
}

#[test]
fn a_grid_or_the_quick_terminal_keeps_the_window_from_opening_maximized() {
    let grid = GridSize {
        columns: Some(80),
        lines: None,
    };
    assert!(opens_maximized(true, GridSize::default(), false));
    assert!(!opens_maximized(false, GridSize::default(), false));
    assert!(!opens_maximized(true, grid, false));
    assert!(!opens_maximized(true, GridSize::default(), true));
}

#[test]
fn a_window_is_created_hidden_with_its_title_size_and_state() {
    let size = LogicalSize::new(800, 600);
    let attributes = base_window_attributes("title", size, true, 0.5);
    assert_eq!(attributes.title, "title");
    assert_eq!(attributes.inner_size, Some(size.into()));
    assert!(attributes.maximized);
    assert!(!attributes.visible);
    assert!(attributes.transparent);
}

#[test]
fn the_window_kind_follows_the_mode() {
    assert_eq!(window_kind(&WindowMode::Normal), WindowKind::Normal);
    assert_eq!(
        window_kind(&WindowMode::Quick(QuickState::new(true))),
        WindowKind::Quick
    );
}

#[test]
fn a_launch_that_takes_nothing_back_does_not_connect() {
    let detached = connect_to_detached(
        &WindowMode::Normal,
        true,
        &Restore::default(),
        &Config::default().window,
    );
    assert!(matches!(detached, Some((None, None))));
}

#[test]
fn a_launch_running_a_program_stays_out_of_the_saved_session() {
    let session = join_session(
        &Config::default(),
        WindowKind::Normal,
        true,
        GridSize::default(),
        &Restore::default(),
        (None, None),
    );
    assert!(session.saver.is_none());
    assert!(session.restored.is_none());
    assert_eq!(session.opening, Opening::Fresh);
}

#[test]
fn a_new_window_takes_nothing_back_and_reopens_nothing_but_is_saved() {
    let restore = Restore {
        new_window: Some(NewWindow::default()),
        ..Restore::default()
    };
    assert!(!takes_back_detached(&WindowMode::Normal, false, &restore));
    assert_eq!(
        saved_session(
            WindowStartup::Session,
            false,
            GridSize::default(),
            &restore,
            false
        ),
        SavedSession::Kept { reopen: false }
    );
}

#[test]
fn a_new_window_is_asked_with_the_folder_of_the_pane() {
    let args = |cwd: Option<&Path>| new_window_args(cwd);
    assert_eq!(args(None), ["--new-window"]);
    assert_eq!(
        args(Some(Path::new("/tmp/my folder"))),
        ["--new-window", "--cwd", "/tmp/my folder"]
    );
}

#[cfg(unix)]
#[test]
fn a_folder_the_command_line_cannot_carry_is_left_out() {
    use std::os::unix::ffi::OsStrExt;

    let dir = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/\xff"));
    assert_eq!(new_window_args(Some(dir)), ["--new-window"]);
}
