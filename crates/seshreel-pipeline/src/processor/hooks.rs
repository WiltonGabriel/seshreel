use crate::coordinator::progress::ProcessingRegistry;
use seshreel_core::{AppConfig, AppMode};
use seshreel_db::Database;
use seshreel_media::FfmpegRunHooks;
use seshreel_watcher::check_smart_pause;
use std::sync::Arc;
use std::time::Duration;

pub(crate) async fn build_hooks(
    registry: Option<&ProcessingRegistry>,
    episode_id: &str,
    stage: &str,
) -> Option<FfmpegRunHooks> {
    let reg = registry?.clone();
    let cancel_rx = reg.reset_cancel(episode_id).await;
    reg.update_progress(episode_id, |p| {
        p.stage = stage.to_string();
        p.percent = 0.0;
        p.speed = None;
        p.fps = None;
        p.eta_secs = None;
    })
    .await;

    let ep_pid = episode_id.to_string();
    let reg_pid = reg.clone();
    let on_pid = Arc::new(move |pid: u32| {
        let r = reg_pid.clone();
        let e = ep_pid.clone();
        if let Ok(h) = tokio::runtime::Handle::try_current() {
            h.spawn(async move { r.set_pid(&e, pid).await });
        }
    });

    let ep_prog = episode_id.to_string();
    let reg_prog = reg.clone();
    let on_progress = Arc::new(move |u: seshreel_media::FfmpegProgressUpdate| {
        let r = reg_prog.clone();
        let e = ep_prog.clone();
        if let Ok(h) = tokio::runtime::Handle::try_current() {
            h.spawn(async move {
                r.update_progress(&e, |p| {
                    p.percent = u.percent;
                    p.speed = u.speed;
                    p.fps = u.fps;
                    p.eta_secs = u.eta_secs;
                    if u.output_size_bytes > 0 {
                        p.output_size_bytes = u.output_size_bytes;
                    }
                })
                .await;
            });
        }
    });

    let ep_log = episode_id.to_string();
    let reg_log = reg;
    let on_log_line = Arc::new(move |line: String| {
        let r = reg_log.clone();
        let e = ep_log.clone();
        if let Ok(h) = tokio::runtime::Handle::try_current() {
            h.spawn(async move { r.push_log(&e, line).await });
        }
    });

    Some(FfmpegRunHooks {
        on_pid: Some(on_pid),
        on_progress: Some(on_progress),
        on_log_line: Some(on_log_line),
        cancel_rx: Some(cancel_rx),
    })
}

pub(crate) fn spawn_mid_edit_game_pause_guard(
    db: &Database,
    cfg: &AppConfig,
    registry: Option<&ProcessingRegistry>,
    episode_id: &str,
) -> Option<tokio::task::JoinHandle<()>> {
    if cfg.mode == AppMode::Creator || !cfg.rules.smart_pause_on_game {
        return None;
    }
    let reg = registry?.clone();
    let db_c = db.clone();
    let rules_c = cfg.rules.clone();
    let ep_id = episode_id.to_string();
    Some(tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(4));
        loop {
            ticker.tick().await;
            let games = db_c.games().list().unwrap_or_default();
            let rules = rules_c.clone();
            let game_running = tokio::task::spawn_blocking(move || {
                check_smart_pause(&rules, &games, false).active_game.is_some()
            })
            .await
            .unwrap_or(false);
            reg.set_game_paused(&ep_id, game_running).await;
        }
    }))
}
