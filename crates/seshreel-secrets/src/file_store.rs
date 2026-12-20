use serde_json::{Map, Value};
use seshreel_core::{AppError, SecretStore};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Restricted-permission (0600 on Unix) JSON fallback store for headless environments
/// without an active OS keyring daemon.
pub struct FileSecretStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl FileSecretStore {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    fn read_map(&self) -> Result<Map<String, Value>, AppError> {
        if !self.path.exists() {
            return Ok(Map::new());
        }
        let raw = std::fs::read_to_string(&self.path).map_err(|e| {
            AppError::secrets(
                "file_read_failed",
                format!("Falha ao ler cofre local '{}': {e}", self.path.display()),
                "Verifique as permissões do arquivo de segredos locais.",
            )
        })?;
        let parsed: Value = serde_json::from_str(&raw).map_err(|e| {
            AppError::secrets(
                "file_parse_failed",
                format!("Cofre local inválido: {e}"),
                "Remova ou recrie o arquivo secrets.local.json e redefina as credenciais.",
            )
        })?;
        Ok(parsed.as_object().cloned().unwrap_or_default())
    }

    fn write_map(&self, map: &Map<String, Value>) -> Result<(), AppError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                AppError::secrets(
                    "dir_create_failed",
                    format!("Falha ao criar pasta de segredos '{}': {e}", parent.display()),
                    "Verifique as permissões do diretório de configuração.",
                )
            })?;
        }
        let json = serde_json::to_string_pretty(map).map_err(|e| {
            AppError::secrets(
                "file_serialize_failed",
                format!("Falha ao serializar segredos: {e}"),
                "Tente salvar novamente.",
            )
        })?;
        std::fs::write(&self.path, json).map_err(|e| {
            AppError::secrets(
                "file_write_failed",
                format!("Falha ao gravar cofre local '{}': {e}", self.path.display()),
                "Verifique permissões de escrita e espaço em disco.",
            )
        })?;
        set_owner_only_permissions(&self.path);
        Ok(())
    }
}

#[cfg(unix)]
fn set_owner_only_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn set_owner_only_permissions(_path: &Path) {}

impl SecretStore for FileSecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, AppError> {
        let _guard = self.lock.lock().map_err(|_| {
            AppError::secrets("lock_poisoned", "Lock do cofre local falhou", "Reinicie o app.")
        })?;
        let map = self.read_map()?;
        Ok(map.get(key).and_then(|v| v.as_str()).map(ToString::to_string))
    }

    fn set(&self, key: &str, value: &str) -> Result<(), AppError> {
        let _guard = self.lock.lock().map_err(|_| {
            AppError::secrets("lock_poisoned", "Lock do cofre local falhou", "Reinicie o app.")
        })?;
        let mut map = self.read_map()?;
        map.insert(key.to_string(), Value::String(value.to_string()));
        self.write_map(&map)
    }

    fn delete(&self, key: &str) -> Result<(), AppError> {
        let _guard = self.lock.lock().map_err(|_| {
            AppError::secrets("lock_poisoned", "Lock do cofre local falhou", "Reinicie o app.")
        })?;
        let mut map = self.read_map()?;
        if map.remove(key).is_some() {
            self.write_map(&map)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_store_roundtrip_and_unix_mode_0600() {
        let tmp = std::env::temp_dir().join(format!("seshreel-secrets-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&tmp);

        let store = FileSecretStore::new(tmp.clone());
        assert_eq!(store.get("obs_password").unwrap(), None);

        store.set("obs_password", "super-secret-value").unwrap();
        assert_eq!(
            store.get("obs_password").unwrap().as_deref(),
            Some("super-secret-value")
        );

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&tmp).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        store.delete("obs_password").unwrap();
        assert_eq!(store.get("obs_password").unwrap(), None);
        let _ = std::fs::remove_file(&tmp);
    }
}
