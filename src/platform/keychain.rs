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

/// The account of the secret header `header` of a provider. Header names ignore case, and
/// a provider name holds no `/`: no header shares the account of a key.
pub fn header_account(provider: &str, header: &str) -> String {
    format!("{provider}/{}", header.to_ascii_lowercase())
}

/// Where the secrets are kept: the system, or a map in the tests.
pub trait Keychain: Send {
    /// The secret of `account`.
    fn read(&self, account: &str) -> Result<Secret, KeychainError>;
    /// Stores the secret of `account`, in place of the one it had.
    fn write(&self, account: &str, secret: &Secret) -> Result<(), KeychainError>;
    /// Forgets the secret of `account`.
    fn delete(&self, account: &str) -> Result<(), KeychainError>;
    /// Whether [`Keychain::read`] of `account` would answer without asking the user
    /// anything; `false` when that cannot be told.
    fn readable_without_prompt(&self, _account: &str) -> bool {
        false
    }
}

/// The keychain of the system.
#[derive(Debug, Clone, Copy)]
pub struct SystemKeychain;

/// Runs `job` with `keychain` on a thread of its own. `job` hands its result over itself.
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

        fn readable_without_prompt(&self, account: &str) -> bool {
            let unlocked = connect().and_then(|service| {
                let found = service.search_items(attributes(account))?;
                Ok(!found.unlocked.is_empty())
            });
            unlocked.unwrap_or_else(|error| {
                log::debug!("cannot tell whether the keychain is locked: {error}");
                false
            })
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
    mod tests;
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
pub mod fake;

#[cfg(test)]
mod tests;
