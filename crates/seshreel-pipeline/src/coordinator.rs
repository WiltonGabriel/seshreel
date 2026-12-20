use crate::notifications::notify_event;
use crate::segments::{
    SegmentPlan, discover_session_files, plan_session_segments, snapshot_video_files,
};
use async_trait::async_trait;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use seshreel_core::{
    AppError, AppMode, AppStorageStatus, DestinationMode, DiskStatus, ImportVideoOptions,
    LiveRecordingStatus, ObsController, SecretStore, SessionState, StorageLimitAction, TriggerMode,
    UploadProcessingMode, VideoFormatOverride, YoutubeAuthStatus,
};
use seshreel_db::Database;
use seshreel_destination::{
    SECRET_YT_CLIENT, SECRET_YT_TOKENS, YoutubeClient, YoutubeClientCredentials,
    parse_client_credentials, run_oauth_loopback_flow,
};
use seshreel_media::{concat_segments, detect_is_short, probe_video};
use seshreel_obs::{ObsProcessManager, ObsWsClient};
use seshreel_watcher::{
    WatcherEvent, calculate_app_storage, check_disk_space, check_smart_pause,
};
use seshreel_web::{CoordinatorHandle, SECRET_OBS_PASSWORD};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

struct ActiveSession {
    session_id: String,
    game_id: i64,
    game_name: String,
    episode_number: i64,
    trigger_mode: TriggerMode,
    started_at: DateTime<Utc>,
    split_supported: bool,
    obs_launched_by_us: bool,
    obs_record_dir: Option<PathBuf>,
    pre_existing_files: HashSet<String>,
}

pub struct SessionCoordinator {
    db: Database,
    secrets: Arc<dyn SecretStore>,
    data_dir: PathBuf,
    active: Arc<Mutex<Option<ActiveSession>>>,
    obs_client: Arc<Mutex<Option<ObsWsClient>>>,
    obs_process: Arc<Mutex<ObsProcessManager>>,
}

impl SessionCoordinator {
    pub fn new(db: Database, secrets: Arc<dyn SecretStore>, data_dir: PathBuf) -> Self {
        Self {
            db,
            secrets,
            data_dir,
            active: Arc::new(Mutex::new(None)),
            obs_client: Arc::new(Mutex::new(None)),
            obs_process: Arc::new(Mutex::new(ObsProcessManager::new())),
        }
    }

    /// Startup crash recovery: cleanly closes leftover `recording` sessions from an abrupt reboot.
    pub fn recover_stale_sessions(&self) {
        if let Ok(stale) = self.db.sessions().find_recording_sessions() {
            for session in stale {
                let err = AppError::system(
                    "recovered_after_crash",
                    "Sessão interrompida antes do encerramento normal (possível reinício ou crash)",
                    "Verifique o arquivo bruto na pasta de gravação do OBS.",
                );
                let _ = self.db.sessions().mark_failed(&session.id, &err);
                tracing::warn!(
                    module = "system",
                    session_id = %session.id,
                    error_code = %err.code,
                    suggested_action = %err.suggested_action,
                    "Sessão anterior marcada para recuperação no boot."
                );
            }
        }
    }

    pub async fn handle_watcher_event(&self, event: WatcherEvent) {
        let cfg = self.db.settings().load_config().unwrap_or_default();
        if cfg.mode == AppMode::Creator {
            return;
        }
        match event {
            WatcherEvent::GameStarted { game_id, game_name } => {
                if let Err(e) = self
                    .start_session_internal(game_id, &game_name, TriggerMode::Watcher)
                    .await
                {
                    tracing::error!(
                        module = %e.module,
                        error_code = %e.code,
                        suggested_action = %e.suggested_action,
                        "{}",
                        e.root_cause
                    );
                }
            }
            WatcherEvent::GameStopped { game_name, .. } => {
                if let Err(e) = self.stop_session_for_game(Some(&game_name)).await {
                    tracing::error!(
                        module = %e.module,
                        error_code = %e.code,
                        suggested_action = %e.suggested_action,
                        "{}",
                        e.root_cause
                    );
                }
            }
        }
    }

