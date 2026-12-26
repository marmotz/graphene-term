#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};

use super::{APP_ID, RELEASE_APP_ID};

/// The desktop entries shipped in `packaging/`.
fn desktop_entries() -> Vec<PathBuf> {
    fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "desktop"))
        .collect()
}

#[test]
fn debug_builds_have_their_own_identifier() {
    let expected = if cfg!(debug_assertions) {
        "graphene-dev"
    } else {
        "graphene"
    };
    assert_eq!(APP_ID, expected);
}

#[test]
fn release_identifier_matches_the_desktop_entry() {
    let entries = desktop_entries();
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(entry.file_stem().unwrap(), RELEASE_APP_ID);
    let content = fs::read_to_string(entry).unwrap();
    let icon = content.lines().find_map(|line| line.strip_prefix("Icon="));
    assert_eq!(icon, Some(RELEASE_APP_ID));
}
