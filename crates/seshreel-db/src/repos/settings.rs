use crate::Database;
use chrono::Utc;
use rusqlite::OptionalExtension;
use seshreel_core::{AppConfig, AppError};

const APP_CONFIG_KEY: &str = "app_config";

#[derive(Clone)]
pub struct SettingsRepo {
    db: Database,
}

impl SettingsRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn load_config(&self) -> Result<AppConfig, AppError> {
        let raw: Option<String> = self.db.with_conn(|conn| {
            conn.query_row(
                "SELECT value_json FROM settings WHERE key = ?1",
                [APP_CONFIG_KEY],
                |row| row.get(0),
            )
            .optional()
        })?;

        match raw {
            Some(json) => serde_json::from_str::<AppConfig>(&json).map_err(|e| {
                AppError::config(
                    "config_parse_failed",
                    format!("Configuração salva inválida: {e}"),
                    "Reconfigure as opções em Ajustes ou restaure os padrões.",
                )
            }),
            None => Ok(AppConfig::default()),
        }
    }

    pub fn save_config(&self, config: &AppConfig) -> Result<(), AppError> {
        let json = serde_json::to_string(config).map_err(|e| {
            AppError::config(
                "config_serialize_failed",
                format!("Falha ao serializar configuração: {e}"),
                "Verifique os valores informados em Ajustes.",
            )
        })?;
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO settings (key, value_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
                rusqlite::params![APP_CONFIG_KEY, json, now],
            )?;
            Ok(())
        })
    }
}
