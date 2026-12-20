use crate::Database;
use rusqlite::{Row, types::Value};
use seshreel_core::{AppError, LogEvent, LogFilter, LogLevel};

#[derive(Clone)]
pub struct LogsRepo {
    db: Database,
}

impl LogsRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn insert(&self, event: &LogEvent) -> Result<i64, AppError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO event_logs (
                    timestamp, level, module, message, error_code,
                    suggested_action, session_id, episode_id, fields_json
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                rusqlite::params![
                    event.timestamp,
                    event.level.as_str(),
                    event.module,
                    event.message,
                    event.error_code,
                    event.suggested_action,
                    event.session_id,
                    event.episode_id,
                    event.fields_json
                ],
            )?;
            Ok(conn.last_insert_rowid())
        })
    }

    pub fn query(&self, filter: &LogFilter) -> Result<Vec<LogEvent>, AppError> {
        let mut clauses: Vec<String> = Vec::new();
        let mut params: Vec<Value> = Vec::new();

        if let Some(level) = filter.level.as_deref().filter(|s| !s.is_empty() && *s != "all") {
            clauses.push("level = ?".to_string());
            params.push(Value::Text(level.to_lowercase()));
        }

        if let Some(module) = filter
            .module
            .as_deref()
            .filter(|s| !s.is_empty() && *s != "all")
        {
            clauses.push("module = ?".to_string());
            params.push(Value::Text(module.to_lowercase()));
        }

        if let Some(search) = filter.search.as_deref().filter(|s| !s.trim().is_empty()) {
            let pattern = format!("%{}%", search.trim());
            clauses.push(
                "(message LIKE ? OR COALESCE(error_code, '') LIKE ? OR COALESCE(suggested_action, '') LIKE ?)"
                    .to_string(),
            );
            params.push(Value::Text(pattern.clone()));
            params.push(Value::Text(pattern.clone()));
            params.push(Value::Text(pattern));
        }

        let limit = filter.limit.unwrap_or(200).min(1000) as i64;
        params.push(Value::Integer(limit));

        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };

        let sql = format!(
            "SELECT id, timestamp, level, module, message, error_code,
                    suggested_action, session_id, episode_id, fields_json
             FROM event_logs
             {where_sql}
             ORDER BY id DESC
             LIMIT ?"
        );

        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map(rusqlite::params_from_iter(params), map_log_row)?;
            rows.collect()
        })
    }

    pub fn prune(&self, max_rows: usize) -> Result<usize, AppError> {
        self.db.with_conn(|conn| {
            conn.execute(
                "DELETE FROM event_logs
                 WHERE id NOT IN (
                     SELECT id FROM event_logs ORDER BY id DESC LIMIT ?1
                 )",
                [max_rows as i64],
            )
        })
    }

    pub fn clear(&self) -> Result<usize, AppError> {
        self.db
            .with_conn(|conn| conn.execute("DELETE FROM event_logs", []))
    }
}

fn map_log_row(row: &Row<'_>) -> Result<LogEvent, rusqlite::Error> {
    let level_raw: String = row.get(2)?;
    Ok(LogEvent {
        id: row.get(0)?,
        timestamp: row.get(1)?,
        level: LogLevel::from_db(&level_raw),
        module: row.get(3)?,
        message: row.get(4)?,
        error_code: row.get(5)?,
        suggested_action: row.get(6)?,
        session_id: row.get(7)?,
        episode_id: row.get(8)?,
        fields_json: row.get(9)?,
    })
}
