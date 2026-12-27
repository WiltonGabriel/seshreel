use super::{ActiveSession, PendingRecording, SessionCoordinator};
use crate::notifications::notify_event;
use crate::segments::snapshot_video_files;
use chrono::Utc;
use seshreel_core::{
    AppError, LiveRecordingStatus, ObsController, StorageLimitAction, TriggerMode,
};
use seshreel_obs::ObsWsClient;
use seshreel_web::SECRET_OBS_PASSWORD;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::sync::oneshot;

const OBS_AUTO_LAUNCH_TIMEOUT_SECS: u64 = 30;
const OBS_AUTO_LAUNCH_POLL_MS: u64 = 500;
const OBS_AUTO_LAUNCH_RETRY_DELAY_SECS: u64 = 5;

impl SessionCoordinator {
    pub(crate) async fn connect_or_auto_launch_obs(
        &self,
        client: &ObsWsClient,
        obs_cfg: &seshreel_core::ObsConfig,
        game_name_for_log: Option<&str>,
        max_launch_attempts: u8,
    ) -> Result<(seshreel_core::ObsConnectionInfo, bool), AppError> {
        match client.connect().await {
            Ok(info) => Ok((info, false)),
            Err(first_err) if obs_cfg.auto_launch => {
                let total_attempts = max_launch_attempts.max(1);
                for attempt in 1..=total_attempts {
                    if let Some(name) = game_name_for_log {
                        tracing::info!(
                            module = "obs",
                            "OBS fechado — abrindo OBS automaticamente para gravar {} (tentativa {attempt}/{total_attempts})...",
                            name
                        );
                    }
                    let mut pm = self.obs_process.lock().await;
                    match pm.launch_if_configured(obs_cfg) {
                        Ok(true) => {
                            drop(pm);
                            let max_polls =
                                (OBS_AUTO_LAUNCH_TIMEOUT_SECS * 1000) / OBS_AUTO_LAUNCH_POLL_MS;
                            let mut connected = None;
                            for _ in 0..max_polls {
                                tokio::time::sleep(Duration::from_millis(OBS_AUTO_LAUNCH_POLL_MS))
                                    .await;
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
                            if let Some(i) = connected {
                                return Ok((i, true));
                            }
                            let _ = client.disconnect().await;
                            self.obs_process
                                .lock()
                                .await
                                .stop_if_launched_by_us_async()
                                .await;

                            if attempt < total_attempts {
                                if self.session_ended_flag.load(Ordering::Acquire) {
                                    break;
                                }
                                tracing::warn!(
                                    module = "obs",
                                    "OBS não respondeu no WebSocket na tentativa {attempt}/{total_attempts} ({OBS_AUTO_LAUNCH_TIMEOUT_SECS}s) — tentando novamente em {OBS_AUTO_LAUNCH_RETRY_DELAY_SECS}s..."
                                );
                                tokio::time::sleep(Duration::from_secs(
                                    OBS_AUTO_LAUNCH_RETRY_DELAY_SECS,
                                ))
                                .await;
                                if self.session_ended_flag.load(Ordering::Acquire) {
                                    break;
                                }
                            }
                        }
                        Ok(false) => {
                            let _ = client.disconnect().await;
                            return Err(first_err);
                        }
                        Err(launch_err) => {
                            let _ = client.disconnect().await;
                            return Err(launch_err);
                        }
                    }
                }
                Err(AppError::obs(
                    "obs_auto_launch_timeout",
                    format!(
                        "OBS foi iniciado, mas não respondeu no WebSocket em {OBS_AUTO_LAUNCH_TIMEOUT_SECS}s ({})",
                        first_err.root_cause
                    ),
                    "Confirme se o servidor WebSocket está ativado no OBS com a porta e senha corretas.",
                ))
            }
            Err(e) => {
                let _ = client.disconnect().await;
                Err(e)
            }
        }
    }

    pub(crate) async fn notify_recording_start_failure(&self, game_name: &str, err: &AppError) {
        if matches!(
            err.code.as_str(),
            "obs_audio_isolation_failed" | "recording_disabled"
        ) {
            return;
        }
        let cfg = self.db.settings().load_config().unwrap_or_default();
        notify_event(
            &cfg.notifications,
            self.secrets.as_ref(),
            "SeshReel - Falha ao iniciar gravação",
            &format!("Não foi possível gravar '{game_name}': {}", err.root_cause),
            true,
        )
        .await;
    }
    pub(crate) async fn build_live_status(&self) -> LiveRecordingStatus {
        let obs_connected = self.obs_client.lock().await.is_some();
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let guard = self.active.lock().await;
        if let Some(a) = guard.as_ref() {
            let elapsed = (Utc::now() - a.started_at).num_seconds().max(0) as u64;
            let split_secs = (cfg.rules.split_interval_mins as u64) * 60;
            let next_split = if split_secs > 0 {
                Some(split_secs - (elapsed % split_secs))
            } else {
                None
            };
            return LiveRecordingStatus {
                active: true,
                recording_enabled: cfg.rules.recording_enabled,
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
                pending_start_in_secs: None,
                pending_game_name: None,
            };
        }
        drop(guard);
        let pending = self.pending_start.lock().await;
        if let Some(p) = pending.as_ref() {
            let remaining = (p.starts_at - Utc::now()).num_seconds().max(0) as u64;
            return LiveRecordingStatus {
                recording_enabled: cfg.rules.recording_enabled,
                obs_connected,
                pending_start_in_secs: Some(remaining),
                pending_game_name: Some(p.game_name.clone()),
                ..LiveRecordingStatus::default()
            };
        }
        LiveRecordingStatus {
            recording_enabled: cfg.rules.recording_enabled,
            obs_connected,
            ..LiveRecordingStatus::default()
        }
    }

    /// Starts immediately when effective delay is 0 (or `TriggerMode::Manual`),
    /// otherwise schedules a cancellable countdown to skip login/loading screens.
    pub(crate) async fn schedule_or_start_session(
        &self,
        game_id: i64,
        game_name: &str,
        trigger_mode: TriggerMode,
    ) -> Result<String, AppError> {
        {
            let active = self.active.lock().await;
            if let Some(curr) = active.as_ref() {
                return Ok(curr.session_id.clone());
            }
        }

        let cfg = self.db.settings().load_config().unwrap_or_default();
        if !cfg.rules.recording_enabled {
            tracing::info!(
                module = "obs",
                "Gravação desligada na aba Fila — ignorando início automático de '{}'.",
                game_name
            );
            return Ok("recording_disabled".to_string());
        }
        let game_override = self
            .db
            .games()
            .get(game_id)
            .ok()
            .flatten()
            .and_then(|g| g.start_delay_secs_override);
        let effective_delay = if trigger_mode == TriggerMode::Manual {
            0
        } else {
            game_override.unwrap_or(cfg.rules.start_delay_secs)
        };

        // Avoid cancelling and resetting an active countdown for the exact same game
        // (e.g. simultaneous `cli_wrapper` + `watcher` start events).
        {
            let pguard = self.pending_start.lock().await;
            if pguard.as_ref().is_some_and(|p| p.game_id == game_id) {
                return Ok("pending_delay".to_string());
            }
        }

        // Cancel any previous pending countdown cleanly.
        if let Some(mut prev) = self.pending_start.lock().await.take()
            && let Some(tx) = prev.cancel_tx.take()
        {
            let _ = tx.send(());
        }

        if effective_delay == 0 {
            return self
                .start_session_internal(game_id, game_name, trigger_mode)
                .await;
        }

        let Some(coord) = self.self_weak.get().and_then(|w| w.upgrade()) else {
            return self
                .start_session_internal(game_id, game_name, trigger_mode)
                .await;
        };

        let (cancel_tx, cancel_rx) = oneshot::channel::<()>();
        let starts_at = Utc::now() + chrono::Duration::seconds(effective_delay as i64);
        self.session_ended_flag.store(false, Ordering::Release);
        *self.pending_start.lock().await = Some(PendingRecording {
            game_id,
            game_name: game_name.to_string(),
            starts_at,
            cancel_tx: Some(cancel_tx),
        });

        tracing::info!(
            module = "obs",
            "Aguardando {effective_delay}s antes de iniciar gravação de '{}' (pular tela de login/carregamento)...",
            game_name
        );

        let gname = game_name.to_string();
        tokio::spawn(async move {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(effective_delay as u64)) => {
                    {
                        let mut guard = coord.pending_start.lock().await;
                        if guard.as_ref().is_some_and(|p| p.game_id == game_id) {
                            guard.take();
                        } else {
                            return;
                        }
                    }
                    if let Err(e) = coord.start_session_internal(game_id, &gname, trigger_mode).await {
                        tracing::error!(
                            module = %e.module,
                            error_code = %e.code,
                            suggested_action = %e.suggested_action,
                            "{}",
                            e.root_cause
                        );
                        coord.notify_recording_start_failure(&gname, &e).await;
                    }
                }
                _ = cancel_rx => {
                    tracing::info!(
                        module = "obs",
                        "Gravação atrasada de '{}' cancelada antes de iniciar.",
                        gname
                    );
                }
            }
        });

