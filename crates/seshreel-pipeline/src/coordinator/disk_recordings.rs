use super::SessionCoordinator;
use super::recovery::{RECOVERABLE_EXTS, discover_obs_record_dirs};
use crate::segments::dedupe_remux_pairs;
use chrono::{DateTime, Utc};
use seshreel_core::{AppConfig, AppError, RecoverableRecording};
use seshreel_media::probe_video;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MIN_ORPHAN_SCAN_BYTES: u64 = 1_048_576; // 1 MiB
const MAX_ORPHAN_AGE_SECS: u64 = 14 * 24 * 60 * 60; // 14 days
const MERGE_MAX_GAP_SECS: i64 = 20 * 60; // 20 minutes
const MERGE_SEQ_GAP_SECS: i64 = 10 * 60; // 10 minutes

/// Collects all managed directories (OBS recording dirs, SeshReel output dir + subdirs, imports dir).
pub(super) fn collect_managed_dirs(cfg: &AppConfig, data_dir: &Path) -> Vec<PathBuf> {
    let mut dirs = discover_obs_record_dirs();
    let output_base = crate::processor::resolve_output_dir(cfg, data_dir);
    if output_base.is_dir() {
        if !dirs.contains(&output_base) {
            dirs.push(output_base.clone());
        }
        if let Ok(entries) = std::fs::read_dir(&output_base) {
            for entry in entries.flatten() {
                let sub = entry.path();
                if sub.is_dir() && !dirs.contains(&sub) {
                    dirs.push(sub);
                }
            }
        }
    }
    let imports_dir = data_dir.join("imports");
    if imports_dir.is_dir() && !dirs.contains(&imports_dir) {
        dirs.push(imports_dir);
    }
    dirs
}

/// Validates that `path` is an existing video file inside one of the known managed directories.
pub(super) fn validate_managed_disk_video(path: &Path, dirs: &[PathBuf]) -> Result<PathBuf, AppError> {
    if !path.is_file() {
        return Err(AppError::storage(
            "disk_video_missing",
            format!("Arquivo não encontrado: {}", path.display()),
            "Atualize a lista de vídeos no disco.",
        ));
    }
    let has_video_ext = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| RECOVERABLE_EXTS.contains(&e.to_ascii_lowercase().as_str()));
    if !has_video_ext {
        return Err(AppError::storage(
            "disk_video_invalid_ext",
            "Formato de arquivo não suportado para esta ação",
            "Selecione um vídeo (.mp4, .mkv, .mov ou .flv).",
        ));
    }
    let canon_file = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let in_managed_dir = dirs.iter().any(|dir| {
        let canon_dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.clone());
        canon_file.starts_with(&canon_dir)
    });
    if !in_managed_dir {
        return Err(AppError::storage(
            "disk_video_outside_allowed_dirs",
            "O arquivo não está em uma pasta de gravação gerenciada pelo SeshReel",
            "Ação permitida apenas para vídeos nas pastas do OBS ou SeshReel.",
        ));
    }
    Ok(path.to_path_buf())
}

/// Returns true if a filename looks like an already-merged output (e.g. `foo_merged.mp4`
/// or `foo_merged_1798394059.mp4`), so we never suggest double-merging it with its raw parts.
pub(crate) fn is_merged_filename(name: &str) -> bool {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name)
        .to_ascii_lowercase();
    if stem.ends_with("_merged") {
        return true;
    }
    if let Some((_, tail)) = stem.rsplit_once("_merged_") {
        return !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit());
    }
    false
}

