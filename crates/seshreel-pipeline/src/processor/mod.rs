mod metadata;
mod prepare;
mod publish_local;
mod publish_youtube;

use crate::coordinator::progress::ProcessingRegistry;
use crate::notifications::notify_event;
use seshreel_core::{
    AiGenerateResponse, AppConfig, AppError, DestinationMode, EpisodeState, SecretStore,
    SessionState, YoutubePrivacy,
};
use seshreel_db::Database;
use seshreel_media::{probe_video, quick_health_check_video};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) const YOUTUBE_VIDEO_UPLOAD_COST: u32 = 1600;
pub(crate) const YOUTUBE_THUMB_COST: i64 = 50;
pub(crate) const YOUTUBE_PLAYLIST_ITEM_COST: i64 = 50;
pub(crate) const MAX_AI_AUDIO_BYTES: usize = 14 * 1024 * 1024;

pub fn resolve_output_dir(cfg: &AppConfig, data_dir: &Path) -> PathBuf {
    cfg.destination
        .local_output_dir
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or_else(seshreel_core::default_videos_output_dir)
        .unwrap_or_else(|| data_dir.join("recordings"))
}

pub(crate) fn pending_metadata_path(data_dir: &Path, episode_id: &str) -> PathBuf {
    data_dir.join("tmp").join(episode_id).join("metadata.json")
}

pub(crate) fn pending_video_path(data_dir: &Path, episode_id: &str) -> PathBuf {
    data_dir.join("tmp").join(episode_id).join("edited.mp4")
}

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