        Ok("pending_delay".to_string())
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
        if !cfg.rules.recording_enabled {
            if trigger_mode == TriggerMode::Manual {
                return Err(AppError::obs(
                    "recording_disabled",
                    "A gravação está desligada na aba Fila",
                    "Ligue o interruptor de gravação na aba Fila para gravar.",
                ));
            }
            tracing::info!(
                module = "obs",
                "Gravação desligada na aba Fila — ignorando início de '{}'.",
                game_name
            );
            return Ok("recording_disabled".to_string());
        }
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
        let client = ObsWsClient::new(cfg.obs.clone(), password);

        // Pre-create the isolated sink BEFORE launching OBS so `pulse-input` never binds
        // to a missing `seshreel_game_sink.monitor` during OBS startup.
        if cfg.obs.audio_mode.trim().eq_ignore_ascii_case("game_only") {
            if let Err(e) = client.prepare_audio_isolation().await {
                tracing::warn!(
                    module = "obs",
                    "Pré-ativação do isolamento de áudio falhou: {}",
                    e.root_cause
                );
            }
        }

        let (info, obs_launched_by_us) = self
            .connect_or_auto_launch_obs(&client, &cfg.obs, Some(game_name), 2)
            .await?;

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

        let base_dir = crate::processor::resolve_output_dir(&cfg, &self.data_dir);
        let target_dir = seshreel_destination::resolve_layout_dir(
            &base_dir,
            cfg.destination.folder_layout,
            game_name,
            game_record
                .as_ref()
                .and_then(|g| g.local_folder_name.as_deref()),
        );
        let obs_record_dir = if std::fs::create_dir_all(&target_dir).is_ok() {
            match client
                .set_record_directory(&target_dir.display().to_string())
                .await
            {
                Ok(()) => {
                    tracing::info!(
                        module = "obs",
                        "Pasta de gravação do OBS definida automaticamente: {}",
                        target_dir.display()
                    );
                    Some(target_dir)
                }
                Err(e) => {
                    tracing::warn!(
                        module = "obs",
                        "Não foi possível definir a pasta de gravação no OBS ({}); usando a pasta configurada no OBS.",
                        e.root_cause
                    );
                    client
                        .record_directory()
                        .await
                        .ok()
                        .flatten()
                        .map(PathBuf::from)
                }
            }
        } else {
            client
                .record_directory()
                .await
                .ok()
                .flatten()
                .map(PathBuf::from)
        };
        let pre_existing_files = snapshot_video_files(obs_record_dir.as_deref());

