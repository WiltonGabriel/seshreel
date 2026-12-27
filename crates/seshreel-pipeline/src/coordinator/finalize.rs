use super::finalize_guard::{FinalizingCleanupGuard, execute_segment_plans};
use super::SessionCoordinator;
use crate::notifications::notify_event;
use crate::segments::{discover_session_files, is_micro_tail_segment, plan_session_segments};
use chrono::Utc;
use seshreel_core::{
    AppError, EpisodeProcessingOverrides, FinalizingStatus, ObsController, SessionState,
};
use seshreel_media::probe_video_with_retry;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;

impl SessionCoordinator {
    pub(crate) async fn stop_session_for_game(
        &self,
        expected_game_id: Option<i64>,
        expected_game_name: Option<&str>,
    ) -> Result<(), AppError> {
        let _guard = self.transition_lock.lock().await;

        // Cancel a pending start-delay countdown if it matches the requested game/app.
        {
            let mut pguard = self.pending_start.lock().await;
            let matches_pending = pguard.as_ref().is_some_and(|p| {
                let id_ok = expected_game_id.is_none_or(|id| p.game_id == id);
                let name_ok =
                    expected_game_name.is_none_or(|n| p.game_name.eq_ignore_ascii_case(n));
                id_ok && name_ok
            });
            if matches_pending
                && let Some(mut pending) = pguard.take()
                && let Some(tx) = pending.cancel_tx.take()
            {
                let _ = tx.send(());
                self.session_ended_flag.store(true, Ordering::Release);
                return Ok(());
            }
        }

        let active = {
            let mut guard = self.active.lock().await;
            if let Some(target_id) = expected_game_id
                && guard.as_ref().is_some_and(|a| a.game_id != target_id)
            {
                return Ok(());
            }
            if let Some(target) = expected_game_name
                && guard
                    .as_ref()
                    .is_some_and(|a| !a.game_name.eq_ignore_ascii_case(target))
            {
                return Ok(());
            }
            guard.take()
        };

        let Some(active) = active else {
            return Ok(());
        };

        self.session_ended_flag.store(true, Ordering::Release);

        let mut finalizing_guard = FinalizingCleanupGuard::new(
            self.finalizing.clone(),
            self.busy_file_paths.clone(),
            FinalizingStatus {
                session_id: active.session_id.clone(),
                game_id: active.game_id,
                game_name: active.game_name.clone(),
                stage: "flushing_obs".to_string(),
                detail: "Encerrando gravação e salvando arquivo no OBS...".to_string(),
                segment_count: 0,
                percent: None,
                speed: None,
                output_size_bytes: 0,
                total_source_bytes: 0,
                started_at: Utc::now().to_rfc3339(),
            },
        );

        let client = self.obs_client.lock().await.take();
        let output_path = if let Some(c) = client {
            let res = c.stop_record().await.unwrap_or(None);
            let _ = c.disconnect().await;
            res
        } else {
            None
        };

        // Wait so OBS flushes remuxed/finalized files and MP4 headers before snapshot diff + probe.
        tokio::time::sleep(Duration::from_millis(1000)).await;

        let elapsed = (Utc::now() - active.started_at).num_seconds().max(0);
        let cfg = self.db.settings().load_config().unwrap_or_default();

        let session_files = discover_session_files(
            active.obs_record_dir.as_deref(),
            &active.pre_existing_files,
            output_path.as_deref(),
        );
        finalizing_guard.track_busy(&session_files);

        if elapsed < cfg.rules.min_session_discard_secs as i64 {
            for f in &session_files {
                let _ = std::fs::remove_file(f);
            }
            let _ = self
                .db
                .sessions()
                .finish(&active.session_id, SessionState::Discarded, elapsed);
            tracing::info!(
                module = "system",
                session_id = %active.session_id,
                "Sessão curta ({elapsed}s) descartada e {} arquivo(s) removido(s).",
                session_files.len()
            );
        } else if session_files.is_empty() {
            let err = AppError::obs(
                "obs_no_output_file",
                format!(
                    "OBS encerrou a gravação de '{}' ({elapsed}s), mas nenhum arquivo de vídeo foi encontrado",
                    active.game_name
                ),
                "Verifique a pasta de gravação e se há uma fonte de captura ativa no OBS.",
            );
            let _ = self.db.sessions().mark_failed(&active.session_id, &err);
            tracing::error!(
                module = "obs",
                session_id = %active.session_id,
                error_code = %err.code,
                suggested_action = %err.suggested_action,
                "{}",
                err.root_cause
            );
            notify_event(
                &cfg.notifications,
                self.secrets.as_ref(),
                "SeshReel — Nenhum vídeo gravado",
                &err.root_cause,
                true,
            )
            .await;
        } else {
            let _ = self
                .db
                .sessions()
                .finish(&active.session_id, SessionState::Processing, elapsed);

            let seg_count = session_files.len();
            finalizing_guard.set_stage(
                "probing",
                format!("Analisando {seg_count} segmento(s) gravado(s)..."),
                seg_count,
                None,
                0,
            );

            let mut probed: Vec<(PathBuf, f64)> = Vec::new();
            for path in session_files {
                let dur = probe_video_with_retry(&path, 8, 400)
                    .await
                    .map(|p| p.duration_secs)
                    .unwrap_or(0.0);
                probed.push((path, dur));
            }

            // Drop trailing corrupt/empty segments (0s after retries) in multi-segment sessions.
            while probed.len() >= 2 && probed.last().is_some_and(|(_, d)| *d <= 0.0) {
                if let Some((bad_path, _)) = probed.pop() {
                    let _ = std::fs::remove_file(&bad_path);
                    tracing::warn!(
                        module = "obs",
                        session_id = %active.session_id,
                        "Segmento final vazio/ilegível descartado: {}",
                        bad_path.display()
                    );
                }
            }

            let min_tail_keep_secs = (cfg.rules.min_session_discard_secs.min(15)) as f64;
            let plans = plan_session_segments(&probed, cfg.rules.short_tail_merge_mins);
            let mut final_paths = execute_segment_plans(
                &active.session_id,
                plans,
                &probed,
                min_tail_keep_secs,
                &self.finalizing,
                &mut finalizing_guard,
            )
            .await;

            // In multi-segment sessions, never publish a micro/short trailing segment as its own episode.
            if final_paths.len() > 1 {
                let mut kept = Vec::with_capacity(final_paths.len());
                for (idx, (p, merged_count)) in final_paths.iter().enumerate() {
                    let known_dur = probed.iter().find(|(pp, _)| pp == p).map(|(_, d)| *d);
                    let dur = match known_dur {
                        Some(d) => d,
                        None => probe_video_with_retry(p, 3, 250)
                            .await
                            .map(|pr| pr.duration_secs)
                            .unwrap_or(0.0),
                    };
                    if idx + 1 == final_paths.len()
                        && (is_micro_tail_segment(dur) || dur < min_tail_keep_secs)
                    {
                        let _ = std::fs::remove_file(p);
                        tracing::warn!(
                            module = "obs",
                            session_id = %active.session_id,
                            "Clipe final curto ({dur:.1}s) descartado automaticamente para evitar upload vazio."
                        );
                    } else {
                        kept.push((p.clone(), *merged_count));
                    }
                }
                if !kept.is_empty() {
                    final_paths = kept;
                }
            }

            finalizing_guard.set_stage(
                "queueing",
                "Adicionando vídeo(s) à fila...",
                final_paths.len(),
                None,
                0,
            );

            let dest_override = self
                .db
                .games()
                .get(active.game_id)
                .ok()
                .flatten()
                .and_then(|g| g.destination_override);
            let effective_dest = dest_override.unwrap_or(cfg.destination.mode);

            let mut episode_ids = Vec::new();
            for (idx, (path, merged_parts_count)) in final_paths.iter().enumerate() {
                let path_str = path.display().to_string();
                let _ = self
                    .db
                    .sessions()
                    .add_segment(&active.session_id, idx as i64, &path_str);
                let ep_num = self
                    .db
                    .games()
                    .increment_episode_number(active.game_id)
                    .unwrap_or(active.episode_number + idx as i64);
                let overrides = merged_parts_count.map(|count| EpisodeProcessingOverrides {
                    merged_parts_count: Some(count),
                    ..EpisodeProcessingOverrides::default()
                });
                if let Ok(ep) = self.db.episodes().create_with_overrides(
                    &active.session_id,
                    active.game_id,
                    ep_num,
                    &path_str,
                    effective_dest,
                    None,
                    false,
                    overrides.as_ref(),
                ) {
                    let size_bytes = std::fs::metadata(path).map(|m| m.len() as i64).unwrap_or(0);
                    let dur_secs = probe_video_with_retry(path, 3, 250)
                        .await
                        .map(|p| p.duration_secs.round() as i64)
                        .unwrap_or(elapsed);
                    let _ = self
                        .db
                        .episodes()
                        .update_media_info(&ep.id, dur_secs, size_bytes);
                    episode_ids.push(ep.id);
                }
            }

            if !episode_ids.is_empty() {
                self.enqueue_recorded_episodes(episode_ids, active.game_name.clone(), &cfg);
            }

            tracing::info!(
                module = "obs",
                session_id = %active.session_id,
                "Gravação finalizada: {} ({elapsed}s, {} episódio(s))",
                active.game_name,
                final_paths.len()
            );
        }

        // Explicitly drop the finalizing guard after episodes are enqueued in DB/registry.
        drop(finalizing_guard);

        self.invalidate_storage_cache().await;

        if active.obs_launched_by_us && cfg.obs.auto_close {
            self.obs_process
                .lock()
                .await
                .stop_if_launched_by_us_async()
                .await;
        }

        Ok(())
    }

