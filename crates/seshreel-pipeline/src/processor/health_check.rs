use super::prepare::PreparedMedia;
use crate::coordinator::progress::ProcessingRegistry;
use crate::notifications::notify_event;
use seshreel_core::{
    AppConfig, DestinationMode, Episode, EpisodeProcessingOverrides, SecretStore,
    UploadProcessingMode,
};
use seshreel_media::quick_health_check_video;

#[allow(clippy::too_many_arguments)]
pub(crate) async fn run_pre_upload_health_check(
    secrets: &dyn SecretStore,
    cfg: &AppConfig,
    episode_id: &str,
    ep: &Episode,
    overrides: &EpisodeProcessingOverrides,
    prepared: &PreparedMedia,
    registry: Option<&ProcessingRegistry>,
) -> bool {
    if !cfg.rules.pre_upload_health_check
        || ep.destination != DestinationMode::Youtube
        || overrides.upload_mode == UploadProcessingMode::Ready
    {
        return false;
    }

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
    if problems.is_empty() {
        return false;
    }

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
    true
}
