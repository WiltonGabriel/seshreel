use crate::coordinator::progress::ProcessingRegistry;
use seshreel_core::{AppConfig, AppError, EpisodeState, SessionState};
use seshreel_db::Database;
use std::path::Path;

pub(crate) fn record_ai_outcome(
    db: &Database,
    cfg: &AppConfig,
    episode_id: &str,
    operation: &str,
    usage: Option<&seshreel_core::AiUsageMetrics>,
    err: Option<&AppError>,
) {
    let usage_date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let (provider, model) = match cfg.ai.provider {
        seshreel_core::AiProviderKind::Api => ("api", cfg.ai.api_model.as_str()),
        seshreel_core::AiProviderKind::Cli => ("cli", cfg.ai.cli_command.as_str()),
    };
    let (input_tokens, output_tokens, total_tokens, is_estimated) = match usage {
        Some(u) => (u.input_tokens, u.output_tokens, u.total_tokens, u.is_estimated),
        None => (0, 0, 0, false),
    };
    let (status, error_code, error_message) = match err {
        None => ("ok", None, None),
        Some(e) if matches!(e.code.as_str(), "ai_rate_limited" | "ai_cli_quota_exceeded") => {
            ("quota_exceeded", Some(e.code.as_str()), Some(e.root_cause.as_str()))
        }
        Some(e) => ("error", Some(e.code.as_str()), Some(e.root_cause.as_str())),
    };
    let _ = db.quota().record_ai_usage(
        &usage_date,
        provider,
        model,
        operation,
        Some(episode_id),
        input_tokens,
        output_tokens,
        total_tokens,
        is_estimated,
        status,
        error_code,
        error_message,
    );
}

pub(crate) async fn wait_if_user_paused(
    db: &Database,
    registry: Option<&ProcessingRegistry>,
    episode_id: &str,
    state: EpisodeState,
    resume_substate: &str,
) -> Result<(), AppError> {
    ensure_not_discarded(db, registry, episode_id).await?;
    let Some(reg) = registry else {
        return Ok(());
    };
    if !reg.is_user_paused(episode_id).await {
        return Ok(());
    }
    let _ = db
        .episodes()
        .update_state(episode_id, state, Some("paused_user"));
    let mut pause_rx = reg.pause_receiver(episode_id).await;
    let mut cancel_rx = reg.cancel_receiver(episode_id).await;
    while *pause_rx.borrow() {
        if *cancel_rx.borrow() && reg.is_discarded(episode_id).await {
            return Err(AppError::storage(
                "episode_discarded",
                "Episódio cancelado pelo usuário",
                "Nenhuma ação necessária.",
            ));
        }
        tokio::select! {
            r = pause_rx.changed() => {
                if r.is_err() {
                    break;
                }
            }
            r = cancel_rx.changed() => {
                if r.is_err() {
                    break;
                }
                if *cancel_rx.borrow_and_update() && reg.is_discarded(episode_id).await {
                    return Err(AppError::storage(
                        "episode_discarded",
                        "Episódio cancelado pelo usuário",
                        "Nenhuma ação necessária.",
                    ));
                }
            }
        }
    }
    ensure_not_discarded(db, registry, episode_id).await?;
    let _ = db
        .episodes()
        .update_state(episode_id, state, Some(resume_substate));
    Ok(())
}

pub(crate) async fn ensure_not_discarded(
    db: &Database,
    registry: Option<&ProcessingRegistry>,
    episode_id: &str,
) -> Result<(), AppError> {
    let discarded = if let Some(reg) = registry {
        reg.is_discarded(episode_id).await
    } else {
        false
    };
    if discarded || db.episodes().get(episode_id).ok().flatten().is_none() {
        return Err(AppError::storage(
            "episode_discarded",
            "Episódio cancelado pelo usuário",
            "Nenhuma ação necessária.",
        ));
    }
    Ok(())
}

pub(crate) async fn cleanup_discarded_episode(
    data_dir: &Path,
    episode_id: &str,
    registry: Option<&ProcessingRegistry>,
) {
    let _ = std::fs::remove_dir_all(data_dir.join("tmp").join(episode_id));
    if let Some(reg) = registry {
        for path in reg.take_discard_delete_paths(episode_id).await {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub(crate) fn sync_session_state(db: &Database, session_id: &str) {
    let queued = db.episodes().list_queue().unwrap_or_default();
    let still_pending = queued
        .iter()
        .any(|e| e.session_id == session_id && e.state != EpisodeState::Failed);
    let any_failed = queued
        .iter()
        .any(|e| e.session_id == session_id && e.state == EpisodeState::Failed);
    if !still_pending {
        let state = if any_failed {
            SessionState::Failed
        } else {
            SessionState::Done
        };
        let _ = db.sessions().finish(session_id, state, 0);
    }
}