async fn cleanup_discarded_episode(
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

/// Processes a recorded or imported episode end-to-end, guaranteeing `mark_failed` + notification
/// on every error path so episodes never get stuck as `processing` forever.
pub async fn process_episode(
    db: Database,
    secrets: Arc<dyn SecretStore>,
    data_dir: PathBuf,
    episode_id: String,
    use_ai: bool,
) -> Result<(), AppError> {
    process_episode_with_registry(db, secrets, data_dir, episode_id, use_ai, None, false).await
}

pub async fn process_episode_with_registry(
    db: Database,
    secrets: Arc<dyn SecretStore>,
    data_dir: PathBuf,
    episode_id: String,
    use_ai: bool,
    registry: Option<ProcessingRegistry>,
    is_game_recording: bool,
) -> Result<(), AppError> {
    let cfg = db.settings().load_config().unwrap_or_default();
    let session_id = db
        .episodes()
        .get(&episode_id)
        .ok()
        .flatten()
        .map(|e| e.session_id);

    let res = process_episode_inner(
        &db,
        secrets.as_ref(),
        &data_dir,
        &cfg,
        &episode_id,
        use_ai,
        registry.as_ref(),
        is_game_recording,
    )
    .await;
    match &res {
        Ok(()) => {
            if let Some(sid) = session_id.as_deref() {
                sync_session_state(&db, sid);
            }
        }
        Err(e) if e.code == "episode_discarded" => {
            cleanup_discarded_episode(&data_dir, &episode_id, registry.as_ref()).await;
            tracing::info!(
                module = "system",
                episode_id = %episode_id,
                "Tarefa de processamento encerrada porque o episódio foi descartado."
            );
        }
        Err(e) => {
            let _ = db.episodes().mark_failed(&episode_id, e);
            if let Some(sid) = session_id.as_deref() {
                sync_session_state(&db, sid);
            }
            tracing::error!(
                module = %e.module,
                episode_id = %episode_id,
                error_code = %e.code,
                suggested_action = %e.suggested_action,
                "{}",
                e.root_cause
            );
            notify_event(
                &cfg.notifications,
                secrets.as_ref(),
                "SeshReel — Falha no processamento",
                &e.root_cause,
                true,
            )
            .await;
        }
    }
    res
}

#[allow(clippy::too_many_arguments)]
async fn process_episode_inner(
    db: &Database,
    secrets: &dyn SecretStore,
    data_dir: &Path,
    cfg: &AppConfig,
    episode_id: &str,
    use_ai: bool,
    registry: Option<&ProcessingRegistry>,
    is_game_recording: bool,
) -> Result<(), AppError> {
    ensure_not_discarded(db, registry, episode_id).await?;

    let ep = db.episodes().get(episode_id)?.ok_or_else(|| {
        AppError::storage(
            "episode_not_found",
            format!("Episódio '{episode_id}' não encontrado"),
            "Atualize a fila e tente novamente.",
        )
    })?;
    let game = db.games().get(ep.game_id)?.ok_or_else(|| {
        AppError::storage(
            "game_not_found",
            "App/projeto associado ao episódio não existe mais",
            "Verifique a lista de apps.",
        )
    })?;

    let api_key = secrets.get("ai_api_key").ok().flatten();
    let source_path = PathBuf::from(&ep.source_file_path);
    let overrides = ep.processing_overrides.clone().unwrap_or_default();

    let prepared = prepare::prepare_episode_media(
        db,
        secrets,
        cfg,
        data_dir,
        episode_id,
        &ep,
        &game,
        &source_path,
        &overrides,
        api_key.clone(),
        use_ai,
        registry,
        is_game_recording,
    )
    .await?;

    ensure_not_discarded(db, registry, episode_id).await?;
    wait_if_user_paused(
        db,
        registry,
        episode_id,
        EpisodeState::Processing,
        if use_ai {
            "ai_generating"
        } else {
            "rendering_thumbnail"
        },
    )
    .await?;

    if let Some(reg) = registry {
        reg.update_progress(episode_id, |p| {
            p.stage = if use_ai {
                "ai_generating".to_string()
            } else {
                "rendering_thumbnail".to_string()
            };
            p.percent = 0.0;
            p.speed = None;
            p.fps = None;
            p.eta_secs = None;
        })
        .await;
    }

    let (metadata, thumb_opt) = if let Some(reg) = registry {
        let mut cancel_rx = reg.cancel_receiver(episode_id).await;
        if *cancel_rx.borrow() && reg.is_discarded(episode_id).await {
            return Err(AppError::storage(
                "episode_discarded",
                "Episódio cancelado pelo usuário",
                "Nenhuma ação necessária.",
            ));
        }
        tokio::select! {
            res = metadata::generate_metadata_and_thumbnail(
                db,
                cfg,
                data_dir,
                episode_id,
                &ep,
                &game,
                &overrides,
                &prepared,
                api_key.as_deref(),
                use_ai,
            ) => res?,
            _ = async {
                loop {
                    if cancel_rx.changed().await.is_err() {
                        std::future::pending::<()>().await;
                    }
                    if *cancel_rx.borrow_and_update() && reg.is_discarded(episode_id).await {
                        break;
                    }
                }
            } => {
                return Err(AppError::storage(
                    "episode_discarded",
                    "Episódio cancelado pelo usuário",
                    "Nenhuma ação necessária.",
                ));
            }
        }
    } else {
        metadata::generate_metadata_and_thumbnail(
            db,
            cfg,
            data_dir,
            episode_id,
            &ep,
            &game,
            &overrides,
            &prepared,
            api_key.as_deref(),
            use_ai,
        )
        .await?
    };

    ensure_not_discarded(db, registry, episode_id).await?;

    let mut force_review = false;
    if cfg.rules.pre_upload_health_check
        && ep.destination == DestinationMode::Youtube
        && overrides.upload_mode != seshreel_core::UploadProcessingMode::Ready
    {
        if let Some(reg) = registry {
            reg.push_log(
                episode_id,
                "Executando checagem rápida de saúde antes do upload...".to_string(),
            )
            .await;
        }
        let mut problems = Vec::new();
        if prepared.probe.duration_secs < 5.0 {
            problems.push(format!(
                "vídeo muito curto ({:.1}s < 5s)",
                prepared.probe.duration_secs
            ));
        }
        if prepared.all_static_frozen {
            problems.push("vídeo praticamente 100% tela parada/loading (AFK)".to_string());
        }
        if prepared.ai_skip_recommended {
            problems.push(
                prepared
                    .ai_skip_reason
                    .clone()
                    .unwrap_or_else(|| "IA recomendou revisão antes de publicar".to_string()),
            );
        }
        if !prepared.all_static_frozen
            && let Ok(check) = quick_health_check_video(&prepared.working_video).await
        {
            if check.is_black_screen {
                problems.push("tela preta detectada".to_string());
            }
            if check.audio_silent {
                problems.push("áudio mudo ou ausente".to_string());
            }
        }
        if !problems.is_empty() {
            force_review = true;
            let msg = format!(
                "Checagem pré-upload encontrou: {}. O envio foi pausado para revisão.",
                problems.join(" e ")
            );
            if let Some(reg) = registry {
                reg.push_log(episode_id, format!("AVISO: {msg}")).await;
            }
            tracing::warn!(
                module = "system",
                episode_id = %episode_id,
                "{msg}"
            );
            notify_event(
                &cfg.notifications,
                secrets,
                "SeshReel — Revise antes de publicar",
                &msg,
                true,
            )
            .await;
        }
    }

    ensure_not_discarded(db, registry, episode_id).await?;

    let should_review = force_review
        || overrides
            .review_before_publish
            .unwrap_or(cfg.rules.review_before_publish);
    if should_review {
        let meta_path = pending_metadata_path(data_dir, episode_id);
        if let Some(parent) = meta_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json_str) = serde_json::to_string_pretty(&metadata) {
            let _ = std::fs::write(&meta_path, json_str);
        }
        let _ = db
            .episodes()
            .update_state(episode_id, EpisodeState::Processing, Some("awaiting_review"));
        tracing::info!(
            module = "system",
            episode_id = %episode_id,
            "Episódio pronto para revisão antes de publicar: {}",
            metadata.title
        );
        if !force_review {
            notify_event(
                &cfg.notifications,
                secrets,
                "SeshReel — Revisão pendente",
                &metadata.title,
                false,
            )
            .await;
        }
        return Ok(());
    }

    ensure_not_discarded(db, registry, episode_id).await?;

    finalize_publish(
        db,
        secrets,
        cfg,
        data_dir,
        episode_id,
        &game,
        ep.episode_number,
        &prepared.working_video,
        &source_path,
        thumb_opt.as_deref(),
        &metadata,
        prepared.probe.duration_secs.round() as i64,
        prepared.probe.size_bytes as i64,
        prepared.is_short,
        ep.destination,
        overrides.privacy_override,
        registry,
    )
    .await
}

