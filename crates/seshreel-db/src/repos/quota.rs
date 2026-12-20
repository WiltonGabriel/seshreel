use crate::Database;
use chrono::Utc;
use seshreel_core::{AppError, DailyQuotaSummary};

#[derive(Clone)]
pub struct QuotaRepo {
    db: Database,
}

impl QuotaRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn record_usage(
        &self,
        quota_date: &str,
        episode_id: Option<&str>,
        operation: &str,
        units: i64,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO youtube_quota_ledger (quota_date, episode_id, operation, units, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![quota_date, episode_id, operation, units, now],
            )?;
            Ok(())
        })
    }

    pub fn daily_summary(&self, quota_date: &str, daily_limit: u32) -> Result<DailyQuotaSummary, AppError> {
        self.db.with_conn(|conn| {
            let (units_used, uploads_today): (i64, i64) = conn.query_row(
                "SELECT COALESCE(SUM(units), 0),
                        COALESCE(SUM(CASE WHEN operation = 'videos.insert' THEN 1 ELSE 0 END), 0)
                 FROM youtube_quota_ledger
                 WHERE quota_date = ?1",
                [quota_date],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            let used = units_used.max(0) as u32;
            Ok(DailyQuotaSummary {
                quota_date: quota_date.to_string(),
                units_used: used,
                daily_limit,
                uploads_today: uploads_today.max(0) as u32,
                remaining_units: daily_limit.saturating_sub(used),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Database;
    use seshreel_core::{DestinationMode, EpisodeState, GameInput, LogEvent, LogFilter, LogLevel, TriggerMode};

    #[test]
    fn db_migrations_and_repositories_work_end_to_end() {
        let db = Database::open_in_memory().expect("open mem db");
        // Idempotent second run
        db.run_migrations().expect("rerun migrations");

        // Games CRUD + ensure_by_name
        let game = db
            .games()
            .create(&GameInput {
                name: "Elden Ring".into(),
                app_kind: seshreel_core::AppKind::Game,
                executables: vec!["eldenring.exe".into()],
                match_cmdline: true,
                enabled: true,
                destination_override: Some(DestinationMode::Youtube),
                auto_playlist: true,
                next_episode_number: 5,
                custom_ai_prompt: Some("Foque em chefes".into()),
                local_folder_name: None,
                editing_preset_override: None,
                thumbnail_style_override: None,
                youtube_privacy_override: None,
                start_delay_secs_override: Some(30),
            })
            .expect("create game");
        assert_eq!(game.slug, "elden-ring");
        assert_eq!(game.next_episode_number, 5);
        assert_eq!(game.start_delay_secs_override, Some(30));

        let same = db.games().ensure_by_name("elden ring", None).expect("ensure existing");
        assert_eq!(same.id, game.id);

        let auto = db.games().ensure_by_name("Hades II", Some("Hades2.exe")).expect("ensure new");
        assert_eq!(auto.slug, "hades-ii");
        assert_eq!(db.games().list().expect("list").len(), 2);

        // Sessions & segments
        let session = db.sessions().create(game.id, TriggerMode::Watcher, false).expect("create session");
        assert_eq!(db.sessions().find_recording_sessions().expect("rec").len(), 1);
        db.sessions().add_segment(&session.id, 0, "/tmp/part0.mp4").expect("seg");
        db.sessions()
            .complete_segment(&session.id, 0, None, 120.5, 1024)
            .expect("complete seg");
        assert_eq!(db.sessions().list_segments(&session.id).expect("segs").len(), 1);

        // Episode & memory
        let ep = db
            .episodes()
            .create(&session.id, game.id, 5, "/tmp/part0.mp4", DestinationMode::Local)
            .expect("create ep");
        db.episodes()
            .update_state(&ep.id, EpisodeState::Done, None)
            .expect("done ep");
        assert_eq!(db.episodes().list_history(10).expect("hist").len(), 1);

        // Logs filtering
        db.logs()
            .insert(&LogEvent {
                id: 0,
                timestamp: "2026-12-20T00:00:00Z".into(),
                level: LogLevel::Error,
                module: "obs".into(),
                message: "WebSocket unreachable".into(),
                error_code: Some("ws_unreachable".into()),
                suggested_action: Some("Enable WebSocket in OBS".into()),
                session_id: Some(session.id.clone()),
                episode_id: None,
                fields_json: None,
            })
            .expect("insert log");

        let filtered = db
            .logs()
            .query(&LogFilter {
                level: Some("error".into()),
                module: Some("obs".into()),
                search: Some("WebSocket".into()),
                limit: Some(10),
            })
            .expect("query logs");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].error_code.as_deref(), Some("ws_unreachable"));

        // Quota
        let quota = db.quota().daily_summary("2026-12-20", 10_000).expect("quota");
        assert_eq!(quota.remaining_units, 10_000);
    }
}
