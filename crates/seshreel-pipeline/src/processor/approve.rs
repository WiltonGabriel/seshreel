use super::finalize_publish;
use super::guards::{cleanup_discarded_episode, ensure_not_discarded, sync_session_state};
use super::{pending_metadata_path, pending_video_path};
use crate::coordinator::progress::ProcessingRegistry;
use crate::notifications::notify_event;
use seshreel_core::{AiGenerateResponse, AppConfig, AppError, SecretStore};
use seshreel_db::Database;
use seshreel_media::probe_video;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
