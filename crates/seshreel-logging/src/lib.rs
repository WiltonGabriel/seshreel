pub mod diagnostics;
pub mod event_layer;

pub use diagnostics::{export_diagnostics_text, export_diagnostics_zip};

use event_layer::EventBusLayer;
use seshreel_core::LogEvent;
use seshreel_db::Database;
use std::path::Path;
use tokio::sync::{broadcast, mpsc};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

#[derive(Clone)]
pub struct LogHandle {
    sse_tx: broadcast::Sender<LogEvent>,
    _guard: std::sync::Arc<Option<WorkerGuard>>,
}

impl LogHandle {
    pub fn subscribe(&self) -> broadcast::Receiver<LogEvent> {
        self.sse_tx.subscribe()
    }

    pub fn new_for_test() -> Self {
        let (sse_tx, _) = broadcast::channel(64);
        Self {
            sse_tx,
            _guard: std::sync::Arc::new(None),
        }
    }
}

/// Initializes structured tracing with stdout, daily rolling file logs, SQLite writer,
/// and a real-time broadcast bus for SSE streaming.
pub fn init_logging(logs_dir: &Path, db: Database) -> LogHandle {
    let _ = std::fs::create_dir_all(logs_dir);
    let file_appender = tracing_appender::rolling::daily(logs_dir, "seshreel.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let (sse_tx, _) = broadcast::channel::<LogEvent>(512);
    let (db_tx, mut db_rx) = mpsc::channel::<LogEvent>(1024);

    // Dedicated background writer draining structured log events into SQLite.
    let db_clone = db.clone();
    tokio::spawn(async move {
        let mut inserted: u64 = 0;
        while let Some(event) = db_rx.recv().await {
            let repo = db_clone.logs();
            let _ = tokio::task::spawn_blocking(move || repo.insert(&event)).await;
            inserted += 1;
            if inserted.is_multiple_of(500) {
                let prune_repo = db_clone.logs();
                let _ = tokio::task::spawn_blocking(move || prune_repo.prune(5000)).await;
            }
        }
    });

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,obws=warn,hyper=warn,tower_http=warn"));

    let bus_layer = EventBusLayer::new(db_tx, sse_tx.clone());

    let _ = tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt::layer().with_target(true).with_ansi(true))
        .with(fmt::layer().with_ansi(false).with_writer(non_blocking))
        .with(bus_layer)
        .try_init();

    LogHandle {
        sse_tx,
        _guard: std::sync::Arc::new(Some(guard)),
    }
}
