use super::{ActiveSession, SessionCoordinator};
use crate::notifications::notify_event;
use crate::segments::{
    SegmentPlan, discover_session_files, plan_session_segments, snapshot_video_files,
};
use chrono::Utc;
use seshreel_core::{
    AppError, LiveRecordingStatus, ObsController, SessionState, StorageLimitAction, TriggerMode,
};
use seshreel_media::{concat_segments, probe_video};
use seshreel_obs::ObsWsClient;
use seshreel_web::SECRET_OBS_PASSWORD;
use std::path::PathBuf;
use std::time::Duration;

impl SessionCoordinator {
    pub(crate) async fn build_live_status(&self) -> LiveRecordingStatus {
        let obs_connected = self.obs_client.lock().await.is_some();
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let guard = self.active.lock().await;
        match guard.as_ref() {
            Some(a) => {
                let elapsed = (Utc::now() - a.started_at).num_seconds().max(0) as u64;
                let split_secs = (cfg.rules.split_interval_mins as u64) * 60;
                let next_split = if split_secs > 0 && a.split_supported {
                    Some(split_secs - (elapsed % split_secs))
                } else {
                    None
                };
                LiveRecordingStatus {
                    active: true,
                    session_id: Some(a.session_id.clone()),
                    game_id: Some(a.game_id),
                    game_name: Some(a.game_name.clone()),
                    episode_number: Some(a.episode_number),
                    trigger_mode: Some(a.trigger_mode),
                    started_at: Some(a.started_at.to_rfc3339()),
                    elapsed_secs: elapsed,
                    next_split_in_secs: next_split,
                    current_file: None,
                    split_supported: a.split_supported,
                    obs_connected,
                }
            }
            None => LiveRecordingStatus {
                obs_connected,
                ..LiveRecordingStatus::default()
            },
        }
    }

