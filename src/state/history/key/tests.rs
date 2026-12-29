use super::*;
use crate::platform::keychain::fake::FakeKeychain;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "graphene-history-key-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_key_is_created_once_then_read_back() {
    let temp = TempDir::new();
    let dir = temp.0.join("history");
    let keychain = FakeKeychain::default();

    let key = load_or_create(&keychain, &dir).unwrap();
    assert_eq!(key.hex().len(), 64);
    assert_eq!(keychain.read("block-history").unwrap().expose(), key.hex());
    assert_eq!(load_or_create(&keychain, &dir).unwrap(), key);
    let mode = fs::metadata(&dir).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    // Another keychain draws another key.
    let other = load_or_create(&FakeKeychain::default(), &dir).unwrap();
    assert_ne!(other, key);
}

#[test]
fn windows_starting_together_get_the_same_key() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    let windows: Vec<_> = (0..8)
        .map(|_| {
            let (keychain, dir) = (keychain.clone(), temp.0.clone());
            thread::spawn(move || load_or_create(&keychain, &dir).unwrap())
        })
        .collect();
    let keys: Vec<Key> = windows.into_iter().map(|w| w.join().unwrap()).collect();
    assert!(keys.iter().all(|key| *key == keys[0]));
}

#[test]
fn a_database_without_its_key_is_reported_and_no_key_is_created() {
    let temp = TempDir::new();
    fs::write(temp.0.join(store::FILE_NAME), "").unwrap();
    let keychain = FakeKeychain::default();

    let error = load_or_create(&keychain, &temp.0).unwrap_err();

    assert!(matches!(error, KeyError::Missing), "{error}");
    assert!(keychain.read("block-history").is_err());
}

#[test]
fn a_keychain_that_does_not_answer_is_reported() {
    let temp = TempDir::new();
    let fail = |error| load_or_create(&FakeKeychain::failing(error), &temp.0).unwrap_err();

    assert!(matches!(
        fail(KeychainError::Unavailable),
        KeyError::Unavailable
    ));
    assert!(matches!(fail(KeychainError::Locked), KeyError::Locked));
    assert!(matches!(
        fail(KeychainError::Failed("boom".to_owned())),
        KeyError::Failed(detail) if detail == "boom"
    ));
}

#[test]
fn a_value_that_is_not_a_key_is_refused() {
    let temp = TempDir::new();
    let keychain = FakeKeychain::default();
    let stored = Secret::new("hunter2");
    keychain.write("block-history", &stored).unwrap();

    let error = load_or_create(&keychain, &temp.0).unwrap_err();

    assert!(matches!(error, KeyError::Failed(_)), "{error}");
    assert_eq!(keychain.read("block-history").unwrap(), stored);
}

#[test]
fn a_key_does_not_show_in_debug_output() {
    let key = Key::from_hex(Secret::new("ab".repeat(32))).unwrap();

    assert!(!format!("{key:?}").contains("abab"));
}