/// Groups chronologically adjacent recordings in the same folder/game that are good merge candidates.
pub(crate) fn assign_merge_groups(
    items: &mut [RecoverableRecording],
    short_tail_merge_mins: u32,
) {
    for item in items.iter_mut() {
        item.merge_group_id = None;
        item.merge_reason = None;
    }

    let mut buckets: HashMap<(String, Option<i64>), Vec<usize>> = HashMap::new();
    for (idx, item) in items.iter().enumerate() {
        if is_merged_filename(&item.file_name) {
            continue;
        }
        let parent = Path::new(&item.file_path)
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        buckets
            .entry((parent, item.suggested_game_id))
            .or_default()
            .push(idx);
    }

    let short_threshold_secs = (short_tail_merge_mins.max(15) as f64) * 60.0;
    let mut group_counter: usize = 0;

    let mut bucket_keys: Vec<_> = buckets.keys().cloned().collect();
    bucket_keys.sort();

    for key in bucket_keys {
        let mut idxs = buckets.remove(&key).unwrap_or_default();
        if idxs.len() < 2 {
            continue;
        }
        idxs.sort_by_key(|&i| {
            DateTime::parse_from_rfc3339(&items[i].modified_at)
                .map(|dt| dt.timestamp())
                .unwrap_or(0)
        });

        let mut cur_group: Vec<(usize, &'static str)> = vec![(idxs[0], "")];
        for w in idxs.windows(2) {
            let prev_i = w[0];
            let next_i = w[1];
            let prev_mtime = DateTime::parse_from_rfc3339(&items[prev_i].modified_at)
                .map(|dt| dt.timestamp())
                .unwrap_or(0);
            let next_mtime = DateTime::parse_from_rfc3339(&items[next_i].modified_at)
                .map(|dt| dt.timestamp())
                .unwrap_or(0);
            let next_dur = items[next_i].duration_secs.unwrap_or(0.0);
            let est_start = next_mtime - next_dur.round() as i64;
            let gap_secs = (est_start - prev_mtime).max(0);

            let is_short_tail = next_dur > 0.0 && next_dur < short_threshold_secs;
            let reason = if gap_secs <= MERGE_MAX_GAP_SECS && is_short_tail {
                Some("Final curto após gravação anterior")
            } else if gap_secs <= MERGE_SEQ_GAP_SECS {
                Some("Gravados em sequência")
            } else {
                None
            };

            if let Some(r) = reason {
                cur_group.push((next_i, r));
            } else {
                if cur_group.len() >= 2 {
                    group_counter += 1;
                    let gid = format!("group-{group_counter}");
                    let grp_reason = cur_group
                        .iter()
                        .rev()
                        .map(|(_, r)| *r)
                        .find(|r| !r.is_empty())
                        .unwrap_or("Gravados em sequência")
                        .to_string();
                    for &(i, _) in &cur_group {
                        items[i].merge_group_id = Some(gid.clone());
                        items[i].merge_reason = Some(grp_reason.clone());
                    }
                }
                cur_group = vec![(next_i, "")];
            }
        }

        if cur_group.len() >= 2 {
            group_counter += 1;
            let gid = format!("group-{group_counter}");
            let grp_reason = cur_group
                .iter()
                .rev()
                .map(|(_, r)| *r)
                .find(|r| !r.is_empty())
                .unwrap_or("Gravados em sequência")
                .to_string();
            for &(i, _) in &cur_group {
                items[i].merge_group_id = Some(gid.clone());
                items[i].merge_reason = Some(grp_reason.clone());
            }
        }
    }
}

impl SessionCoordinator {
    /// Scans SeshReel output folders and OBS recording directories (including `$HOME`)
    /// for untracked video files (>= 1 MiB, last 14 days) so the user can queue or merge them.
    pub(crate) async fn scan_recoverable_recordings(
        &self,
    ) -> Result<Vec<RecoverableRecording>, AppError> {
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let games = self.db.games().list().unwrap_or_default();
        let active_dir = self
            .active
            .lock()
            .await
            .as_ref()
            .and_then(|a| a.obs_record_dir.clone());
        let busy_snapshot: HashSet<String> = self
            .busy_file_paths
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();

        let dirs = collect_managed_dirs(&cfg, &self.data_dir);

        let cutoff = SystemTime::now()
            .checked_sub(Duration::from_secs(MAX_ORPHAN_AGE_SECS))
            .unwrap_or(SystemTime::UNIX_EPOCH);

        let mut known_paths = HashSet::new();
        for ep in self
            .db
            .episodes()
            .list_history(500)
            .unwrap_or_default()
            .into_iter()
            .chain(self.db.episodes().list_queue().unwrap_or_default())
        {
            known_paths.insert(ep.source_file_path);
            if let Some(final_path) = ep.final_file_path {
                known_paths.insert(final_path);
            }
        }

        let mut candidates: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        let mut seen = HashSet::new();

        for dir in &dirs {
            if active_dir.as_ref().is_some_and(|ad| ad == dir) {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let path_lower = path.display().to_string().to_ascii_lowercase();
                if path_lower.contains("/tmp/")
                    || path_lower.contains("\\tmp\\")
                    || path_lower.ends_with(".concat.txt")
                {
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
                if meta.len() < MIN_ORPHAN_SCAN_BYTES {
                    continue;
                }
                let Ok(mtime) = meta.modified() else {
                    continue;
                };
                if mtime < cutoff {
                    continue;
                }
                let key = path.display().to_string();
                if busy_snapshot.contains(&key)
                    || known_paths.contains(&key)
                    || self.db.episodes().exists_by_source_path(&key).unwrap_or(false)
                    || !seen.insert(key)
                {
                    continue;
                }
                candidates.push((mtime, meta.len(), path));
            }
        }

        let deduped_paths: HashSet<PathBuf> = dedupe_remux_pairs(
            candidates.iter().map(|(_, _, p)| p.clone()).collect(),
            None,
        )
        .into_iter()
        .collect();

        let mut results: Vec<(SystemTime, RecoverableRecording)> = candidates
            .into_iter()
            .filter(|(_, _, p)| deduped_paths.contains(p))
            .map(|(mtime, size_bytes, path)| {
                let file_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("video.mp4")
                    .to_string();
                let parent_name = path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();

                let suggested_game = games.iter().find(|g| {
                    let gname = g.name.to_ascii_lowercase();
                    let folder = g
                        .local_folder_name
                        .as_deref()
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    !parent_name.is_empty()
                        && (parent_name == gname
                            || (!folder.is_empty() && parent_name == folder)
                            || parent_name == g.slug.to_ascii_lowercase())
                });

                let modified_at = DateTime::<Utc>::from(mtime).to_rfc3339();
                (
                    mtime,
                    RecoverableRecording {
                        file_path: path.display().to_string(),
                        file_name,
                        size_bytes,
                        modified_at,
                        suggested_game_id: suggested_game.map(|g| g.id),
                        suggested_game_name: suggested_game.map(|g| g.name.clone()),
                        duration_secs: None,
                        merge_group_id: None,
                        merge_reason: None,
                    },
                )
            })
            .collect();

        results.sort_by_key(|a| std::cmp::Reverse(a.0));
        results.truncate(20);

        let mut items: Vec<RecoverableRecording> = results.into_iter().map(|(_, r)| r).collect();
        for item in &mut items {
            let p = PathBuf::from(&item.file_path);
            item.duration_secs = probe_video(&p).await.ok().map(|pr| pr.duration_secs);
        }
        assign_merge_groups(&mut items, cfg.rules.short_tail_merge_mins);

        Ok(items)
    }

    pub(crate) async fn handle_open_recoverable_file(
        &self,
        file_path: PathBuf,
    ) -> Result<(), AppError> {
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let dirs = collect_managed_dirs(&cfg, &self.data_dir);
        let validated = validate_managed_disk_video(&file_path, &dirs)?;
        open::that(&validated).map_err(|e| {
            AppError::storage(
                "open_file_failed",
                format!("Falha ao abrir '{}': {e}", validated.display()),
                "Verifique se há um player de vídeo instalado no sistema.",
            )
        })
    }

    pub(crate) async fn handle_delete_recoverable_file(
        &self,
        file_path: PathBuf,
    ) -> Result<(), AppError> {
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let dirs = collect_managed_dirs(&cfg, &self.data_dir);
        let validated = validate_managed_disk_video(&file_path, &dirs)?;
        let key = validated.display().to_string();

        let is_busy = self
            .busy_file_paths
            .lock()
            .map(|s| s.contains(&key))
            .unwrap_or(false);
        if is_busy {
            return Err(AppError::storage(
                "disk_video_busy",
                "Este arquivo está sendo finalizado ou unido agora",
                "Aguarde a conclusão antes de remover.",
            ));
        }
        if self.db.episodes().exists_by_source_path(&key).unwrap_or(false) {
            return Err(AppError::storage(
                "disk_video_tracked",
                "Este vídeo já está registrado na fila ou no histórico",
                "Cancele ou gerencie o episódio pela própria fila.",
            ));
        }

        std::fs::remove_file(&validated).map_err(|e| {
            AppError::storage(
                "disk_video_delete_failed",
                format!("Falha ao remover '{}': {e}", validated.display()),
                "Verifique permissões ou se o arquivo está aberto em outro programa.",
            )
        })?;
        self.invalidate_storage_cache().await;
        tracing::info!(
            module = "storage",
            "Vídeo não enviado removido do disco: {}",
            validated.display()
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_rec(name: &str, mtime_iso: &str, duration_secs: Option<f64>, game_id: Option<i64>) -> RecoverableRecording {
        RecoverableRecording {
            file_path: format!("/videos/Game/{name}"),
            file_name: name.to_string(),
            size_bytes: 50_000_000,
            modified_at: mtime_iso.to_string(),
            suggested_game_id: game_id,
            suggested_game_name: game_id.map(|_| "Game".to_string()),
            duration_secs,
            merge_group_id: None,
            merge_reason: None,
        }
    }

    #[test]
    fn groups_short_tail_and_sequential_recordings_for_merge() {
        let mut items = vec![
            mk_rec("part1.mp4", "2026-12-27T10:00:00Z", Some(3600.0), Some(1)),
            mk_rec("part2_short.mp4", "2026-12-27T10:08:00Z", Some(360.0), Some(1)),
            mk_rec("other_day.mp4", "2026-12-27T14:00:00Z", Some(1800.0), Some(1)),
        ];

        assign_merge_groups(&mut items, 15);
        assert_eq!(items[0].merge_group_id, items[1].merge_group_id);
        assert!(items[0].merge_group_id.is_some());
        assert_eq!(
            items[0].merge_reason.as_deref(),
            Some("Final curto após gravação anterior")
        );
        assert!(items[2].merge_group_id.is_none());
    }

    #[test]
    fn groups_two_normal_recordings_close_in_time() {
        let mut items = vec![
            mk_rec("a.mp4", "2026-12-27T10:00:00Z", Some(1800.0), Some(1)),
            mk_rec("b.mp4", "2026-12-27T10:35:00Z", Some(1800.0), Some(1)),
        ];
        assign_merge_groups(&mut items, 15);
        assert!(items[0].merge_group_id.is_some());
        assert_eq!(items[0].merge_group_id, items[1].merge_group_id);
        assert_eq!(items[0].merge_reason.as_deref(), Some("Gravados em sequência"));
    }

    #[test]
    fn excludes_already_merged_files_from_merge_groups() {
        let mut items = vec![
            mk_rec("2026-12-27 10-25-44.mp4", "2026-12-27T11:25:00Z", Some(3600.0), Some(1)),
            mk_rec("2026-12-27 11-25-45.mp4", "2026-12-27T11:33:00Z", Some(442.0), Some(1)),
            mk_rec("2026-12-27 10-25-44_merged.mp4", "2026-12-27T11:33:30Z", Some(4043.0), Some(1)),
        ];
        assign_merge_groups(&mut items, 15);
        assert!(items[0].merge_group_id.is_some());
        assert_eq!(items[0].merge_group_id, items[1].merge_group_id);
        assert!(items[2].merge_group_id.is_none());
        assert!(is_merged_filename("video_merged.mp4"));
        assert!(is_merged_filename("video_merged_1798394059.mp4"));
        assert!(!is_merged_filename("video.mp4"));
    }
}