/// Approves a pending `awaiting_review` episode with optional edited title/description and publishes it.
pub async fn approve_and_publish_episode(
    db: Database,
    secrets: Arc<dyn SecretStore>,
    data_dir: PathBuf,
    episode_id: String,
    title_override: Option<String>,
    description_override: Option<String>,
    registry: Option<ProcessingRegistry>,
) -> Result<(), AppError> {
    let cfg = db.settings().load_config().unwrap_or_default();
    let session_id = db
        .episodes()
        .get(&episode_id)
        .ok()
        .flatten()
        .map(|e| e.session_id);

    let res = approve_inner(
        &db,
        secrets.as_ref(),
        &data_dir,
        &cfg,
        &episode_id,
        title_override,
        description_override,
        registry.as_ref(),
    )
    .await;

    match &res {
        Ok(()) => {
            if let Some(sid) = session_id.as_deref() {
                sync_session_state(&db, sid);
            }
        }
        Err(e) if e.code == "episode_discarded" => {
            cleanup_discarded_episode(&data_dir, &episode_id, registry.as_ref()).await;
            tracing::info!(
                module = "system",
                episode_id = %episode_id,
                "Tarefa de processamento encerrada porque o episódio foi descartado."
            );
        }
        Err(e) => {
            let _ = db.episodes().mark_failed(&episode_id, e);
            if let Some(sid) = session_id.as_deref() {
                sync_session_state(&db, sid);
            }
            notify_event(
                &cfg.notifications,
                secrets.as_ref(),
                "SeshReel — Falha ao publicar",
                &e.root_cause,
                true,
            )
            .await;
        }
    }
    res
}

