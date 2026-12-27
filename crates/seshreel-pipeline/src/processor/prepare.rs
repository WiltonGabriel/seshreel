use super::{
    MAX_AI_AUDIO_BYTES, ensure_not_discarded, pending_video_path, record_ai_outcome,
    wait_if_user_paused,
};
use crate::coordinator::progress::ProcessingRegistry;
use crate::notifications::notify_event;
use seshreel_ai::{format_srt, generate_edit_plan_with_usage, transcribe_audio_to_cues_with_usage};
use seshreel_core::{
    AiEditPlanRequest, AppConfig, AppError, AppMode, EditingPreset, Episode,
    EpisodeProcessingOverrides, EpisodeState, Game, SecretStore, UploadProcessingMode,
};
use seshreel_db::Database;
use seshreel_media::{
    ExtractedFrame, FfmpegRunHooks, VideoProbe, apply_video_editing_with_freezes_and_hooks,
    burn_subtitles_into_video_with_hooks, detect_afk_freezes, detect_is_short, detect_silences,
    extract_ai_audio, extract_frames, probe_video,
};
use seshreel_watcher::check_smart_pause;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub(crate) struct PreparedMedia {
    pub working_video: PathBuf,
    pub probe: VideoProbe,
    pub is_short: bool,
    pub frames: Vec<ExtractedFrame>,
    pub audio_path: Option<PathBuf>,
    pub tmp_dir: PathBuf,
    pub all_static_frozen: bool,
    pub ai_skip_recommended: bool,
    pub ai_skip_reason: Option<String>,
}

