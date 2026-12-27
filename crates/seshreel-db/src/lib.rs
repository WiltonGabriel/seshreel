pub mod repos;

pub use repos::{
    episodes as episodes_repo, games as games_repo, logs as logs_repo, oauth as oauth_repo,
    quota as quota_repo, sessions as sessions_repo, settings as settings_repo,
};

use chrono::Utc;
use r2d2::{Pool, PooledConnection};
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::Connection;
use seshreel_core::AppError;
use std::path::Path;
use std::sync::{Arc, Mutex};

const MIGRATION_0001: &str = include_str!("../../../migrations/0001_init.sql");
const MIGRATION_0002: &str = include_str!("../../../migrations/0002_game_auto_playlist.sql");
const MIGRATION_0003: &str = include_str!("../../../migrations/0003_studio_and_import.sql");
const MIGRATION_0004: &str = include_str!("../../../migrations/0004_app_kind_and_upload_overrides.sql");
const MIGRATION_0005: &str = include_str!("../../../migrations/0005_game_start_delay.sql");
const MIGRATION_0006: &str = include_str!("../../../migrations/0006_ai_usage_ledger.sql");

#[derive(Debug)]
struct PragmaCustomizer;

impl r2d2::CustomizeConnection<Connection, rusqlite::Error> for PragmaCustomizer {
    fn on_acquire(&self, conn: &mut Connection) -> Result<(), rusqlite::Error> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
    }
}

#[derive(Clone)]
pub enum Database {
    Pooled(Pool<SqliteConnectionManager>),
    /// Dedicated single connection for `:memory:` tests so schema and data persist across calls.
    InMemory(Arc<Mutex<Connection>>),
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                AppError::storage(
                    "db_dir_failed",
                    format!("Falha ao criar pasta do banco '{}': {e}", parent.display()),
                    "Verifique as permissões de escrita do diretório de dados.",
                )
            })?;
        }

        let manager = SqliteConnectionManager::file(path);
        let pool = Pool::builder()
            .max_size(8)
            .connection_customizer(Box::new(PragmaCustomizer))
            .build(manager)
            .map_err(|e| {
                AppError::storage(
                    "db_open_failed",
                    format!("Falha ao abrir banco SQLite '{}': {e}", path.display()),
                    "Feche outras instâncias do SeshReel e verifique o espaço em disco.",
                )
            })?;

        let db = Self::Pooled(pool);
        db.run_migrations()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory().map_err(|e| {
            AppError::storage(
                "db_mem_failed",
                format!("Falha ao abrir SQLite em memória: {e}"),
                "Reinicie o aplicativo.",
            )
        })?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")
            .map_err(|e| {
                AppError::storage(
                    "db_pragma_failed",
                    format!("Falha ao configurar PRAGMAs do SQLite: {e}"),
                    "Reinicie o aplicativo.",
                )
            })?;

        let db = Self::InMemory(Arc::new(Mutex::new(conn)));
        db.run_migrations()?;
        Ok(db)
    }

    pub fn with_conn<T, F>(&self, f: F) -> Result<T, AppError>
    where
        F: FnOnce(&Connection) -> Result<T, rusqlite::Error>,
    {
        match self {
            Self::Pooled(pool) => {
                let conn: PooledConnection<SqliteConnectionManager> =
                    pool.get().map_err(|e| {
                        AppError::storage(
                            "db_pool_failed",
                            format!("Falha ao obter conexão do pool SQLite: {e}"),
                            "Tente novamente em alguns instantes.",
                        )
                    })?;
                f(&conn).map_err(map_sql_err)
            }
            Self::InMemory(arc) => {
                let guard = arc.lock().map_err(|_| {
                    AppError::storage(
                        "db_lock_poisoned",
                        "Lock do banco SQLite corrompido",
                        "Reinicie o SeshReel.",
                    )
                })?;
                f(&guard).map_err(map_sql_err)
            }
        }
    }

    pub fn run_migrations(&self) -> Result<(), AppError> {
        self.with_conn(|conn| {
            conn.execute_batch(MIGRATION_0001)?;
            let already_applied: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = 1)",
                [],
                |row| row.get(0),
            )?;
            if !already_applied {
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    rusqlite::params![1i64, "0001_init", Utc::now().to_rfc3339()],
                )?;
            }

            let m2_applied: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = 2)",
                [],
                |row| row.get(0),
            )?;
            if !m2_applied {
                let _ = conn.execute_batch(MIGRATION_0002);
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    rusqlite::params![2i64, "0002_game_auto_playlist", Utc::now().to_rfc3339()],
                )?;
            }

            let m3_applied: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = 3)",
                [],
                |row| row.get(0),
            )?;
            if !m3_applied {
                for stmt in MIGRATION_0003.split(';') {
                    let trimmed = stmt
                        .lines()
                        .filter(|l| !l.trim_start().starts_with("--"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !trimmed.trim().is_empty() {
                        let _ = conn.execute(&trimmed, []);
                    }
                }
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    rusqlite::params![3i64, "0003_studio_and_import", Utc::now().to_rfc3339()],
                )?;
            }

            let m4_applied: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = 4)",
                [],
                |row| row.get(0),
            )?;
            if !m4_applied {
                for stmt in MIGRATION_0004.split(';') {
                    let trimmed = stmt
                        .lines()
                        .filter(|l| !l.trim_start().starts_with("--"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !trimmed.trim().is_empty() {
                        let _ = conn.execute(&trimmed, []);
                    }
                }
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    rusqlite::params![4i64, "0004_app_kind_and_upload_overrides", Utc::now().to_rfc3339()],
                )?;
            }

            let m5_applied: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = 5)",
                [],
                |row| row.get(0),
            )?;
            if !m5_applied {
                for stmt in MIGRATION_0005.split(';') {
                    let trimmed = stmt
                        .lines()
                        .filter(|l| !l.trim_start().starts_with("--"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !trimmed.trim().is_empty() {
                        let _ = conn.execute(&trimmed, []);
                    }
                }
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    rusqlite::params![5i64, "0005_game_start_delay", Utc::now().to_rfc3339()],
                )?;
            }

            let m6_applied: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = 6)",
                [],
                |row| row.get(0),
            )?;
            if !m6_applied {
                conn.execute_batch(MIGRATION_0006)?;
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    rusqlite::params![6i64, "0006_ai_usage_ledger", Utc::now().to_rfc3339()],
                )?;
            }
            Ok(())
        })
    }

    pub fn oauth(&self) -> oauth_repo::OAuthRepo {
        oauth_repo::OAuthRepo::new(self.clone())
    }

    pub fn settings(&self) -> settings_repo::SettingsRepo {
        settings_repo::SettingsRepo::new(self.clone())
    }

    pub fn games(&self) -> games_repo::GamesRepo {
        games_repo::GamesRepo::new(self.clone())
    }

    pub fn sessions(&self) -> sessions_repo::SessionsRepo {
        sessions_repo::SessionsRepo::new(self.clone())
    }

    pub fn episodes(&self) -> episodes_repo::EpisodesRepo {
        episodes_repo::EpisodesRepo::new(self.clone())
    }

    pub fn logs(&self) -> logs_repo::LogsRepo {
        logs_repo::LogsRepo::new(self.clone())
    }

    pub fn quota(&self) -> quota_repo::QuotaRepo {
        quota_repo::QuotaRepo::new(self.clone())
    }
}

pub(crate) fn map_sql_err(err: rusqlite::Error) -> AppError {
    AppError::storage(
        "db_query_failed",
        format!("Erro de banco SQLite: {err}"),
        "Verifique os logs e exporte o diagnóstico caso o problema persista.",
    )
}
