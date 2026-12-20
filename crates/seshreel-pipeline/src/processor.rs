use crate::notifications::notify_event;
use chrono::Utc;
use seshreel_ai::{build_provider, generate_ai_thumbnail, generate_edit_plan, generate_with_retry};
use seshreel_core::{
    AiEditPlanRequest, AiGenerateRequest, AiGenerateResponse, AppConfig, AppError, AppMode,
    DestinationMode, EditingPreset, EpisodeState, ErrorModule, SecretStore, ThumbnailStyle,
    UploadProcessingMode, YoutubePrivacy,
};
use seshreel_db::Database;
use seshreel_destination::{
    SECRET_YT_CLIENT, SECRET_YT_TOKENS, YoutubeClient, YoutubeClientCredentials,
    YoutubeOAuthTokens, YoutubeUploadMetadata, publish_local, refresh_access_token,
};
use seshreel_media::{
    ThumbnailRenderOptions, apply_video_editing, detect_is_short, detect_silences,
    extract_ai_audio, extract_frames, probe_video, render_thumbnail_with_options,
};
use seshreel_watcher::check_smart_pause;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const YOUTUBE_VIDEO_UPLOAD_COST: u32 = 1600;
const YOUTUBE_THUMB_COST: i64 = 50;
const YOUTUBE_PLAYLIST_ITEM_COST: i64 = 50;
const MAX_AI_AUDIO_BYTES: usize = 14 * 1024 * 1024;

pub fn resolve_output_dir(cfg: &AppConfig, data_dir: &Path) -> PathBuf {
    cfg.destination
        .local_output_dir
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir.join("recordings"))
}

fn pending_metadata_path(data_dir: &Path, episode_id: &str) -> PathBuf {
    data_dir.join("tmp").join(episode_id).join("metadata.json")
}

fn pending_video_path(data_dir: &Path, episode_id: &str) -> PathBuf {
    data_dir.join("tmp").join(episode_id).join("edited.mp4")
}

