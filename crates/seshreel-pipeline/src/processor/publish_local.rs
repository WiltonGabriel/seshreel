use super::{ensure_not_discarded, resolve_output_dir};
use crate::coordinator::progress::ProcessingRegistry;
use crate::notifications::notify_event;
use seshreel_core::{AiGenerateResponse, AppConfig, AppError, Game, SecretStore};
use seshreel_db::Database;
use seshreel_destination::publish_local;
use std::path::Path;

#[allow(clippy::too_many_arguments)]
pub(crate) async fn finalize_local_publish(
    db: &Database,
    secrets: &dyn SecretStore,
    cfg: &AppConfig,
    data_dir: &Path,
    episode_id: &str,
    game: &Game,
    episode_number: i64,
    video_path: &Path,
    thumb_opt: Option<&Path>,
    metadata: &AiGenerateResponse,
    duration_secs: i64,
    size_bytes: i64,
    registry: Option<&ProcessingRegistry>,
) -> Result<(), AppError> {
    ensure_not_discarded(db, registry, episode_id).await?;

    let out_dir = resolve_output_dir(cfg, data_dir);
    let layout = cfg.destination.folder_layout;
    let tmpl = cfg.destination.local_filename_template.clone();
    let game_c = game.clone();
    let video_c = video_path.to_path_buf();
    let thumb_c = thumb_opt.map(Path::to_path_buf);
    let meta_c = metadata.clone();

    let published = tokio::task::spawn_blocking(move || {
        publish_local(
            &out_dir,
            layout,
            &tmpl,
            &game_c,
            episode_number,
            &video_c,
            thumb_c.as_deref(),
            &meta_c,
        )
    })
    .await
    .map_err(|e| AppError::storage("publish_local_join", e.to_string(), "Tente novamente."))??;

    if let Err(e) = ensure_not_discarded(db, registry, episode_id).await {
        let _ = std::fs::remove_file(&published.video_path);
        return Err(e);
    }

    let _ = db.episodes().mark_published_local(
        episode_id,
        &published.video_path.display().to_string(),
        duration_secs,
        size_bytes,
    );

    let _ = std::fs::remove_dir_all(data_dir.join("tmp").join(episode_id));

    tracing::info!(
        module = "system",
        episode_id = %episode_id,
        "Episódio salvo localmente: {}",
        published.video_path.display()
    );

    notify_event(
        &cfg.notifications,
        secrets,
        "SeshReel — Vídeo salvo",
        &metadata.title,
        false,
    )
    .await;

    Ok(())
}