    pub(crate) async fn start_session_internal(
        &self,
        game_id: i64,
        game_name: &str,
        trigger_mode: TriggerMode,
    ) -> Result<String, AppError> {
        let _guard = self.transition_lock.lock().await;

        {
            let active = self.active.lock().await;
            if let Some(curr) = active.as_ref() {
                if curr.game_id == game_id {
                    return Ok(curr.session_id.clone());
                }
                tracing::info!(
                    module = "obs",
                    "Já existe uma gravação ativa ({}); ignorando início paralelo de {}.",
                    curr.game_name,
                    game_name
                );
                return Ok(curr.session_id.clone());
            }
        }

        let cfg = self.db.settings().load_config().unwrap_or_default();
        let disk = self.compute_disk_status().await;
        if disk.is_low {
            return Err(AppError::storage(
                "disk_space_low",
                format!(
                    "Espaço em disco insuficiente ({:.1} GB livres; mínimo {} GB)",
                    disk.free_gb, disk.min_guard_gb
                ),
                "Libere espaço em disco ou ajuste o limite em Ajustes > Gravação.",
            ));
        }
        let app_storage = self.compute_app_storage_status().await;
        if app_storage.exceeded && cfg.rules.max_app_storage_action == StorageLimitAction::Pause {
            return Err(AppError::storage(
                "app_storage_exceeded",
                format!(
                    "Limite de armazenamento do app atingido ({:.1} GB / {} GB)",
                    app_storage.used_gb, app_storage.max_gb
                ),
                "Limpe arquivos já enviados na aba Cota ou aumente o limite em Ajustes > Gravação.",
            ));
        }

        let password = self.secrets.get(SECRET_OBS_PASSWORD).ok().flatten();
        let mut obs_launched_by_us = false;
        let client = ObsWsClient::new(cfg.obs.clone(), password);

        let info = match client.connect().await {
            Ok(info) => info,
            Err(first_err) if cfg.obs.auto_launch => {
                tracing::info!(
                    module = "obs",
                    "OBS fechado — abrindo OBS automaticamente para gravar {}...",
                    game_name
                );
                let mut pm = self.obs_process.lock().await;
                match pm.launch_if_configured(&cfg.obs) {
                    Ok(true) => {
                        obs_launched_by_us = true;
                        drop(pm);
                        let mut connected = None;
                        for _ in 0..24 {
                            tokio::time::sleep(Duration::from_millis(500)).await;
                            if let Ok(i) = client.connect().await {
                                tracing::info!(
                                    module = "obs",
                                    "OBS conectado após inicialização automática."
                                );
                                connected = Some(i);
                                break;
                            }
                            if self.obs_process.lock().await.has_exited() {
                                break;
                            }
                        }
                        match connected {
                            Some(i) => i,
                            None => {
                                self.obs_process
                                    .lock()
                                    .await
                                    .stop_if_launched_by_us_async()
                                    .await;
                                return Err(AppError::obs(
                                    "obs_auto_launch_timeout",
                                    format!(
                                        "OBS foi iniciado, mas não respondeu no WebSocket em 12s ({})",
                                        first_err.root_cause
                                    ),
                                    "Confirme se o servidor WebSocket está ativado no OBS com a porta e senha corretas.",
                                ));
                            }
                        }
                    }
                    Ok(false) => return Err(first_err),
                    Err(launch_err) => return Err(launch_err),
                }
            }
            Err(e) => return Err(e),
        };

        if info.is_recording && cfg.obs.respect_manual_recording {
            let _ = client.disconnect().await;
            tracing::warn!(
                module = "obs",
                "OBS já está gravando manualmente; SeshReel não vai interferir nesta sessão."
            );
            return Err(AppError::obs(
                "obs_manual_recording_active",
                "O OBS já está gravando manualmente",
                "Finalize a gravação manual caso deseje que o SeshReel controle a sessão.",
            ));
        }

        let game_record = self.db.games().get(game_id)?;
        let executables = game_record
            .as_ref()
            .map(|g| g.executables.clone())
            .unwrap_or_default();
        let ep_number = game_record
            .as_ref()
            .map(|g| g.next_episode_number)
            .unwrap_or(1);

        let obs_record_dir = client
            .record_directory()
            .await
            .ok()
            .flatten()
            .map(PathBuf::from);
        let pre_existing_files = snapshot_video_files(obs_record_dir.as_deref());

        if let Err(e) = client.start_record_for_game(game_name, &executables).await {
            let _ = client.disconnect().await;
            if obs_launched_by_us && cfg.obs.auto_close {
                self.obs_process
                    .lock()
                    .await
                    .stop_if_launched_by_us_async()
                    .await;
            }
            return Err(e);
        }

        let session = self
            .db
            .sessions()
            .create(game_id, trigger_mode, obs_launched_by_us)?;

        // Commit state BEFORE spawning background routing/split tasks so they immediately see it active.
        *self.obs_client.lock().await = Some(client);
        *self.active.lock().await = Some(ActiveSession {
            session_id: session.id.clone(),
            game_id,
            game_name: game_name.to_string(),
            episode_number: ep_number,
            trigger_mode,
            started_at: Utc::now(),
            split_supported: info.split_supported,
            obs_launched_by_us,
            obs_record_dir,
            pre_existing_files,
        });

        if cfg.obs.audio_mode.trim().eq_ignore_ascii_case("game_only") {
            let active_ref = self.active.clone();
            let gname = game_name.to_string();
            let exes = executables.clone();
            let sid = session.id.clone();
            tokio::spawn(async move {
                for _ in 0..15 {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    let still_active = active_ref
                        .lock()
                        .await
                        .as_ref()
                        .is_some_and(|a| a.session_id == sid);
                    if !still_active {
                        break;
                    }
                    let g = gname.clone();
                    let e = exes.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        seshreel_obs::route_game_streams_to_sink(&g, &e)
                    })
                    .await;
                }
            });
        }

        if cfg.rules.split_interval_mins > 0 && info.split_supported {
            let interval_secs = (cfg.rules.split_interval_mins as u64) * 60;
            let active_ref = self.active.clone();
            let obs_ref = self.obs_client.clone();
            let sid = session.id.clone();
            let gname = game_name.to_string();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(interval_secs)).await;
                    let still_active = active_ref
                        .lock()
                        .await
                        .as_ref()
                        .is_some_and(|a| a.session_id == sid);
                    if !still_active {
                        break;
                    }
                    let res = {
                        let guard = obs_ref.lock().await;
                        if let Some(c) = guard.as_ref() {
                            c.split_record_file().await
                        } else {
                            break;
                        }
                    };
                    match res {
                        Ok(()) => tracing::info!(
                            module = "obs",
                            session_id = %sid,
                            "Corte automático executado (SplitRecordFile): {}",
                            gname
                        ),
                        Err(e) => tracing::warn!(
                            module = "obs",
                            session_id = %sid,
                            "Corte automático falhou: {}",
                            e.root_cause
                        ),
                    }
                }
            });
        }

        tracing::info!(
            module = "obs",
            session_id = %session.id,
            "Gravação iniciada: {} (#{:02})",
            game_name,
            ep_number
        );

        notify_event(
            &cfg.notifications,
            self.secrets.as_ref(),
            "SeshReel — Gravando",
            &format!("{game_name} #{ep_number:02}"),
            false,
        )
        .await;

        Ok(session.id)
    }

    pub(crate) async fn stop_session_for_game(
        &self,
        expected_game_id: Option<i64>,
        expected_game_name: Option<&str>,
    ) -> Result<(), AppError> {
        let _guard = self.transition_lock.lock().await;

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

        let client = self.obs_client.lock().await.take();
        let output_path = if let Some(c) = client {
            let res = c.stop_record().await.unwrap_or(None);
            let _ = c.disconnect().await;
            res
        } else {
            None
        };

        // Brief wait so OBS flushes remuxed/finalized files before snapshot diff.
        tokio::time::sleep(Duration::from_millis(500)).await;

        let elapsed = (Utc::now() - active.started_at).num_seconds().max(0);
        let cfg = self.db.settings().load_config().unwrap_or_default();

        let session_files = discover_session_files(
            active.obs_record_dir.as_deref(),
            &active.pre_existing_files,
            output_path.as_deref(),
        );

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

            let mut probed: Vec<(PathBuf, f64)> = Vec::new();
            for path in session_files {
                let dur = probe_video(&path)
                    .await
                    .map(|p| p.duration_secs)
                    .unwrap_or(0.0);
                probed.push((path, dur));
            }

            let plans = plan_session_segments(&probed, cfg.rules.short_tail_merge_mins);
            let mut final_paths: Vec<PathBuf> = Vec::new();
            for plan in plans {
                match plan {
                    SegmentPlan::Single(p) => final_paths.push(p),
                    SegmentPlan::MergePair { first, second } => {
                        let ext = first
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("mp4");
                        let stem = first
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("merged");
                        let merged = first.with_file_name(format!("{stem}_merged.{ext}"));
                        match concat_segments(&[first.clone(), second.clone()], &merged).await {
                            Ok(()) => {
                                tracing::info!(
                                    module = "ffmpeg",
                                    session_id = %active.session_id,
                                    "Final curto unido sem re-encodar: {}",
                                    merged.display()
                                );
                                let _ = std::fs::remove_file(&first);
                                let _ = std::fs::remove_file(&second);
                                final_paths.push(merged);
                            }
                            Err(e) => {
                                tracing::warn!(
                                    module = "ffmpeg",
                                    session_id = %active.session_id,
                                    "Junção de final curto falhou ({}); mantendo segmentos separados.",
                                    e.root_cause
                                );
                                final_paths.push(first);
                                final_paths.push(second);
                            }
                        }
                    }
                }
            }

            let dest_override = self
                .db
                .games()
                .get(active.game_id)
                .ok()
                .flatten()
                .and_then(|g| g.destination_override);
            let effective_dest = dest_override.unwrap_or(cfg.destination.mode);

            let mut episode_ids = Vec::new();
            for (idx, path) in final_paths.iter().enumerate() {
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
                if let Ok(ep) = self.db.episodes().create(
                    &active.session_id,
                    active.game_id,
                    ep_num,
                    &path_str,
                    effective_dest,
                ) {
                    episode_ids.push(ep.id);
                }
            }

            if !episode_ids.is_empty() {
                let db_c = self.db.clone();
                let secrets_c = self.secrets.clone();
                let data_c = self.data_dir.clone();
                tokio::spawn(async move {
                    for ep_id in episode_ids {
                        let _ = crate::processor::process_episode(
                            db_c.clone(),
                            secrets_c.clone(),
                            data_c.clone(),
                            ep_id,
                            true,
                        )
                        .await;
                    }
                });
            }

            tracing::info!(
                module = "obs",
                session_id = %active.session_id,
                "Gravação finalizada: {} ({elapsed}s, {} episódio(s))",
                active.game_name,
                final_paths.len()
            );
        }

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
}
