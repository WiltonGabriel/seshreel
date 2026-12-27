use crate::Database;
use chrono::Utc;
use rusqlite::{OptionalExtension, Row};
use seshreel_core::{
    AiGenerateResponse, AppError, DestinationMode, Episode, EpisodeMemory,
    EpisodeProcessingOverrides, EpisodeState,
};
use uuid::Uuid;

const EPISODE_SELECT_COLS: &str = "\
    e.id, e.session_id, e.game_id, g.name, e.episode_number, e.state, e.substate,
    e.source_file_path, e.final_file_path, e.duration_secs, e.file_size_bytes,
    e.title, e.description, e.memory_summary, e.thumbnail_path, e.destination,
    e.youtube_video_id, e.youtube_bytes_uploaded, e.local_file_deleted, e.retry_count,
    e.error_module, e.error_code, e.error_message, e.error_action,
    e.user_context, e.is_short, e.thumbnail_headline, e.processing_options_json,
    e.recorded_at, e.completed_at, e.created_at, e.updated_at";

#[derive(Clone)]
pub struct EpisodesRepo {
    db: Database,
}

impl EpisodesRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn create(
        &self,
        session_id: &str,
        game_id: i64,
        episode_number: i64,
        source_file_path: &str,
        destination: DestinationMode,
    ) -> Result<Episode, AppError> {
        self.create_with_context(session_id, game_id, episode_number, source_file_path, destination, None, false)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_with_context(
        &self,
        session_id: &str,
        game_id: i64,
        episode_number: i64,
        source_file_path: &str,
        destination: DestinationMode,
        user_context: Option<&str>,
        is_short: bool,
    ) -> Result<Episode, AppError> {
        self.create_with_overrides(
            session_id,
            game_id,
            episode_number,
            source_file_path,
            destination,
            user_context,
            is_short,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_with_overrides(
        &self,
        session_id: &str,
        game_id: i64,
        episode_number: i64,
        source_file_path: &str,
        destination: DestinationMode,
        user_context: Option<&str>,
        is_short: bool,
        overrides: Option<&EpisodeProcessingOverrides>,
    ) -> Result<Episode, AppError> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let dest = match destination {
            DestinationMode::Local => "local",
            DestinationMode::Youtube => "youtube",
        };
        let ctx_clean = user_context.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let opts_json = overrides.and_then(|o| serde_json::to_string(o).ok());
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO episodes (
                    id, session_id, game_id, episode_number, state, source_file_path,
                    destination, user_context, is_short, processing_options_json,
                    recorded_at, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, 'processing', ?5, ?6, ?7, ?8, ?9, ?10, ?10, ?10)",
                rusqlite::params![
                    id,
                    session_id,
                    game_id,
                    episode_number,
                    source_file_path,
                    dest,
                    ctx_clean,
                    is_short as i64,
                    opts_json,
                    now
                ],
            )?;
            Ok(())
        })?;

        Ok(Episode {
            id,
            session_id: session_id.to_string(),
            game_id,
            game_name: None,
            episode_number,
            state: EpisodeState::Processing,
            substate: None,
            source_file_path: source_file_path.to_string(),
            final_file_path: None,
            duration_secs: 0,
            file_size_bytes: 0,
            title: None,
            description: None,
            memory_summary: None,
            thumbnail_path: None,
            destination,
            youtube_video_id: None,
            youtube_bytes_uploaded: 0,
            local_file_deleted: false,
            retry_count: 0,
            error_module: None,
            error_code: None,
            error_message: None,
            error_action: None,
            user_context: ctx_clean,
            is_short,
            thumbnail_headline: None,
            processing_overrides: overrides.cloned(),
            recorded_at: now.clone(),
            completed_at: None,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn update_state(
        &self,
        id: &str,
        state: EpisodeState,
        substate: Option<&str>,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        let completed_at = if state == EpisodeState::Done {
            Some(now.clone())
        } else {
            None
        };
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET
                    state = ?1, substate = ?2, completed_at = COALESCE(?3, completed_at), updated_at = ?4
                 WHERE id = ?5",
                rusqlite::params![state.as_str(), substate, completed_at, now, id],
            )?;
            Ok(())
        })
    }

    pub fn update_short_flag(&self, id: &str, is_short: bool) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET is_short = ?1, updated_at = ?2 WHERE id = ?3",
                rusqlite::params![is_short as i64, now, id],
            )?;
            Ok(())
        })
    }

    pub fn save_edit_plan(&self, id: &str, plan_json: &str) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET edit_plan_json = ?1, updated_at = ?2 WHERE id = ?3",
                rusqlite::params![plan_json, now, id],
            )?;
            Ok(())
        })
    }

    pub fn update_media_info(
        &self,
        id: &str,
        duration_secs: i64,
        file_size_bytes: i64,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET duration_secs = ?1, file_size_bytes = ?2, updated_at = ?3 WHERE id = ?4",
                rusqlite::params![duration_secs, file_size_bytes, now, id],
            )?;
            Ok(())
        })
    }

    pub fn update_pre_edit_options(
        &self,
        id: &str,
        user_context: Option<&str>,
        overrides: Option<&EpisodeProcessingOverrides>,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        let ctx_clean = user_context
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let opts_json = overrides.and_then(|o| serde_json::to_string(o).ok());
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET user_context = ?1, processing_options_json = ?2, updated_at = ?3 WHERE id = ?4",
                rusqlite::params![ctx_clean, opts_json, now, id],
            )?;
            Ok(())
        })
    }

    pub fn delete(&self, id: &str) -> Result<(), AppError> {
        self.db.with_conn(|conn| {
            conn.execute("DELETE FROM episodes WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    pub fn list_queue(&self) -> Result<Vec<Episode>, AppError> {
        self.db.with_conn(|conn| {
            let sql = format!(
                "SELECT {EPISODE_SELECT_COLS}
                 FROM episodes e
                 JOIN games g ON g.id = e.game_id
                 WHERE e.state IN ('recording', 'processing', 'uploading', 'failed')
                 ORDER BY e.created_at DESC"
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map([], map_episode_row)?;
            rows.collect()
        })
    }

    pub fn list_history(&self, limit: usize) -> Result<Vec<Episode>, AppError> {
        self.db.with_conn(|conn| {
            let sql = format!(
                "SELECT {EPISODE_SELECT_COLS}
                 FROM episodes e
                 JOIN games g ON g.id = e.game_id
                 WHERE e.state = 'done'
                 ORDER BY e.completed_at DESC, e.created_at DESC
                 LIMIT ?1"
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map([limit as i64], map_episode_row)?;
            rows.collect()
        })
    }

    pub fn list_completed_since(
        &self,
        since_rfc3339: &str,
        limit: usize,
    ) -> Result<Vec<Episode>, AppError> {
        self.db.with_conn(|conn| {
            let sql = format!(
                "SELECT {EPISODE_SELECT_COLS}
                 FROM episodes e
                 JOIN games g ON g.id = e.game_id
                 WHERE e.state = 'done'
                   AND COALESCE(e.completed_at, e.updated_at) >= ?1
                 ORDER BY COALESCE(e.completed_at, e.updated_at) DESC
                 LIMIT ?2"
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map(rusqlite::params![since_rfc3339, limit as i64], map_episode_row)?;
            rows.collect()
        })
    }

    pub fn list_uploaded_with_local_files_oldest_first(&self) -> Result<Vec<Episode>, AppError> {
        self.db.with_conn(|conn| {
            let sql = format!(
                "SELECT {EPISODE_SELECT_COLS}
                 FROM episodes e
                 JOIN games g ON g.id = e.game_id
                 WHERE e.state = 'done'
                   AND e.destination = 'youtube'
                   AND e.youtube_video_id IS NOT NULL
                   AND e.local_file_deleted = 0
                 ORDER BY COALESCE(e.completed_at, e.created_at) ASC"
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map([], map_episode_row)?;
            rows.collect()
        })
    }

    pub fn last_completed_memory(
        &self,
        game_id: i64,
        limit: usize,
    ) -> Result<Vec<EpisodeMemory>, AppError> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT episode_number, COALESCE(title, ''), COALESCE(memory_summary, '')
                 FROM episodes
                 WHERE game_id = ?1 AND state = 'done' AND memory_summary IS NOT NULL
                 ORDER BY episode_number DESC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(rusqlite::params![game_id, limit as i64], |row| {
                Ok(EpisodeMemory {
                    episode_number: row.get(0)?,
                    title: row.get(1)?,
                    memory_summary: row.get(2)?,
                })
            })?;
            rows.collect()
        })
    }

    pub fn get(&self, id: &str) -> Result<Option<Episode>, AppError> {
        self.db.with_conn(|conn| {
            let sql = format!(
                "SELECT {EPISODE_SELECT_COLS}
                 FROM episodes e
                 JOIN games g ON g.id = e.game_id
                 WHERE e.id = ?1"
            );
            conn.query_row(&sql, [id], map_episode_row).optional()
        })
    }

    pub fn last_episode_for_game(&self, game_id: i64) -> Result<Option<Episode>, AppError> {
        self.db.with_conn(|conn| {
            let sql = format!(
                "SELECT {EPISODE_SELECT_COLS}
                 FROM episodes e
                 JOIN games g ON g.id = e.game_id
                 WHERE e.game_id = ?1 AND e.state = 'done'
                 ORDER BY e.episode_number DESC, e.completed_at DESC
                 LIMIT 1"
            );
            conn.query_row(&sql, [game_id], map_episode_row).optional()
        })
    }

    pub fn save_ai_metadata(
        &self,
        id: &str,
        provider: &str,
        resp: &AiGenerateResponse,
        thumbnail_path: Option<&str>,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        let chapters_json = serde_json::to_string(&resp.chapters).unwrap_or_else(|_| "[]".into());
        let tags_json = serde_json::to_string(&resp.tags).unwrap_or_else(|_| "[]".into());
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET
                    ai_provider_used = ?1, title = ?2, description = ?3,
                    chapters_json = ?4, tags_json = ?5, memory_summary = ?6,
                    thumbnail_frame_index = ?7, thumbnail_path = ?8,
                    thumbnail_headline = ?9,
                    error_module = NULL, error_code = NULL, error_message = NULL, error_action = NULL,
                    updated_at = ?10
                 WHERE id = ?11",
                rusqlite::params![
                    provider,
                    resp.title,
                    resp.description,
                    chapters_json,
                    tags_json,
                    resp.memory_summary,
                    resp.thumbnail_frame_index as i64,
                    thumbnail_path,
                    resp.thumbnail_headline,
                    now,
                    id
                ],
            )?;
            Ok(())
        })
    }

    pub fn mark_uploading(&self, id: &str, file_size_bytes: i64) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET
                    state = 'uploading', substate = 'youtube_uploading',
                    destination = 'youtube', file_size_bytes = ?1,
                    youtube_bytes_uploaded = 0, updated_at = ?2
                 WHERE id = ?3",
                rusqlite::params![file_size_bytes, now, id],
            )?;
            Ok(())
        })
    }

    pub fn update_upload_progress(&self, id: &str, bytes_uploaded: i64) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET youtube_bytes_uploaded = ?1, updated_at = ?2 WHERE id = ?3",
                rusqlite::params![bytes_uploaded, now, id],
            )?;
            Ok(())
        })
    }

    pub fn mark_published_youtube(
        &self,
        id: &str,
        youtube_video_id: &str,
        playlist_item_id: Option<&str>,
        duration_secs: i64,
        file_size_bytes: i64,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET
                    state = 'done', substate = 'youtube_published',
                    destination = 'youtube', youtube_video_id = ?1,
                    youtube_playlist_item_id = ?2, youtube_bytes_uploaded = ?4,
                    duration_secs = ?3, file_size_bytes = ?4, completed_at = ?5,
                    error_module = NULL, error_code = NULL, error_message = NULL, error_action = NULL,
                    updated_at = ?5
                 WHERE id = ?6",
                rusqlite::params![youtube_video_id, playlist_item_id, duration_secs, file_size_bytes, now, id],
            )?;
            Ok(())
        })
    }

    pub fn mark_local_deleted(&self, id: &str) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET local_file_deleted = 1, updated_at = ?1 WHERE id = ?2",
                rusqlite::params![now, id],
            )?;
            Ok(())
        })
    }

    pub fn mark_published_local(
        &self,
        id: &str,
        final_file_path: &str,
        duration_secs: i64,
        file_size_bytes: i64,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET
                    state = 'done', substate = 'local_saved', final_file_path = ?1,
                    duration_secs = ?2, file_size_bytes = ?3, completed_at = ?4,
                    error_module = NULL, error_code = NULL, error_message = NULL, error_action = NULL,
                    updated_at = ?4
                 WHERE id = ?5",
                rusqlite::params![final_file_path, duration_secs, file_size_bytes, now, id],
            )?;
            Ok(())
        })
    }

    pub fn mark_failed(&self, id: &str, err: &AppError) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE episodes SET
                    state = 'failed', substate = NULL, retry_count = retry_count + 1,
                    error_module = ?1, error_code = ?2, error_message = ?3, error_action = ?4,
                    updated_at = ?5
                 WHERE id = ?6",
                rusqlite::params![
                    err.module.as_str(),
                    err.code,
                    err.root_cause,
                    err.suggested_action,
                    now,
                    id
                ],
            )?;
            Ok(())
        })
    }

    pub fn exists_by_source_path(&self, path: &str) -> Result<bool, AppError> {
        self.db.with_conn(|conn| {
            let exists: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM episodes WHERE source_file_path = ?1)",
                [path],
                |row| row.get(0),
            )?;
            Ok(exists)
        })
    }
}

