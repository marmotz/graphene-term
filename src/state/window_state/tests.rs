use std::ffi::OsString;

use super::*;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-window-state-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        TempDir(dir)
    }

    fn file(&self) -> PathBuf {
        self.0.join("graphene").join(WINDOW_FILE)
    }

    fn write(&self, text: &str) -> PathBuf {
        let file = self.file();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        file
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn round_trip() {
    let dir = TempDir::new("round-trip");
    let file = dir.file();
    let state = WindowState {
        width: 1280,
        height: 720,
        maximized: true,
    };
    state.save(&file).unwrap();
    assert_eq!(WindowState::load(&file), Some(state));

    // Saving again replaces the file and leaves no temporary file behind.
    let state = WindowState {
        width: 800,
        height: 500,
        maximized: false,
    };
    state.save(&file).unwrap();
    assert_eq!(WindowState::load(&file), Some(state));
    let entries: Vec<_> = std::fs::read_dir(file.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(entries, vec![OsString::from(WINDOW_FILE)]);
}

#[test]
fn missing_file_is_nothing_remembered() {
    let dir = TempDir::new("missing");
    assert_eq!(WindowState::load(&dir.file()), None);
}

#[test]
fn corrupt_file_is_nothing_remembered() {
    let dir = TempDir::new("corrupt");
    let file = dir.write("{ \"width\": ");
    assert_eq!(WindowState::load(&file), None);
    let file = dir.write("{ \"width\": \"wide\", \"height\": 600, \"maximized\": false }");
    assert_eq!(WindowState::load(&file), None);
    let file = dir.write("{ \"width\": 800 }");
    assert_eq!(WindowState::load(&file), None);
}

#[test]
fn zero_size_is_nothing_remembered() {
    let dir = TempDir::new("zero");
    let file = dir.write("{ \"width\": 0, \"height\": 600, \"maximized\": false }");
    assert_eq!(WindowState::load(&file), None);
    let file = dir.write("{ \"width\": 800, \"height\": 0, \"maximized\": true }");
    assert_eq!(WindowState::load(&file), None);
}

fn followed() -> WindowState {
    WindowState {
        width: 800,
        height: 600,
        maximized: false,
    }
}

#[test]
fn a_resize_is_remembered_only_outside_full_screen_and_maximized() {
    let mut state = followed();
    state.follow_resize(LogicalSize::new(1024, 700), false, false);
    assert_eq!((state.width, state.height), (1024, 700));
    state.follow_resize(LogicalSize::new(1920, 1050), true, false);
    assert_eq!(
        (state.width, state.height, state.maximized),
        (1024, 700, true)
    );
    state.follow_resize(LogicalSize::new(1920, 1080), false, true);
    assert_eq!(
        (state.width, state.height, state.maximized),
        (1024, 700, true)
    );
}

#[test]
fn full_screen_saves_the_maximized_state_from_before() {
    let mut state = followed();
    assert!(!state.outside_fullscreen(true, true).maximized);
    assert!(state.outside_fullscreen(true, false).maximized);
    state.maximized = true;
    assert!(state.outside_fullscreen(false, true).maximized);
    assert!(!state.outside_fullscreen(false, false).maximized);
}
