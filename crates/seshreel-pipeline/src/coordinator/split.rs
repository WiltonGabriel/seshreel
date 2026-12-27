use super::SessionCoordinator;
use chrono::Utc;
use seshreel_core::ObsController;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// RAII guard that marks a planned split rotation in progress so the OBS watchdog
/// never treats a Stop + Restart rotation as a manual/external stop.
pub(crate) struct SplittingGuard(Arc<AtomicBool>);

impl SplittingGuard {
    fn acquire(flag: &Arc<AtomicBool>) -> Self {
        flag.store(true, Ordering::Release);
        Self(flag.clone())
    }
}

impl Drop for SplittingGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl SessionCoordinator {
    /// Spawns a background loop that rotates the active OBS recording every `interval_secs`.
    /// Acquires `transition_lock` so splits never race with session stop or cancel.
    pub(crate) fn spawn_split_loop(
        &self,
        session_id: String,
        game_name: String,
        interval_secs: u64,
    ) {
        let active_ref = self.active.clone();
        let obs_ref = self.obs_client.clone();
        let transition_ref = self.transition_lock.clone();
        let splitting_flag = self.is_splitting.clone();
        let last_split_ref = self.last_split_finished_at.clone();

        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(interval_secs)).await;

                let _transition = transition_ref.lock().await;
                let still_active = active_ref
                    .lock()
                    .await
                    .as_ref()
                    .is_some_and(|a| a.session_id == session_id);
                if !still_active {
                    break;
                }

                let _splitting_guard = SplittingGuard::acquire(&splitting_flag);
                let res = {
                    let guard = obs_ref.lock().await;
                    if let Some(c) = guard.as_ref() {
                        c.split_record_file().await
                    } else {
                        break;
                    }
                };
                *last_split_ref.lock().await = Some(Utc::now());
                match res {
                    Ok(()) => tracing::info!(
                        module = "obs",
                        session_id = %session_id,
                        "Corte automático executado (novo segmento iniciado): {}",
                        game_name
                    ),
                    Err(e) => tracing::warn!(
                        module = "obs",
                        session_id = %session_id,
                        "Corte automático falhou: {}",
                        e.root_cause
                    ),
                }
            }
        });
    }
}