fn map_episode_row(row: &Row<'_>) -> Result<Episode, rusqlite::Error> {
    let state_raw: String = row.get(5)?;
    let dest_raw: String = row.get(15)?;
    Ok(Episode {
        id: row.get(0)?,
        session_id: row.get(1)?,
        game_id: row.get(2)?,
        game_name: row.get(3)?,
        episode_number: row.get(4)?,
        state: EpisodeState::from_db(&state_raw),
        substate: row.get(6)?,
        source_file_path: row.get(7)?,
        final_file_path: row.get(8)?,
        duration_secs: row.get(9)?,
        file_size_bytes: row.get(10)?,
        title: row.get(11)?,
        description: row.get(12)?,
        memory_summary: row.get(13)?,
        thumbnail_path: row.get(14)?,
        destination: if dest_raw == "youtube" {
            DestinationMode::Youtube
        } else {
            DestinationMode::Local
        },
        youtube_video_id: row.get(16)?,
        youtube_bytes_uploaded: row.get(17)?,
        local_file_deleted: row.get::<_, i64>(18)? != 0,
        retry_count: row.get(19)?,
        error_module: row.get(20)?,
        error_code: row.get(21)?,
        error_message: row.get(22)?,
        error_action: row.get(23)?,
        user_context: row.get(24)?,
        is_short: row.get::<_, i64>(25)? != 0,
        thumbnail_headline: row.get(26)?,
        processing_overrides: row
            .get::<_, Option<String>>(27)?
            .and_then(|s| serde_json::from_str(&s).ok()),
        recorded_at: row.get(28)?,
        completed_at: row.get(29)?,
        created_at: row.get(30)?,
        updated_at: row.get(31)?,
    })
}
