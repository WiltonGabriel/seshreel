pub mod edit_plan;
pub mod image_gen;
pub mod parser;
pub mod prompt;
pub mod providers;
pub mod transcribe;

pub use edit_plan::{generate_edit_plan, parse_edit_plan};
pub use image_gen::generate_ai_thumbnail;
pub use parser::parse_ai_response;
pub use prompt::build_user_prompt;
pub use providers::{ApiAiProvider, CliAiProvider, api as api_provider, cli as cli_provider};
pub use transcribe::{SubtitleCue, format_srt, parse_subtitle_cues, transcribe_audio_to_cues};

use seshreel_core::{
    AiConfig, AiGenerateRequest, AiGenerateResponse, AiProvider, AiProviderKind, AppError,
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

/// Calls the configured AI provider with exponential backoff retries.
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
                last_err = Some(err);
                if attempt < max_retries {
                    let wait = Duration::from_secs(2u64.pow(attempt));
                    tokio::time::sleep(wait).await;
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
