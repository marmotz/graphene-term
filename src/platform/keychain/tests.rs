use std::sync::mpsc;
use std::time::Duration;

use super::fake::FakeKeychain;
use super::*;

const KEY: &str = "sk-very-secret";

/// Writes, replaces, reads and deletes the secret of `account`.
fn exercise(keychain: &impl Keychain, account: &str) {
    assert_eq!(keychain.read(account), Err(KeychainError::Missing));
    keychain.write(account, &Secret::new("first")).unwrap();
    keychain.write(account, &Secret::new(KEY)).unwrap();
    assert_eq!(keychain.read(account), Ok(Secret::new(KEY)));
    keychain.delete(account).unwrap();
    assert_eq!(keychain.read(account), Err(KeychainError::Missing));
    assert_eq!(keychain.delete(account), Err(KeychainError::Missing));
}

#[test]
fn a_secret_is_written_replaced_read_and_deleted() {
    exercise(&FakeKeychain::default(), "work");
}

#[test]
#[ignore = "writes to the keychain of the system"]
fn the_keychain_of_the_system_keeps_a_secret() {
    exercise(&SystemKeychain, "graphene-test");
}

#[test]
fn accounts_do_not_share_their_secret() {
    let keychain = FakeKeychain::default();
    keychain.write("work", &Secret::new(KEY)).unwrap();
    assert_eq!(keychain.read("home"), Err(KeychainError::Missing));
}

#[test]
fn a_failing_keychain_tells_why() {
    for error in [KeychainError::Unavailable, KeychainError::Locked] {
        let keychain = FakeKeychain::failing(error.clone());
        assert_eq!(keychain.read("work"), Err(error.clone()));
        assert_eq!(
            keychain.write("work", &Secret::new(KEY)),
            Err(error.clone())
        );
        assert_eq!(keychain.delete("work"), Err(error));
    }
}

#[test]
fn a_job_runs_on_the_thread_of_the_keychain() {
    let keychain = FakeKeychain::default();
    keychain.write("work", &Secret::new(KEY)).unwrap();
    let (sender, receiver) = mpsc::channel();
    in_background(keychain, move |keychain| {
        let name = thread::current().name().map(str::to_owned);
        sender.send((name, keychain.read("work"))).unwrap();
    })
    .unwrap();
    let (name, read) = receiver.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(name.as_deref(), Some("keychain"));
    assert_eq!(read, Ok(Secret::new(KEY)));
}

#[test]
fn a_secret_is_never_shown() {
    let secret = Secret::new(KEY);
    assert_eq!(format!("{secret:?}"), "Secret(..)");
    assert!(!format!("{:?}", Some(&secret)).contains(KEY));

    // Not valid UTF-8, after the readable part of the value.
    let mut bytes = KEY.as_bytes().to_vec();
    bytes.push(0xff);
    let error = Secret::from_bytes(bytes).unwrap_err();
    assert!(!format!("{error:?} {error}").contains(KEY));
}

#[test]
fn the_codes_of_macos_have_their_error() {
    let error = |code| macos_error(code, || "detail".to_owned());
    assert_eq!(error(-25300), KeychainError::Missing);
    for code in [-128, -25293, -25308] {
        assert_eq!(error(code), KeychainError::Locked);
    }
    for code in [-25291, -25294, -25307] {
        assert_eq!(error(code), KeychainError::Unavailable);
    }
    assert_eq!(error(-50), KeychainError::Failed("detail".to_owned()));
}