    /// Periodic disk guard, app storage quota check, and retention cleanup loop.
    pub fn spawn_disk_guard_loop(self: Arc<Self>) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(10));
            let mut storage_ticks: u64 = 0;
            loop {
                ticker.tick().await;
                storage_ticks += 1;

                // Check app storage & retention once every ~5 minutes (30 ticks)
                if storage_ticks % 30 == 1 {
                    let cfg = self.db.settings().load_config().unwrap_or_default();
                    if cfg.rules.retention_days_after_upload > 0 {
                        let cutoff = Utc::now()
                            - ChronoDuration::days(cfg.rules.retention_days_after_upload as i64);
                        if let Ok(items) = self.db.episodes().list_uploaded_with_local_files_oldest_first() {
                            for ep in items {
                                let ts = ep.completed_at.as_deref().unwrap_or(&ep.created_at);
                                if let Ok(dt) = DateTime::parse_from_rfc3339(ts)
                                    && dt.with_timezone(&Utc) < cutoff
                                {
                                    let _ = std::fs::remove_file(&ep.source_file_path);
                                    if let Some(f) = ep.final_file_path.as_deref() {
                                        let _ = std::fs::remove_file(f);
                                    }
                                    let _ = self.db.episodes().mark_local_deleted(&ep.id);
                                }
                            }
                        }
                    }

                    let storage = self.app_storage_status().await;
                    if storage.exceeded && cfg.rules.max_app_storage_action == StorageLimitAction::CleanupUploaded {
                        let _ = self.cleanup_uploaded_files().await;
                    } else if storage.warning && cfg.rules.max_app_storage_gb > 0 {
                        tracing::warn!(
                            module = "storage",
                            "Uso de armazenamento do SeshReel em {:.1} GB / {} GB ({:.0}%).",
                            storage.used_gb,
                            storage.max_gb,
                            storage.usage_pct
                        );
                    }
                }

                let has_active = self.active.lock().await.is_some();
                if !has_active {
                    continue;
                }
                let disk = self.disk_status().await;
                if disk.is_low {
                    tracing::error!(
                        module = "storage",
                        error_code = "disk_guard_triggered",
                        suggested_action = "Libere espaço em disco antes de gravar novas sessões.",
                        "Espaço livre ({:.1} GB) abaixo do limite ({} GB); parando gravação com segurança.",
                        disk.free_gb,
                        disk.min_guard_gb
                    );
                    let cfg = self.db.settings().load_config().unwrap_or_default();
                    notify_event(
                        &cfg.notifications,
                        self.secrets.as_ref(),
                        "SeshReel — Disco quase cheio",
                        &format!(
                            "Espaço livre ({:.1} GB) abaixo do limite ({} GB). Gravação encerrada.",
                            disk.free_gb, disk.min_guard_gb
                        ),
                        true,
                    )
                    .await;
                    let _ = self.stop_session_for_game(None).await;
                }
            }
        })
    }

    async fn start_session_internal(
        &self,
        game_id: i64,
        game_name: &str,
        trigger_mode: TriggerMode,
    ) -> Result<String, AppError> {
        {
            let guard = self.active.lock().await;
            if let Some(curr) = guard.as_ref() {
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
        let disk = self.disk_status().await;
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
        let app_storage = self.app_storage_status().await;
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
                        connected.ok_or(first_err)?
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

        client
            .start_record_for_game(game_name, &executables)
            .await?;

        let session = self
            .db
            .sessions()
            .create(game_id, trigger_mode, obs_launched_by_us)?;

        // Poll briefly to route late-initializing game/Proton audio streams into `seshreel_game_sink`.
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

        // Periodic automatic SplitRecordFile loop when enabled and supported by OBS 30.2+.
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

    async fn stop_session_for_game(&self, expected_game_name: Option<&str>) -> Result<(), AppError> {
        let active = {
            let mut guard = self.active.lock().await;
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
        } else {
            let _ = self
                .db
                .sessions()
                .finish(&active.session_id, SessionState::Processing, elapsed);

            // Probe each recorded segment and merge a short trailing segment losslessly.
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

            let mut episode_ids = Vec::new();
            for (idx, path) in final_paths.iter().enumerate() {
                let path_str = path.display().to_string();
                let _ = self
                    .db
                    .sessions()
                    .add_segment(&active.session_id, idx as i64, &path_str);
                let ep_num = active.episode_number + idx as i64;
                let _ = self.db.games().increment_episode_number(active.game_id);
                if let Ok(ep) = self.db.episodes().create(
                    &active.session_id,
                    active.game_id,
                    ep_num,
                    &path_str,
                    cfg.destination.mode,
                ) {
                    episode_ids.push(ep.id);
                }
            }

            if !episode_ids.is_empty() {
                let db_c = self.db.clone();
                let secrets_c = self.secrets.clone();
                let data_c = self.data_dir.clone();
                tokio::spawn(async move {
                    // Process sequentially so segment N+1 receives segment N's memory.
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

        if active.obs_launched_by_us && cfg.obs.auto_close {
            self.obs_process.lock().await.stop_if_launched_by_us();
        }

        Ok(())
    }
}

#[async_trait]
impl CoordinatorHandle for SessionCoordinator {
    async fn live_status(&self) -> LiveRecordingStatus {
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

    async fn stop_active_recording(&self) -> Result<(), AppError> {
        self.stop_session_for_game(None).await
    }

    async fn start_manual_recording(&self, game_id: i64) -> Result<String, AppError> {
        let game = self.db.games().get(game_id)?.ok_or_else(|| {
            AppError::storage(
                "game_not_found",
                format!("Jogo com id {game_id} não encontrado"),
                "Selecione um jogo válido para gravar.",
            )
        })?;
        self.start_session_internal(game.id, &game.name, TriggerMode::Manual)
            .await
    }

    async fn retry_episode_ai(&self, episode_id: &str) -> Result<(), AppError> {
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let ep_id = episode_id.to_string();
        tokio::spawn(async move {
            let _ = crate::processor::process_episode(db_c, secrets_c, data_c, ep_id, true).await;
        });
        Ok(())
    }

    async fn publish_episode_without_ai(&self, episode_id: &str) -> Result<(), AppError> {
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let ep_id = episode_id.to_string();
        tokio::spawn(async move {
            let _ = crate::processor::process_episode(db_c, secrets_c, data_c, ep_id, false).await;
        });
        Ok(())
    }

    async fn approve_episode(
        &self,
        episode_id: &str,
        title: Option<String>,
        description: Option<String>,
    ) -> Result<(), AppError> {
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let ep_id = episode_id.to_string();
        crate::processor::approve_and_publish_episode(
            db_c,
            secrets_c,
            data_c,
            ep_id,
            title,
            description,
        )
        .await
    }

    async fn smart_pause_status(&self) -> serde_json::Value {
        let recording_active = self.active.lock().await.is_some();
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let games = self.db.games().list().unwrap_or_default();
        let status = tokio::task::spawn_blocking(move || {
            check_smart_pause(&cfg.rules, &games, recording_active)
        })
        .await
        .unwrap_or_default();
        serde_json::to_value(status).unwrap_or_default()
    }

    async fn test_notifications(
        &self,
        config: &seshreel_core::NotificationConfig,
        webhook_url: Option<&str>,
    ) -> Result<String, AppError> {
        let saved = self.secrets.get("webhook_url").ok().flatten();
        let url = webhook_url
            .filter(|s| !s.trim().is_empty())
            .map(ToString::to_string)
            .or(saved);
        crate::notifications::test_notifications(config, url.as_deref()).await
    }

    async fn install_portable_ffmpeg(&self) -> Result<String, AppError> {
        let dir = seshreel_media::install_portable_ffmpeg(&self.data_dir).await?;
        Ok(dir.display().to_string())
    }

    async fn start_cli_session(
        &self,
        game_name: &str,
        executable: Option<&str>,
    ) -> Result<String, AppError> {
        let game = self.db.games().ensure_by_name(game_name, executable)?;
        self.start_session_internal(game.id, &game.name, TriggerMode::CliWrapper)
            .await
    }

    async fn end_cli_session(&self, game_name: &str) -> Result<(), AppError> {
        self.stop_session_for_game(Some(game_name)).await
    }

    async fn disk_status(&self) -> DiskStatus {
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let target = cfg
            .destination
            .local_output_dir
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.data_dir.clone());
        let min_gb = cfg.rules.disk_guard_min_gb;
        tokio::task::spawn_blocking(move || check_disk_space(&target, min_gb))
            .await
            .unwrap_or(DiskStatus {
                path: self.data_dir.display().to_string(),
                free_bytes: 0,
                total_bytes: 0,
                free_gb: 0.0,
                min_guard_gb: min_gb,
                is_low: false,
            })
    }

    async fn app_storage_status(&self) -> AppStorageStatus {
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let max_gb = cfg.rules.max_app_storage_gb;
        let mut paths = vec![self.data_dir.clone()];
        if let Some(out) = cfg
            .destination
            .local_output_dir
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            paths.push(PathBuf::from(out));
        }
        tokio::task::spawn_blocking(move || calculate_app_storage(&paths, max_gb))
            .await
            .unwrap_or_default()
    }

    async fn cleanup_uploaded_files(&self) -> Result<(usize, u64), AppError> {
        let items = self
            .db
            .episodes()
            .list_uploaded_with_local_files_oldest_first()?;
        let mut removed = 0usize;
        let mut freed = 0u64;
        for ep in items {
            let mut deleted_any = false;
            for path_str in [Some(ep.source_file_path.as_str()), ep.final_file_path.as_deref()]
                .into_iter()
                .flatten()
            {
                let p = PathBuf::from(path_str);
                if p.exists() {
                    let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                    if std::fs::remove_file(&p).is_ok() {
                        freed = freed.saturating_add(size);
                        deleted_any = true;
                    }
                }
            }
            let _ = self.db.episodes().mark_local_deleted(&ep.id);
            if deleted_any {
                removed += 1;
            }
        }
        tracing::info!(
            module = "storage",
            "Limpeza manual concluída: {} arquivo(s) removido(s), {:.2} GB liberados.",
            removed,
            freed as f64 / (1024.0 * 1024.0 * 1024.0)
        );
        Ok((removed, freed))
    }

    async fn import_video_path(
        &self,
        file_path: PathBuf,
        options: ImportVideoOptions,
    ) -> Result<String, AppError> {
        if !file_path.exists() {
            return Err(AppError::storage(
                "import_file_missing",
                format!("Arquivo não encontrado: {}", file_path.display()),
                "Selecione um arquivo de vídeo válido.",
            ));
        }

        let cfg = self.db.settings().load_config().unwrap_or_default();
        let game = match options.game_id {
            Some(id) => self.db.games().get(id)?.ok_or_else(|| {
                AppError::storage(
                    "game_not_found",
                    format!("App/projeto {id} não encontrado"),
                    "Selecione um app/projeto válido.",
                )
            })?,
            None => self.db.games().ensure_by_name("Uploads", None)?,
        };

        let target_path = if options.copy_into_imports {
            let imports_dir = self.data_dir.join("imports");
            let _ = std::fs::create_dir_all(&imports_dir);
            let fname = file_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("video.mp4");
            let dest = imports_dir.join(format!("{}_{}", Utc::now().timestamp_millis(), fname));
            std::fs::copy(&file_path, &dest).map_err(|e| {
                AppError::storage(
                    "import_copy_failed",
                    format!("Falha ao copiar vídeo para imports: {e}"),
                    "Verifique o espaço em disco.",
                )
            })?;
            dest
        } else {
            file_path
        };

        let is_short = match options.video_format {
            VideoFormatOverride::Short => true,
            VideoFormatOverride::Long => false,
            VideoFormatOverride::Auto => {
                if cfg.editing.auto_detect_shorts {
                    probe_video(&target_path)
                        .await
                        .map(|p| {
                            detect_is_short(
                                &p,
                                cfg.editing.short_max_duration_secs,
                                cfg.editing.short_require_vertical,
                            )
                        })
                        .unwrap_or(false)
                } else {
                    false
                }
            }
        };

        let session = self.db.sessions().create(game.id, TriggerMode::Manual, false)?;
        let ep_num = self.db.games().increment_episode_number(game.id)?;
        let dest = if options.upload_mode == UploadProcessingMode::EditOnly {
            DestinationMode::Local
        } else {
            game.destination_override.unwrap_or(cfg.destination.mode)
        };
        let overrides = options.to_processing_overrides();
        let ep = self.db.episodes().create_with_overrides(
            &session.id,
            game.id,
            ep_num,
            &target_path.display().to_string(),
            dest,
            options.user_context.as_deref(),
            is_short,
            Some(&overrides),
        )?;
        let _ = self
            .db
            .sessions()
            .finish(&session.id, SessionState::Processing, 0);

        let ep_id = ep.id.clone();
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let use_ai = options.use_ai;
        tokio::spawn(async move {
            let _ = crate::processor::process_episode(db_c, secrets_c, data_c, ep_id, use_ai).await;
        });

        tracing::info!(
            module = "system",
            episode_id = %ep.id,
            "Vídeo importado para a fila ({}): {}",
            if is_short { "Short/TikTok" } else { "Longo" },
            target_path.display()
        );

        Ok(ep.id)
    }

    async fn youtube_status(&self) -> YoutubeAuthStatus {
        let configured = self
            .secrets
            .get(SECRET_YT_CLIENT)
            .ok()
            .flatten()
            .is_some();
        let connected = self
            .secrets
            .get(SECRET_YT_TOKENS)
            .ok()
            .flatten()
            .is_some();
        let meta = self.db.oauth().get("youtube").ok().flatten();
        YoutubeAuthStatus {
            configured,
            connected,
            channel_title: meta.as_ref().and_then(|m| m.channel_title.clone()),
            account_email: meta.as_ref().and_then(|m| m.account_email.clone()),
            redirect_uri: Some("http://127.0.0.1 (porta automática loopback)".to_string()),
        }
    }

    async fn save_youtube_credentials(
        &self,
        client_json: Option<String>,
        client_id: Option<String>,
        client_secret: Option<String>,
    ) -> Result<YoutubeAuthStatus, AppError> {
        let creds = if let Some(raw) = client_json.filter(|s| !s.trim().is_empty()) {
            parse_client_credentials(&raw)?
        } else {
            let cid = client_id.unwrap_or_default().trim().to_string();
            let csec = client_secret.unwrap_or_default().trim().to_string();
            if cid.is_empty() || csec.is_empty() {
                return Err(AppError::new(
                    seshreel_core::ErrorModule::Youtube,
                    "yt_creds_empty",
                    "Informe o client_secret.json ou Client ID + Client Secret",
                    "Baixe o arquivo OAuth do Google Cloud Console e cole aqui.",
                ));
            }
            YoutubeClientCredentials {
                client_id: cid,
                client_secret: csec,
            }
        };

        let serialized = serde_json::to_string(&creds).map_err(|e| {
            AppError::new(seshreel_core::ErrorModule::Youtube, "yt_creds_serialize", e.to_string(), "Tente novamente.")
        })?;
        self.secrets.set(SECRET_YT_CLIENT, &serialized)?;
        tracing::info!(module = "youtube", "Credenciais OAuth do YouTube salvas no cofre.");
        Ok(self.youtube_status().await)
    }

    async fn start_youtube_auth(&self) -> Result<YoutubeAuthStatus, AppError> {
        let raw = self.secrets.get(SECRET_YT_CLIENT)?.ok_or_else(|| {
            AppError::new(
                seshreel_core::ErrorModule::Youtube,
                "yt_not_configured",
                "Salve o client_secret.json antes de conectar a conta Google",
                "Preencha as credenciais OAuth acima e clique em Salvar credenciais.",
            )
        })?;
        let creds: YoutubeClientCredentials = serde_json::from_str(&raw).map_err(|e| {
            AppError::new(seshreel_core::ErrorModule::Youtube, "yt_creds_corrupt", e.to_string(), "Salve novamente.")
        })?;

        let tokens = run_oauth_loopback_flow(&creds).await?;
        let yt = YoutubeClient::new();
        let channel_title = yt
            .fetch_channel_title(&tokens.access_token)
            .await
            .ok()
            .flatten();

        let serialized = serde_json::to_string(&tokens).map_err(|e| {
            AppError::new(seshreel_core::ErrorModule::Youtube, "yt_tokens_serialize", e.to_string(), "Tente novamente.")
        })?;
        self.secrets.set(SECRET_YT_TOKENS, &serialized)?;
        let _ = self.db.oauth().upsert(
            "youtube",
            None,
            channel_title.as_deref(),
            tokens.expires_at.as_deref(),
        );
        tracing::info!(
            module = "youtube",
            "Conta Google conectada: {}",
            channel_title.as_deref().unwrap_or("YouTube")
        );
        Ok(self.youtube_status().await)
    }

    async fn disconnect_youtube(&self) -> Result<(), AppError> {
        let _ = self.secrets.delete(SECRET_YT_TOKENS);
        let _ = self.db.oauth().delete("youtube");
        tracing::info!(module = "youtube", "Conta Google desconectada.");
        Ok(())
    }
}
