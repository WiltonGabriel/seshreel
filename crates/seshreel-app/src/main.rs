mod cli;
mod wrapper;

use clap::Parser;
use cli::{Cli, Commands};
use seshreel_core::AppPaths;
use seshreel_db::Database;
use seshreel_logging::init_logging;
use seshreel_pipeline::SessionCoordinator;
use seshreel_secrets::CompositeSecretStore;
use seshreel_watcher::{InboxVideoEvent, WatcherEvent, spawn_inbox_watcher, spawn_process_watcher};
use seshreel_web::{CoordinatorHandle, WebState, build_router};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

#[tokio::main]
async fn main() {
    let args = Cli::parse();
    let default_port = args.port.unwrap_or(48765);

    match args.command {
        Some(Commands::Run { game, command }) => {
            let code = wrapper::run_game_wrapper(default_port, &game, &command).await;
            std::process::exit(code);
        }
        Some(Commands::Status) => {
            let code = wrapper::print_status(default_port).await;
            std::process::exit(code);
        }
        Some(Commands::Daemon) | None => {
            if let Err(e) = run_daemon(args.port, args.headless, args.open).await {
                eprintln!("[seshreel] erro fatal: {e}");
                std::process::exit(1);
            }
        }
    }
}

async fn run_daemon(
    port_override: Option<u16>,
    headless: bool,
    open_browser: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let paths = AppPaths::resolve()?;
    paths.ensure_dirs()?;

    let db = Database::open(&paths.db_path)?;
    let log_handle = init_logging(&paths.logs_dir, db.clone());
    let secrets = Arc::new(CompositeSecretStore::new(paths.secrets_fallback_path.clone()));

    let cfg = db.settings().load_config().unwrap_or_default();
    let port = port_override.unwrap_or(cfg.server.port);
    let addr: SocketAddr = format!("{}:{}", cfg.server.host, port).parse()?;

    let coordinator = Arc::new(SessionCoordinator::new(
        db.clone(),
        secrets.clone(),
        paths.data_dir.clone(),
    ));
    coordinator.set_self_arc();
    coordinator.recover_stale_sessions();

    // Start passive disk guard, on-demand auto-exit, and OBS watchdog loops.
    let _disk_guard = coordinator.clone().spawn_disk_guard_loop();
    let _auto_exit = coordinator.clone().spawn_auto_exit_loop();
    let _obs_watchdog = coordinator.clone().spawn_obs_watchdog_loop();
    let mut shutdown_rx = coordinator.subscribe_shutdown();

    // Start passive process watcher (zero injection).
    let (watch_tx, mut watch_rx) = mpsc::channel::<WatcherEvent>(32);
    let db_for_watcher = db.clone();
    let _watcher_task = spawn_process_watcher(
        move || db_for_watcher.games().list().unwrap_or_default(),
        Duration::from_secs(cfg.rules.watcher_poll_secs.max(1)),
        Duration::from_secs(cfg.rules.watcher_exit_debounce_secs.max(1)),
        watch_tx,
    );

    let coord_for_watcher = coordinator.clone();
    tokio::spawn(async move {
        while let Some(ev) = watch_rx.recv().await {
            coord_for_watcher.handle_watcher_event(ev).await;
        }
    });

    // Optional watched inbox folder for automatic video ingestion.
    let (inbox_tx, mut inbox_rx) = mpsc::channel::<InboxVideoEvent>(16);
    let db_for_inbox = db.clone();
    let _inbox_task = spawn_inbox_watcher(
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
    let coord_for_inbox = coordinator.clone();
    tokio::spawn(async move {
        while let Some(ev) = inbox_rx.recv().await {
            let _ = coord_for_inbox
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

    let web_state = WebState {
        db,
        secrets,
        logs: log_handle,
        coordinator: coordinator.clone(),
        logs_dir: paths.logs_dir,
        focus_tx: None,
    };

    let router = build_router(web_state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let url = format!("http://{addr}");

    tracing::info!(
        module = "system",
        "SeshReel v{} iniciado em {} ({})",
        env!("CARGO_PKG_VERSION"),
        url,
        if headless { "headless" } else { "desktop" }
    );

    if open_browser {
        let _ = open::that(&url);
    }

    let auto_shutdown = async move {
        while shutdown_rx.changed().await.is_ok() {
            if *shutdown_rx.borrow_and_update() {
                break;
            }
        }
    };

    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = shutdown_signal() => {},
                _ = auto_shutdown => {},
            }
        })
        .await?;

    let _ = coordinator.stop_active_recording().await;
    tracing::info!(module = "system", "SeshReel encerrado.");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