#[allow(clippy::too_many_arguments)]
async fn approve_inner(
    db: &Database,
    secrets: &dyn SecretStore,
    data_dir: &Path,
    cfg: &AppConfig,
    episode_id: &str,
    title_override: Option<String>,
    description_override: Option<String>,
    registry: Option<&ProcessingRegistry>,
) -> Result<(), AppError> {
    ensure_not_discarded(db, registry, episode_id).await?;

    let ep = db.episodes().get(episode_id)?.ok_or_else(|| {
        AppError::storage(
            "episode_not_found",
            format!("Episódio '{episode_id}' não encontrado"),
            "Atualize a fila e tente novamente.",
        )
    })?;
    let game = db.games().get(ep.game_id)?.ok_or_else(|| {
        AppError::storage(
            "game_not_found",
            "App/projeto associado ao episódio não existe mais",
            "Verifique a lista de apps.",
        )
    })?;

    let source_path = PathBuf::from(&ep.source_file_path);
    let edited = pending_video_path(data_dir, episode_id);
    let working_video = if edited.exists() {
        edited
    } else {
        source_path.clone()
    };
    let probe = probe_video(&working_video).await?;

    let meta_path = pending_metadata_path(data_dir, episode_id);
    let mut metadata: AiGenerateResponse = std::fs::read_to_string(&meta_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| AiGenerateResponse {
            title: ep
                .title
                .clone()
                .unwrap_or_else(|| format!("{} #{:02}", game.name, ep.episode_number)),
            description: ep.description.clone().unwrap_or_default(),
            chapters: vec![],
            tags: vec![game.slug.clone()],
            memory_summary: ep.memory_summary.clone().unwrap_or_default(),
            thumbnail_frame_index: 0,
            thumbnail_headline: ep.thumbnail_headline.clone(),
        });

    if let Some(t) = title_override.filter(|s| !s.trim().is_empty()) {
        metadata.title = t.trim().to_string();
    }
    if let Some(d) = description_override {
        metadata.description = d;
    }

    let thumb_path = data_dir.join("tmp").join(episode_id).join("thumbnail.png");
    let thumb_opt = if thumb_path.exists() {
        Some(thumb_path.as_path())
    } else {
        None
    };

    let _ = db.episodes().save_ai_metadata(
        episode_id,
        "reviewed",
        &metadata,
        thumb_opt.and_then(|p| p.to_str()),
    );

    let overrides = ep.processing_overrides.clone().unwrap_or_default();
    ensure_not_discarded(db, registry, episode_id).await?;
    finalize_publish(
        db,
        secrets,
        cfg,
        data_dir,
        episode_id,
        &game,
        ep.episode_number,
        &working_video,
        &source_path,
        thumb_opt,
        &metadata,
        probe.duration_secs.round() as i64,
        probe.size_bytes as i64,
        ep.is_short,
        ep.destination,
        overrides.privacy_override,
        registry,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn finalize_publish(
    db: &Database,
    secrets: &dyn SecretStore,
    cfg: &AppConfig,
    data_dir: &Path,
    episode_id: &str,
    game: &seshreel_core::Game,
    episode_number: i64,
    video_path: &Path,
    source_path: &Path,
    thumb_opt: Option<&Path>,
    metadata: &AiGenerateResponse,
    duration_secs: i64,
    size_bytes: i64,
    is_short: bool,
    effective_dest: DestinationMode,
    privacy_override: Option<YoutubePrivacy>,
    registry: Option<&ProcessingRegistry>,
) -> Result<(), AppError> {
    match effective_dest {
        DestinationMode::Local => {
            publish_local::finalize_local_publish(
                db,
                secrets,
                cfg,
                data_dir,
                episode_id,
                game,
                episode_number,
                video_path,
                thumb_opt,
                metadata,
                duration_secs,
                size_bytes,
                registry,
            )
            .await
        }
        DestinationMode::Youtube => {
            publish_youtube::finalize_youtube_publish(
                db,
                secrets,
                cfg,
                data_dir,
                episode_id,
                game,
                video_path,
                source_path,
                thumb_opt,
                metadata,
                duration_secs,
                size_bytes,
                is_short,
                privacy_override,
                registry,
            )
            .await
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