/// Processes a recorded or imported episode end-to-end:
/// smart pause -> probe & Short/Long detection -> optional audio extract ->
/// editing (None/Basic/Polished/AiDirected) -> frame extraction -> AI metadata ->
/// thumbnail (Clean/Episode/Editorial/AiGenerated) -> optional review gate ->
/// Local or YouTube resumable upload.
pub async fn process_episode(
    db: Database,
    secrets: Arc<dyn SecretStore>,
    data_dir: PathBuf,
    episode_id: String,
    use_ai: bool,
) -> Result<(), AppError> {
    let ep = db.episodes().get(&episode_id)?.ok_or_else(|| {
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

    let cfg = db.settings().load_config().unwrap_or_default();
    let source_path = PathBuf::from(&ep.source_file_path);

    // Smart pause check before heavy FFmpeg/AI processing (skip game pause in Creator-only mode).
    if cfg.mode != AppMode::Creator
        && (cfg.rules.smart_pause_on_game || cfg.rules.smart_pause_cpu_threshold > 0)
    {
        for _ in 0..120 {
            let games = db.games().list().unwrap_or_default();
            let rules_c = cfg.rules.clone();
            let status = tokio::task::spawn_blocking(move || {
                check_smart_pause(&rules_c, &games, false)
            })
            .await
            .unwrap_or_default();
            if !status.paused {
                break;
            }
            let _ = db
                .episodes()
                .update_state(&episode_id, EpisodeState::Processing, Some("paused_smart"));
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }

    let _ = db
        .episodes()
        .update_state(&episode_id, EpisodeState::Processing, Some("probing"));

    let mut probe = match probe_video(&source_path).await {
        Ok(p) => p,
        Err(e) => {
            let _ = db.episodes().mark_failed(&episode_id, &e);
            notify_event(
                &cfg.notifications,
                secrets.as_ref(),
                "SeshReel — Falha no vídeo",
                &e.root_cause,
                true,
            )
            .await;
            return Err(e);
        }
    };

    // Respect explicit Short flag from import; otherwise auto-detect via configured thresholds.
    let is_short = if ep.is_short {
        true
    } else if cfg.editing.auto_detect_shorts {
        let detected = detect_is_short(
            &probe,
            cfg.editing.short_max_duration_secs,
            cfg.editing.short_require_vertical,
        );
        if detected != ep.is_short {
            let _ = db.episodes().update_short_flag(&episode_id, detected);
        }
        detected
    } else {
        false
    };

    let tmp_dir = data_dir.join("tmp").join(&episode_id);
    let _ = std::fs::create_dir_all(&tmp_dir);

    let api_key = secrets.get("ai_api_key").ok().flatten();
    let overrides = ep.processing_overrides.clone().unwrap_or_default();

    // Optional lightweight audio extraction for multimodal AI (Gemini audio inlineData).
    let effective_edit_preset = if overrides.upload_mode == UploadProcessingMode::Ready {
        EditingPreset::None
    } else if is_short {
        cfg.editing
            .short_editing_preset
            .unwrap_or_else(|| game.editing_preset_override.unwrap_or(cfg.editing.preset))
    } else {
        game.editing_preset_override.unwrap_or(cfg.editing.preset)
    };

    let need_audio = use_ai
        && (cfg.ai.analyze_audio || effective_edit_preset == EditingPreset::AiDirected);
    let audio_path = if need_audio {
        let out_mp3 = tmp_dir.join("audio.mp3");
        match extract_ai_audio(&source_path, &out_mp3, probe.duration_secs, MAX_AI_AUDIO_BYTES).await {
            Ok(p) => Some(p),
            Err(e) => {
                tracing::warn!(
                    module = "ffmpeg",
                    episode_id = %episode_id,
                    "Extração de áudio opcional ignorada: {}",
                    e.root_cause
                );
                None
            }
        }
    } else {
        None
    };

    // Optional video editing step (Basic / Polished / AiDirected).
    let mut working_video = source_path.clone();
    if effective_edit_preset != EditingPreset::None {
        let _ = db
            .episodes()
            .update_state(&episode_id, EpisodeState::Processing, Some("editing"));

        let ai_plan = if use_ai && effective_edit_preset == EditingPreset::AiDirected {
            let silences = detect_silences(
                &source_path,
                cfg.editing.silence_noise_db,
                cfg.editing.min_silence_secs,
            )
            .await;
            let plan_req = AiEditPlanRequest {
                system_prompt: cfg.editing.edit_system_prompt.clone(),
                duration_secs: probe.duration_secs,
                silences,
                user_context: ep.user_context.clone(),
                is_short,
                audio_path: audio_path.clone(),
                frame_paths: vec![],
            };
            match generate_edit_plan(&cfg.ai, api_key.clone(), plan_req).await {
                Ok(plan) => {
                    if let Ok(json_str) = serde_json::to_string(&plan) {
                        let _ = db.episodes().save_edit_plan(&episode_id, &json_str);
                    }
                    Some(plan)
                }
                Err(e) => {
                    tracing::warn!(
                        module = "ai",
                        episode_id = %episode_id,
                        "Plano de edição IA falhou ({}); usando modo Polida local.",
                        e.root_cause
                    );
                    None
                }
            }
        } else {
            None
        };

        let edited_out = pending_video_path(&data_dir, &episode_id);
        match apply_video_editing(
            &source_path,
            &edited_out,
            &probe,
            &cfg.editing,
            effective_edit_preset,
            ai_plan.as_ref(),
            is_short,
        )
        .await
        {
            Ok(outcome) if outcome.edited => {
                working_video = outcome.output_path;
                if let Ok(p) = probe_video(&working_video).await {
                    probe = p;
                }
                tracing::info!(
                    module = "ffmpeg",
                    episode_id = %episode_id,
                    "Edição aplicada ({} trecho(s) mantido(s)).",
                    outcome.segments_kept
                );
            }
            Ok(_) => {}
            Err(e) => {
                tracing::warn!(
                    module = "ffmpeg",
                    episode_id = %episode_id,
                    "Edição automática falhou ({}); prosseguindo com vídeo original.",
                    e.root_cause
                );
            }
        }
    }

    let _ = db
        .episodes()
        .update_state(&episode_id, EpisodeState::Processing, Some("extracting_frames"));

    let frames_dir = tmp_dir.join("frames");
    let frames = extract_frames(
        &working_video,
        probe.duration_secs,
        &frames_dir,
        cfg.ai.frame_count.clamp(1, 30),
    )
    .await?;

    let (metadata, provider_used) = if use_ai {
        let _ = db
            .episodes()
            .update_state(&episode_id, EpisodeState::Processing, Some("ai_generating"));

        let provider = build_provider(&cfg.ai, api_key.clone());
        let recent_memory = db
            .episodes()
            .last_completed_memory(game.id, cfg.ai.memory_episodes_count as usize)
            .unwrap_or_default();

        let req = AiGenerateRequest {
            system_prompt: cfg.ai.system_prompt.clone(),
            game_name: game.name.clone(),
            episode_number: ep.episode_number,
            duration_secs: probe.duration_secs.round() as u64,
            custom_prompt: game.custom_ai_prompt.clone(),
            recent_memory,
            frame_paths: frames.iter().map(|f| f.path.clone()).collect(),
            frame_labels: frames.iter().map(|f| f.timestamp_label.clone()).collect(),
            audio_path: audio_path.clone(),
            user_context: ep.user_context.clone(),
            is_short,
        };

        let mut resp = match generate_with_retry(provider.as_ref(), req, 2).await {
            Ok(r) => r,
            Err(e) => {
                let _ = db.episodes().mark_failed(&episode_id, &e);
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
                    "SeshReel — Falha na IA",
                    &e.root_cause,
                    true,
                )
                .await;
                return Err(e);
            }
        };
        if let Some(custom_title) = overrides
            .custom_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            resp.title = custom_title.to_string();
        }
        (resp, provider.name().to_string())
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
                format!("Gravação de {} (episódio #{:02}).", game.name, ep.episode_number)
            });
        let fallback = AiGenerateResponse {
            title,
            description,
            chapters: vec![],
            tags: vec![game.slug.clone()],
            memory_summary: format!("Sessão #{:02} concluída sem IA.", ep.episode_number),
            thumbnail_frame_index: frames.len() / 2,
            thumbnail_headline: Some(game.name.to_uppercase()),
        };
        (fallback, "manual".to_string())
    };

    // Thumbnail generation (Clean / Episode / Editorial / AiGenerated with local fallback)
    let _ = db
        .episodes()
        .update_state(&episode_id, EpisodeState::Processing, Some("rendering_thumbnail"));

    let effective_thumb_style = if is_short {
        cfg.editing
            .short_thumbnail_style
            .unwrap_or_else(|| game.thumbnail_style_override.unwrap_or(cfg.thumbnail.style))
    } else {
        game.thumbnail_style_override.unwrap_or(cfg.thumbnail.style)
    };

    let thumb_idx = metadata
        .thumbnail_frame_index
        .min(frames.len().saturating_sub(1));
    let thumb_out = tmp_dir.join("thumbnail.png");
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
        match generate_ai_thumbnail(
            &cfg.ai,
            &cfg.thumbnail,
            api_key.as_deref(),
            &frames[thumb_idx].path,
            &metadata.title,
            headline.as_deref().unwrap_or(""),
            &thumb_out,
        )
        .await
        {
            Ok(()) => true,
            Err(e) => {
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
                render_thumbnail_with_options(&frames[thumb_idx].path, &thumb_out, &opts).is_ok()
            }
        }
    } else {
        let opts = ThumbnailRenderOptions::from_config(
            &cfg.thumbnail,
            Some(effective_thumb_style),
            ep.episode_number,
            headline,
        );
        render_thumbnail_with_options(&frames[thumb_idx].path, &thumb_out, &opts).is_ok()
    };

    let thumb_opt = if thumb_ok && thumb_out.exists() {
        Some(thumb_out.as_path())
    } else {
        None
    };

    let _ = db.episodes().save_ai_metadata(
        &episode_id,
        &provider_used,
        &metadata,
        thumb_opt.and_then(|p| p.to_str()),
    );

    let should_review = overrides
        .review_before_publish
        .unwrap_or(cfg.rules.review_before_publish && use_ai);
    if should_review {
        let meta_path = pending_metadata_path(&data_dir, &episode_id);
        if let Some(parent) = meta_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json_str) = serde_json::to_string_pretty(&metadata) {
            let _ = std::fs::write(&meta_path, json_str);
        }
        let _ = db
            .episodes()
            .update_state(&episode_id, EpisodeState::Processing, Some("awaiting_review"));
        tracing::info!(
            module = "system",
            episode_id = %episode_id,
            "Episódio pronto para revisão antes de publicar: {}",
            metadata.title
        );
        notify_event(
            &cfg.notifications,
            secrets.as_ref(),
            "SeshReel — Revisão pendente",
            &metadata.title,
            false,
        )
        .await;
        return Ok(());
    }

    finalize_publish(
        &db,
        secrets.as_ref(),
        &cfg,
        &data_dir,
        &episode_id,
        &game,
        ep.episode_number,
        &working_video,
        &source_path,
        thumb_opt,
        &metadata,
        probe.duration_secs.round() as i64,
        probe.size_bytes as i64,
        is_short,
        ep.destination,
        overrides.privacy_override,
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
) -> Result<(), AppError> {
    let ep = db.episodes().get(&episode_id)?.ok_or_else(|| {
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
    let cfg = db.settings().load_config().unwrap_or_default();
    let source_path = PathBuf::from(&ep.source_file_path);
    let edited = pending_video_path(&data_dir, &episode_id);
    let working_video = if edited.exists() {
        edited
    } else {
        source_path.clone()
    };
    let probe = probe_video(&working_video).await?;

    let meta_path = pending_metadata_path(&data_dir, &episode_id);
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

    let thumb_path = data_dir.join("tmp").join(&episode_id).join("thumbnail.png");
    let thumb_opt = if thumb_path.exists() {
        Some(thumb_path.as_path())
    } else {
        None
    };

    let _ = db.episodes().save_ai_metadata(
        &episode_id,
        "reviewed",
        &metadata,
        thumb_opt.and_then(|p| p.to_str()),
    );

    let overrides = ep.processing_overrides.clone().unwrap_or_default();
    finalize_publish(
        &db,
        secrets.as_ref(),
        &cfg,
        &data_dir,
        &episode_id,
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
) -> Result<(), AppError> {
    match effective_dest {
        DestinationMode::Local => {
            finalize_local_publish(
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
            )
            .await
        }
        DestinationMode::Youtube => {
            finalize_youtube_publish(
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
            )
            .await
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn finalize_local_publish(
    db: &Database,
    secrets: &dyn SecretStore,
    cfg: &AppConfig,
    data_dir: &Path,
    episode_id: &str,
    game: &seshreel_core::Game,
    episode_number: i64,
    video_path: &Path,
    thumb_opt: Option<&Path>,
    metadata: &AiGenerateResponse,
    duration_secs: i64,
    size_bytes: i64,
) -> Result<(), AppError> {
    let out_dir = resolve_output_dir(cfg, data_dir);
    let published = publish_local(
        &out_dir,
        &cfg.destination.local_filename_template,
        game,
        episode_number,
        video_path,
        thumb_opt,
        metadata,
    )?;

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

#[allow(clippy::too_many_arguments)]
async fn finalize_youtube_publish(
    db: &Database,
    secrets: &dyn SecretStore,
    cfg: &AppConfig,
    data_dir: &Path,
    episode_id: &str,
    game: &seshreel_core::Game,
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
        AppError::new(ErrorModule::Youtube, "yt_creds_corrupt", e.to_string(), "Salve o client_secret.json novamente.")
    })?;
    let mut tokens: YoutubeOAuthTokens = serde_json::from_str(&tokens_json).map_err(|e| {
        AppError::new(ErrorModule::Youtube, "yt_tokens_corrupt", e.to_string(), "Reconecte sua conta Google.")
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
    let video_id = match yt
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
        .await
    {
        Ok(id) => id,
        Err(e) => {
            let _ = db.episodes().mark_failed(episode_id, &e);
            notify_event(
                &cfg.notifications,
                secrets,
                "SeshReel — Falha no upload YouTube",
                &e.root_cause,
                true,
            )
            .await;
            return Err(e);
        }
    };

    let _ = db
        .quota()
        .record_usage(&today, Some(episode_id), "videos.insert", YOUTUBE_VIDEO_UPLOAD_COST as i64);

    if let Some(thumb) = thumb_opt {
        match yt.set_thumbnail(&tokens.access_token, &video_id, thumb).await {
            Ok(()) => {
                let _ = db
                    .quota()
                    .record_usage(&today, Some(episode_id), "thumbnails.set", YOUTUBE_THUMB_COST);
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
            match yt.ensure_playlist(&tokens.access_token, &game.name, privacy).await {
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
            && let Ok(item_id) = yt.add_to_playlist(&tokens.access_token, &pid, &video_id).await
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