    /// Cancels a pending countdown or active recording session without queueing it,
    /// optionally deleting any recorded video files from disk.
    pub(crate) async fn cancel_recording_session(
        &self,
        delete_file: bool,
    ) -> Result<(), AppError> {
        let _guard = self.transition_lock.lock().await;

        if let Some(mut pending) = self.pending_start.lock().await.take()
            && let Some(tx) = pending.cancel_tx.take()
        {
            let _ = tx.send(());
            self.session_ended_flag.store(true, Ordering::Release);
            tracing::info!(
                module = "obs",
                "Gravação agendada de '{}' cancelada.",
                pending.game_name
            );
            return Ok(());
        }

        let active = self.active.lock().await.take();
        let Some(active) = active else {
            return Ok(());
        };

        self.session_ended_flag.store(true, Ordering::Release);

        let client = self.obs_client.lock().await.take();
        let output_path = if let Some(c) = client {
            let res = c.stop_record().await.unwrap_or(None);
            let _ = c.disconnect().await;
            res
        } else {
            None
        };

        tokio::time::sleep(Duration::from_millis(500)).await;

        let elapsed = (Utc::now() - active.started_at).num_seconds().max(0);
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let session_files = discover_session_files(
            active.obs_record_dir.as_deref(),
            &active.pre_existing_files,
            output_path.as_deref(),
        );

        if delete_file {
            for f in &session_files {
                let _ = std::fs::remove_file(f);
            }
        }

        let _ = self
            .db
            .sessions()
            .finish(&active.session_id, SessionState::Discarded, elapsed);

        self.invalidate_storage_cache().await;

        if active.obs_launched_by_us && cfg.obs.auto_close {
            self.obs_process
                .lock()
                .await
                .stop_if_launched_by_us_async()
                .await;
        }

        tracing::info!(
            module = "obs",
            session_id = %active.session_id,
            "Gravação de '{}' cancelada ({elapsed}s, {} arquivo(s) {}).",
            active.game_name,
            session_files.len(),
            if delete_file { "excluído(s)" } else { "mantido(s)" }
        );

        Ok(())
    }
}
