use super::{CachedStorage, SessionCoordinator};
use crate::notifications::notify_event;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use seshreel_core::{AppError, AppStorageStatus, DiskStatus, StorageLimitAction};
use seshreel_watcher::{calculate_app_storage, check_disk_space};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const STORAGE_CACHE_TTL: Duration = Duration::from_secs(30);

pub(crate) fn spawn_disk_guard_loop(coord: Arc<SessionCoordinator>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(10));
        let mut storage_ticks: u64 = 0;
        let mut storage_warned = false;
        loop {
            ticker.tick().await;
            storage_ticks += 1;

            // Check app storage & retention once every ~5 minutes (30 ticks)
            if storage_ticks % 30 == 1 {
                let cfg = coord.db.settings().load_config().unwrap_or_default();
                if cfg.rules.retention_days_after_upload > 0 {
                    let cutoff = Utc::now()
                        - ChronoDuration::days(cfg.rules.retention_days_after_upload as i64);
                    if let Ok(items) = coord
                        .db
                        .episodes()
                        .list_uploaded_with_local_files_oldest_first()
                    {
                        for ep in items {
                            let ts = ep.completed_at.as_deref().unwrap_or(&ep.created_at);
                            if let Ok(dt) = DateTime::parse_from_rfc3339(ts)
                                && dt.with_timezone(&Utc) < cutoff
                            {
                                let _ = std::fs::remove_file(&ep.source_file_path);
                                if let Some(f) = ep.final_file_path.as_deref() {
                                    let _ = std::fs::remove_file(f);
                                }
                                let _ = coord.db.episodes().mark_local_deleted(&ep.id);
                            }
                        }
                    }
                }

                let mut storage = coord.compute_app_storage_status().await;
                if storage.exceeded
                    && cfg.rules.max_app_storage_action == StorageLimitAction::CleanupUploaded
                {
                    let _ = coord.perform_cleanup_uploaded_files().await;
                    storage = coord.compute_app_storage_status().await;
                }
                if (storage.warning || storage.exceeded) && cfg.rules.max_app_storage_gb > 0 {
                    tracing::warn!(
                        module = "storage",
                        "Uso de armazenamento do SeshReel em {:.1} GB / {} GB ({:.0}%).",
                        storage.used_gb,
                        storage.max_gb,
                        storage.usage_pct
                    );
                    if !storage_warned {
                        storage_warned = true;
                        notify_event(
                            &cfg.notifications,
                            coord.secrets.as_ref(),
                            "SeshReel - Armazenamento do app alto",
                            &format!(
                                "Uso atual em {:.1} GB de {} GB ({:.0}%).",
                                storage.used_gb, storage.max_gb, storage.usage_pct
                            ),
                            storage.exceeded,
                        )
                        .await;
                    }
                } else {
                    storage_warned = false;
                }
            }

            let has_active = coord.active.lock().await.is_some();
            if !has_active {
                continue;
            }
            let disk = coord.compute_disk_status().await;
            if disk.is_low {
                tracing::error!(
                    module = "storage",
                    error_code = "disk_guard_triggered",
                    suggested_action = "Libere espaço em disco antes de gravar novas sessões.",
                    "Espaço livre ({:.1} GB) abaixo do limite ({} GB); parando gravação com segurança.",
                    disk.free_gb,
                    disk.min_guard_gb
                );
                let cfg = coord.db.settings().load_config().unwrap_or_default();
                notify_event(
                    &cfg.notifications,
                    coord.secrets.as_ref(),
                    "SeshReel — Disco quase cheio",
                    &format!(
                        "Espaço livre ({:.1} GB) abaixo do limite ({} GB). Gravação encerrada.",
                        disk.free_gb, disk.min_guard_gb
                    ),
                    true,
                )
                .await;
                let _ = coord.stop_session_for_game(None, None).await;
            }
        }
    })
}

impl SessionCoordinator {
    pub(crate) async fn compute_disk_status(&self) -> DiskStatus {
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

    pub(crate) async fn compute_app_storage_status(&self) -> AppStorageStatus {
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let max_gb = cfg.rules.max_app_storage_gb;
        {
            let guard = self.storage_cache.lock().await;
            if let Some(cached) = guard.as_ref()
                && cached.computed_at.elapsed() < STORAGE_CACHE_TTL
                && cached.status.max_gb == max_gb
            {
                return cached.status.clone();
            }
        }

        let mut paths = vec![self.data_dir.clone()];
        let out_dir = crate::processor::resolve_output_dir(&cfg, &self.data_dir);
        if out_dir != self.data_dir {
            paths.push(out_dir);
        }
        let status = tokio::task::spawn_blocking(move || calculate_app_storage(&paths, max_gb))
            .await
            .unwrap_or_default();
        *self.storage_cache.lock().await = Some(CachedStorage {
            computed_at: Instant::now(),
            status: status.clone(),
        });
        status
    }

    pub(crate) async fn perform_cleanup_uploaded_files(&self) -> Result<(usize, u64), AppError> {
        let items = self
            .db
            .episodes()
            .list_uploaded_with_local_files_oldest_first()?;
        let mut removed = 0usize;
        let mut freed = 0u64;
        for ep in items {
            let mut deleted_any = false;
            for path_str in [
                Some(ep.source_file_path.as_str()),
                ep.final_file_path.as_deref(),
            ]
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
        self.invalidate_storage_cache().await;
        tracing::info!(
            module = "storage",
            "Limpeza manual concluída: {} arquivo(s) removido(s), {:.2} GB liberados.",
            removed,
            freed as f64 / (1024.0 * 1024.0 * 1024.0)
        );
        Ok((removed, freed))
    }
}
