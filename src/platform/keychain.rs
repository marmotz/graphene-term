//! Secrets kept by the keychain of the system: the Secret Service on Linux (GNOME
//! Keyring, KWallet, KeePassXC...), the Keychain on macOS.
//!
//! A call blocks for as long as the system asks the user to unlock the keychain: it never
//! runs on the UI thread, see [`in_background`].

use std::fmt;
use std::io;
use std::thread;

/// Service every secret of Graphene is stored under. The account is the name of what the
/// secret opens.
const SERVICE: &str = "graphene-term";

/// A value that no log nor error message shows.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the settings of the assistant (#352)")
    )]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// A value read from an environment variable.
    pub fn from_env(value: String) -> Self {
        Self(value)
    }

    /// The value itself, to hand to what needs it.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Reads the bytes a keychain holds. The error does not quote them.
    fn from_bytes(bytes: Vec<u8>) -> Result<Self, KeychainError> {
        String::from_utf8(bytes)
            .map(Self)
            .map_err(|_| KeychainError::Failed("the stored value is not text".to_owned()))
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

/// Why a keychain did not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeychainError {
    /// The system has no keychain, or it does not run.
    Unavailable,
    /// The keychain is locked and the user did not unlock it.
    Locked,
    /// The keychain holds nothing for this account.
    Missing,
    /// Anything else, as the system tells it.
    Failed(String),
}

impl fmt::Display for KeychainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("no keychain is available"),
            Self::Locked => f.write_str("the keychain is locked"),
            Self::Missing => f.write_str("the keychain has no such secret"),
            Self::Failed(detail) => write!(f, "the keychain failed: {detail}"),
        }
    }
}

impl std::error::Error for KeychainError {}

/// Where the secrets are kept: the system, or a map in the tests.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the providers of the assistant (#345)")
)]
pub trait Keychain: Send {
    /// The secret of `account`.
    fn read(&self, account: &str) -> Result<Secret, KeychainError>;
    /// Stores the secret of `account`, in place of the one it had.
    fn write(&self, account: &str, secret: &Secret) -> Result<(), KeychainError>;
    /// Forgets the secret of `account`.
    fn delete(&self, account: &str) -> Result<(), KeychainError>;
}

/// The keychain of the system.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the providers of the assistant (#345)")
)]
#[derive(Debug, Clone, Copy)]
pub struct SystemKeychain;

/// Runs `job` with `keychain` on a thread of its own. `job` hands its result over itself.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the settings of the assistant (#352)")
)]
pub fn in_background<K: Keychain + 'static>(
    keychain: K,
    job: impl FnOnce(&K) + Send + 'static,
) -> io::Result<()> {
    thread::Builder::new()
        .name("keychain".to_owned())
        .spawn(move || job(&keychain))
        .map(drop)
}

#[cfg(target_os = "linux")]
mod system {
    use std::collections::HashMap;

    use secret_service::blocking::{Item, SecretService};
    use secret_service::{EncryptionType, Error};
    use zbus::fdo;

    use super::{Keychain, KeychainError, SERVICE, Secret, SystemKeychain};

    /// Name given to the default collection when the system has none yet.
    const COLLECTION_LABEL: &str = "Default keyring";
    const DEFAULT_ALIAS: &str = "default";
    const CONTENT_TYPE: &str = "text/plain";

