use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::{Keychain, KeychainError, Secret};

/// Clones share the same secrets.
#[derive(Debug, Clone, Default)]
pub struct FakeKeychain {
    secrets: Arc<Mutex<HashMap<String, Secret>>>,
    /// What every call answers, when set.
    error: Arc<Mutex<Option<KeychainError>>>,
}

impl FakeKeychain {
    /// A keychain whose every call fails with `error`.
    pub fn failing(error: KeychainError) -> Self {
        Self {
            error: Arc::new(Mutex::new(Some(error))),
            ..Self::default()
        }
    }

    /// Makes every call of this keychain and its clones fail with `error`, or work
    /// again with `None`.
    pub fn set_error(&self, error: Option<KeychainError>) {
        *self.error.lock().unwrap() = error;
    }

    fn check(&self) -> Result<(), KeychainError> {
        self.error.lock().unwrap().clone().map_or(Ok(()), Err)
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

    fn readable_without_prompt(&self, account: &str) -> bool {
        self.read(account).is_ok()
    }
}
