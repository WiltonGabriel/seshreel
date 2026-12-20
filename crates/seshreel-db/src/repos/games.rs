use crate::Database;
use chrono::Utc;
use rusqlite::{OptionalExtension, Row};
use seshreel_core::{
    AppError, AppKind, DestinationMode, EditingPreset, Game, GameInput, ThumbnailStyle,
    YoutubePrivacy, slugify,
};

#[derive(Clone)]
pub struct GamesRepo {
    db: Database,
}

const GAME_SELECT_COLS: &str = "\
    id, name, slug, executables_json, match_cmdline, enabled,
    destination_override, youtube_playlist_id, auto_playlist, next_episode_number,
    custom_ai_prompt, local_folder_name, editing_preset_override,
    thumbnail_style_override, youtube_privacy_override, app_kind, start_delay_secs_override, created_at, updated_at";

impl GamesRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn list(&self) -> Result<Vec<Game>, AppError> {
        self.db.with_conn(|conn| {
            let sql = format!("SELECT {GAME_SELECT_COLS} FROM games ORDER BY LOWER(name) ASC");
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map([], map_game_row)?;
            rows.collect()
        })
    }

    pub fn get(&self, id: i64) -> Result<Option<Game>, AppError> {
        self.db.with_conn(|conn| {
            let sql = format!("SELECT {GAME_SELECT_COLS} FROM games WHERE id = ?1");
            conn.query_row(&sql, [id], map_game_row).optional()
        })
    }

    pub fn get_by_name(&self, name: &str) -> Result<Option<Game>, AppError> {
        self.db.with_conn(|conn| {
            let sql = format!("SELECT {GAME_SELECT_COLS} FROM games WHERE LOWER(name) = LOWER(?1)");
            conn.query_row(&sql, [name.trim()], map_game_row).optional()
        })
    }

    pub fn create(&self, input: &GameInput) -> Result<Game, AppError> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(AppError::config(
                "game_name_empty",
                "O nome do app ou projeto não pode ficar vazio",
                "Informe um nome para identificar o app ou projeto.",
            ));
        }

        let slug = slugify(name);
        let executables_json = serde_json::to_string(&normalize_exes(&input.executables))
            .unwrap_or_else(|_| "[]".to_string());
        let dest = input.destination_override.map(dest_to_db);
        let edit_ov = input.editing_preset_override.map(|p| p.as_str());
        let thumb_ov = input.thumbnail_style_override.map(|s| s.as_str());
        let priv_ov = input.youtube_privacy_override.map(|p| p.as_str());
        let now = Utc::now().to_rfc3339();
        let next_ep = input.next_episode_number.max(1);

        let id = self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO games (
                    name, slug, executables_json, match_cmdline, enabled,
                    destination_override, auto_playlist, next_episode_number, custom_ai_prompt,
                    local_folder_name, editing_preset_override, thumbnail_style_override,
                    youtube_privacy_override, app_kind, start_delay_secs_override, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
                rusqlite::params![
                    name,
                    slug,
                    executables_json,
                    input.match_cmdline as i64,
                    input.enabled as i64,
                    dest,
                    input.auto_playlist as i64,
                    next_ep,
                    clean_opt(&input.custom_ai_prompt),
                    clean_opt(&input.local_folder_name),
                    edit_ov,
                    thumb_ov,
                    priv_ov,
                    input.app_kind.as_str(),
                    input.start_delay_secs_override.map(i64::from),
                    now,
                    now
                ],
            )?;
            Ok(conn.last_insert_rowid())
        })?;

        self.get(id)?.ok_or_else(|| {
            AppError::storage(
                "game_missing_after_insert",
                "App/projeto não encontrado após cadastro",
                "Tente atualizar a lista.",
            )
        })
    }

    pub fn update(&self, id: i64, input: &GameInput) -> Result<Game, AppError> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(AppError::config(
                "game_name_empty",
                "O nome do app ou projeto não pode ficar vazio",
                "Informe um nome válido.",
            ));
        }

        let slug = slugify(name);
        let executables_json = serde_json::to_string(&normalize_exes(&input.executables))
            .unwrap_or_else(|_| "[]".to_string());
        let dest = input.destination_override.map(dest_to_db);
        let edit_ov = input.editing_preset_override.map(|p| p.as_str());
        let thumb_ov = input.thumbnail_style_override.map(|s| s.as_str());
        let priv_ov = input.youtube_privacy_override.map(|p| p.as_str());
        let now = Utc::now().to_rfc3339();
        let next_ep = input.next_episode_number.max(1);

        let changed = self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE games SET
                    name = ?1, slug = ?2, executables_json = ?3, match_cmdline = ?4,
                    enabled = ?5, destination_override = ?6, auto_playlist = ?7,
                    next_episode_number = ?8, custom_ai_prompt = ?9,
                    local_folder_name = ?10, editing_preset_override = ?11,
                    thumbnail_style_override = ?12, youtube_privacy_override = ?13,
                    app_kind = ?14, start_delay_secs_override = ?15, updated_at = ?16
                 WHERE id = ?17",
                rusqlite::params![
                    name,
                    slug,
                    executables_json,
                    input.match_cmdline as i64,
                    input.enabled as i64,
                    dest,
                    input.auto_playlist as i64,
                    next_ep,
                    clean_opt(&input.custom_ai_prompt),
                    clean_opt(&input.local_folder_name),
                    edit_ov,
                    thumb_ov,
                    priv_ov,
                    input.app_kind.as_str(),
                    input.start_delay_secs_override.map(i64::from),
                    now,
                    id
                ],
            )
        })?;

        if changed == 0 {
            return Err(AppError::storage(
                "game_not_found",
                format!("App/projeto com id {id} não encontrado"),
                "Recarregue a lista.",
            ));
        }

        self.get(id)?.ok_or_else(|| {
            AppError::storage(
                "game_not_found",
                format!("App/projeto com id {id} não encontrado após atualização"),
                "Recarregue a lista.",
            )
        })
    }

    pub fn set_youtube_playlist_id(&self, id: i64, playlist_id: &str) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            conn.execute(
                "UPDATE games SET youtube_playlist_id = ?1, updated_at = ?2 WHERE id = ?3",
                rusqlite::params![playlist_id, now, id],
            )?;
            Ok(())
        })
    }

    pub fn delete(&self, id: i64) -> Result<(), AppError> {
        self.db.with_conn(|conn| {
            conn.execute("DELETE FROM games WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    /// Used by `seshreel run --game "..."` or direct import to auto-register unknown apps/projects cleanly.
    pub fn ensure_by_name(&self, name: &str, executable: Option<&str>) -> Result<Game, AppError> {
        if let Some(existing) = self.get_by_name(name)? {
            return Ok(existing);
        }
        let exes = executable
            .map(|e| vec![e.to_string()])
            .unwrap_or_default();
        let input = GameInput {
            name: name.to_string(),
            app_kind: AppKind::Game,
            executables: exes,
            match_cmdline: true,
            enabled: true,
            destination_override: None,
            auto_playlist: true,
            next_episode_number: 1,
            custom_ai_prompt: None,
            local_folder_name: None,
            editing_preset_override: None,
            thumbnail_style_override: None,
            youtube_privacy_override: None,
            start_delay_secs_override: None,
        };
        self.create(&input)
    }

    pub fn increment_episode_number(&self, id: i64) -> Result<i64, AppError> {
        let now = Utc::now().to_rfc3339();
        self.db.with_conn(|conn| {
            let current: i64 = conn.query_row(
                "SELECT next_episode_number FROM games WHERE id = ?1",
                [id],
                |row| row.get(0),
            )?;
            conn.execute(
                "UPDATE games SET next_episode_number = ?1, updated_at = ?2 WHERE id = ?3",
                rusqlite::params![current + 1, now, id],
            )?;
            Ok(current)
        })
    }
}

fn map_game_row(row: &Row<'_>) -> Result<Game, rusqlite::Error> {
    let executables_json: String = row.get(3)?;
    let executables: Vec<String> = serde_json::from_str(&executables_json).unwrap_or_default();
    let dest_raw: Option<String> = row.get(6)?;
    let destination_override = dest_raw.as_deref().and_then(dest_from_db);
    let edit_raw: Option<String> = row.get(12)?;
    let thumb_raw: Option<String> = row.get(13)?;
    let priv_raw: Option<String> = row.get(14)?;
    let kind_raw: String = row.get(15)?;
    let start_delay_raw: Option<i64> = row.get(16)?;

    Ok(Game {
        id: row.get(0)?,
        name: row.get(1)?,
        slug: row.get(2)?,
        app_kind: AppKind::from_db(&kind_raw),
        executables,
        match_cmdline: row.get::<_, i64>(4)? != 0,
        enabled: row.get::<_, i64>(5)? != 0,
        destination_override,
        youtube_playlist_id: row.get(7)?,
        auto_playlist: row.get::<_, i64>(8)? != 0,
        next_episode_number: row.get(9)?,
        custom_ai_prompt: row.get(10)?,
        local_folder_name: row.get(11)?,
        editing_preset_override: edit_raw.as_deref().and_then(EditingPreset::from_db),
        thumbnail_style_override: thumb_raw.as_deref().and_then(ThumbnailStyle::from_db),
        youtube_privacy_override: priv_raw.as_deref().and_then(YoutubePrivacy::from_db),
        start_delay_secs_override: start_delay_raw.map(|v| v.max(0) as u32),
        created_at: row.get(17)?,
        updated_at: row.get(18)?,
    })
}

fn normalize_exes(exes: &[String]) -> Vec<String> {
    exes.iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn clean_opt(opt: &Option<String>) -> Option<String> {
    opt.as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn dest_to_db(mode: DestinationMode) -> &'static str {
    match mode {
        DestinationMode::Local => "local",
        DestinationMode::Youtube => "youtube",
    }
}

fn dest_from_db(raw: &str) -> Option<DestinationMode> {
    match raw {
        "local" => Some(DestinationMode::Local),
        "youtube" => Some(DestinationMode::Youtube),
        _ => None,
    }
}