    /// Opens a session whose secrets are encrypted on the bus.
    fn connect() -> Result<SecretService<'static>, Error> {
        SecretService::connect(EncryptionType::Dh)
    }

    fn attributes(account: &str) -> HashMap<&str, &str> {
        HashMap::from([("service", SERVICE), ("account", account)])
    }

    /// Every item of `account`, the readable ones first.
    fn items<'a>(service: &'a SecretService<'a>, account: &str) -> Result<Vec<Item<'a>>, Error> {
        let found = service.search_items(attributes(account))?;
        Ok(found.unlocked.into_iter().chain(found.locked).collect())
    }

    /// Asks the user to unlock `item` when it is locked.
    fn unlock(item: &Item<'_>) -> Result<(), Error> {
        if item.is_locked()? {
            item.unlock()?;
        }
        Ok(())
    }

    fn read(account: &str) -> Result<Vec<u8>, Error> {
        let service = connect()?;
        let items = items(&service, account)?;
        let item = items.first().ok_or(Error::NoResult)?;
        unlock(item)?;
        item.get_secret()
    }

    fn write(account: &str, secret: &Secret) -> Result<(), Error> {
        let service = connect()?;
        let secret = secret.expose().as_bytes();
        // The item `read` would return, whichever collection it is in.
        if let Some(item) = items(&service, account)?.first() {
            unlock(item)?;
            return item.set_secret(secret, CONTENT_TYPE);
        }
        let collection = match service.get_default_collection() {
            Err(Error::NoResult) => service.create_collection(COLLECTION_LABEL, DEFAULT_ALIAS)?,
            collection => collection?,
        };
        if collection.is_locked()? {
            collection.unlock()?;
        }
        let label = format!("Graphene: {account}");
        collection
            .create_item(&label, attributes(account), secret, true, CONTENT_TYPE)
            .map(drop)
    }

    fn delete(account: &str) -> Result<(), Error> {
        let service = connect()?;
        let items = items(&service, account)?;
        if items.is_empty() {
            return Err(Error::NoResult);
        }
        for item in &items {
            unlock(item)?;
            item.delete()?;
        }
        Ok(())
    }

    impl Keychain for SystemKeychain {
        fn read(&self, account: &str) -> Result<Secret, KeychainError> {
            Secret::from_bytes(read(account)?)
        }

        fn write(&self, account: &str, secret: &Secret) -> Result<(), KeychainError> {
            Ok(write(account, secret)?)
        }

        fn delete(&self, account: &str) -> Result<(), KeychainError> {
            Ok(delete(account)?)
        }
    }

    impl From<Error> for KeychainError {
        fn from(error: Error) -> Self {
            match error {
                Error::Unavailable => Self::Unavailable,
                // The user closed the dialog that unlocks the keychain.
                Error::Locked | Error::Prompt => Self::Locked,
                Error::NoResult => Self::Missing,
                // The bus itself is out of reach.
                Error::Zbus(zbus::Error::InputOutput(_)) => Self::Unavailable,
                Error::Zbus(zbus::Error::FDO(error)) if no_provider(&error) => Self::Unavailable,
                Error::ZbusFdo(error) if no_provider(&error) => Self::Unavailable,
                error => Self::Failed(error.to_string()),
            }
        }
    }

    /// Whether the bus answered that nothing provides the Secret Service.
    fn no_provider(error: &fdo::Error) -> bool {
        matches!(
            error,
            fdo::Error::ServiceUnknown(_)
                | fdo::Error::NameHasNoOwner(_)
                | fdo::Error::SpawnExecFailed(_)
                | fdo::Error::SpawnChildExited(_)
                | fdo::Error::SpawnFailed(_)
                | fdo::Error::SpawnServiceNotFound(_)
        )
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn no_service_on_the_bus_means_no_keychain() {
            let unknown = || fdo::Error::ServiceUnknown("org.freedesktop.secrets".to_owned());
            for error in [
                Error::Unavailable,
                Error::ZbusFdo(unknown()),
                Error::Zbus(unknown().into()),
                Error::Zbus(zbus::Error::InputOutput(
                    std::io::Error::from(std::io::ErrorKind::ConnectionRefused).into(),
                )),
            ] {
                assert_eq!(KeychainError::from(error), KeychainError::Unavailable);
            }
        }

        #[test]
        fn a_closed_unlock_dialog_is_a_locked_keychain() {
            assert_eq!(KeychainError::from(Error::Prompt), KeychainError::Locked);
            assert_eq!(KeychainError::from(Error::Locked), KeychainError::Locked);
        }

        #[test]
        fn no_item_is_a_missing_secret() {
            assert_eq!(KeychainError::from(Error::NoResult), KeychainError::Missing);
        }

        #[test]
        fn another_error_keeps_what_the_system_says() {
            let error = Error::ZbusFdo(fdo::Error::AccessDenied("not allowed".to_owned()));
            assert!(matches!(
                KeychainError::from(error),
                KeychainError::Failed(detail) if detail.contains("not allowed")
            ));
        }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use security_framework::base::Error;
    use security_framework::passwords;

    use super::{Keychain, KeychainError, SERVICE, Secret, SystemKeychain, macos_error};

    impl Keychain for SystemKeychain {
        fn read(&self, account: &str) -> Result<Secret, KeychainError> {
            let options = passwords::PasswordOptions::new_generic_password(SERVICE, account);
            Secret::from_bytes(passwords::generic_password(options)?)
        }

        fn write(&self, account: &str, secret: &Secret) -> Result<(), KeychainError> {
            let secret = secret.expose().as_bytes();
            Ok(passwords::set_generic_password(SERVICE, account, secret)?)
        }

        fn delete(&self, account: &str) -> Result<(), KeychainError> {
            Ok(passwords::delete_generic_password(SERVICE, account)?)
        }
    }

    impl From<Error> for KeychainError {
        fn from(error: Error) -> Self {
            macos_error(error.code(), || error.to_string())
        }
    }
}

