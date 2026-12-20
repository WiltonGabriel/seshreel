use super::{YOUTUBE_PLAYLIST_ITEM_COST, YOUTUBE_THUMB_COST, YOUTUBE_VIDEO_UPLOAD_COST};
use crate::notifications::notify_event;
use chrono::Utc;
use seshreel_core::{
    AiGenerateResponse, AppConfig, AppError, EpisodeState, ErrorModule, Game, SecretStore,
    YoutubePrivacy,
};
use seshreel_db::Database;
use seshreel_destination::{
    SECRET_YT_CLIENT, SECRET_YT_TOKENS, YoutubeClient, YoutubeClientCredentials,
    YoutubeOAuthTokens, YoutubeUploadMetadata, refresh_access_token,
};
use std::path::Path;

#[allow(clippy::too_many_arguments)]
pub(crate) async fn finalize_youtube_publish(
    db: &Database,
    secrets: &dyn SecretStore,
    cfg: &AppConfig,
    data_dir: &Path,
    episode_id: &str,
    game: &Game,
    video_path: &Path,
    source_path: &Path,
    thumb_opt: Option<&Path>,
    metadata: &AiGenerateResponse,
    duration_secs: i64,
    size_bytes: i64,
    is_short: bool,
    privacy_override: Option<YoutubePrivacy>,
) -> Result<(), AppError> {
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let quota = db
        .quota()
        .daily_summary(&today, cfg.destination.youtube_daily_quota_limit)?;
    if quota.remaining_units < YOUTUBE_VIDEO_UPLOAD_COST {
        let _ = db
            .episodes()
            .update_state(episode_id, EpisodeState::Processing, Some("paused_quota"));
        tracing::warn!(
            module = "youtube",
            episode_id = %episode_id,
            "Cota diária do YouTube insuficiente ({} restantes); pausado até o reset.",
            quota.remaining_units
        );
        notify_event(
            &cfg.notifications,
            secrets,
            "SeshReel — Cota YouTube atingida",
            &format!("{} aguardando renovação da cota diária.", metadata.title),
            true,
        )
        .await;
        return Ok(());
    }

    let creds_json = secrets.get(SECRET_YT_CLIENT).ok().flatten().ok_or_else(|| {
        AppError::new(
            ErrorModule::Youtube,
            "yt_not_configured",
            "Credenciais OAuth do YouTube não configuradas",
            "Importe o client_secret.json em Ajustes > Destino.",
        )
    })?;
    let tokens_json = secrets.get(SECRET_YT_TOKENS).ok().flatten().ok_or_else(|| {
        AppError::new(
            ErrorModule::Youtube,
            "yt_not_connected",
            "Conta Google ainda não conectada ao YouTube",
            "Clique em 'Conectar conta Google' em Ajustes > Destino.",
        )
    })?;

    let creds: YoutubeClientCredentials = serde_json::from_str(&creds_json).map_err(|e| {
        AppError::new(
            ErrorModule::Youtube,
            "yt_creds_corrupt",
            e.to_string(),
            "Salve o client_secret.json novamente.",
        )
    })?;
    let mut tokens: YoutubeOAuthTokens = serde_json::from_str(&tokens_json).map_err(|e| {
        AppError::new(
            ErrorModule::Youtube,
            "yt_tokens_corrupt",
            e.to_string(),
            "Reconecte sua conta Google.",
        )
    })?;

    if tokens.is_expired() {
        tokens = refresh_access_token(&creds, &tokens).await?;
        if let Ok(serialized) = serde_json::to_string(&tokens) {
            let _ = secrets.set(SECRET_YT_TOKENS, &serialized);
        }
    }

    let _ = db.episodes().mark_uploading(episode_id, size_bytes);
    let privacy = privacy_override
        .or(game.youtube_privacy_override)
        .unwrap_or(cfg.destination.youtube_privacy);

    let upload_meta = YoutubeUploadMetadata {
        title: metadata.title.clone(),
        description: metadata.description.clone(),
        tags: metadata.tags.clone(),
        privacy,
        is_short,
        short_auto_hashtag: cfg.editing.short_auto_hashtag,
    };

    let yt = YoutubeClient::new();
    let db_prog = db.clone();
    let ep_prog = episode_id.to_string();
    let video_id = yt
        .upload_video_resumable(
            &tokens.access_token,
            video_path,
            &upload_meta,
            cfg.rules.upload_bandwidth_limit_mbps,
            move |uploaded| {
                let _ = db_prog
                    .episodes()
                    .update_upload_progress(&ep_prog, uploaded as i64);
            },
        )
        .await?;

    let _ = db.quota().record_usage(
        &today,
        Some(episode_id),
        "videos.insert",
        YOUTUBE_VIDEO_UPLOAD_COST as i64,
    );

    if let Some(thumb) = thumb_opt {
        match yt.set_thumbnail(&tokens.access_token, &video_id, thumb).await {
            Ok(()) => {
                let _ = db.quota().record_usage(
                    &today,
                    Some(episode_id),
                    "thumbnails.set",
                    YOUTUBE_THUMB_COST,
                );
            }
            Err(e) => {
                tracing::warn!(
                    module = "youtube",
                    episode_id = %episode_id,
                    "Capa personalizada não aplicada: {}",
                    e.root_cause
                );
            }
        }
    }

    let mut playlist_item_id = None;
    if game.auto_playlist && cfg.destination.youtube_auto_playlist {
        let playlist_id = if let Some(existing) = game.youtube_playlist_id.clone() {
            Some(existing)
        } else {
            match yt
                .ensure_playlist(&tokens.access_token, &game.name, privacy)
                .await
            {
                Ok(pid) => {
                    let _ = db.games().set_youtube_playlist_id(game.id, &pid);
                    Some(pid)
                }
                Err(e) => {
                    tracing::warn!(
                        module = "youtube",
                        episode_id = %episode_id,
                        "Playlist automática não criada: {}",
                        e.root_cause
                    );
                    None
                }
            }
        };

        if let Some(pid) = playlist_id
            && let Ok(item_id) = yt
                .add_to_playlist(&tokens.access_token, &pid, &video_id)
                .await
        {
            playlist_item_id = item_id;
            let _ = db.quota().record_usage(
                &today,
                Some(episode_id),
                "playlistItems.insert",
                YOUTUBE_PLAYLIST_ITEM_COST,
            );
        }
    }

    let _ = db.episodes().mark_published_youtube(
        episode_id,
        &video_id,
        playlist_item_id.as_deref(),
        duration_secs,
        size_bytes,
    );

    if cfg.rules.delete_local_after_upload && cfg.rules.retention_days_after_upload == 0 {
        let _ = std::fs::remove_file(source_path);
        let _ = db.episodes().mark_local_deleted(episode_id);
    }

    let _ = std::fs::remove_dir_all(data_dir.join("tmp").join(episode_id));

    tracing::info!(
        module = "youtube",
        episode_id = %episode_id,
        "Vídeo publicado no YouTube ({}): https://youtu.be/{}",
        privacy.as_str(),
        video_id
    );

    notify_event(
        &cfg.notifications,
        secrets,
        "SeshReel — Publicado no YouTube",
        &metadata.title,
        false,
    )
    .await;

    Ok(())
}
