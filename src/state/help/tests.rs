use super::*;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("graphene-help-state-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        TempDir(dir)
    }

    fn file(&self) -> PathBuf {
        self.0.join("graphene").join(HELP_FILE)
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

fn tips(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|&id| id.to_owned()).collect()
}

#[test]
fn a_missing_file_remembers_nothing() {
    let dir = TempDir::new("missing");
    assert_eq!(HelpState::load(&dir.file()), HelpState::default());
}

#[test]
fn a_corrupt_file_remembers_nothing() {
    let dir = TempDir::new("corrupt");
    let file = dir.write("{ not json");
    assert_eq!(HelpState::load(&file), HelpState::default());
}

#[test]
fn missing_keys_take_their_default() {
    let dir = TempDir::new("partial");
    let file = dir.write(r#"{ "onboarding_seen": true }"#);
    assert_eq!(
        HelpState::load(&file),
        HelpState {
            onboarding_seen: true,
            ..HelpState::default()
        }
    );
}

#[test]
fn the_saved_state_reads_back() {
    let dir = TempDir::new("round-trip");
    let state = HelpState {
        panel_width: Some(420.0),
        panel_shade: Some(Shade::Light),
        onboarding_seen: true,
        tips_seen: tips(&["split", "palette"]),
    };
    assert_eq!(state.save(&dir.file()).unwrap(), state);
    assert_eq!(HelpState::load(&dir.file()), state);
}

#[test]
fn saving_keeps_what_the_other_process_noted() {
    let dir = TempDir::new("merge");
    let file = dir.write(
            r#"{ "panel_width": 300.0, "panel_shade": "dark", "onboarding_seen": true, "tips_seen": ["split"] }"#,
        );
    let ours = HelpState {
        panel_width: Some(500.0),
        panel_shade: None,
        onboarding_seen: false,
        tips_seen: tips(&["palette"]),
    };
    let written = ours.save(&file).unwrap();
    assert_eq!(
        written,
        HelpState {
            panel_width: Some(500.0),
            panel_shade: Some(Shade::Dark),
            onboarding_seen: true,
            tips_seen: tips(&["palette", "split"]),
        }
    );
    assert_eq!(HelpState::load(&file), written);
}

#[test]
fn a_state_without_width_keeps_the_width_of_the_file() {
    let mut state = HelpState {
        panel_width: Some(300.0),
        ..HelpState::default()
    };
    state.merge(&HelpState::default());
    assert_eq!(state.panel_width, Some(300.0));
}

#[test]
fn the_shade_chosen_last_wins_and_is_written_in_lowercase() {
    let dir = TempDir::new("shade");
    let mut state = HelpState {
        panel_shade: Some(Shade::Dark),
        ..HelpState::default()
    };
    state.merge(&HelpState {
        panel_shade: Some(Shade::Light),
        ..HelpState::default()
    });
    assert_eq!(state.panel_shade, Some(Shade::Light));
    state.merge(&HelpState::default());
    assert_eq!(state.panel_shade, Some(Shade::Light));
    state.save(&dir.file()).unwrap();
    let text = std::fs::read_to_string(dir.file()).unwrap();
    assert!(text.contains(r#""panel_shade": "light""#), "{text}");
    // Never chosen, the key is not written.
    let none = TempDir::new("no-shade");
    HelpState::default().save(&none.file()).unwrap();
    let text = std::fs::read_to_string(none.file()).unwrap();
    assert!(!text.contains("panel_shade"), "{text}");
}

#[test]
fn the_welcome_page_key_of_older_versions_is_ignored() {
    let dir = TempDir::new("welcome-seen");
    let file = dir.write(r#"{ "welcome_seen": true, "tips_seen": ["split"] }"#);
    assert_eq!(
        HelpState::load(&file),
        HelpState {
            tips_seen: tips(&["split"]),
            ..HelpState::default()
        }
    );
}
