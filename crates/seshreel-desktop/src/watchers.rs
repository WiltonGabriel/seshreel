use seshreel_db::Database;
use seshreel_pipeline::SessionCoordinator;
use seshreel_watcher::{InboxVideoEvent, WatcherEvent, spawn_inbox_watcher, spawn_process_watcher};
use seshreel_web::CoordinatorHandle;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

pub fn spawn_game_watcher(
    db: Database,
    coordinator: Arc<SessionCoordinator>,
    poll_secs: u64,
    exit_debounce_secs: u64,
) -> JoinHandle<()> {
    let (watch_tx, mut watch_rx) = mpsc::channel::<WatcherEvent>(32);
    let db_for_watcher = db;
    let watcher_task = spawn_process_watcher(
        move || db_for_watcher.games().list().unwrap_or_default(),
        Duration::from_secs(poll_secs.max(1)),
        Duration::from_secs(exit_debounce_secs.max(1)),
        watch_tx,
    );

    tokio::spawn(async move {
        while let Some(ev) = watch_rx.recv().await {
            coordinator.handle_watcher_event(ev).await;
        }
    });

    watcher_task
}

pub fn spawn_inbox_ingestion_watcher(
    db: Database,
    coordinator: Arc<SessionCoordinator>,
    data_dir: PathBuf,
) -> JoinHandle<()> {
    let (inbox_tx, mut inbox_rx) = mpsc::channel::<InboxVideoEvent>(16);
    let db_for_inbox = db.clone();
    let inbox_task = spawn_inbox_watcher(
        move || {
            db_for_inbox
                .settings()
                .load_config()
                .ok()
                .and_then(|c| c.rules.inbox_dir)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
        },
        Duration::from_secs(4),
        inbox_tx,
    );

    tokio::spawn(async move {
        while let Some(ev) = inbox_rx.recv().await {
            let path_str = ev.file_path.display().to_string();
            if db
                .episodes()
                .exists_by_source_path(&path_str)
                .unwrap_or(false)
            {
                continue;
            }
            if coordinator.live_status().await.active {
                let cfg = db.settings().load_config().unwrap_or_default();
                let out_dir = seshreel_pipeline::resolve_output_dir(&cfg, &data_dir);
                if ev.file_path.starts_with(&out_dir) {
                    continue;
                }
            }
            let _ = coordinator
                .import_video_path(
                    ev.file_path,
                    seshreel_core::ImportVideoOptions {
                        copy_into_imports: true,
                        ..Default::default()
                    },
                )
                .await;
        }
    });

    inbox_task
}
