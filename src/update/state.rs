//! Update check state, shared by every Graphene instance: `update.json` in the state
//! directory. Errors are only logged: a missing or unreadable file means "never checked".

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Release;
use crate::config;
use crate::platform::atomic_file;

/// Name of the state file inside the state directory.
pub const STATE_FILE: &str = "update.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// Unix time of the last successful check, `0` when never checked.
    #[serde(default)]
    pub last_check: u64,
    /// Newest release found by the last check.
    #[serde(default)]
    pub latest: Option<Release>,
    /// Tag the user chose to ignore.
    #[serde(default)]
    pub ignored: Option<String>,
    /// Highest version (`major.minor.patch`) a Graphene instance has started, so that
    /// the first launch of a newer one can show what changed. `None` before the first
    /// launch of a version that records it.
    #[serde(default)]
    pub seen: Option<String>,
}

/// `update.json` in the state directory ([`config::state_dir`]).
pub fn path() -> Option<PathBuf> {
    config::state_dir().map(|dir| dir.join(STATE_FILE))
}

impl State {
    /// Reads the state file. A missing, unreadable or corrupt file gives the default
    /// state; only the last two are logged.
    pub fn load(file: &Path) -> State {
        atomic_file::read_json(file).unwrap_or_default()
    }

    /// Writes the state file through a temporary file renamed over it, so that another
    /// instance never reads a partial file.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        atomic_file::write_json(file, self)
    }
}

/// Records `tag` as the ignored version in the state `file`, keeping the other fields.
pub fn ignore(file: &Path, tag: &str) -> io::Result<()> {
    let mut state = State::load(file);
    state.ignored = Some(tag.to_owned());
    state.save(file)
}

#[cfg(test)]
mod tests {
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
}
