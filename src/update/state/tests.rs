use std::ffi::OsString;

use super::*;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-update-state-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        TempDir(dir)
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
    let file = dir.0.join("graphene").join(STATE_FILE);
    let state = State {
        last_check: 1_794_501_169,
        latest: Some(Release {
            tag: "v0.2.0".to_owned(),
            url: "https://github.com/marmotz/graphene-term/releases/tag/v0.2.0".to_owned(),
        }),
        ignored: Some("v0.1.1".to_owned()),
        seen: None,
    };
    state.save(&file).unwrap();
    assert_eq!(State::load(&file), state);

    // Saving again replaces the file and leaves no temporary file behind.
    let state = State {
        last_check: 1_794_600_000,
        ..State::default()
    };
    state.save(&file).unwrap();
    assert_eq!(State::load(&file), state);
    let entries: Vec<_> = std::fs::read_dir(file.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(entries, vec![OsString::from(STATE_FILE)]);
}

#[test]
fn missing_file_is_never_checked() {
    let dir = TempDir::new("missing");
    assert_eq!(State::load(&dir.0.join(STATE_FILE)), State::default());
}

#[test]
fn corrupt_file_is_never_checked() {
    let dir = TempDir::new("corrupt");
    std::fs::create_dir_all(&dir.0).unwrap();
    let file = dir.0.join(STATE_FILE);
    std::fs::write(&file, "{ \"last_check\": ").unwrap();
    assert_eq!(State::load(&file), State::default());
    std::fs::write(&file, "{ \"last_check\": \"yesterday\" }").unwrap();
    assert_eq!(State::load(&file), State::default());
}

#[test]
fn ignore_keeps_the_other_fields() {
    let dir = TempDir::new("ignore");
    let file = dir.0.join("graphene").join(STATE_FILE);
    let latest = Some(Release {
        tag: "v0.2.0".to_owned(),
        url: "https://github.com/marmotz/graphene-term/releases/tag/v0.2.0".to_owned(),
    });
    State {
        last_check: 1_794_501_169,
        latest: latest.clone(),
        ignored: Some("v0.1.1".to_owned()),
        seen: None,
    }
    .save(&file)
    .unwrap();

    ignore(&file, "v0.2.0").unwrap();
    assert_eq!(
        State::load(&file),
        State {
            last_check: 1_794_501_169,
            latest,
            ignored: Some("v0.2.0".to_owned()),
            seen: None,
        }
    );
}

#[test]
fn ignore_creates_a_missing_file() {
    let dir = TempDir::new("ignore-missing");
    let file = dir.0.join("graphene").join(STATE_FILE);
    ignore(&file, "v0.2.0").unwrap();
    assert_eq!(
        State::load(&file),
        State {
            ignored: Some("v0.2.0".to_owned()),
            ..State::default()
        }
    );
}

#[test]
fn a_file_without_seen_is_still_read() {
    let dir = TempDir::new("without-seen");
    std::fs::create_dir_all(&dir.0).unwrap();
    let file = dir.0.join(STATE_FILE);
    std::fs::write(
        &file,
        "{ \"last_check\": 1794501169, \"ignored\": \"v0.3.0\" }",
    )
    .unwrap();
    let state = State::load(&file);
    assert_eq!(state.last_check, 1_794_501_169);
    assert_eq!(state.ignored.as_deref(), Some("v0.3.0"));
    assert_eq!(state.seen, None);
}

#[test]
fn seen_round_trips() {
    let dir = TempDir::new("seen");
    let file = dir.0.join("graphene").join(STATE_FILE);
    let state = State {
        seen: Some("0.6.1".to_owned()),
        ..State::default()
    };
    state.save(&file).unwrap();
    assert_eq!(State::load(&file), state);
}

#[test]
fn missing_fields_take_their_default() {
    let dir = TempDir::new("partial");
    std::fs::create_dir_all(&dir.0).unwrap();
    let file = dir.0.join(STATE_FILE);
    std::fs::write(&file, "{ \"ignored\": \"v0.3.0\" }").unwrap();
    assert_eq!(
        State::load(&file),
        State {
            ignored: Some("v0.3.0".to_owned()),
            ..State::default()
        }
    );
}
