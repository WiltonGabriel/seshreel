use super::SessionCoordinator;
use crate::notifications::notify_event;
use chrono::Utc;
use seshreel_core::{Episode, EpisodeState, ObsController};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::watch;

/// RAII guard that tracks spawned episode processing/upload tasks so auto-exit never interrupts work.
pub(crate) struct InFlightGuard(Arc<AtomicUsize>);

impl InFlightGuard {
    pub(crate) fn acquire(counter: &Arc<AtomicUsize>) -> Self {
        counter.fetch_add(1, Ordering::AcqRel);
        Self(counter.clone())
    }
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Pure decision helper determining whether the app may shut down in on-demand mode.
pub(crate) fn should_auto_exit(
    auto_exit_enabled: bool,
    session_ended: bool,
    recording_active: bool,
    in_flight_tasks: usize,
    queue: &[Episode],
) -> bool {
    if !auto_exit_enabled || !session_ended || recording_active || in_flight_tasks > 0 {
        return false;
    }

    !queue.iter().any(|ep| {
        let is_active_state = matches!(
            ep.state,
            EpisodeState::Recording | EpisodeState::Processing | EpisodeState::Uploading
        );
        let is_paused_quota = ep.substate.as_deref() == Some("paused_quota");
        let is_awaiting_confirm = ep.substate.as_deref() == Some("awaiting_edit_confirm");
        (is_active_state && !is_paused_quota) || is_awaiting_confirm
    })
}

impl SessionCoordinator {
    pub fn subscribe_shutdown(&self) -> watch::Receiver<bool> {
        self.shutdown_tx.subscribe()
    }

    /// Watches for idle post-session state when `ui.auto_exit_after_session` is enabled.
    /// Requires 2 consecutive idle ticks (10s grace period) before requesting graceful shutdown.
    pub fn spawn_auto_exit_loop(self: Arc<Self>) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(5));
            let mut idle_ticks: u8 = 0;

            loop {
                ticker.tick().await;
                let auto_exit = self
                    .db
                    .settings()
                    .load_config()
                    .map(|c| c.ui.auto_exit_after_session)
                    .unwrap_or(false);
                let session_ended = self.session_ended_flag.load(Ordering::Acquire);
                let recording_active = self.active.lock().await.is_some();
                let in_flight = self.in_flight_tasks.load(Ordering::Acquire);
                let queue = self.db.episodes().list_queue().unwrap_or_default();

                if should_auto_exit(auto_exit, session_ended, recording_active, in_flight, &queue) {
                    idle_ticks = idle_ticks.saturating_add(1);
                    if idle_ticks >= 2 {
                        self.obs_process
                            .lock()
                            .await
                            .stop_if_launched_by_us_async()
                            .await;
                        tracing::info!(
                            module = "system",
                            "Sessão e fila concluídas — encerrando SeshReel automaticamente (modo sob demanda)."
                        );
                        let _ = self.shutdown_tx.send(true);
                        break;
                    }
                } else {
                    idle_ticks = 0;
                }
            }
        })
    }
}

/// Pure decision helper determining whether the OBS watchdog should trigger an external stop.
pub(crate) fn should_trigger_external_stop(
    is_splitting: bool,
    secs_since_start: i64,
    secs_since_split: Option<i64>,
    consecutive_inactive: u8,
) -> bool {
    if is_splitting || secs_since_start < 8 {
        return false;
    }
    if secs_since_split.is_some_and(|s| s < 10) {
        return false;
    }
    consecutive_inactive >= 2
}

