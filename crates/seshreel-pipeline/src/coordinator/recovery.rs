use super::SessionCoordinator;
use crate::segments::dedupe_remux_pairs;
use chrono::{DateTime, Utc};
use seshreel_core::{AppError, EpisodeState, SessionState};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

pub(crate) const RECOVERABLE_EXTS: &[&str] = &["mp4", "mkv", "mov", "flv"];
const MIN_RECOVERABLE_BYTES: u64 = 102_400; // 100 KiB

/// Parses `FilePath=...` and `RecFilePath=...` values from an OBS `basic.ini` file.
pub(crate) fn parse_obs_record_dirs_from_ini(content: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        let value = trimmed
            .strip_prefix("FilePath=")
            .or_else(|| trimmed.strip_prefix("RecFilePath="));
        if let Some(raw) = value {
            let cleaned = raw.trim().trim_matches('"');
            if !cleaned.is_empty() {
                dirs.push(PathBuf::from(cleaned));
            }
        }
    }
    dirs
}

/// Discovers candidate OBS recording directories across OS profile configs, Videos, and Home.
pub(crate) fn discover_obs_record_dirs() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    let home_dir = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);

    let profiles_root = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("obs-studio/basic/profiles"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home_dir.as_ref().map(|h| h.join(".config")))
            .map(|c| c.join("obs-studio/basic/profiles"))
    };

    if let Some(root) = profiles_root
        && let Ok(entries) = std::fs::read_dir(root)
    {
        for entry in entries.flatten() {
            let ini_path = entry.path().join("basic.ini");
            if let Ok(text) = std::fs::read_to_string(ini_path) {
                candidates.extend(parse_obs_record_dirs_from_ini(&text));
            }
        }
    }

    if let Some(h) = &home_dir {
        candidates.push(h.join("Videos"));
        candidates.push(h.join("Vídeos"));
        candidates.push(h.clone());
    }

    let mut seen = HashSet::new();
    candidates
        .into_iter()
        .filter(|p| p.is_dir())
        .filter(|p| seen.insert(p.clone()))
        .collect()
}

/// Scans candidate directories (non-recursively) for untracked video files modified at or after
/// `started_at - 10s`, deduplicating OBS remux pairs (`.mkv` + `.mp4`).
pub(crate) fn find_recoverable_videos_in_dirs<F>(
    dirs: &[PathBuf],
    started_at: DateTime<Utc>,
    is_tracked: F,
) -> Vec<PathBuf>
where
    F: Fn(&str) -> bool,
{
    let cutoff = SystemTime::from(started_at)
        .checked_sub(Duration::from_secs(10))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut found: Vec<(SystemTime, PathBuf)> = Vec::new();
    let mut seen = HashSet::new();

    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let has_video_ext = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| RECOVERABLE_EXTS.contains(&e.to_ascii_lowercase().as_str()));
            if !has_video_ext {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.len() < MIN_RECOVERABLE_BYTES {
                continue;
            }
            let Ok(mtime) = meta.modified() else {
                continue;
            };
            if mtime < cutoff {
                continue;
            }
            let key = path.display().to_string();
            if is_tracked(&key) || !seen.insert(key) {
                continue;
            }
            found.push((mtime, path));
        }
    }

    found.sort_by_key(|(mtime, _)| *mtime);
    dedupe_remux_pairs(found.into_iter().map(|(_, p)| p).collect(), None)
}

