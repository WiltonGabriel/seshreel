use super::prepare::PreparedMedia;
use super::record_ai_outcome;
use seshreel_ai::{generate_ai_thumbnail_with_usage, generate_with_retry_usage};
use seshreel_core::{
    AiGenerateRequest, AiGenerateResponse, AppConfig, AppError, Episode,
    EpisodeProcessingOverrides, EpisodeState, Game, ThumbnailStyle,
};
use seshreel_db::Database;
use seshreel_media::{ThumbnailRenderOptions, render_thumbnail_with_options};
use std::path::{Path, PathBuf};

#[allow(clippy::too_many_arguments)]
pub(crate) async fn generate_metadata_and_thumbnail(
    db: &Database,
    cfg: &AppConfig,
    _data_dir: &Path,
    episode_id: &str,
    ep: &Episode,
    game: &Game,
    overrides: &EpisodeProcessingOverrides,
    prepared: &PreparedMedia,
    api_key: Option<&str>,
    use_ai: bool,
) -> Result<(AiGenerateResponse, Option<PathBuf>), AppError> {
    let (metadata, provider_used) = if use_ai {
        let _ = db
            .episodes()
            .update_state(episode_id, EpisodeState::Processing, Some("ai_generating"));

        let recent_memory = db
            .episodes()
            .last_completed_memory(game.id, cfg.ai.memory_episodes_count as usize)
            .unwrap_or_default();

        let req = AiGenerateRequest {
            system_prompt: cfg.ai.system_prompt.clone(),
            game_name: game.name.clone(),
            episode_number: ep.episode_number,
            duration_secs: prepared.probe.duration_secs.round() as u64,
            custom_prompt: game.custom_ai_prompt.clone(),
            recent_memory,
            frame_paths: prepared.frames.iter().map(|f| f.path.clone()).collect(),
            frame_labels: prepared
                .frames
                .iter()
                .map(|f| f.timestamp_label.clone())
                .collect(),
            audio_path: prepared.audio_path.clone(),
            user_context: ep.user_context.clone(),
            is_short: prepared.is_short,
        };

        let (mut resp, usage, provider_name) =
            match generate_with_retry_usage(&cfg.ai, api_key.map(ToString::to_string), req, 2).await
            {
                Ok(ok) => ok,
                Err(e) => {
                    record_ai_outcome(db, cfg, episode_id, "metadata", None, Some(&e));
                    return Err(e);
                }
            };
        record_ai_outcome(db, cfg, episode_id, "metadata", Some(&usage), None);
        if let Some(custom_title) = overrides
            .custom_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            resp.title = custom_title.to_string();
        }
        (resp, provider_name)
    } else {
        let custom_title = overrides
            .custom_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let title = custom_title
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("{} #{:02}", game.name, ep.episode_number));
        let description = ep
            .user_context
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| {
                format!(
                    "Gravação de {} (episódio #{:02}).",
                    game.name, ep.episode_number
                )
            });
        let fallback = AiGenerateResponse {
            title,
            description,
            chapters: vec![],
            tags: vec![game.slug.clone()],
            memory_summary: format!("Sessão #{:02} concluída sem IA.", ep.episode_number),
            thumbnail_frame_index: prepared.frames.len() / 2,
            thumbnail_headline: Some(game.name.to_uppercase()),
        };
        (fallback, "manual".to_string())
    };

    let _ = db
        .episodes()
        .update_state(episode_id, EpisodeState::Processing, Some("rendering_thumbnail"));

    let effective_thumb_style = if prepared.is_short {
        cfg.editing
            .short_thumbnail_style
            .unwrap_or_else(|| game.thumbnail_style_override.unwrap_or(cfg.thumbnail.style))
    } else {
        game.thumbnail_style_override.unwrap_or(cfg.thumbnail.style)
    };

    let thumb_idx = metadata
        .thumbnail_frame_index
        .min(prepared.frames.len().saturating_sub(1));
    let thumb_out = prepared.tmp_dir.join("thumbnail.png");
    let headline = metadata
        .thumbnail_headline
        .clone()
        .or_else(|| Some(metadata.title.clone()));

    let thumb_ok = if overrides.skip_thumbnail {
        false
    } else if let Some(custom_thumb) = overrides
        .custom_thumbnail_path
        .as_deref()
        .map(Path::new)
        .filter(|p| p.exists())
    {
        std::fs::copy(custom_thumb, &thumb_out).is_ok()
    } else if effective_thumb_style == ThumbnailStyle::AiGenerated && use_ai {
        match generate_ai_thumbnail_with_usage(
            &cfg.ai,
            &cfg.thumbnail,
            api_key,
            &prepared.frames[thumb_idx].path,
            &metadata.title,
            headline.as_deref().unwrap_or(""),
            &thumb_out,
        )
        .await
        {
            Ok(usage) => {
                record_ai_outcome(db, cfg, episode_id, "thumbnail", Some(&usage), None);
                true
            }
            Err(e) => {
                record_ai_outcome(db, cfg, episode_id, "thumbnail", None, Some(&e));
                tracing::warn!(
                    module = "ai",
                    episode_id = %episode_id,
                    "Thumbnail IA falhou ({}); usando estilo Editorial local.",
                    e.root_cause
                );
                let opts = ThumbnailRenderOptions::from_config(
                    &cfg.thumbnail,
                    Some(ThumbnailStyle::Editorial),
                    ep.episode_number,
                    headline.clone(),
                );
                render_thumbnail_with_options(&prepared.frames[thumb_idx].path, &thumb_out, &opts)
                    .is_ok()
            }
        }
    } else {
        let opts = ThumbnailRenderOptions::from_config(
            &cfg.thumbnail,
            Some(effective_thumb_style),
            ep.episode_number,
            headline,
        );
        render_thumbnail_with_options(&prepared.frames[thumb_idx].path, &thumb_out, &opts).is_ok()
    };

    let thumb_opt = if thumb_ok && thumb_out.exists() {
        Some(thumb_out)
    } else {
        None
    };

    let _ = db.episodes().save_ai_metadata(
        episode_id,
        &provider_used,
        &metadata,
        thumb_opt.as_deref().and_then(|p| p.to_str()),
    );

    Ok((metadata, thumb_opt))
}
