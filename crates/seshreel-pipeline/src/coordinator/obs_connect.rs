use super::SessionCoordinator;
use crate::notifications::notify_event;
use chrono::Utc;
use seshreel_core::{AppError, LiveRecordingStatus, ObsController};
use seshreel_obs::ObsWsClient;
use std::sync::atomic::Ordering;
use std::time::Duration;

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
                finalizing: None,
            };
        }
        drop(guard);
        let finalizing = self.finalizing.lock().ok().and_then(|g| g.clone());
        let pending = self.pending_start.lock().await;
        if let Some(p) = pending.as_ref() {
            let remaining = (p.starts_at - Utc::now()).num_seconds().max(0) as u64;
            return LiveRecordingStatus {
                recording_enabled: cfg.rules.recording_enabled,
                obs_connected,
                pending_start_in_secs: Some(remaining),
                pending_game_name: Some(p.game_name.clone()),
                finalizing,
                ..LiveRecordingStatus::default()
            };
        }
        LiveRecordingStatus {
            recording_enabled: cfg.rules.recording_enabled,
            obs_connected,
            finalizing,
            ..LiveRecordingStatus::default()
        }
    }
}
