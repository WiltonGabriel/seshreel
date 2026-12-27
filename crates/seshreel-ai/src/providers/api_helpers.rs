use serde_json::Value;
use seshreel_core::{AiUsageMetrics, AppError, ErrorModule};

pub(crate) fn estimate_tokens(text: &str) -> u64 {
    (text.chars().count() as u64).div_ceil(4)
}

pub(crate) fn map_http_status(code: u16, body: &str) -> AppError {
    let snippet: String = body.chars().take(180).collect();
    match code {
        401 | 403 => AppError::new(
            ErrorModule::Ai,
            "ai_invalid_key",
            format!("Chave de API rejeitada (HTTP {code}): {snippet}"),
            "Verifique e salve novamente sua chave de API em Ajustes > IA.",
        ),
        404 => AppError::new(
            ErrorModule::Ai,
            "ai_model_not_found",
            format!("Modelo ou endpoint não encontrado (HTTP 404): {snippet}"),
            "Confirme o nome do modelo (ex: gemini-2.5-flash) e a URL base.",
        ),
        429 => AppError::new(
            ErrorModule::Ai,
            "ai_rate_limited",
            format!("Limite de requisições atingido (HTTP 429): {snippet}"),
            "Aguarde alguns instantes ou verifique a cota da sua conta de IA.",
        ),
        _ => AppError::new(
            ErrorModule::Ai,
            "ai_http_error",
            format!("Erro HTTP {code} da API de IA: {snippet}"),
            "Verifique o status do provedor de IA e tente novamente.",
        ),
    }
}

pub(crate) fn parse_gemini_usage(
    json: &Value,
    system_prompt: &str,
    user_prompt: &str,
    raw_text: &str,
) -> AiUsageMetrics {
    if let Some(meta) = json.get("usageMetadata") {
        let input_tokens = meta["promptTokenCount"].as_u64().unwrap_or(0);
        let output_tokens = meta["candidatesTokenCount"]
            .as_u64()
            .unwrap_or(0)
            .saturating_add(meta["thoughtsTokenCount"].as_u64().unwrap_or(0));
        let total_tokens = meta["totalTokenCount"]
            .as_u64()
            .unwrap_or_else(|| input_tokens.saturating_add(output_tokens));
        AiUsageMetrics {
            input_tokens,
            output_tokens,
            total_tokens,
            is_estimated: false,
        }
    } else {
        let input_tokens = estimate_tokens(system_prompt) + estimate_tokens(user_prompt);
        let output_tokens = estimate_tokens(raw_text);
        AiUsageMetrics {
            input_tokens,
            output_tokens,
            total_tokens: input_tokens + output_tokens,
            is_estimated: true,
        }
    }
}

pub(crate) fn parse_openai_usage(
    json: &Value,
    system_prompt: &str,
    user_prompt: &str,
    raw_text: &str,
) -> AiUsageMetrics {
    if let Some(u) = json.get("usage") {
        let input_tokens = u["prompt_tokens"].as_u64().unwrap_or(0);
        let output_tokens = u["completion_tokens"].as_u64().unwrap_or(0);
        let total_tokens = u["total_tokens"]
            .as_u64()
            .unwrap_or_else(|| input_tokens.saturating_add(output_tokens));
        AiUsageMetrics {
            input_tokens,
            output_tokens,
            total_tokens,
            is_estimated: false,
        }
    } else {
        let input_tokens = estimate_tokens(system_prompt) + estimate_tokens(user_prompt);
        let output_tokens = estimate_tokens(raw_text);
        AiUsageMetrics {
            input_tokens,
            output_tokens,
            total_tokens: input_tokens + output_tokens,
            is_estimated: true,
        }
    }
}
