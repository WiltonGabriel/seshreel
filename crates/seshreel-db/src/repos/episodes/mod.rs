mod mutations;
mod queries;

use crate::Database;
use chrono::Utc;
use rusqlite::Row;
use seshreel_core::{
    AppError, DestinationMode, Episode, EpisodeProcessingOverrides, EpisodeState,
};
use uuid::Uuid;

pub(super) const EPISODE_SELECT_COLS: &str = "\
    e.id, e.session_id, e.game_id, g.name, e.episode_number, e.state, e.substate,
    e.source_file_path, e.final_file_path, e.duration_secs, e.file_size_bytes,
    e.title, e.description, e.memory_summary, e.thumbnail_path, e.destination,
    e.youtube_video_id, e.youtube_bytes_uploaded, e.local_file_deleted, e.retry_count,
    e.error_module, e.error_code, e.error_message, e.error_action,
    e.user_context, e.is_short, e.thumbnail_headline, e.processing_options_json,
    e.recorded_at, e.completed_at, e.created_at, e.updated_at";

#[derive(Clone)]
pub struct EpisodesRepo {
    pub(super) db: Database,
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
        self.create_with_context(
            session_id,
            game_id,
            episode_number,
            source_file_path,
            destination,
            None,
            false,
        )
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
        let ctx_clean = user_context
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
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

    pub fn delete(&self, id: &str) -> Result<(), AppError> {
        self.db.with_conn(|conn| {
            conn.execute("DELETE FROM episodes WHERE id = ?1", [id])?;
            Ok(())
        })
    }
}

pub(super) fn map_episode_row(row: &Row<'_>) -> Result<Episode, rusqlite::Error> {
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
