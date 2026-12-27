pub mod assets;
pub mod routes;
pub mod state;

pub use state::{
    CoordinatorHandle, KNOWN_SECRET_KEYS, SECRET_OBS_PASSWORD, SECRET_YT_CLIENT, SECRET_YT_TOKENS,
    WebState,
};

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post, put};
use tower_http::cors::{Any, CorsLayer};

pub fn build_router(state: WebState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/api/health", get(routes::system::health))
        .route("/api/system/info", get(routes::system::system_info))
        .route("/api/diagnostics/export", get(routes::system::export_diagnostics))
        .route("/api/diagnostics/text", get(routes::system::export_diagnostics_text_route))
        .route("/api/system/install-ffmpeg", post(routes::system::install_ffmpeg))
        .route("/api/storage/cleanup-uploaded", post(routes::system::cleanup_uploaded))
        .route("/api/videos/import", post(routes::import::import_video_path))
        .route(
            "/api/videos/upload",
            post(routes::import::upload_video_raw).layer(DefaultBodyLimit::disable()),
        )
        .route("/api/youtube/status", get(routes::youtube::get_status))
        .route("/api/youtube/credentials", post(routes::youtube::save_credentials))
        .route("/api/youtube/auth/start", post(routes::youtube::start_auth))
        .route("/api/youtube/disconnect", post(routes::youtube::disconnect))
        .route("/api/games", get(routes::games::list_games).post(routes::games::create_game))
        .route("/api/games/processes", get(routes::games::list_processes))
        .route(
            "/api/games/{id}",
            put(routes::games::update_game).delete(routes::games::delete_game),
        )
        .route("/api/games/{id}/memory", get(routes::games::get_game_memory))
        .route("/api/games/{id}/open-folder", post(routes::games::open_game_folder))
        .route("/api/queue", get(routes::queue::get_queue))
        .route("/api/recording/start", post(routes::queue::start_recording))
        .route("/api/recording/stop", post(routes::queue::stop_recording))
        .route(
            "/api/recording/enabled",
            post(routes::queue::set_recording_enabled),
        )
        .route(
            "/api/recording/cancel",
            post(routes::queue::cancel_recording),
        )
        .route("/api/episodes/{id}/retry", post(routes::queue::retry_episode))
        .route(
            "/api/episodes/{id}/publish-without-ai",
            post(routes::queue::publish_without_ai),
        )
        .route(
            "/api/episodes/{id}/approve",
            post(routes::queue::approve_episode),
        )
        .route(
            "/api/episodes/{id}/start-now",
            post(routes::queue::start_episode_now),
        )
        .route(
            "/api/episodes/{id}/snooze",
            post(routes::queue::snooze_episode),
        )
        .route(
            "/api/episodes/{id}/skip-edit",
            post(routes::queue::skip_episode_edit),
        )
        .route(
            "/api/episodes/{id}/toggle-pause",
            post(routes::queue::toggle_episode_pause),
        )
        .route(
            "/api/episodes/{id}/discard",
            post(routes::queue::discard_episode),
        )
        .route(
            "/api/episodes/{id}/open-file",
            post(routes::queue::open_episode_file),
        )
        .route("/api/history", get(routes::queue::get_history))
        .route("/api/quota", get(routes::queue::get_quota))
        .route(
            "/api/recovery/orphans",
            get(routes::queue::scan_recoverable_recordings),
        )
        .route(
            "/api/recovery/open",
            post(routes::recovery::open_recoverable_file),
        )
        .route(
            "/api/recovery/delete",
            post(routes::recovery::delete_recoverable_file),
        )
        .route(
            "/api/recovery/merge",
            post(routes::recovery::merge_recoverable_recordings),
        )
        .route(
            "/api/logs",
            get(routes::logs::get_logs).delete(routes::logs::clear_logs),
        )
        .route("/api/logs/stream", get(routes::logs::stream_logs))
        .route(
            "/api/settings",
            get(routes::settings::get_settings).put(routes::settings::save_settings),
        )
        .route("/api/settings/test-obs", post(routes::settings::test_obs))
        .route(
            "/api/settings/test-obs-recording",
            post(routes::settings::test_obs_recording),
        )
        .route("/api/settings/test-ai", post(routes::settings::test_ai))
        .route("/api/settings/ai-models", post(routes::settings::list_ai_models))
        .route(
            "/api/settings/setup-obs-scene",
            post(routes::settings::setup_obs_scene),
        )
        .route(
            "/api/settings/audio-devices",
            get(routes::settings::list_audio_devices),
        )
        .route(
            "/api/settings/test-notification",
            post(routes::settings::test_notification),
        )
        .route("/api/hooks/session/start", post(routes::hooks::session_start))
        .route("/api/hooks/session/end", post(routes::hooks::session_end))
        .route("/api/system/focus", post(routes::system::focus_window))
        .fallback(assets::static_handler)
        .layer(cors)
        .with_state(state)
}

pub async fn build_router_serve(
    listener: tokio::net::TcpListener,
    state: WebState,
) -> std::io::Result<()> {
    let router = build_router(state);
    axum::serve(listener, router).await
}
