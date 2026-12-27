use serde_json::Value;
use seshreel_core::{AiUsageMetrics, AppError, ErrorModule};
use std::io::ErrorKind;

pub(crate) fn estimate_tokens(text: &str) -> u64 {
    (text.chars().count() as u64).div_ceil(4)
}

/// Extracts optional structured usage metadata if a CLI emits a JSON envelope (e.g. `claude --output-format json`),
/// otherwise estimates token count from prompt and stdout lengths.
pub(crate) fn extract_cli_usage(combined_prompt: &str, stdout: &str) -> (String, AiUsageMetrics) {
    let trimmed = stdout.trim();
    if let Ok(val) = serde_json::from_str::<Value>(trimmed)
        && let Some(u) = val.get("usage")
    {
        let input_tokens = u["input_tokens"]
            .as_u64()
            .or_else(|| u["prompt_tokens"].as_u64())
            .unwrap_or(0);
        let output_tokens = u["output_tokens"]
            .as_u64()
            .or_else(|| u["completion_tokens"].as_u64())
            .unwrap_or(0);
        let total_tokens = u["total_tokens"]
            .as_u64()
            .unwrap_or_else(|| input_tokens.saturating_add(output_tokens));
        let text = val["result"]
            .as_str()
            .map(ToString::to_string)
            .unwrap_or_else(|| stdout.to_string());
        if total_tokens > 0 {
            return (
                text,
                AiUsageMetrics {
                    input_tokens,
                    output_tokens,
                    total_tokens,
                    is_estimated: false,
                },
            );
        }
    }

    let input_tokens = estimate_tokens(combined_prompt);
    let output_tokens = estimate_tokens(stdout);
    (
        stdout.to_string(),
        AiUsageMetrics {
            input_tokens,
            output_tokens,
            total_tokens: input_tokens.saturating_add(output_tokens),
            is_estimated: true,
        },
    )
}

pub(crate) fn login_hint_for(bin: &str) -> String {
    match bin.trim().to_ascii_lowercase().as_str() {
        "agy" => "Execute 'agy login' (ou abra o terminal e valide 'agy -p OK') para autenticar.".to_string(),
        "claude" => "Execute 'claude login' no terminal para autenticar sua conta Anthropic.".to_string(),
        "codex" => "Execute 'codex login' no terminal para autenticar sua conta OpenAI.".to_string(),
        _ => format!("Execute '{bin}' no terminal para concluir o login ou validar as credenciais."),
    }
}

pub(crate) fn classify_spawn_error(bin: &str, err: &std::io::Error) -> AppError {
    if err.kind() == ErrorKind::NotFound {
        return AppError::new(
            ErrorModule::Ai,
            "ai_cli_not_installed",
            format!("A CLI '{bin}' não está instalada no computador"),
            format!(
                "Instale '{bin}' e confirme que está no PATH do sistema, ou troque para o modo API (Gemini grátis) em Ajustes > IA."
            ),
        );
    }
    AppError::new(
        ErrorModule::Ai,
        "ai_cli_spawn_failed",
        format!("Não foi possível executar '{bin}': {err}"),
        "Verifique as permissões de execução do binário ou troque para o modo API em Ajustes > IA.",
    )
}

pub(crate) fn classify_cli_failure(
    bin: &str,
    stdout: &str,
    stderr: &str,
    exit_code: Option<i32>,
) -> AppError {
    let combined_raw = if !stderr.trim().is_empty() && !stdout.trim().is_empty() {
        format!("{} | {}", stderr.trim(), stdout.trim())
    } else if !stderr.trim().is_empty() {
        stderr.trim().to_string()
    } else {
        stdout.trim().to_string()
    };
    let lower = combined_raw.to_ascii_lowercase();
    let snippet: String = combined_raw.chars().take(220).collect();

    let is_auth = [
        "not logged",
        "login",
        "unauthenticated",
        "unauthorized",
        "401",
        "403",
        "api key",
        "api_key",
        "sign in",
        "authenticate",
        "credentials",
        "no auth",
        "token expired",
    ]
    .iter()
    .any(|kw| lower.contains(kw));

    if is_auth {
        return AppError::new(
            ErrorModule::Ai,
            "ai_cli_not_logged_in",
            format!("A CLI '{bin}' não está autenticada (login pendente ou expirado)"),
            login_hint_for(bin),
        );
    }

    let is_quota = [
        "429",
        "rate limit",
        "quota",
        "billing",
        "credit",
        "insufficient",
        "limit exceeded",
    ]
    .iter()
    .any(|kw| lower.contains(kw));

    if is_quota {
        return AppError::new(
            ErrorModule::Ai,
            "ai_cli_quota_exceeded",
            format!("A conta da CLI '{bin}' atingiu o limite de uso ou cota"),
            "Aguarde a renovação da cota ou alterne para outro provedor em Ajustes > IA.",
        );
    }

    let is_args = [
        "unknown option",
        "unexpected argument",
        "unrecognized",
        "invalid option",
        "usage:",
    ]
    .iter()
    .any(|kw| lower.contains(kw));

    if is_args {
        return AppError::new(
            ErrorModule::Ai,
            "ai_cli_invalid_args",
            format!("Flags inválidas no comando da CLI '{bin}'"),
            "Use um preset válido (ex: agy -p, claude -p ou codex exec) em Ajustes > IA.",
        );
    }

    let code_label = exit_code
        .map(|c| format!("código {c}"))
        .unwrap_or_else(|| "erro".to_string());
    let detail = if snippet.is_empty() {
        format!("CLI '{bin}' finalizou com {code_label}")
    } else {
        format!("CLI '{bin}' falhou ({code_label}): {snippet}")
    };

    AppError::new(ErrorModule::Ai, "ai_cli_failed", detail, login_hint_for(bin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_auth_quota_args_and_stdout_failures() {
        let e_auth = classify_cli_failure("claude", "Error: not logged in. Run login", "", Some(1));
        assert_eq!(e_auth.code, "ai_cli_not_logged_in");
        assert!(e_auth.suggested_action.contains("claude login"));

        let e_codex = classify_cli_failure("codex", "", "401 Unauthorized", Some(1));
        assert_eq!(e_codex.code, "ai_cli_not_logged_in");
        assert!(e_codex.suggested_action.contains("codex login"));

        let e_agy = classify_cli_failure("agy", "", "Please sign in first", Some(1));
        assert_eq!(e_agy.code, "ai_cli_not_logged_in");
        assert!(e_agy.suggested_action.contains("agy login"));

        let e_quota = classify_cli_failure("codex", "", "HTTP 429 rate limit exceeded", Some(1));
        assert_eq!(e_quota.code, "ai_cli_quota_exceeded");

        let e_args = classify_cli_failure("agy", "", "error: unknown option '--foo'", Some(2));
        assert_eq!(e_args.code, "ai_cli_invalid_args");

        let e_gen = classify_cli_failure("mycli", "boom detail on stdout", "", Some(5));
        assert_eq!(e_gen.code, "ai_cli_failed");
        assert!(e_gen.root_cause.contains("boom detail on stdout"));
    }
}