impl SessionCoordinator {
    /// Startup crash recovery: restores/unloads any orphaned `seshreel_game_sink`, recovers
    /// orphaned OBS recordings for interrupted `recording` sessions into the queue, and marks
    /// interrupted `processing`/`uploading` episodes as failed (preserving `awaiting_review`/`paused_quota`).
    pub fn recover_stale_sessions(&self) {
        std::thread::spawn(|| {
            seshreel_obs::cleanup_orphaned_game_sink();
        });

        let mut record_dirs = discover_obs_record_dirs();
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let output_base = crate::processor::resolve_output_dir(&cfg, &self.data_dir);
        if output_base.is_dir() {
            if !record_dirs.contains(&output_base) {
                record_dirs.push(output_base.clone());
            }
            if let Ok(entries) = std::fs::read_dir(&output_base) {
                for entry in entries.flatten() {
                    let sub = entry.path();
                    if sub.is_dir() && !record_dirs.contains(&sub) {
                        record_dirs.push(sub);
                    }
                }
            }
        }

        // Sweep stale in-flight episodes FIRST so newly recovered recordings below
        // are never immediately stamped `recovered_after_crash`.
        if let Ok(queued) = self.db.episodes().list_queue() {
            for ep in queued {
                let is_in_flight =
                    matches!(ep.state, EpisodeState::Processing | EpisodeState::Uploading);
                let is_paused = matches!(
                    ep.substate.as_deref(),
                    Some("awaiting_edit_confirm")
                        | Some("awaiting_review")
                        | Some("paused_quota")
                        | Some("paused_user")
                );
                if is_in_flight && !is_paused {
                    let err = AppError::system(
                        "recovered_after_crash",
                        "Processamento interrompido antes de concluir (reinício ou fechamento do app)",
                        "Clique em Retentar para continuar.",
                    );
                    let _ = self.db.episodes().mark_failed(&ep.id, &err);
                }
            }
        }

        if let Ok(stale) = self.db.sessions().find_recording_sessions() {
            for session in stale {
                let started_dt = DateTime::parse_from_rfc3339(&session.started_at)
                    .map(|dt| dt.with_timezone(&Utc))
                    .ok();

                let recovered = match started_dt {
                    Some(dt) => find_recoverable_videos_in_dirs(&record_dirs, dt, |p| {
                        self.db.episodes().exists_by_source_path(p).unwrap_or(false)
                    }),
                    None => Vec::new(),
                };

                if !recovered.is_empty() {
                    let elapsed = started_dt
                        .and_then(|dt| {
                            let last_mtime = recovered
                                .iter()
                                .filter_map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
                                .max()?;
                            let last_dt: DateTime<Utc> = last_mtime.into();
                            Some((last_dt - dt).num_seconds().max(0))
                        })
                        .unwrap_or(0);

                    let _ = self
                        .db
                        .sessions()
                        .finish(&session.id, SessionState::Processing, elapsed);

                    let dest_override = self
                        .db
                        .games()
                        .get(session.game_id)
                        .ok()
                        .flatten()
                        .and_then(|g| g.destination_override);
                    let effective_dest = dest_override.unwrap_or(cfg.destination.mode);

                    let mut episode_ids = Vec::new();
                    for (idx, path) in recovered.iter().enumerate() {
                        let path_str = path.display().to_string();
                        let _ = self
                            .db
                            .sessions()
                            .add_segment(&session.id, idx as i64, &path_str);
                        let ep_num = self
                            .db
                            .games()
                            .increment_episode_number(session.game_id)
                            .unwrap_or((idx + 1) as i64);
                        if let Ok(ep) = self.db.episodes().create(
                            &session.id,
                            session.game_id,
                            ep_num,
                            &path_str,
                            effective_dest,
                        ) {
                            tracing::info!(
                                module = "system",
                                session_id = %session.id,
                                episode_id = %ep.id,
                                "Gravação anterior recuperada automaticamente após reinício: {}",
                                path.display()
                            );
                            episode_ids.push(ep.id);
                        }
                    }

                    if !episode_ids.is_empty()
                        && tokio::runtime::Handle::try_current().is_ok()
                    {
                        let game_name = self
                            .db
                            .games()
                            .get(session.game_id)
                            .ok()
                            .flatten()
                            .map(|g| g.name)
                            .unwrap_or_else(|| format!("Sessão {}", session.game_id));
                        self.enqueue_recorded_episodes(episode_ids, game_name, &cfg);
                    }
                    continue;
                }

                let game_name = self
                    .db
                    .games()
                    .get(session.game_id)
                    .ok()
                    .flatten()
                    .map(|g| g.name)
                    .unwrap_or_else(|| format!("id={}", session.game_id));
                let err = AppError::system(
                    "recovered_after_crash",
                    format!(
                        "Sessão de '{game_name}' interrompida antes do encerramento normal (nenhum arquivo encontrado em {} pasta(s) verificada(s))",
                        record_dirs.len()
                    ),
                    "Verifique o arquivo bruto na pasta de gravação do OBS ou use 'Procurar vídeos não enviados' na Fila.",
                );
                let _ = self.db.sessions().mark_failed(&session.id, &err);
                tracing::warn!(
                    module = "system",
                    session_id = %session.id,
                    error_code = %err.code,
                    suggested_action = %err.suggested_action,
                    "Sessão anterior de '{}' marcada para recuperação no boot ({} pasta(s) verificada(s), 0 arquivo(s) encontrado(s)).",
                    game_name,
                    record_dirs.len()
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_obs_record_dirs_from_basic_ini() {
        let ini = r#"
[SimpleOutput]
FilePath=/home/user/Videos
[AdvOut]
RecFilePath="/home/user/Recordings"
"#;
        let dirs = parse_obs_record_dirs_from_ini(ini);
        assert_eq!(
            dirs,
            vec![
                PathBuf::from("/home/user/Videos"),
                PathBuf::from("/home/user/Recordings")
            ]
        );
    }

    #[test]
    fn finds_only_untracked_recent_large_videos() {
        let tmp = std::env::temp_dir().join(format!(
            "seshreel_recovery_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let big_mp4 = tmp.join("2026-12-20 20-08-40.mp4");
        let big_mkv = tmp.join("2026-12-20 20-08-40.mkv");
        let tracked = tmp.join("already_tracked.mp4");
        let tiny = tmp.join("tiny.mp4");
        let data = vec![0u8; 120_000];
        std::fs::write(&big_mp4, &data).unwrap();
        std::fs::write(&big_mkv, &data).unwrap();
        std::fs::write(&tracked, &data).unwrap();
        std::fs::write(&tiny, vec![0u8; 1024]).unwrap();

        let started = Utc::now() - chrono::Duration::minutes(5);
        let tracked_str = tracked.display().to_string();
        let found = find_recoverable_videos_in_dirs(
            std::slice::from_ref(&tmp),
            started,
            |p| p == tracked_str,
        );
        assert_eq!(found, vec![big_mp4]);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
