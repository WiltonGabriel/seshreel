use crate::parser::parse_ai_response;
use crate::prompt::build_user_prompt;
use async_trait::async_trait;
use serde_json::Value;
use seshreel_core::{
    AiGenerateRequest, AiGenerateResponse, AiProvider, AiTestResult, AiUsageMetrics, AppError,
    ErrorModule,
};
use std::io::ErrorKind;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

fn estimate_tokens(text: &str) -> u64 {
    (text.chars().count() as u64).div_ceil(4)
}

/// Extracts optional structured usage metadata if a CLI emits a JSON envelope (e.g. `claude --output-format json`),
/// otherwise estimates token count from prompt and stdout lengths.
fn extract_cli_usage(combined_prompt: &str, stdout: &str) -> (String, AiUsageMetrics) {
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

/// Local CLI driver (`agy -p`, `claude -p`, `codex exec`, or custom command).
/// Runs strictly without shell interpolation and confined to the temporary frames folder.
pub struct CliAiProvider {
    command: String,
    timeout: Duration,
}

impl CliAiProvider {
    pub fn new(command: String, timeout_secs: u64) -> Self {
        Self {
            command,
            timeout: Duration::from_secs(timeout_secs.max(10)),
        }
    }

    fn split_args(&self) -> Result<(String, Vec<String>), AppError> {
        let parts: Vec<String> = self
            .command
            .split_whitespace()
            .map(ToString::to_string)
            .collect();
        if parts.is_empty() {
            return Err(AppError::new(
                ErrorModule::Ai,
                "ai_cli_empty",
                "Comando de IA local não configurado",
                "Informe um comando válido (ex: agy -p, claude -p ou codex exec) em Ajustes > IA.",
            ));
        }
        Ok((parts[0].clone(), parts[1..].to_vec()))
    }

    fn build_invocation(&self, prompt: &str) -> Result<(String, Vec<String>, bool), AppError> {
        let (bin, mut args) = self.split_args()?;
        let pass_as_arg = matches!(
            args.last().map(String::as_str),
            Some("-p" | "--print" | "--prompt" | "exec")
        );
        if pass_as_arg {
            args.push(prompt.to_string());
        }
        Ok((bin, args, !pass_as_arg))
    }

    pub async fn call_raw(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        work_dir: Option<&Path>,
    ) -> Result<(String, AiUsageMetrics), AppError> {
        let combined_prompt = if system_prompt.trim().is_empty() {
            user_prompt.to_string()
        } else {
            format!("{system_prompt}\n\n{user_prompt}")
        };
        let (bin, args, use_stdin) = self.build_invocation(&combined_prompt)?;

        let mut cmd = Command::new(&bin);
        cmd.args(&args)
            .kill_on_drop(true)
            .stdin(if use_stdin { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        if let Some(dir) = work_dir {
            cmd.current_dir(dir);
        }

        let mut child = cmd.spawn().map_err(|e| classify_spawn_error(&bin, &e))?;

        if use_stdin && let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(combined_prompt.as_bytes()).await;
            drop(stdin);
        }

        let output = tokio::time::timeout(self.timeout, child.wait_with_output())
            .await
            .map_err(|_| {
                AppError::new(
                    ErrorModule::Ai,
                    "ai_cli_timeout",
                    format!(
                        "CLI '{bin}' excedeu o tempo limite ({}s) — pode estar aguardando login interativo",
                        self.timeout.as_secs()
                    ),
                    login_hint_for(&bin),
                )
            })?
            .map_err(|e| {
                AppError::new(
                    ErrorModule::Ai,
                    "ai_cli_wait_failed",
                    format!("Erro ao aguardar saída de '{bin}': {e}"),
                    "Verifique os logs do comando local.",
                )
            })?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() {
            return Err(classify_cli_failure(&bin, &stdout, &stderr, output.status.code()));
        }

        Ok(extract_cli_usage(&combined_prompt, &stdout))
    }

    pub async fn generate_metadata_with_usage(
        &self,
        req: AiGenerateRequest,
    ) -> Result<(AiGenerateResponse, AiUsageMetrics), AppError> {
        let work_dir = req.frame_paths.first().and_then(|p| p.parent());
        let (stdout, usage) = self
            .call_raw(&req.system_prompt, &build_user_prompt(&req), work_dir)
            .await?;
        let parsed = parse_ai_response(&stdout, req.frame_paths.len())?;
        Ok((parsed, usage))
    }
}

fn login_hint_for(bin: &str) -> String {
    match bin.trim().to_ascii_lowercase().as_str() {
        "agy" => "Execute 'agy login' (ou abra o terminal e valide 'agy -p OK') para autenticar.".to_string(),
        "claude" => "Execute 'claude login' no terminal para autenticar sua conta Anthropic.".to_string(),
        "codex" => "Execute 'codex login' no terminal para autenticar sua conta OpenAI.".to_string(),
        _ => format!("Execute '{bin}' no terminal para concluir o login ou validar as credenciais."),
    }
}

fn classify_spawn_error(bin: &str, err: &std::io::Error) -> AppError {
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

fn classify_cli_failure(bin: &str, stdout: &str, stderr: &str, exit_code: Option<i32>) -> AppError {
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

    AppError::new(
        ErrorModule::Ai,
        "ai_cli_failed",
        detail,
        login_hint_for(bin),
    )
}

#[async_trait]
impl AiProvider for CliAiProvider {
    fn name(&self) -> &str {
        "cli"
    }

    async fn generate_metadata(&self, req: AiGenerateRequest) -> Result<AiGenerateResponse, AppError> {
        let (resp, _) = self.generate_metadata_with_usage(req).await?;
        Ok(resp)
    }

    async fn test_connection(&self) -> Result<AiTestResult, AppError> {
        let prompt = "Responda apenas: OK";
        let (bin, args, use_stdin) = self.build_invocation(prompt)?;
        let start = Instant::now();
        let mut cmd = Command::new(&bin);
        cmd.args(&args)
            .kill_on_drop(true)
            .stdin(if use_stdin { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|e| classify_spawn_error(&bin, &e))?;

        if use_stdin && let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(prompt.as_bytes()).await;
            drop(stdin);
        }

        let output = tokio::time::timeout(Duration::from_secs(30), child.wait_with_output())
            .await
            .map_err(|_| {
                AppError::new(
                    ErrorModule::Ai,
                    "ai_cli_timeout",
                    format!(
                        "CLI '{bin}' não respondeu em 30s — pode estar aguardando login no terminal"
                    ),
                    login_hint_for(&bin),
                )
            })?
            .map_err(|e| {
                AppError::new(
                    ErrorModule::Ai,
                    "ai_cli_wait_failed",
                    format!("Falha ao testar '{bin}': {e}"),
                    "Verifique as permissões de execução da CLI.",
                )
            })?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() {
            return Err(classify_cli_failure(&bin, &stdout, &stderr, output.status.code()));
        }

        Ok(AiTestResult {
            provider: "cli".to_string(),
            model: self.command.clone(),
            latency_ms: start.elapsed().as_millis() as u64,
            reply_preview: stdout.trim().chars().take(60).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_non_interactive_invocations_for_presets_and_custom() {
        let agy = CliAiProvider::new("agy -p".into(), 30);
        let (bin, args, stdin) = agy.build_invocation("hi").unwrap();
        assert_eq!(bin, "agy");
        assert_eq!(args, vec!["-p", "hi"]);
        assert!(!stdin);

        let claude = CliAiProvider::new("claude -p".into(), 30);
        let (bin, args, stdin) = claude.build_invocation("hi").unwrap();
        assert_eq!(bin, "claude");
        assert_eq!(args, vec!["-p", "hi"]);
        assert!(!stdin);

        let codex = CliAiProvider::new("codex exec".into(), 30);
        let (bin, args, stdin) = codex.build_invocation("hi").unwrap();
        assert_eq!(bin, "codex");
        assert_eq!(args, vec!["exec", "hi"]);
        assert!(!stdin);

        let custom = CliAiProvider::new("my-llm --json".into(), 30);
        let (bin, args, stdin) = custom.build_invocation("hi").unwrap();
        assert_eq!(bin, "my-llm");
        assert_eq!(args, vec!["--json"]);
        assert!(stdin);
    }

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