/// The error behind an `OSStatus` of the macOS Security framework (`SecBase.h`).
#[cfg(any(target_os = "macos", test))]
fn macos_error(code: i32, detail: impl FnOnce() -> String) -> KeychainError {
    const USER_CANCELED: i32 = -128;
    const NOT_AVAILABLE: i32 = -25291;
    const AUTH_FAILED: i32 = -25293;
    const NO_SUCH_KEYCHAIN: i32 = -25294;
    const ITEM_NOT_FOUND: i32 = -25300;
    const NO_DEFAULT_KEYCHAIN: i32 = -25307;
    const INTERACTION_NOT_ALLOWED: i32 = -25308;
    match code {
        ITEM_NOT_FOUND => KeychainError::Missing,
        USER_CANCELED | AUTH_FAILED | INTERACTION_NOT_ALLOWED => KeychainError::Locked,
        NOT_AVAILABLE | NO_SUCH_KEYCHAIN | NO_DEFAULT_KEYCHAIN => KeychainError::Unavailable,
        _ => KeychainError::Failed(detail()),
    }
}

/// A keychain in memory, for the tests of what reads and writes secrets.
#[cfg(test)]
pub mod fake {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use super::{Keychain, KeychainError, Secret};

    /// Clones share the same secrets.
    #[derive(Debug, Clone, Default)]
    pub struct FakeKeychain {
        secrets: Arc<Mutex<HashMap<String, Secret>>>,
        /// What every call answers, when set.
        error: Option<KeychainError>,
    }

    impl FakeKeychain {
        /// A keychain whose every call fails with `error`.
        pub fn failing(error: KeychainError) -> Self {
            Self {
                error: Some(error),
                ..Self::default()
            }
        }

        fn check(&self) -> Result<(), KeychainError> {
            self.error.clone().map_or(Ok(()), Err)
        }
    }

    impl Keychain for FakeKeychain {
        fn read(&self, account: &str) -> Result<Secret, KeychainError> {
            self.check()?;
            let secrets = self.secrets.lock().unwrap();
            secrets.get(account).cloned().ok_or(KeychainError::Missing)
        }

        fn write(&self, account: &str, secret: &Secret) -> Result<(), KeychainError> {
            self.check()?;
            let mut secrets = self.secrets.lock().unwrap();
            secrets.insert(account.to_owned(), secret.clone());
            Ok(())
        }

        fn delete(&self, account: &str) -> Result<(), KeychainError> {
            self.check()?;
            let removed = self.secrets.lock().unwrap().remove(account);
            removed.map(drop).ok_or(KeychainError::Missing)
        }
    }
}

#[cfg(test)]
mod tests {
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
}
