use super::SessionCoordinator;
use crate::notifications::notify_event;
use chrono::Utc;
use seshreel_core::AfkRecordingAction;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AfkGuardDecision {
    None,
    Notify,
    Stop,
    ResetNotified,
}

/// Returns `Some(new_bucket)` when `elapsed_secs` crosses a new multiple of `threshold_mins`.
pub(crate) fn should_send_long_reminder(
    enabled: bool,
    threshold_mins: u32,
    elapsed_secs: u64,
    last_bucket: u32,
) -> Option<u32> {
    if !enabled || threshold_mins == 0 {
        return None;
    }
    let threshold_secs = (threshold_mins as u64) * 60;
    let bucket = (elapsed_secs / threshold_secs) as u32;
    if bucket >= 1 && bucket > last_bucket {
        Some(bucket)
    } else {
        None
    }
}

/// Evaluates whether the live AFK guard should notify, stop the recording, or reset its notified flag.
pub(crate) fn evaluate_afk_guard(
    enabled: bool,
    threshold_mins: u32,
    action: AfkRecordingAction,
    idle_secs: Option<u64>,
    already_notified: bool,
) -> AfkGuardDecision {
    if !enabled || threshold_mins == 0 {
        return AfkGuardDecision::None;
    }
    let Some(idle) = idle_secs else {
        return AfkGuardDecision::None;
    };
    let threshold_secs = (threshold_mins as u64) * 60;
    if idle < threshold_secs {
        return if already_notified {
            AfkGuardDecision::ResetNotified
        } else {
            AfkGuardDecision::None
        };
    }

    match action {
        AfkRecordingAction::Stop => AfkGuardDecision::Stop,
        AfkRecordingAction::Notify if !already_notified => AfkGuardDecision::Notify,
        AfkRecordingAction::Notify => AfkGuardDecision::None,
    }
}

impl SessionCoordinator {
    /// Periodically checks active recording sessions for prolonged user inactivity (AFK guard)
    /// and long-running recording reminders.
    pub fn spawn_recording_guards_loop(self: Arc<Self>) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(15));
            let mut tracked_session_id: Option<String> = None;
            let mut last_reminder_bucket: u32 = 0;
            let mut afk_notified = false;

            loop {
                ticker.tick().await;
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

                let Some((sid, game_id, game_name, started_at)) = snapshot else {
                    tracked_session_id = None;
                    last_reminder_bucket = 0;
                    afk_notified = false;
                    continue;
                };

                if tracked_session_id.as_deref() != Some(&sid) {
                    tracked_session_id = Some(sid.clone());
                    last_reminder_bucket = 0;
                    afk_notified = false;
                }

                let cfg = self.db.settings().load_config().unwrap_or_default();
                let elapsed_secs = (Utc::now() - started_at).num_seconds().max(0) as u64;

                if let Some(new_bucket) = should_send_long_reminder(
                    cfg.rules.long_recording_reminder_enabled,
                    cfg.rules.long_recording_reminder_mins,
                    elapsed_secs,
                    last_reminder_bucket,
                ) {
                    last_reminder_bucket = new_bucket;
                    let mins = elapsed_secs / 60;
                    let msg = format!(
                        "A gravação de '{game_name}' já está em {mins} min. Confira se ainda deseja continuar gravando."
                    );
                    tracing::info!(module = "obs", session_id = %sid, "{msg}");
                    notify_event(
                        &cfg.notifications,
                        self.secrets.as_ref(),
                        "SeshReel — Gravação longa em andamento",
                        &msg,
                        false,
                    )
                    .await;
                }

                if !cfg.rules.afk_guard_enabled || cfg.rules.afk_guard_mins == 0 {
                    continue;
                }

                let idle_secs = tokio::task::spawn_blocking(seshreel_watcher::system_idle_secs)
                    .await
                    .unwrap_or(None);

                match evaluate_afk_guard(
                    cfg.rules.afk_guard_enabled,
                    cfg.rules.afk_guard_mins,
                    cfg.rules.afk_guard_action,
                    idle_secs,
                    afk_notified,
                ) {
                    AfkGuardDecision::ResetNotified => {
                        afk_notified = false;
                    }
                    AfkGuardDecision::Notify => {
                        afk_notified = true;
                        let idle_mins = idle_secs.unwrap_or(0) / 60;
                        let msg = format!(
                            "Sem atividade no teclado/mouse há {idle_mins} min durante a gravação de '{game_name}'. A gravação continua ativa."
                        );
                        tracing::info!(module = "obs", session_id = %sid, "{msg}");
                        notify_event(
                            &cfg.notifications,
                            self.secrets.as_ref(),
                            "SeshReel — Jogo parado há muito tempo?",
                            &msg,
                            false,
                        )
                        .await;
                    }
                    AfkGuardDecision::Stop => {
                        let idle_mins = idle_secs.unwrap_or(0) / 60;
                        let msg = format!(
                            "Sem atividade há {idle_mins} min durante '{game_name}'. Encerrando e salvando a gravação automaticamente."
                        );
                        tracing::warn!(module = "obs", session_id = %sid, "{msg}");
                        notify_event(
                            &cfg.notifications,
                            self.secrets.as_ref(),
                            "SeshReel — Gravação parada por inatividade",
                            &msg,
                            true,
                        )
                        .await;
                        let _ = self.stop_session_for_game(Some(game_id), None).await;
                    }
                    AfkGuardDecision::None => {}
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_long_recording_reminder_once_per_interval() {
        assert_eq!(should_send_long_reminder(false, 60, 7200, 0), None);
        assert_eq!(should_send_long_reminder(true, 0, 7200, 0), None);
        assert_eq!(should_send_long_reminder(true, 90, 5399, 0), None);
        assert_eq!(should_send_long_reminder(true, 90, 5400, 0), Some(1));
        assert_eq!(should_send_long_reminder(true, 90, 5500, 1), None);
        assert_eq!(should_send_long_reminder(true, 90, 10800, 1), Some(2));
    }

    #[test]
    fn evaluates_afk_guard_notify_stop_and_reset() {
        assert_eq!(
            evaluate_afk_guard(false, 15, AfkRecordingAction::Stop, Some(1200), false),
            AfkGuardDecision::None
        );
        assert_eq!(
            evaluate_afk_guard(true, 15, AfkRecordingAction::Notify, None, false),
            AfkGuardDecision::None
        );
        assert_eq!(
            evaluate_afk_guard(true, 15, AfkRecordingAction::Notify, Some(900), false),
            AfkGuardDecision::Notify
        );
        assert_eq!(
            evaluate_afk_guard(true, 15, AfkRecordingAction::Notify, Some(960), true),
            AfkGuardDecision::None
        );
        assert_eq!(
            evaluate_afk_guard(true, 15, AfkRecordingAction::Notify, Some(10), true),
            AfkGuardDecision::ResetNotified
        );
        assert_eq!(
            evaluate_afk_guard(true, 15, AfkRecordingAction::Stop, Some(900), false),
            AfkGuardDecision::Stop
        );
    }
}
