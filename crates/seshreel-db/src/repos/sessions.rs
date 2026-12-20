use crate::Database;
use chrono::Utc;
use rusqlite::Row;
use seshreel_core::{AppError, Segment, SegmentStatus, Session, SessionState, TriggerMode};
use uuid::Uuid;

#[derive(Clone)]
pub struct SessionsRepo {
    db: Database,
}

impl SessionsRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn create(
        &self,
        game_id: i64,
        trigger_mode: TriggerMode,
        obs_launched_by_us: bool,
    ) -> Result<Session, AppError> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO sessions (
                    id, game_id, trigger_mode, state, obs_launched_by_us,
                    started_at, total_duration_secs, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?6, ?6)",
                rusqlite::params![
                    id,
                    game_id,
                    trigger_mode.as_str(),
                    SessionState::Recording.as_str(),
                    obs_launched_by_us as i64,
                    now
                ],
            )?;
            Ok(())
        })?;

        Ok(Session {
            id,
            game_id,
            trigger_mode,
            state: SessionState::Recording,
            obs_launched_by_us,
            started_at: now.clone(),
            ended_at: None,
            total_duration_secs: 0,
            error_module: None,
            error_code: None,
            error_message: None,
            error_action: None,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn finish(
        &self,
        session_id: &str,
        state: SessionState,
        total_duration_secs: i64,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE sessions SET state = ?1, ended_at = ?2, total_duration_secs = ?3, updated_at = ?2
                 WHERE id = ?4",
                rusqlite::params![state.as_str(), now, total_duration_secs, session_id],
            )?;
            Ok(())
        })
    }

    pub fn mark_failed(&self, session_id: &str, err: &AppError) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE sessions SET
                    state = 'failed', ended_at = ?1, error_module = ?2,
                    error_code = ?3, error_message = ?4, error_action = ?5, updated_at = ?1
                 WHERE id = ?6",
                rusqlite::params![
                    now,
                    err.module.as_str(),
                    err.code,
                    err.root_cause,
                    err.suggested_action,
                    session_id
                ],
            )?;
            Ok(())
        })
    }

    pub fn find_recording_sessions(&self) -> Result<Vec<Session>, AppError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, game_id, trigger_mode, state, obs_launched_by_us,
                        started_at, ended_at, total_duration_secs,
                        error_module, error_code, error_message, error_action,
                        created_at, updated_at
                 FROM sessions WHERE state = 'recording' ORDER BY started_at ASC",
            )?;
            let rows = stmt.query_map([], map_session_row)?;
            rows.collect()
        })
    }

    pub fn add_segment(
        &self,
        session_id: &str,
        segment_index: i64,
        file_path: &str,
    ) -> Result<Segment, AppError> {
        let now = Utc::now().to_rfc3339();
        let id = self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO segments (session_id, segment_index, file_path, status, started_at)
                 VALUES (?1, ?2, ?3, 'recording', ?4)",
                rusqlite::params![session_id, segment_index, file_path, now],
            )?;
            Ok(conn.last_insert_rowid())
        })?;
        Ok(Segment {
            id,
            session_id: session_id.to_string(),
            segment_index,
            file_path: file_path.to_string(),
            duration_secs: None,
            size_bytes: None,
            status: SegmentStatus::Recording,
            started_at: now,
            ended_at: None,
        })
    }

    pub fn complete_segment(
        &self,
        session_id: &str,
        segment_index: i64,
        file_path: Option<&str>,
        duration_secs: f64,
        size_bytes: i64,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE segments SET
                    file_path = COALESCE(?1, file_path),
                    duration_secs = ?2,
                    size_bytes = ?3,
                    status = 'recorded',
                    ended_at = ?4
                 WHERE session_id = ?5 AND segment_index = ?6",
                rusqlite::params![
                    file_path,
                    duration_secs,
                    size_bytes,
                    now,
                    session_id,
                    segment_index
                ],
            )?;
            Ok(())
        })
    }

    pub fn list_segments(&self, session_id: &str) -> Result<Vec<Segment>, AppError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, session_id, segment_index, file_path, duration_secs, size_bytes, status, started_at, ended_at
                 FROM segments WHERE session_id = ?1 ORDER BY segment_index ASC",
            )?;
            let rows = stmt.query_map([session_id], map_segment_row)?;
            rows.collect()
        })
    }
}

fn map_session_row(row: &Row<'_>) -> Result<Session, rusqlite::Error> {
    let trigger_raw: String = row.get(2)?;
    let state_raw: String = row.get(3)?;
    Ok(Session {
        id: row.get(0)?,
        game_id: row.get(1)?,
        trigger_mode: TriggerMode::from_db(&trigger_raw),
        state: SessionState::from_db(&state_raw),
        obs_launched_by_us: row.get::<_, i64>(4)? != 0,
        started_at: row.get(5)?,
        ended_at: row.get(6)?,
        total_duration_secs: row.get(7)?,
        error_module: row.get(8)?,
        error_code: row.get(9)?,
        error_message: row.get(10)?,
        error_action: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

fn map_segment_row(row: &Row<'_>) -> Result<Segment, rusqlite::Error> {
    let status_raw: String = row.get(6)?;
    Ok(Segment {
        id: row.get(0)?,
        session_id: row.get(1)?,
        segment_index: row.get(2)?,
        file_path: row.get(3)?,
        duration_secs: row.get(4)?,
        size_bytes: row.get(5)?,
        status: SegmentStatus::from_db(&status_raw),
        started_at: row.get(7)?,
        ended_at: row.get(8)?,
    })
}
