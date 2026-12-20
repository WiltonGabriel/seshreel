pub mod file_store;
pub mod keyring_store;

pub use file_store::FileSecretStore;
pub use keyring_store::KeyringSecretStore;

use seshreel_core::{AppError, SecretStore};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// Uses the OS native keyring first and transparently falls back to a 0600 local JSON file
/// in headless environments or when no keyring daemon is available.
pub struct CompositeSecretStore {
    keyring: KeyringSecretStore,
    fallback: FileSecretStore,
    warned_fallback: AtomicBool,
}

impl CompositeSecretStore {
    pub fn new(fallback_path: PathBuf) -> Self {
        Self {
            keyring: KeyringSecretStore::new(),
            fallback: FileSecretStore::new(fallback_path),
            warned_fallback: AtomicBool::new(false),
        }
    }

    fn note_fallback(&self, reason: &str) {
        if !self.warned_fallback.swap(true, Ordering::Relaxed) {
            tracing::warn!(
                module = "secrets",
                "Cofre nativo indisponível ({reason}); usando armazenamento local restrito (0600)."
            );
        }
    }
}

impl SecretStore for CompositeSecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, AppError> {
        match self.keyring.get(key) {
            Ok(Some(v)) => Ok(Some(v)),
            Ok(None) => self.fallback.get(key),
            Err(e) => {
                self.note_fallback(&e.code);
                self.fallback.get(key)
            }
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<(), AppError> {
        if let Err(e) = self.keyring.set(key, value) {
            self.note_fallback(&e.code);
            return self.fallback.set(key, value);
        }
        // Keep fallback clean when keyring succeeds.
        let _ = self.fallback.delete(key);
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), AppError> {
        let _ = self.keyring.delete(key);
        self.fallback.delete(key)
    }
}
