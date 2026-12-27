use super::EpisodesRepo;
use chrono::Utc;
use seshreel_core::{AiGenerateResponse, AppError, EpisodeProcessingOverrides, EpisodeState};

impl EpisodesRepo {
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
}