        if let Err(e) = client.start_record_for_game(game_name, &executables).await {
            if e.code == "obs_audio_isolation_failed" {
                notify_event(
                    &cfg.notifications,
                    self.secrets.as_ref(),
                    "SeshReel — Falha no áudio isolado",
                    &e.root_cause,
                    true,
                )
                .await;
            }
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
        self.session_ended_flag.store(false, Ordering::Release);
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

            // Live silent-audio watchdog (Linux game_only): verify OBS is actually reading
            // from `seshreel_game_sink.monitor` 15s into recording, self-heal once, and alert
            // immediately if still unattached so the user never plays 40 min muted.
            if cfg!(target_os = "linux") {
                let active_ref = self.active.clone();
                let obs_ref = self.obs_client.clone();
                let secrets_ref = self.secrets.clone();
                let notif_cfg = cfg.notifications.clone();
                let gname = game_name.to_string();
                let exes = executables.clone();
                let sid = session.id.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(15)).await;
                    let still_active = active_ref
                        .lock()
                        .await
                        .as_ref()
                        .is_some_and(|a| a.session_id == sid);
                    if !still_active {
                        return;
                    }
                    let attached = tokio::task::spawn_blocking(
                        seshreel_obs::is_obs_capturing_seshreel_sink,
                    )
                    .await
                    .unwrap_or(false);

                    if !attached {
                        tracing::warn!(
                            module = "obs",
                            session_id = %sid,
                            "OBS ainda não conectou à fonte 'SeshReel Audio' — tentando auto-reparo..."
                        );
                        {
                            let guard = obs_ref.lock().await;
                            if let Some(c) = guard.as_ref() {
                                let _ = c.repair_isolated_audio_source(&exes).await;
                            }
                        }
                        let g = gname.clone();
                        let e = exes.clone();
                        let _ = tokio::task::spawn_blocking(move || {
                            seshreel_obs::route_game_streams_to_sink(&g, &e)
                        })
                        .await;

                        tokio::time::sleep(Duration::from_secs(5)).await;
                        let still_active_2 = active_ref
                            .lock()
                            .await
                            .as_ref()
                            .is_some_and(|a| a.session_id == sid);
                        if !still_active_2 {
                            return;
                        }
                        let attached_after = tokio::task::spawn_blocking(
                            seshreel_obs::is_obs_capturing_seshreel_sink,
                        )
                        .await
                        .unwrap_or(false);

                        if !attached_after {
                            let msg = format!(
                                "O OBS não conectou ao áudio isolado do jogo ('SeshReel Audio') durante '{gname}'. O vídeo pode ficar sem som."
                            );
                            tracing::error!(
                                module = "obs",
                                session_id = %sid,
                                error_code = "obs_audio_silent_warning",
                                suggested_action = "Pare a gravação e execute 'Testar gravação (5s)' em Ajustes > OBS.",
                                "{}",
                                msg
                            );
                            notify_event(
                                &notif_cfg,
                                secrets_ref.as_ref(),
                                "SeshReel — Aviso: áudio desconectado",
                                &msg,
                                true,
                            )
                            .await;
                        } else {
                            tracing::info!(
                                module = "obs",
                                session_id = %sid,
                                "Auto-reparo da fonte 'SeshReel Audio' concluído com sucesso."
                            );
                        }
                    }

                    tokio::time::sleep(Duration::from_secs(10)).await;
                    let still_active_3 = active_ref
                        .lock()
                        .await
                        .as_ref()
                        .is_some_and(|a| a.session_id == sid);
                    if !still_active_3 {
                        return;
                    }
                    let routed_count = tokio::task::spawn_blocking(
                        seshreel_obs::count_streams_on_seshreel_sink,
                    )
                    .await
                    .unwrap_or(0);
                    if routed_count == 0 {
                        tracing::warn!(
                            module = "obs",
                            session_id = %sid,
                            error_code = "obs_audio_no_game_stream",
                            suggested_action = "Verifique se o jogo está emitindo som ou adicione o executável correto em Apps.",
                            "Nenhum stream de áudio do jogo '{}' foi roteado para seshreel_game_sink após 25s.",
                            gname
                        );
                    }
                });
            }
        }

        if cfg.rules.split_interval_mins > 0 {
            let interval_secs = (cfg.rules.split_interval_mins as u64) * 60;
            self.spawn_split_loop(session.id.clone(), game_name.to_string(), interval_secs);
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
}
