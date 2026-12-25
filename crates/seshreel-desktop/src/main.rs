#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod commands;
mod tray;

use commands::DesktopState;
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
use tauri::{Emitter, Manager, WindowEvent};
use tokio::sync::mpsc;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let launch_minimized_arg = args
        .iter()
        .any(|a| a == "--minimized" || a == "--background");

    let paths = match AppPaths::resolve() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[seshreel] erro ao resolver diretórios: {e}");
            std::process::exit(1);
        }
    };
    if let Err(e) = paths.ensure_dirs() {
        eprintln!("[seshreel] erro ao criar diretórios: {e}");
        std::process::exit(1);
    }

    let db = match Database::open(&paths.db_path) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("[seshreel] erro ao abrir banco SQLite: {e}");
            std::process::exit(1);
        }
    };

    let cfg = db.settings().load_config().unwrap_or_default();

    // Single-instance guard: bind the local hook server before spawning watchers or opening a window.
    let addr: SocketAddr = format!("{}:{}", cfg.server.host, cfg.server.port)
        .parse()
        .unwrap_or_else(|_| SocketAddr::from(([127, 0, 0, 1], 48765)));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(_) => {
            // If launched with `--minimized` / `--background`, silently exit without stealing focus.
            if !launch_minimized_arg {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                if let Ok(Ok(mut stream)) = tokio::time::timeout(
                    Duration::from_millis(1500),
                    tokio::net::TcpStream::connect(addr),
                )
                .await
                {
                    let req = format!(
                        "POST /api/system/focus HTTP/1.1\r\nHost: {addr}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    let _ = stream.write_all(req.as_bytes()).await;
                    let _ = stream.flush().await;
                    let mut buf = [0u8; 256];
                    let _ = tokio::time::timeout(Duration::from_millis(500), stream.read(&mut buf))
                        .await;
                }
            }
            return;
        }
    };
    let (focus_tx, mut focus_rx) = mpsc::unbounded_channel::<()>();

    let log_handle = init_logging(&paths.logs_dir, db.clone());
    autostart::sync_autostart(cfg.ui.launch_at_login);

    let secrets = Arc::new(CompositeSecretStore::new(paths.secrets_fallback_path.clone()));

    let coordinator = Arc::new(SessionCoordinator::new(
        db.clone(),
        secrets.clone(),
        paths.data_dir.clone(),
    ));
    coordinator.set_self_arc();
    coordinator.set_focus_tx(focus_tx.clone());
    coordinator.recover_stale_sessions();
    let _disk_guard = coordinator.clone().spawn_disk_guard_loop();
    let _auto_exit = coordinator.clone().spawn_auto_exit_loop();
    let _obs_watchdog = coordinator.clone().spawn_obs_watchdog_loop();
    let mut shutdown_rx = coordinator.subscribe_shutdown();

    // Passive process watcher (zero injection).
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

    // Optional watched inbox folder for automatic video ingestion (Creator/Both modes).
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
    let db_for_inbox_guard = db.clone();
    let data_dir_for_inbox = paths.data_dir.clone();
    tokio::spawn(async move {
        while let Some(ev) = inbox_rx.recv().await {
            let path_str = ev.file_path.display().to_string();
            if db_for_inbox_guard
                .episodes()
                .exists_by_source_path(&path_str)
                .unwrap_or(false)
            {
                continue;
            }
            if coord_for_inbox.live_status().await.active {
                let cfg = db_for_inbox_guard.settings().load_config().unwrap_or_default();
                let out_dir = seshreel_pipeline::resolve_output_dir(&cfg, &data_dir_for_inbox);
                if ev.file_path.starts_with(&out_dir) {
                    continue;
                }
            }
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

    // Keep the local 127.0.0.1 hook server running so `seshreel run --game -- %command%` works seamlessly.
    let hook_state = WebState {
        db: db.clone(),
        secrets: secrets.clone(),
        logs: log_handle.clone(),
        coordinator: coordinator.clone(),
        logs_dir: paths.logs_dir.clone(),
        focus_tx: Some(focus_tx),
    };
    let _ = build_router;
    tokio::spawn(async move {
        let _ = seshreel_web::build_router_serve(listener, hook_state).await;
    });

    let desktop_state = DesktopState {
        db: db.clone(),
        secrets,
        coordinator,
        data_dir: paths.data_dir,
        logs_dir: paths.logs_dir,
    };

    let start_minimized = launch_minimized_arg || cfg.ui.start_minimized;
    let tray_ok = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let tray_ok_setup = tray_ok.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(desktop_state)
        .invoke_handler(tauri::generate_handler![
            commands::get_health,
            commands::get_system_info,
            commands::list_games,
            commands::create_game,
            commands::update_game,
            commands::delete_game,
            commands::list_processes,
            commands::get_game_memory,
            commands::open_game_folder,
            commands::get_queue,
            commands::set_recording_enabled,
            commands::start_manual_recording,
            commands::stop_recording,
            commands::cancel_recording,
            commands::retry_episode,
            commands::publish_without_ai,
            commands::approve_episode,
            commands::start_episode_now,
            commands::snooze_episode,
            commands::skip_episode_edit,
            commands::toggle_episode_pause,
            commands::discard_episode,
            commands::open_episode_file,
            commands::get_history,
            commands::get_quota,
            commands::get_logs,
            commands::clear_logs,
            commands::get_settings,
            commands::save_settings,
            commands::test_obs,
            commands::test_obs_recording,
            commands::test_ai,
            commands::list_ai_models,
            commands::setup_obs_scene,
            commands::list_audio_devices,
            commands::test_notification,
            commands::install_ffmpeg,
            commands::import_video,
            commands::scan_recoverable_recordings,
            commands::cleanup_uploaded_files,
            commands::get_youtube_status,
            commands::save_youtube_credentials,
            commands::start_youtube_auth,
            commands::disconnect_youtube,
            commands::export_diagnostics,
            commands::get_diagnostics_text,
            commands::save_diagnostics_to_path,
        ])
        .setup(move |app| {
            let tray_handle = tray::setup_tray(app.handle()).ok();
            let available = tray_handle.is_some();
            tray_ok_setup.store(available, std::sync::atomic::Ordering::Relaxed);
            if !available {
                tracing::warn!(
                    module = "system",
                    "Ícone da bandeja indisponível neste ambiente gráfico; fechar a janela encerrará o app."
                );
            }

            if let Some(tray) = tray_handle {
                let tooltip_app = app.handle().clone();
                tokio::spawn(async move {
                    let mut ticker = tokio::time::interval(Duration::from_secs(3));
                    loop {
                        ticker.tick().await;
                        let Some(state) = tooltip_app.try_state::<DesktopState>() else {
                            continue;
                        };
                        let live = state.coordinator.live_status().await;
                        let label = if live.active {
                            format!(
                                "SeshReel — Gravando {}",
                                live.game_name.as_deref().unwrap_or("sessão")
                            )
                        } else if let Some(secs) = live.pending_start_in_secs {
                            format!("SeshReel — Iniciando gravação ({secs}s)")
                        } else {
                            let progress = state.coordinator.episode_progress_map().await;
                            if let Some(p) = progress.values().next() {
                                if p.awaiting_confirmation {
                                    "SeshReel — Aguardando confirmação para editar".to_string()
                                } else if let Some(rem) = p.wait_remaining_secs {
                                    format!("SeshReel — Edição em {rem}s")
                                } else if p.stage == "uploading" {
                                    format!("SeshReel — Enviando {:.0}%", p.percent)
                                } else if p.paused_by_game || p.paused_by_user {
                                    "SeshReel — Edição pausada".to_string()
                                } else if p.stage == "editing" || p.stage == "subtitling" {
                                    format!("SeshReel — Editando {:.0}%", p.percent)
                                } else {
                                    "SeshReel — Processando...".to_string()
                                }
                            } else if !live.recording_enabled {
                                "SeshReel — Desligado (não grava)".to_string()
                            } else {
                                "SeshReel — Pronto".to_string()
                            }
                        };
                        let _ = tray.set_tooltip(Some(label));
                    }
                });
            }

            if start_minimized
                && available
                && let Some(win) = app.get_webview_window("main")
            {
                let _ = win.hide();
            }

            // Forward real-time structured logs into the native Tauri window (surviving broadcast lag).
            let handle = app.handle().clone();
            let mut rx = log_handle.subscribe();
            tokio::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(event) => {
                            let _ = handle.emit("seshreel://log", &event);
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });

            // Bring existing window to front when a second instance signals focus.
            let focus_handle = app.handle().clone();
            tokio::spawn(async move {
                while focus_rx.recv().await.is_some() {
                    if let Some(win) = focus_handle.get_webview_window("main") {
                        let _ = win.show();
                        let _ = win.unminimize();
                        let _ = win.set_focus();
                    }
                }
            });

            // Exit gracefully when on-demand auto-exit mode signals shutdown.
            let shutdown_handle = app.handle().clone();
            tokio::spawn(async move {
                while shutdown_rx.changed().await.is_ok() {
                    if *shutdown_rx.borrow_and_update() {
                        shutdown_handle.exit(0);
                        break;
                    }
                }
            });

            tracing::info!(
                module = "system",
                "SeshReel Desktop v{} iniciado (Tauri v2)",
                env!("CARGO_PKG_VERSION")
            );
            Ok(())
        })
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let minimize = db
                    .settings()
                    .load_config()
                    .map(|c| c.ui.minimize_to_tray)
                    .unwrap_or(true);
                let has_tray = tray_ok.load(std::sync::atomic::Ordering::Relaxed);
                if minimize && has_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    api.prevent_close();
                    tracing::info!(
                        module = "system",
                        "Encerramento solicitado pelo fechamento da janela principal."
                    );
                    let handle = window.app_handle().clone();
                    tauri::async_runtime::spawn(async move {
                        if let Some(state) = handle.try_state::<DesktopState>() {
                            let _ = state.coordinator.stop_active_recording().await;
                        }
                        handle.exit(0);
                    });
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("Erro ao executar aplicativo desktop SeshReel");
}
