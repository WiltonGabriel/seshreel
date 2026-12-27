pub mod edit_plan;
pub mod image_gen;
pub mod parser;
pub mod prompt;
pub mod providers;
pub mod transcribe;

pub use edit_plan::{generate_edit_plan, generate_edit_plan_with_usage, parse_edit_plan};
pub use image_gen::{generate_ai_thumbnail, generate_ai_thumbnail_with_usage};
pub use parser::parse_ai_response;
pub use prompt::build_user_prompt;
pub use providers::{ApiAiProvider, CliAiProvider, api as api_provider, cli as cli_provider};
pub use transcribe::{
    SubtitleCue, format_srt, parse_subtitle_cues, transcribe_audio_to_cues,
    transcribe_audio_to_cues_with_usage,
};

use seshreel_core::{
    AiConfig, AiGenerateRequest, AiGenerateResponse, AiProvider, AiProviderKind, AiUsageMetrics,
    AppError,
};
use std::time::Duration;

pub fn build_provider(cfg: &AiConfig, api_key: Option<String>) -> Box<dyn AiProvider> {
    match cfg.provider {
        AiProviderKind::Cli => Box::new(CliAiProvider::new(
            cfg.cli_command.clone(),
            cfg.cli_timeout_secs,
        )),
        AiProviderKind::Api => Box::new(ApiAiProvider::new(
            cfg.api_provider_preset.clone(),
            cfg.api_base_url.clone(),
            cfg.api_model.clone(),
            api_key,
        )),
    }
}

/// Returns `false` for permanent configuration/auth errors that retrying cannot fix.
pub fn is_retryable_ai_error(err: &AppError) -> bool {
    !matches!(
        err.code.as_str(),
        "ai_invalid_key"
            | "ai_api_key_missing"
            | "ai_model_not_found"
            | "ai_cli_not_installed"
            | "ai_cli_not_logged_in"
            | "ai_cli_invalid_args"
            | "ai_cli_empty"
    )
}

fn retry_wait_for(err: &AppError, attempt: u32) -> Duration {
    if matches!(err.code.as_str(), "ai_rate_limited" | "ai_http_error") {
        Duration::from_secs(3u64.saturating_mul(2u64.pow(attempt)).min(24))
    } else {
        Duration::from_secs(2u64.pow(attempt))
    }
}

/// Calls the configured AI provider with smart backoff retries (skipping permanent errors).
pub async fn generate_with_retry(
    provider: &dyn AiProvider,
    req: AiGenerateRequest,
    max_retries: u32,
) -> Result<AiGenerateResponse, AppError> {
    let mut last_err = None;
    for attempt in 0..=max_retries {
        match provider.generate_metadata(req.clone()).await {
            Ok(resp) => return Ok(resp),
            Err(err) => {
                tracing::warn!(
                    module = "ai",
                    error_code = %err.code,
                    "Tentativa {}/{} da IA falhou: {}",
                    attempt + 1,
                    max_retries + 1,
                    err.root_cause
                );
                let retryable = is_retryable_ai_error(&err);
                let wait = retry_wait_for(&err, attempt);
                last_err = Some(err);
                if retryable && attempt < max_retries {
                    tokio::time::sleep(wait).await;
                } else {
                    break;
                }
            }
        }
    }
    Err(last_err.unwrap_or_else(|| {
        AppError::new(
            seshreel_core::ErrorModule::Ai,
            "ai_failed",
            "Falha desconhecida ao gerar metadados com IA",
            "Tente novamente ou publique sem IA.",
        )
    }))
}

/// Calls the configured API or CLI provider with smart backoff retries and returns token usage metrics.
pub async fn generate_with_retry_usage(
    cfg: &AiConfig,
    api_key: Option<String>,
    req: AiGenerateRequest,
    max_retries: u32,
) -> Result<(AiGenerateResponse, AiUsageMetrics, String), AppError> {
    let mut last_err = None;
    for attempt in 0..=max_retries {
        let res = match cfg.provider {
            AiProviderKind::Cli => {
                let cli = CliAiProvider::new(cfg.cli_command.clone(), cfg.cli_timeout_secs);
                let name = cli.name().to_string();
                cli.generate_metadata_with_usage(req.clone())
                    .await
                    .map(|(resp, usage)| (resp, usage, name))
            }
            AiProviderKind::Api => {
                let api = ApiAiProvider::new(
                    cfg.api_provider_preset.clone(),
                    cfg.api_base_url.clone(),
                    cfg.api_model.clone(),
                    api_key.clone(),
                );
                let name = api.name().to_string();
                api.generate_metadata_with_usage(req.clone())
                    .await
                    .map(|(resp, usage)| (resp, usage, name))
            }
        };

        match res {
            Ok(ok) => return Ok(ok),
            Err(err) => {
                tracing::warn!(
                    module = "ai",
                    error_code = %err.code,
                    "Tentativa {}/{} da IA falhou: {}",
                    attempt + 1,
                    max_retries + 1,
                    err.root_cause
                );
                let retryable = is_retryable_ai_error(&err);
                let wait = retry_wait_for(&err, attempt);
                last_err = Some(err);
                if retryable && attempt < max_retries {
                    tokio::time::sleep(wait).await;
                } else {
                    break;
                }
            }
        }
    }
    Err(last_err.unwrap_or_else(|| {
        AppError::new(
            seshreel_core::ErrorModule::Ai,
            "ai_failed",
            "Falha desconhecida ao gerar metadados com IA",
            "Tente novamente ou publique sem IA.",
        )
    }))
}