async fn build_hooks(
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

fn spawn_mid_edit_game_pause_guard(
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

#[allow(clippy::too_many_arguments)]
pub(crate) async fn prepare_episode_media(
    db: &Database,
    secrets: &dyn SecretStore,
    cfg: &AppConfig,
    data_dir: &Path,
    episode_id: &str,
    ep: &Episode,
    game: &Game,
    source_path: &Path,
    overrides: &EpisodeProcessingOverrides,
    api_key: Option<String>,
    use_ai: bool,
    registry: Option<&ProcessingRegistry>,
    is_game_recording: bool,
) -> Result<PreparedMedia, AppError> {
    // Smart pause before heavy FFmpeg/AI work (skip game pause in Creator-only mode).
    if cfg.mode != AppMode::Creator
        && (cfg.rules.smart_pause_on_game || cfg.rules.smart_pause_cpu_threshold > 0)
    {
        loop {
            let games = db.games().list().unwrap_or_default();
            let recording_active = db
                .sessions()
                .find_recording_sessions()
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            let rules_c = cfg.rules.clone();
            let status = tokio::task::spawn_blocking(move || {
                check_smart_pause(&rules_c, &games, recording_active)
            })
            .await
            .unwrap_or_default();
            if !status.paused {
                break;
            }
            ensure_not_discarded(db, registry, episode_id).await?;
            let _ = db
                .episodes()
                .update_state(episode_id, EpisodeState::Processing, Some("paused_smart"));
            if let Some(reg) = registry {
                reg.update_progress(episode_id, |p| {
                    p.stage = "paused_smart".to_string();
                    p.paused_by_game = true;
                })
                .await;
                let mut cancel_rx = reg.cancel_receiver(episode_id).await;
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(5)) => {}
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
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }

    ensure_not_discarded(db, registry, episode_id).await?;
    wait_if_user_paused(db, registry, episode_id, EpisodeState::Processing, "probing").await?;

    let _ = db
        .episodes()
        .update_state(episode_id, EpisodeState::Processing, Some("probing"));

    let mut probe = probe_video(source_path).await?;
    ensure_not_discarded(db, registry, episode_id).await?;
    let _ = db
        .episodes()
        .update_media_info(episode_id, probe.duration_secs.round() as i64, probe.size_bytes as i64);

    let is_short = if ep.is_short {
        true
    } else if cfg.editing.auto_detect_shorts {
        let detected = detect_is_short(
            &probe,
            cfg.editing.short_max_duration_secs,
            cfg.editing.short_require_vertical,
        );
        if detected != ep.is_short {
            let _ = db.episodes().update_short_flag(episode_id, detected);
        }
        detected
    } else {
        false
    };

    let tmp_dir = data_dir.join("tmp").join(episode_id);
    let _ = std::fs::create_dir_all(&tmp_dir);

    let effective_edit_preset = if overrides.upload_mode == UploadProcessingMode::Ready {
        EditingPreset::None
    } else if let Some(ep_override) = overrides.editing_preset_override {
        ep_override
    } else if is_short {
        cfg.editing
            .short_editing_preset
            .unwrap_or_else(|| game.editing_preset_override.unwrap_or(cfg.editing.preset))
    } else if let Some(game_override) = game.editing_preset_override {
        game_override
    } else if is_game_recording && let Some(global_game_preset) = cfg.editing.game_editing_preset {
        global_game_preset
    } else {
        cfg.editing.preset
    };

    let mut working_video = source_path.to_path_buf();
    let mut edited_audio_hint: Option<PathBuf> = None;
    let mut all_static_frozen = false;
    let mut ai_skip_recommended = false;
    let mut ai_skip_reason: Option<String> = None;

    if effective_edit_preset != EditingPreset::None {
        wait_if_user_paused(db, registry, episode_id, EpisodeState::Processing, "editing").await?;
        let _ = db
            .episodes()
            .update_state(episode_id, EpisodeState::Processing, Some("editing"));

        if cfg.rules.notify_on_edit_start {
            notify_event(
                &cfg.notifications,
                secrets,
                "SeshReel — Iniciando edição",
                &format!(
                    "Editando {} #{:02} ({}).",
                    game.name,
                    ep.episode_number,
                    effective_edit_preset.as_str()
                ),
                false,
            )
            .await;
        }

        // Extract pre-edit audio only if AI-directed editing needs it.
        let edit_plan_audio = if use_ai && effective_edit_preset == EditingPreset::AiDirected {
            let out_mp3 = tmp_dir.join("audio_pre_edit.mp3");
            extract_ai_audio(source_path, &out_mp3, probe.duration_secs, MAX_AI_AUDIO_BYTES)
                .await
                .ok()
        } else {
            None
        };

        let mut precomputed_freezes: Option<Vec<(f64, f64)>> = None;
        let ai_plan = if use_ai && effective_edit_preset == EditingPreset::AiDirected {
            let hooks_for_scan = build_hooks(registry, episode_id, "editing").await;
            let silences = detect_silences(
                source_path,
                cfg.editing.silence_noise_db,
                cfg.editing.min_silence_secs,
            )
            .await;
            let freezes = if cfg.editing.cut_afk_freeze
                && probe.duration_secs > cfg.editing.afk_min_secs.max(10) as f64
            {
                let f = detect_afk_freezes(
                    source_path,
                    cfg.editing.afk_min_secs,
                    probe.duration_secs,
                    hooks_for_scan.as_ref(),
                )
                .await;
                precomputed_freezes = Some(f.clone());
                f
            } else {
                Vec::new()
            };

            let edit_frames_dir = tmp_dir.join("edit_frames");
            let edit_frames = extract_frames(
                source_path,
                probe.duration_secs,
                &edit_frames_dir,
                cfg.ai.frame_count.clamp(1, 10),
            )
            .await
            .unwrap_or_default();

            let plan_req = AiEditPlanRequest {
                system_prompt: cfg.editing.edit_system_prompt.clone(),
                duration_secs: probe.duration_secs,
                silences,
                freezes,
                user_context: ep.user_context.clone(),
                is_short,
                audio_path: edit_plan_audio.clone(),
                frame_paths: edit_frames.iter().map(|f| f.path.clone()).collect(),
                frame_labels: edit_frames.iter().map(|f| f.timestamp_label.clone()).collect(),
            };
            match generate_edit_plan_with_usage(&cfg.ai, api_key.clone(), plan_req).await {
                Ok((plan, usage)) => {
                    record_ai_outcome(db, cfg, episode_id, "edit_plan", Some(&usage), None);
                    if plan.skip_recommended {
                        ai_skip_recommended = true;
                        ai_skip_reason = plan.skip_reason.clone();
                    }
                    if let Ok(json_str) = serde_json::to_string(&plan) {
                        let _ = db.episodes().save_edit_plan(episode_id, &json_str);
                    }
                    Some(plan)
                }
                Err(e) => {
                    record_ai_outcome(db, cfg, episode_id, "edit_plan", None, Some(&e));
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

        ensure_not_discarded(db, registry, episode_id).await?;
        wait_if_user_paused(db, registry, episode_id, EpisodeState::Processing, "editing").await?;

        let hooks = build_hooks(registry, episode_id, "editing").await;
        let pause_guard = spawn_mid_edit_game_pause_guard(db, cfg, registry, episode_id);
        let edited_out = pending_video_path(data_dir, episode_id);
        let edit_res = apply_video_editing_with_freezes_and_hooks(
            source_path,
            &edited_out,
            &probe,
            &cfg.editing,
            effective_edit_preset,
            ai_plan.as_ref(),
            is_short,
            precomputed_freezes.as_deref(),
            hooks.as_ref(),
        )
        .await;
        if let Some(h) = pause_guard {
            h.abort();
        }
        if let Some(reg) = registry {
            reg.clear_pid(episode_id).await;
        }

        match edit_res {
            Ok(outcome) if outcome.all_static_frozen => {
                all_static_frozen = true;
                if let Some(reg) = registry {
                    let enc = outcome.encoder_used;
                    reg.update_progress(episode_id, |p| p.encoder = Some(enc)).await;
                }
                edited_audio_hint = edit_plan_audio;
            }
            Ok(outcome) if outcome.edited => {
                working_video = outcome.output_path;
                if let Some(reg) = registry {
                    let enc = outcome.encoder_used.clone();
                    reg.update_progress(episode_id, |p| {
                        p.encoder = Some(enc);
                        p.percent = 100.0;
                    })
                    .await;
                }
                if let Ok(p) = probe_video(&working_video).await {
                    probe = p;
                }
                tracing::info!(
                    module = "ffmpeg",
                    episode_id = %episode_id,
                    "Edição aplicada ({} trecho(s), encoder: {}).",
                    outcome.segments_kept,
                    outcome.encoder_used
                );
            }
            Ok(outcome) => {
                if let Some(reg) = registry {
                    let enc = outcome.encoder_used;
                    reg.update_progress(episode_id, |p| p.encoder = Some(enc)).await;
                }
                edited_audio_hint = edit_plan_audio;
            }
            Err(e) => {
                // Check discard BEFORE skip_edit/ffmpeg_cancelled so a cancel is never treated as "skip edit".
                ensure_not_discarded(db, registry, episode_id).await?;
                let skipped = if let Some(reg) = registry {
                    reg.is_skip_edit(episode_id).await
                } else {
                    false
                };
                edited_audio_hint = edit_plan_audio;
                if skipped || e.code == "ffmpeg_cancelled" {
                    let _ = std::fs::remove_file(&edited_out);
                    tracing::info!(
                        module = "ffmpeg",
                        episode_id = %episode_id,
                        "Edição pulada pelo usuário — prosseguindo com vídeo original."
                    );
                    if let Some(reg) = registry {
                        reg.push_log(
                            episode_id,
                            "Edição pulada pelo usuário — usando vídeo original.".to_string(),
                        )
                        .await;
                    }
                } else {
                    tracing::warn!(
                        module = "ffmpeg",
                        episode_id = %episode_id,
                        "Edição automática falhou ({}); prosseguindo com vídeo original.",
                        e.root_cause
                    );
                }
            }
        }
    }

    // Extract metadata audio from `working_video` (post-edit) so chapter timestamps match frames!
    ensure_not_discarded(db, registry, episode_id).await?;
    let audio_path = if use_ai && cfg.ai.analyze_audio {
        if let Some(reuse) = edited_audio_hint {
            Some(reuse)
        } else {
            let out_mp3 = tmp_dir.join("audio.mp3");
            match extract_ai_audio(&working_video, &out_mp3, probe.duration_secs, MAX_AI_AUDIO_BYTES)
                .await
            {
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
        }
    } else {
        None
    };

    // Optional AI audio transcription & burned-in subtitles (always falls back cleanly on error).
    if cfg.editing.subtitles_enabled
        && use_ai
        && overrides.upload_mode != UploadProcessingMode::Ready
    {
        let _ = db
            .episodes()
            .update_state(episode_id, EpisodeState::Processing, Some("subtitling"));

        let sub_audio = match audio_path.clone() {
            Some(p) => Some(p),
            None => {
                let out_mp3 = tmp_dir.join("audio_subtitles.mp3");
                extract_ai_audio(&working_video, &out_mp3, probe.duration_secs, MAX_AI_AUDIO_BYTES)
                    .await
                    .ok()
            }
        };

        if let Some(sub_audio_path) = sub_audio {
            ensure_not_discarded(db, registry, episode_id).await?;
            wait_if_user_paused(db, registry, episode_id, EpisodeState::Processing, "subtitling").await?;
            match transcribe_audio_to_cues_with_usage(&cfg.ai, api_key.clone(), &sub_audio_path, probe.duration_secs).await {
                Ok((cues, usage)) if !cues.is_empty() => {
                    record_ai_outcome(db, cfg, episode_id, "subtitles", Some(&usage), None);
                    ensure_not_discarded(db, registry, episode_id).await?;
                    let cue_count = cues.len();
                    let srt_path = tmp_dir.join("subtitles.srt");
                    let srt_text = format_srt(&cues);
                    if tokio::fs::write(&srt_path, srt_text).await.is_ok() {
                        let subtitled_out = tmp_dir.join("video_subtitled.mp4");
                        let hooks = build_hooks(registry, episode_id, "subtitling").await;
                        let pause_guard =
                            spawn_mid_edit_game_pause_guard(db, cfg, registry, episode_id);
                        let sub_res = burn_subtitles_into_video_with_hooks(
                            &working_video,
                            &srt_path,
                            &subtitled_out,
                            is_short,
                            probe.duration_secs,
                            cfg.editing.max_cpu_threads,
                            hooks.as_ref(),
                        )
                        .await;
                        if let Some(h) = pause_guard {
                            h.abort();
                        }
                        if let Some(reg) = registry {
                            reg.clear_pid(episode_id).await;
                        }
                        match sub_res {
                            Ok(out_path) => {
                                working_video = out_path;
                                if let Ok(p) = probe_video(&working_video).await {
                                    probe = p;
                                }
                                tracing::info!(
                                    module = "ffmpeg",
                                    episode_id = %episode_id,
                                    "Legendas geradas e aplicadas no vídeo ({cue_count} trechos)."
                                );
                            }
                            Err(e) => {
                                ensure_not_discarded(db, registry, episode_id).await?;
                                tracing::warn!(
                                    module = "ffmpeg",
                                    episode_id = %episode_id,
                                    "Queima de legendas ignorada ({}); mantendo vídeo sem legendas.",
                                    e.root_cause
                                );
                            }
                        }
                    }
                }
                Ok((_, usage)) => {
                    record_ai_outcome(db, cfg, episode_id, "subtitles", Some(&usage), None);
                    tracing::info!(
                        module = "ai",
                        episode_id = %episode_id,
                        "Nenhuma fala detectada para legendas; mantendo vídeo sem legendas."
                    );
                }
                Err(e) => {
                    record_ai_outcome(db, cfg, episode_id, "subtitles", None, Some(&e));
                    tracing::warn!(
                        module = "ai",
                        episode_id = %episode_id,
                        "Transcrição de legendas ignorada ({}); mantendo vídeo sem legendas.",
                        e.root_cause
                    );
                }
            }
        } else {
            tracing::warn!(
                module = "ffmpeg",
                episode_id = %episode_id,
                "Áudio indisponível para transcrição de legendas; mantendo vídeo sem legendas."
            );
        }
    }

    ensure_not_discarded(db, registry, episode_id).await?;
    wait_if_user_paused(
        db,
        registry,
        episode_id,
        EpisodeState::Processing,
        "extracting_frames",
    )
    .await?;

    let _ = db
        .episodes()
        .update_state(episode_id, EpisodeState::Processing, Some("extracting_frames"));
    if let Some(reg) = registry {
        reg.update_progress(episode_id, |p| {
            p.stage = "extracting_frames".to_string();
            p.speed = None;
            p.fps = None;
            p.eta_secs = None;
        })
        .await;
    }

    let frames_dir = tmp_dir.join("frames");
    let frames = extract_frames(
        &working_video,
        probe.duration_secs,
        &frames_dir,
        cfg.ai.frame_count.clamp(1, 30),
    )
    .await?;

    ensure_not_discarded(db, registry, episode_id).await?;

    Ok(PreparedMedia {
        working_video,
        probe,
        is_short,
        frames,
        audio_path,
        tmp_dir,
        all_static_frozen,
        ai_skip_recommended,
        ai_skip_reason,
    })
}