impl SessionCoordinator {
    /// Watches OBS during active recording sessions so manual stops or unexpected OBS
    /// crashes/closures are handled immediately with partial-video recovery and notification.
    pub fn spawn_obs_watchdog_loop(self: Arc<Self>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(4));
        let mut consecutive_inactive: u8 = 0;
        loop {
            ticker.tick().await;
            if self.is_splitting.load(Ordering::Acquire) {
                consecutive_inactive = 0;
                continue;
            }
            let snapshot = {
                let guard = self.active.lock().await;
                guard.as_ref().map(|a| {
                    (
                        a.session_id.clone(),
                        a.game_id,
                        a.game_name.clone(),
                        a.started_at,
                    )
                })
            };
            let Some((_sid, game_id, game_name, started_at)) = snapshot else {
                consecutive_inactive = 0;
                continue;
            };
            let secs_since_start = (Utc::now() - started_at).num_seconds();
            let secs_since_split = self
                .last_split_finished_at
                .lock()
                .await
                .map(|t| (Utc::now() - t).num_seconds());
            if secs_since_start < 8 || secs_since_split.is_some_and(|s| s < 10) {
                consecutive_inactive = 0;
                continue;
            }

            let check = {
                let guard = self.obs_client.lock().await;
                match guard.as_ref() {
                    Some(client) => client.is_recording().await,
                    None => {
                        consecutive_inactive = 0;
                        continue;
                    }
                }
            };

            // Re-check split state after awaiting OBS to avoid acting on a stale tick.
            let is_splitting_now = self.is_splitting.load(Ordering::Acquire);
            let secs_since_split_now = self
                .last_split_finished_at
                .lock()
                .await
                .map(|t| (Utc::now() - t).num_seconds());
            if is_splitting_now || secs_since_split_now.is_some_and(|s| s < 10) {
                consecutive_inactive = 0;
                continue;
            }

            let cfg = self.db.settings().load_config().unwrap_or_default();
            match check {
                Ok(true) => {
                    consecutive_inactive = 0;
                }
                Ok(false) => {
                    consecutive_inactive = consecutive_inactive.saturating_add(1);
                    if !should_trigger_external_stop(
                        is_splitting_now,
                        secs_since_start,
                        secs_since_split_now,
                        consecutive_inactive,
                    ) {
                        continue;
                    }
                    consecutive_inactive = 0;
                    tracing::warn!(
                        module = "obs",
                        error_code = "obs_stopped_externally",
                        "OBS parou a gravação de '{}' manualmente — finalizando e salvando o vídeo gravado até agora.",
                        game_name
                    );
                    notify_event(
                        &cfg.notifications,
                        self.secrets.as_ref(),
                        "SeshReel — Gravação parada no OBS",
                        &format!(
                            "A gravação de '{game_name}' foi parada manualmente no OBS. Recuperando e salvando o vídeo gravado até agora."
                        ),
                        false,
                    )
                    .await;
                    let _ = self.stop_session_for_game(Some(game_id), None).await;
                }
                Err(e) => {
                    consecutive_inactive = 0;
                    tracing::error!(
                        module = "obs",
                        error_code = "obs_closed_unexpectedly",
                        "OBS foi fechado ou desconectou durante a gravação de '{}' ({}) — tentando recuperar o arquivo gravado.",
                        game_name,
                        e.root_cause
                    );
                    notify_event(
                        &cfg.notifications,
                        self.secrets.as_ref(),
                        "SeshReel — OBS fechado durante gravação",
                        &format!(
                            "O OBS fechou ou desconectou enquanto gravava '{game_name}'. Tentando recuperar o vídeo gravado até o momento."
                        ),
                        true,
                    )
                    .await;
                    let _ = self.stop_session_for_game(Some(game_id), None).await;
                }
            }
        }
    })
}
}

#[cfg(test)]
mod tests {
    use super::*;
    use seshreel_core::DestinationMode;

    fn make_episode(state: EpisodeState, substate: Option<&str>) -> Episode {
        Episode {
            id: "ep-1".into(),
            session_id: "sess-1".into(),
            game_id: 1,
            game_name: Some("Test".into()),
            episode_number: 1,
            state,
            substate: substate.map(ToString::to_string),
            source_file_path: "/tmp/a.mp4".into(),
            final_file_path: None,
            duration_secs: 60,
            file_size_bytes: 0,
            title: None,
            description: None,
            memory_summary: None,
            thumbnail_path: None,
            destination: DestinationMode::Local,
            youtube_video_id: None,
            youtube_bytes_uploaded: 0,
            local_file_deleted: false,
            retry_count: 0,
            error_module: None,
            error_code: None,
            error_message: None,
            error_action: None,
            user_context: None,
            is_short: false,
            thumbnail_headline: None,
            processing_overrides: None,
            recorded_at: String::new(),
            completed_at: None,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn respects_auto_exit_flag_and_session_state() {
        assert!(!should_auto_exit(false, true, false, 0, &[]));
        assert!(!should_auto_exit(true, false, false, 0, &[]));
        assert!(!should_auto_exit(true, true, true, 0, &[]));
        assert!(!should_auto_exit(true, true, false, 1, &[]));
        assert!(should_auto_exit(true, true, false, 0, &[]));
    }

    #[test]
    fn blocks_on_active_or_review_but_allows_paused_quota_and_done() {
        assert!(!should_auto_exit(
            true,
            true,
            false,
            0,
            &[make_episode(EpisodeState::Processing, None)]
        ));
        assert!(!should_auto_exit(
            true,
            true,
            false,
            0,
            &[make_episode(EpisodeState::Uploading, Some("awaiting_review"))]
        ));
        assert!(should_auto_exit(
            true,
            true,
            false,
            0,
            &[make_episode(EpisodeState::Uploading, Some("paused_quota"))]
        ));
        assert!(should_auto_exit(
            true,
            true,
            false,
            0,
            &[
                make_episode(EpisodeState::Done, None),
                make_episode(EpisodeState::Failed, None),
            ]
        ));
    }

    #[test]
    fn watchdog_ignores_splits_and_requires_two_inactive_ticks() {
        assert!(!should_trigger_external_stop(true, 100, Some(20), 3));
        assert!(!should_trigger_external_stop(false, 4, None, 3));
        assert!(!should_trigger_external_stop(false, 100, Some(5), 3));
        assert!(!should_trigger_external_stop(false, 100, Some(12), 1));
        assert!(should_trigger_external_stop(false, 100, Some(12), 2));
        assert!(should_trigger_external_stop(false, 100, None, 2));
    }
}
