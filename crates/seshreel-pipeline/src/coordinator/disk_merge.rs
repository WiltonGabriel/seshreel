use super::disk_recordings::{collect_managed_dirs, validate_managed_disk_video};
use super::lifecycle::InFlightGuard;
use super::SessionCoordinator;
use chrono::Utc;
use seshreel_core::{AppError, EpisodeProcessingOverrides, EpisodeState, SessionState, TriggerMode};
use seshreel_media::{
    FfmpegProgressUpdate, FfmpegRunHooks, concat_segments_with_hooks, detect_is_short, probe_video,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn collision_free_merged_path(first: &Path) -> PathBuf {
    let ext = first.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let stem = first
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("merged");
    let candidate = first.with_file_name(format!("{stem}_merged.{ext}"));
    if !candidate.exists() {
        return candidate;
    }
    first.with_file_name(format!("{stem}_merged_{}.{ext}", Utc::now().timestamp()))
}

impl SessionCoordinator {
    pub(crate) async fn handle_merge_recoverable_recordings(
        &self,
        file_paths: Vec<PathBuf>,
        game_id: Option<i64>,
        delete_originals: bool,
    ) -> Result<String, AppError> {
        if file_paths.len() < 2 {
            return Err(AppError::storage(
                "merge_insufficient_files",
                "Selecione pelo menos 2 vídeos para unir",
                "Marque dois ou mais vídeos na lista do disco.",
            ));
        }

        let cfg = self.db.settings().load_config().unwrap_or_default();
        let dirs = collect_managed_dirs(&cfg, &self.data_dir);
        let mut validated_paths = Vec::with_capacity(file_paths.len());
        for p in file_paths {
            validated_paths.push(validate_managed_disk_video(&p, &dirs)?);
        }

        let game = match game_id {
            Some(id) => self.db.games().get(id)?.ok_or_else(|| {
                AppError::storage(
                    "game_not_found",
                    format!("App/projeto {id} não encontrado"),
                    "Selecione um app/projeto válido.",
                )
            })?,
            None => self.db.games().ensure_by_name("Uploads", None)?,
        };

        let merged_path = collision_free_merged_path(&validated_paths[0]);
        let parts_count = validated_paths.len() as u32;

        let mut busy_keys: Vec<String> = validated_paths
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        let merged_key = merged_path.display().to_string();
        busy_keys.push(merged_key.clone());

        self.mark_files_busy(&validated_paths);
        self.mark_files_busy(std::slice::from_ref(&merged_path));

        let session = self.db.sessions().create(game.id, TriggerMode::Manual, false)?;
        let ep_num = self.db.games().increment_episode_number(game.id)?;
        let effective_dest = game.destination_override.unwrap_or(cfg.destination.mode);
        let overrides = EpisodeProcessingOverrides {
            merged_parts_count: Some(parts_count),
            ..EpisodeProcessingOverrides::default()
        };
        let ep = self.db.episodes().create_with_overrides(
            &session.id,
            game.id,
            ep_num,
            &merged_key,
            effective_dest,
            None,
            false,
            Some(&overrides),
        )?;
        let _ = self
            .db
            .episodes()
            .update_state(&ep.id, EpisodeState::Processing, Some("merging"));
        let _ = self
            .db
            .sessions()
            .finish(&session.id, SessionState::Processing, 0);

        let ep_id = ep.id.clone();
        let cancel_rx = self.progress_registry.ensure_job(&ep_id, "merging").await;
        self.progress_registry
            .push_log(
                &ep_id,
                format!("Unindo {parts_count} vídeo(s) sem re-encodar..."),
            )
            .await;

        let coord_weak = self.self_weak.get().cloned();
        let db_c = self.db.clone();
        let registry_c = self.progress_registry.clone();
        let busy_ref = self.busy_file_paths.clone();
        let game_name = game.name.clone();
        let cfg_c = cfg.clone();
        let merged_out = merged_path.clone();
        let ep_id_task = ep_id.clone();
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);

        tokio::spawn(async move {
            let _guard = guard;
            let mut total_dur = 0.0;
            for p in &validated_paths {
                if let Ok(pr) = probe_video(p).await {
                    total_dur += pr.duration_secs;
                }
            }

            let reg_pid = registry_c.clone();
            let ep_pid = ep_id_task.clone();
            let reg_prog = registry_c.clone();
            let ep_prog = ep_id_task.clone();
            let reg_log = registry_c.clone();
            let ep_log = ep_id_task.clone();

            let hooks = FfmpegRunHooks {
                on_pid: Some(Arc::new(move |pid: u32| {
                    let r = reg_pid.clone();
                    let e = ep_pid.clone();
                    if let Ok(h) = tokio::runtime::Handle::try_current() {
                        h.spawn(async move { r.set_pid(&e, pid).await });
                    }
                })),
                on_progress: Some(Arc::new(move |u: FfmpegProgressUpdate| {
                    let r = reg_prog.clone();
                    let e = ep_prog.clone();
                    if let Ok(h) = tokio::runtime::Handle::try_current() {
                        h.spawn(async move {
                            r.update_progress(&e, |p| {
                                p.stage = "merging".to_string();
                                p.percent = u.percent;
                                p.speed = u.speed;
                                p.eta_secs = u.eta_secs;
                                if u.output_size_bytes > 0 {
                                    p.output_size_bytes = u.output_size_bytes;
                                }
                            })
                            .await;
                        });
                    }
                })),
                on_log_line: Some(Arc::new(move |line: String| {
                    let r = reg_log.clone();
                    let e = ep_log.clone();
                    if let Ok(h) = tokio::runtime::Handle::try_current() {
                        h.spawn(async move { r.push_log(&e, line).await });
                    }
                })),
                cancel_rx: Some(cancel_rx),
            };

            let res =
                concat_segments_with_hooks(&validated_paths, &merged_out, total_dur, Some(&hooks))
                    .await;
            registry_c.clear_pid(&ep_id_task).await;

            // Always unmark busy files once concat finishes.
            if let Ok(mut set) = busy_ref.lock() {
                for k in &busy_keys {
                    set.remove(k);
                }
            }

            match res {
                Ok(()) => {
                    if delete_originals {
                        for p in &validated_paths {
                            let _ = std::fs::remove_file(p);
                        }
                    }
                    if let Ok(pr) = probe_video(&merged_out).await {
                        let _ = db_c.episodes().update_media_info(
                            &ep_id_task,
                            pr.duration_secs.round() as i64,
                            pr.size_bytes as i64,
                        );
                        if cfg_c.editing.auto_detect_shorts {
                            let is_short = detect_is_short(
                                &pr,
                                cfg_c.editing.short_max_duration_secs,
                                cfg_c.editing.short_require_vertical,
                            );
                            let _ = db_c.episodes().update_short_flag(&ep_id_task, is_short);
                        }
                    }
                    tracing::info!(
                        module = "ffmpeg",
                        episode_id = %ep_id_task,
                        "União manual concluída ({parts_count} vídeos): {}",
                        merged_out.display()
                    );
                    if let Some(coord) = coord_weak.and_then(|w| w.upgrade()) {
                        coord.invalidate_storage_cache().await;
                        coord.enqueue_recorded_episodes(vec![ep_id_task], game_name, &cfg_c);
                    }
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&merged_out);
                    let discarded = registry_c.is_discarded(&ep_id_task).await;
                    if !discarded {
                        let _ = db_c.episodes().mark_failed(&ep_id_task, &e);
                        tracing::error!(
                            module = "ffmpeg",
                            episode_id = %ep_id_task,
                            error_code = %e.code,
                            "{}",
                            e.root_cause
                        );
                    }
                    registry_c.remove(&ep_id_task).await;
                }
            }
        });

        Ok(ep_id)
    }
}
