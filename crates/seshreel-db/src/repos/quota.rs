use crate::Database;
use chrono::Utc;
use rusqlite::OptionalExtension;
use seshreel_core::{AiProviderUsageBreakdown, AiQuotaSummary, AppError, DailyQuotaSummary};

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
                ai: None,
            })
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_ai_usage(
        &self,
        usage_date: &str,
        provider: &str,
        model: &str,
        operation: &str,
        episode_id: Option<&str>,
        input_tokens: u64,
        output_tokens: u64,
        total_tokens: u64,
        is_estimated: bool,
        status: &str,
        error_code: Option<&str>,
        error_message: Option<&str>,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        let total = if total_tokens > 0 {
            total_tokens
        } else {
            input_tokens.saturating_add(output_tokens)
        };
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO ai_usage_ledger (
                    usage_date, provider, model, operation, episode_id,
                    input_tokens, output_tokens, total_tokens, is_estimated,
                    status, error_code, error_message, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                rusqlite::params![
                    usage_date,
                    provider,
                    model,
                    operation,
                    episode_id,
                    input_tokens as i64,
                    output_tokens as i64,
                    total as i64,
                    is_estimated as i64,
                    status,
                    error_code,
                    error_message,
                    now
                ],
            )?;
            Ok(())
        })
    }

    pub fn ai_daily_summary(
        &self,
        usage_date: &str,
        active_provider: &str,
        active_model: &str,
        daily_token_limit: u64,
        daily_request_limit: u32,
    ) -> Result<AiQuotaSummary, AppError> {
        self.db.with_conn(|conn| {
            let (requests_today, input_today, output_today, total_today, has_est, quota_errors): (
                i64,
                i64,
                i64,
                i64,
                i64,
                i64,
            ) = conn.query_row(
                "SELECT COUNT(*),
                        COALESCE(SUM(input_tokens), 0),
                        COALESCE(SUM(output_tokens), 0),
                        COALESCE(SUM(total_tokens), 0),
                        COALESCE(MAX(is_estimated), 0),
                        COALESCE(SUM(CASE WHEN status = 'quota_exceeded' THEN 1 ELSE 0 END), 0)
                 FROM ai_usage_ledger
                 WHERE usage_date = ?1",
                [usage_date],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )?;

            let total_all_time: i64 = conn.query_row(
                "SELECT COALESCE(SUM(total_tokens), 0) FROM ai_usage_ledger",
                [],
                |row| row.get(0),
            )?;

            let last_quota_err: Option<(Option<String>, String)> = conn
                .query_row(
                    "SELECT error_message, created_at
                     FROM ai_usage_ledger
                     WHERE usage_date = ?1 AND status = 'quota_exceeded'
                     ORDER BY id DESC
                     LIMIT 1",
                    [usage_date],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;

            let mut stmt = conn.prepare(
                "SELECT provider, model, COUNT(*),
                        COALESCE(SUM(input_tokens), 0),
                        COALESCE(SUM(output_tokens), 0),
                        COALESCE(SUM(total_tokens), 0),
                        COALESCE(MAX(is_estimated), 0),
                        COALESCE(SUM(CASE WHEN status = 'quota_exceeded' THEN 1 ELSE 0 END), 0)
                 FROM ai_usage_ledger
                 WHERE usage_date = ?1
                 GROUP BY provider, model
                 ORDER BY SUM(total_tokens) DESC, COUNT(*) DESC",
            )?;
            let by_provider: Vec<AiProviderUsageBreakdown> = stmt
                .query_map([usage_date], |row| {
                    Ok(AiProviderUsageBreakdown {
                        provider: row.get(0)?,
                        model: row.get(1)?,
                        requests_today: row.get::<_, i64>(2)?.max(0) as u32,
                        input_tokens: row.get::<_, i64>(3)?.max(0) as u64,
                        output_tokens: row.get::<_, i64>(4)?.max(0) as u64,
                        total_tokens: row.get::<_, i64>(5)?.max(0) as u64,
                        has_estimated: row.get::<_, i64>(6)? != 0,
                        quota_errors_today: row.get::<_, i64>(7)?.max(0) as u32,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            let req_today_u32 = requests_today.max(0) as u32;
            let total_today_u64 = total_today.max(0) as u64;
            let quota_errors_u32 = quota_errors.max(0) as u32;
            let quota_exhausted = quota_errors_u32 > 0
                || (daily_token_limit > 0 && total_today_u64 >= daily_token_limit)
                || (daily_request_limit > 0 && req_today_u32 >= daily_request_limit);

            Ok(AiQuotaSummary {
                usage_date: usage_date.to_string(),
                active_provider: active_provider.to_string(),
                active_model: active_model.to_string(),
                requests_today: req_today_u32,
                input_tokens_today: input_today.max(0) as u64,
                output_tokens_today: output_today.max(0) as u64,
                total_tokens_today: total_today_u64,
                total_tokens_all_time: total_all_time.max(0) as u64,
                has_estimated_tokens: has_est != 0,
                daily_token_limit,
                daily_request_limit,
                quota_exhausted,
                quota_errors_today: quota_errors_u32,
                last_quota_error: last_quota_err.as_ref().and_then(|(m, _)| m.clone()),
                last_quota_error_at: last_quota_err.map(|(_, ts)| ts),
                by_provider,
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

        // Completed since filter
        let completed = db
            .episodes()
            .list_completed_since("2020-01-01T00:00:00Z", 10)
            .expect("completed since");
        assert_eq!(completed.len(), 1);
        let none_future = db
            .episodes()
            .list_completed_since("2999-01-01T00:00:00Z", 10)
            .expect("none future");
        assert!(none_future.is_empty());

        // AI usage ledger and daily summary
        db.quota()
            .record_ai_usage(
                "2026-12-25",
                "api",
                "gemini-2.5-flash",
                "metadata",
                None,
                1200,
                300,
                1500,
                false,
                "ok",
                None,
                None,
            )
            .expect("record api usage");
        db.quota()
            .record_ai_usage(
                "2026-12-25",
                "cli",
                "agy -p",
                "edit_plan",
                None,
                400,
                100,
                500,
                true,
                "ok",
                None,
                None,
            )
            .expect("record cli usage");
        let ai_summary = db
            .quota()
            .ai_daily_summary("2026-12-25", "api", "gemini-2.5-flash", 2000, 0)
            .expect("ai summary");
        assert_eq!(ai_summary.requests_today, 2);
        assert_eq!(ai_summary.input_tokens_today, 1600);
        assert_eq!(ai_summary.output_tokens_today, 400);
        assert_eq!(ai_summary.total_tokens_today, 2000);
        assert!(ai_summary.has_estimated_tokens);
        assert!(ai_summary.quota_exhausted);
        assert_eq!(ai_summary.by_provider.len(), 2);

        db.quota()
            .record_ai_usage(
                "2026-12-25",
                "api",
                "gemini-2.5-flash",
                "metadata",
                None,
                0,
                0,
                0,
                false,
                "quota_exceeded",
                Some("ai_rate_limited"),
                Some("HTTP 429 quota exceeded"),
            )
            .expect("record quota err");
        let ai_after_err = db
            .quota()
            .ai_daily_summary("2026-12-25", "api", "gemini-2.5-flash", 0, 0)
            .expect("ai summary after err");
        assert!(ai_after_err.quota_exhausted);
        assert_eq!(ai_after_err.quota_errors_today, 1);
        assert_eq!(
            ai_after_err.last_quota_error.as_deref(),
            Some("HTTP 429 quota exceeded")
        );
    }
}
