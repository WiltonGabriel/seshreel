use crate::error::AppError;

/// Abstraction over OS keyring with local restricted-permission fallback.
pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, AppError>;
    fn set(&self, key: &str, value: &str) -> Result<(), AppError>;
    fn delete(&self, key: &str) -> Result<(), AppError>;
    fn list_configured_keys(&self, known_keys: &[&str]) -> Vec<String> {
        known_keys
            .iter()
            .filter(|k| matches!(self.get(k), Ok(Some(v)) if !v.is_empty()))
            .map(|k| (*k).to_string())
            .collect()
    }
}
