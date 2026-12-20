use crate::Database;
use chrono::Utc;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use seshreel_core::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthMetadata {
    pub provider: String,
    pub account_email: Option<String>,
    pub channel_title: Option<String>,
    pub expires_at: Option<String>,
    pub updated_at: String,
}

/// Stores non-secret OAuth account metadata in SQLite.
/// Client secrets and access/refresh tokens live strictly in `SecretStore`.
#[derive(Clone)]
pub struct OAuthRepo {
    db: Database,
}

impl OAuthRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn get(&self, provider: &str) -> Result<Option<OAuthMetadata>, AppError> {
        self.db.with_conn(|conn| {
            conn.query_row(
                "SELECT provider, account_email, channel_title, expires_at, updated_at
                 FROM oauth_credentials WHERE provider = ?1",
                [provider],
                |row| {
                    Ok(OAuthMetadata {
                        provider: row.get(0)?,
                        account_email: row.get(1)?,
                        channel_title: row.get(2)?,
                        expires_at: row.get(3)?,
                        updated_at: row.get(4)?,
                    })
                },
            )
            .optional()
        })
    }

    pub fn upsert(
        &self,
        provider: &str,
        account_email: Option<&str>,
        channel_title: Option<&str>,
        expires_at: Option<&str>,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO oauth_credentials (
                    provider, client_id, client_secret, account_email, channel_title, expires_at, updated_at
                 ) VALUES (?1, 'vault', 'vault', ?2, ?3, ?4, ?5)
                 ON CONFLICT(provider) DO UPDATE SET
                    account_email = excluded.account_email,
                    channel_title = excluded.channel_title,
                    expires_at = excluded.expires_at,
                    updated_at = excluded.updated_at",
                rusqlite::params![provider, account_email, channel_title, expires_at, now],
            )?;
            Ok(())
        })
    }

    pub fn delete(&self, provider: &str) -> Result<(), AppError> {
        self.db.with_conn(|conn| {
            conn.execute("DELETE FROM oauth_credentials WHERE provider = ?1", [provider])?;
            Ok(())
        })
    }
}
