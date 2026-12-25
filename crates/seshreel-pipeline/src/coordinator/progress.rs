use seshreel_core::{AppError, EditingPreset, EpisodeLiveProgress};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::{Mutex, mpsc, watch};

const MAX_LOG_LINES: usize = 80;

#[derive(Debug, Clone)]
pub enum PreEditCommand {
    StartNow {
        editing_preset: Option<EditingPreset>,
        user_context: Option<String>,
    },
    Snooze(u64),
    Discard {
        delete_file: bool,
    },
}

pub(crate) struct EpisodeJobRuntime {
    pub progress: EpisodeLiveProgress,
    pub active_pid: Option<u32>,
    pub cancel_tx: watch::Sender<bool>,
    pub skip_edit_flag: Arc<AtomicBool>,
    pub discarded_flag: Arc<AtomicBool>,
    pub delete_on_discard_paths: Vec<PathBuf>,
    pub pre_edit_tx: Option<mpsc::UnboundedSender<PreEditCommand>>,
}

#[derive(Clone, Default)]
pub struct ProcessingRegistry {
    inner: Arc<Mutex<HashMap<String, EpisodeJobRuntime>>>,
}

impl ProcessingRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn ensure_job(&self, episode_id: &str, stage: &str) -> watch::Receiver<bool> {
        let mut map = self.inner.lock().await;
        if let Some(existing) = map.get_mut(episode_id) {
            existing.progress.stage = stage.to_string();
            return existing.cancel_tx.subscribe();
        }
        let (cancel_tx, cancel_rx) = watch::channel(false);
        map.insert(
            episode_id.to_string(),
            EpisodeJobRuntime {
                progress: EpisodeLiveProgress {
                    episode_id: episode_id.to_string(),
                    stage: stage.to_string(),
                    ..EpisodeLiveProgress::default()
                },
                active_pid: None,
                cancel_tx,
                skip_edit_flag: Arc::new(AtomicBool::new(false)),
                discarded_flag: Arc::new(AtomicBool::new(false)),
                delete_on_discard_paths: Vec::new(),
                pre_edit_tx: None,
            },
        );
        cancel_rx
    }

    pub async fn register_pre_edit(&self, episode_id: &str) -> mpsc::UnboundedReceiver<PreEditCommand> {
        let (tx, rx) = mpsc::unbounded_channel();
        let mut map = self.inner.lock().await;
        if let Some(existing) = map.get_mut(episode_id) {
            existing.pre_edit_tx = Some(tx);
        } else {
            let (cancel_tx, _) = watch::channel(false);
            map.insert(
                episode_id.to_string(),
                EpisodeJobRuntime {
                    progress: EpisodeLiveProgress {
                        episode_id: episode_id.to_string(),
                        stage: "waiting_edit".to_string(),
                        ..EpisodeLiveProgress::default()
                    },
                    active_pid: None,
                    cancel_tx,
                    skip_edit_flag: Arc::new(AtomicBool::new(false)),
                    discarded_flag: Arc::new(AtomicBool::new(false)),
                    delete_on_discard_paths: Vec::new(),
                    pre_edit_tx: Some(tx),
                },
            );
        }
        rx
    }

    pub async fn clear_pre_edit(&self, episode_id: &str) {
        let mut map = self.inner.lock().await;
        if let Some(job) = map.get_mut(episode_id) {
            job.pre_edit_tx = None;
            job.progress.wait_remaining_secs = None;
            job.progress.awaiting_confirmation = false;
        }
    }

    pub async fn reset_cancel(&self, episode_id: &str) -> watch::Receiver<bool> {
        let mut map = self.inner.lock().await;
        if let Some(job) = map.get_mut(episode_id) {
            if job.discarded_flag.load(Ordering::Acquire) {
                let (_tx, rx) = watch::channel(true);
                return rx;
            }
            let (cancel_tx, cancel_rx) = watch::channel(false);
            job.cancel_tx = cancel_tx;
            job.skip_edit_flag.store(false, Ordering::Release);
            cancel_rx
        } else {
            let (cancel_tx, cancel_rx) = watch::channel(false);
            map.insert(
                episode_id.to_string(),
                EpisodeJobRuntime {
                    progress: EpisodeLiveProgress {
                        episode_id: episode_id.to_string(),
                        stage: "processing".to_string(),
                        ..EpisodeLiveProgress::default()
                    },
                    active_pid: None,
                    cancel_tx,
                    skip_edit_flag: Arc::new(AtomicBool::new(false)),
                    discarded_flag: Arc::new(AtomicBool::new(false)),
                    delete_on_discard_paths: Vec::new(),
                    pre_edit_tx: None,
                },
            );
            cancel_rx
        }
    }

    pub async fn update_progress<F>(&self, episode_id: &str, f: F)
    where
        F: FnOnce(&mut EpisodeLiveProgress),
    {
        let mut map = self.inner.lock().await;
        if let Some(job) = map.get_mut(episode_id) {
            f(&mut job.progress);
        } else {
            let (cancel_tx, _) = watch::channel(false);
            let mut progress = EpisodeLiveProgress {
                episode_id: episode_id.to_string(),
                ..EpisodeLiveProgress::default()
            };
            f(&mut progress);
            map.insert(
                episode_id.to_string(),
                EpisodeJobRuntime {
                    progress,
                    active_pid: None,
                    cancel_tx,
                    skip_edit_flag: Arc::new(AtomicBool::new(false)),
                    discarded_flag: Arc::new(AtomicBool::new(false)),
                    delete_on_discard_paths: Vec::new(),
                    pre_edit_tx: None,
                },
            );
        }
    }

    pub async fn push_log(&self, episode_id: &str, line: String) {
        self.update_progress(episode_id, |p| {
            p.logs.push(line);
            if p.logs.len() > MAX_LOG_LINES {
                let excess = p.logs.len() - MAX_LOG_LINES;
                p.logs.drain(0..excess);
            }
        })
        .await;
    }

    pub async fn set_pid(&self, episode_id: &str, pid: u32) {
        let mut map = self.inner.lock().await;
        if let Some(job) = map.get_mut(episode_id) {
            job.active_pid = Some(pid);
        }
    }

    pub async fn clear_pid(&self, episode_id: &str) {
        let mut map = self.inner.lock().await;
        if let Some(job) = map.get_mut(episode_id) {
            job.active_pid = None;
            job.progress.paused_by_user = false;
            job.progress.paused_by_game = false;
        }
    }

    pub async fn is_skip_edit(&self, episode_id: &str) -> bool {
        let map = self.inner.lock().await;
        map.get(episode_id)
            .is_some_and(|j| j.skip_edit_flag.load(Ordering::Acquire))
    }

    pub async fn is_discarded(&self, episode_id: &str) -> bool {
        let map = self.inner.lock().await;
        map.get(episode_id)
            .is_some_and(|j| j.discarded_flag.load(Ordering::Acquire))
    }

    pub async fn cancel_receiver(&self, episode_id: &str) -> watch::Receiver<bool> {
        let mut map = self.inner.lock().await;
        if let Some(job) = map.get(episode_id) {
            return job.cancel_tx.subscribe();
        }
        let (cancel_tx, cancel_rx) = watch::channel(false);
        map.insert(
            episode_id.to_string(),
            EpisodeJobRuntime {
                progress: EpisodeLiveProgress {
                    episode_id: episode_id.to_string(),
                    stage: "processing".to_string(),
                    ..EpisodeLiveProgress::default()
                },
                active_pid: None,
                cancel_tx,
                skip_edit_flag: Arc::new(AtomicBool::new(false)),
                discarded_flag: Arc::new(AtomicBool::new(false)),
                delete_on_discard_paths: Vec::new(),
                pre_edit_tx: None,
            },
        );
        cancel_rx
    }

    pub async fn mark_discarded(
        &self,
        episode_id: &str,
        delete_file: bool,
        paths_to_delete: Vec<PathBuf>,
    ) -> bool {
        let mut map = self.inner.lock().await;
        let Some(job) = map.get_mut(episode_id) else {
            return false;
        };
        job.discarded_flag.store(true, Ordering::Release);
        if delete_file {
            job.delete_on_discard_paths = paths_to_delete;
        }
        let _ = job.cancel_tx.send(true);
        #[cfg(unix)]
        if let Some(pid) = job.active_pid {
            send_unix_signal(pid, "-CONT");
        }
        if let Some(tx) = &job.pre_edit_tx {
            let _ = tx.send(PreEditCommand::Discard { delete_file });
        }
        true
    }

    pub async fn take_discard_delete_paths(&self, episode_id: &str) -> Vec<PathBuf> {
        let mut map = self.inner.lock().await;
        map.get_mut(episode_id)
            .map(|j| std::mem::take(&mut j.delete_on_discard_paths))
            .unwrap_or_default()
    }

    pub async fn skip_edit(&self, episode_id: &str) -> Result<(), AppError> {
        let map = self.inner.lock().await;
        let Some(job) = map.get(episode_id) else {
            return Err(AppError::storage(
                "episode_not_active",
                "Episódio não está em edição no momento",
                "Atualize a fila e tente novamente.",
            ));
        };
        job.skip_edit_flag.store(true, Ordering::Release);
        let _ = job.cancel_tx.send(true);
        // Ensure a paused process is resumed so kill/wait completes immediately.
        #[cfg(unix)]
        if let Some(pid) = job.active_pid {
            send_unix_signal(pid, "-CONT");
        }
        Ok(())
    }

    pub async fn toggle_pause(&self, episode_id: &str) -> Result<bool, AppError> {
        #[cfg(not(unix))]
        {
            let _ = episode_id;
            return Err(AppError::system(
                "pause_unsupported",
                "Pausar FFmpeg no meio está disponível apenas no Linux/macOS",
                "Use 'Pular edição' se quiser liberar a CPU imediatamente.",
            ));
        }

        #[cfg(unix)]
        {
            let mut map = self.inner.lock().await;
            let Some(job) = map.get_mut(episode_id) else {
                return Err(AppError::storage(
                    "episode_not_active",
                    "Episódio não está em processamento no momento",
                    "Atualize a fila.",
                ));
            };
            let Some(pid) = job.active_pid else {
                return Err(AppError::storage(
                    "episode_no_pid",
                    "Nenhum processo FFmpeg ativo para pausar agora",
                    "Aguarde o início da renderização.",
                ));
            };
            let next_paused = !job.progress.paused_by_user;
            if next_paused {
                send_unix_signal(pid, "-STOP");
            } else if !job.progress.paused_by_game {
                send_unix_signal(pid, "-CONT");
            }
            job.progress.paused_by_user = next_paused;
            Ok(next_paused)
        }
    }

    pub async fn set_game_paused(&self, episode_id: &str, paused: bool) {
        #[cfg(unix)]
        {
            let mut map = self.inner.lock().await;
            let Some(job) = map.get_mut(episode_id) else {
                return;
            };
            if job.progress.paused_by_game == paused {
                return;
            }
            if let Some(pid) = job.active_pid {
                if paused {
                    send_unix_signal(pid, "-STOP");
                } else if !job.progress.paused_by_user {
                    send_unix_signal(pid, "-CONT");
                }
            }
            job.progress.paused_by_game = paused;
        }
        #[cfg(not(unix))]
        {
            let _ = (episode_id, paused);
        }
    }

    pub async fn send_pre_edit(&self, episode_id: &str, cmd: PreEditCommand) -> Result<(), AppError> {
        let tx = {
            let map = self.inner.lock().await;
            map.get(episode_id).and_then(|j| j.pre_edit_tx.clone())
        };
        let Some(tx) = tx else {
            return Err(AppError::storage(
                "pre_edit_not_waiting",
                "Este episódio não está mais aguardando início de edição",
                "Atualize a fila.",
            ));
        };
        tx.send(cmd).map_err(|_| {
            AppError::storage(
                "pre_edit_closed",
                "O estado de espera deste episódio já foi encerrado",
                "Atualize a fila.",
            )
        })
    }

    pub async fn snapshot_all(&self) -> HashMap<String, EpisodeLiveProgress> {
        let map = self.inner.lock().await;
        map.iter()
            .filter(|(_, v)| !v.discarded_flag.load(Ordering::Acquire))
            .map(|(k, v)| (k.clone(), v.progress.clone()))
            .collect()
    }

    pub async fn remove(&self, episode_id: &str) {
        let mut map = self.inner.lock().await;
        map.remove(episode_id);
    }
}

#[cfg(unix)]
fn send_unix_signal(pid: u32, sig: &str) {
    let _ = std::process::Command::new("kill")
        .args([sig, &pid.to_string()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}
