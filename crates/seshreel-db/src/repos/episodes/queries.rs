use super::{EPISODE_SELECT_COLS, EpisodesRepo, map_episode_row};
use rusqlite::OptionalExtension;
use seshreel_core::{AppError, Episode, EpisodeMemory};

impl EpisodesRepo {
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
