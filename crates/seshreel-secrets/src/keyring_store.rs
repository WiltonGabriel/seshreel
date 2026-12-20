use keyring::{Entry, Error as KeyringError};
use seshreel_core::{AppError, SecretStore};

const SERVICE_NAME: &str = "seshreel";

pub struct KeyringSecretStore;

impl KeyringSecretStore {
    pub fn new() -> Self {
        Self
    }

    fn entry(key: &str) -> Result<Entry, AppError> {
        Entry::new(SERVICE_NAME, key).map_err(|e| {
            AppError::secrets(
                "keyring_entry_failed",
                format!("Falha ao acessar cofre do sistema para '{key}': {e}"),
                "Verifique se o serviço de senhas do sistema operacional está ativo.",
            )
        })
    }
}

impl Default for KeyringSecretStore {
    fn default() -> Self {
        Self::new()
    }
}

impl SecretStore for KeyringSecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, AppError> {
        let entry = Self::entry(key)?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(e) => Err(AppError::secrets(
                "keyring_get_failed",
                format!("Cofre do sistema indisponível ao ler '{key}': {e}"),
                "Usando fallback local restrito quando disponível.",
            )),
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<(), AppError> {
        let entry = Self::entry(key)?;
        entry.set_password(value).map_err(|e| {
            AppError::secrets(
                "keyring_set_failed",
                format!("Falha ao gravar '{key}' no cofre do sistema: {e}"),
                "Usando fallback local restrito quando disponível.",
            )
        })
    }

    fn delete(&self, key: &str) -> Result<(), AppError> {
        let entry = Self::entry(key)?;
        match entry.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(e) => Err(AppError::secrets(
                "keyring_delete_failed",
                format!("Falha ao remover '{key}' do cofre do sistema: {e}"),
                "Verifique o serviço de senhas do sistema.",
            )),
        }
    }
}
