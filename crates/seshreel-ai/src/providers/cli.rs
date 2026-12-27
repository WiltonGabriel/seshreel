use crate::parser::parse_ai_response;
use crate::prompt::build_user_prompt;
use crate::providers::cli_errors::{
    classify_cli_failure, classify_spawn_error, extract_cli_usage, login_hint_for,
};
use async_trait::async_trait;
use seshreel_core::{
    AiGenerateRequest, AiGenerateResponse, AiProvider, AiTestResult, AiUsageMetrics, AppError,
    ErrorModule,
};
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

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
}
