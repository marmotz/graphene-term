//! The key of the history database: 32 random bytes, in hexadecimal, in the keychain.

use std::fmt;
use std::io;
use std::path::Path;

use crate::config;
use crate::platform::file_lock::lock;
use crate::platform::keychain::{Keychain, KeychainError, Secret};
use crate::state::history::store;

/// Account of the key in the keychain.
const ACCOUNT: &str = "block-history";
/// Lock held while the key is read or created, so that two windows never create two.
const LOCK_FILE: &str = "key.lock";
const KEY_BYTES: usize = 32;

/// The key of the database. Its `Debug` form does not show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key(Secret);

impl Key {
    /// Reads the hexadecimal form the keychain holds. `None` when it is not a key.
    pub(super) fn from_hex(secret: Secret) -> Option<Self> {
        let hex = secret.expose();
        let valid = hex.len() == 2 * KEY_BYTES && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
        valid.then_some(Self(secret))
    }

    /// The key in hexadecimal, for the database only.
    pub(super) fn hex(&self) -> &str {
        self.0.expose()
    }

    fn random() -> Result<Self, getrandom::Error> {
        let mut bytes = [0; KEY_BYTES];
        getrandom::fill(&mut bytes)?;
        let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(Self(Secret::new(hex)))
    }
}

/// Why there is no key.
#[derive(Debug)]
pub enum KeyError {
    /// The system has no keychain, or it does not run: the history stays off.
    Unavailable,
    /// The keychain is locked and the user did not unlock it: the history waits.
    Locked,
    /// The database exists and the keychain has no key for it: nothing can be written
    /// until the database is erased.
    Missing,
    /// The folder of the history cannot be used.
    Io(io::Error),
    /// Anything else, as told by what failed.
    Failed(String),
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("no keychain is available"),
            Self::Locked => f.write_str("the keychain is locked"),
            Self::Missing => f.write_str("the keychain has no key for the history database"),
            Self::Io(error) => write!(f, "the history folder cannot be used: {error}"),
            Self::Failed(detail) => write!(f, "cannot get the key of the history: {detail}"),
        }
    }
}

impl std::error::Error for KeyError {}

impl From<io::Error> for KeyError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<KeychainError> for KeyError {
    fn from(error: KeychainError) -> Self {
        match error {
            KeychainError::Unavailable => Self::Unavailable,
            KeychainError::Locked => Self::Locked,
            KeychainError::Missing => Self::Missing,
            KeychainError::Failed(detail) => Self::Failed(detail),
        }
    }
}

/// The key of the database of the folder `dir`, created when neither the key nor the
/// database exists. Blocks while the keychain asks the user to unlock it.
pub fn load_or_create<K: Keychain + ?Sized>(keychain: &K, dir: &Path) -> Result<Key, KeyError> {
    config::create_private_dir(dir)?;
    let _creating = lock(&dir.join(LOCK_FILE))?;
    match keychain.read(ACCOUNT) {
        Ok(secret) => Key::from_hex(secret)
            .ok_or_else(|| KeyError::Failed("the stored key is not valid".to_owned())),
        // A new key would not open the existing database.
        Err(KeychainError::Missing) if !dir.join(store::FILE_NAME).try_exists()? => {
            let key = Key::random().map_err(|error| KeyError::Failed(error.to_string()))?;
            keychain.write(ACCOUNT, &key.0)?;
            Ok(key)
        }
        Err(error) => Err(error.into()),
    }
}

/// Whether the key can be read without asking the user anything.
pub fn readable_without_prompt<K: Keychain + ?Sized>(keychain: &K) -> bool {
    keychain.readable_without_prompt(ACCOUNT)
}

/// Forgets the key, when it no longer opens a database.
pub fn forget<K: Keychain + ?Sized>(keychain: &K) -> Result<(), KeyError> {
    match keychain.delete(ACCOUNT) {
        Ok(()) | Err(KeychainError::Missing) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests;
