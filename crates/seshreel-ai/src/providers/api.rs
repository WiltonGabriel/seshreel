use crate::parser::parse_ai_response;
use crate::prompt::build_user_prompt;
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use reqwest::Client;
use serde_json::{Value, json};
use seshreel_core::{
    AiGenerateRequest, AiGenerateResponse, AiProvider, AiTestResult, AiUsageMetrics, AppError,
    ErrorModule,
};
use std::time::{Duration, Instant};

fn estimate_tokens(text: &str) -> u64 {
    (text.chars().count() as u64).div_ceil(4)
}

/// Remote/local HTTP API driver supporting Gemini API, OpenAI-compatible APIs, and Ollama.
pub struct ApiAiProvider {
    preset: String,
    base_url: String,
    model: String,
    api_key: Option<String>,
    http: Client,
}

impl ApiAiProvider {
    pub fn new(preset: String, base_url: String, model: String, api_key: Option<String>) -> Self {
        let http = Client::builder()
            .https_only(base_url.trim().starts_with("https://"))
            .timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_default();
        Self {
            preset: preset.to_lowercase(),
            base_url: base_url.trim_end_matches('/').to_string(),
            model,
            api_key,
            http,
        }
    }

    fn is_gemini(&self) -> bool {
        self.preset == "gemini" || self.base_url.contains("generativelanguage.googleapis.com")
    }

    fn require_api_key(&self) -> Result<&str, AppError> {
        self.api_key
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                AppError::new(
                    ErrorModule::Ai,
                    "ai_api_key_missing",
                    "Chave de API não configurada",
                    "Informe a chave em Ajustes > IA e clique em Salvar antes de testar.",
                )
            })
    }

    async fn call_gemini_with_usage(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        frames: &[std::path::PathBuf],
        audio_path: Option<&std::path::Path>,
    ) -> Result<(String, AiUsageMetrics), AppError> {
        let key = self.require_api_key()?;
        let url = format!(
            "{}/v1beta/models/{}:generateContent",
            self.base_url, self.model
        );

        let mut parts = vec![json!({ "text": user_prompt })];
        for path in frames {
            if let Ok(bytes) = tokio::fs::read(path).await {
                parts.push(json!({
                    "inlineData": {
                        "mimeType": "image/webp",
                        "data": BASE64.encode(bytes)
                    }
                }));
            }
        }
        if let Some(audio) = audio_path
            && let Ok(bytes) = tokio::fs::read(audio).await
        {
            parts.push(json!({
                "inlineData": {
                    "mimeType": "audio/mpeg",
                    "data": BASE64.encode(bytes)
                }
            }));
        }

        let mut body = json!({
            "contents": [{ "role": "user", "parts": parts }],
            "generationConfig": {
                "temperature": 0.2
            }
        });

        if !system_prompt.trim().is_empty() {
            body["systemInstruction"] = json!({
                "parts": [{ "text": system_prompt }]
            });
        }
        if !frames.is_empty() || audio_path.is_some() {
            body["generationConfig"]["responseMimeType"] = json!("application/json");
        }

        let res = self
            .http
            .post(&url)
            .header("x-goog-api-key", key)
            .json(&body)
            .send()
            .await
            .map_err(|e| {
            AppError::new(
                ErrorModule::Ai,
                "ai_network_error",
                format!("Falha de rede ao chamar Gemini API: {e}"),
                "Verifique sua conexão com a internet e o URL base em Ajustes > IA.",
            )
        })?;

        let status = res.status();
        let text = res.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(map_http_status(status.as_u16(), &text));
        }

        let json: Value = serde_json::from_str(&text).map_err(|e| {
            AppError::new(
                ErrorModule::Ai,
                "ai_parse_error",
                format!("Resposta inesperada da Gemini API: {e}"),
                "Verifique o modelo selecionado em Ajustes > IA.",
            )
        })?;

        let raw_text = json["candidates"][0]["content"]["parts"]
            .as_array()
            .and_then(|parts| {
                parts
                    .iter()
                    .find(|p| p.get("thought").and_then(|v| v.as_bool()) != Some(true) && p.get("text").is_some())
                    .or_else(|| parts.iter().find(|p| p.get("text").is_some()))
            })
            .and_then(|p| p["text"].as_str())
            .map(ToString::to_string)
            .ok_or_else(|| {
                AppError::new(
                    ErrorModule::Ai,
                    "ai_empty_response",
                    "Gemini API retornou resposta vazia",
                    "Tente novamente ou verifique os limites da sua chave API.",
                )
            })?;

        let usage = if let Some(meta) = json.get("usageMetadata") {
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
            let output_tokens = estimate_tokens(&raw_text);
            AiUsageMetrics {
                input_tokens,
                output_tokens,
                total_tokens: input_tokens + output_tokens,
                is_estimated: true,
            }
        };

        Ok((raw_text, usage))
    }

    async fn call_openai_compat_with_usage(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        frames: &[std::path::PathBuf],
    ) -> Result<(String, AiUsageMetrics), AppError> {
        let url = format!("{}/chat/completions", self.base_url);
        let mut content = vec![json!({ "type": "text", "text": user_prompt })];
        for path in frames {
            if let Ok(bytes) = tokio::fs::read(path).await {
                let data_url = format!("data:image/webp;base64,{}", BASE64.encode(bytes));
                content.push(json!({
                    "type": "image_url",
                    "image_url": { "url": data_url }
                }));
            }
        }

        let mut messages = Vec::new();
        if !system_prompt.trim().is_empty() {
            messages.push(json!({ "role": "system", "content": system_prompt }));
        }
        messages.push(json!({ "role": "user", "content": content }));

        let body = json!({
            "model": self.model,
            "messages": messages,
            "temperature": 0.2
        });

        let mut req = self.http.post(&url).json(&body);
        if let Some(key) = self.api_key.as_deref().filter(|s| !s.trim().is_empty()) {
            req = req.bearer_auth(key);
        }

        let res = req.send().await.map_err(|e| {
            AppError::new(
                ErrorModule::Ai,
                "ai_network_error",
                format!("Falha de rede ao chamar API '{}': {e}", self.base_url),
                "Confirme se o servidor (ex: Ollama) ou internet está acessível.",
            )
        })?;

        let status = res.status();
        let text = res.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(map_http_status(status.as_u16(), &text));
        }

        let json: Value = serde_json::from_str(&text).map_err(|e| {
            AppError::new(
                ErrorModule::Ai,
                "ai_parse_error",
                format!("Resposta JSON inesperada da API: {e}"),
                "Verifique o modelo e URL base em Ajustes > IA.",
            )
        })?;

        let raw_text = json["choices"][0]["message"]["content"]
            .as_str()
            .map(ToString::to_string)
            .ok_or_else(|| {
                AppError::new(
                    ErrorModule::Ai,
                    "ai_empty_response",
                    "API retornou resposta vazia",
                    "Verifique se o modelo escolhido suporta texto/visão.",
                )
            })?;

        let usage = if let Some(u) = json.get("usage") {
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
            let output_tokens = estimate_tokens(&raw_text);
            AiUsageMetrics {
                input_tokens,
                output_tokens,
                total_tokens: input_tokens + output_tokens,
                is_estimated: true,
            }
        };

        Ok((raw_text, usage))
    }

    pub async fn call_raw_with_usage(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        frames: &[std::path::PathBuf],
        audio_path: Option<&std::path::Path>,
    ) -> Result<(String, AiUsageMetrics), AppError> {
        if self.is_gemini() {
            self.call_gemini_with_usage(system_prompt, user_prompt, frames, audio_path)
                .await
        } else {
            self.call_openai_compat_with_usage(system_prompt, user_prompt, frames)
                .await
        }
    }

    pub async fn call_raw(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        frames: &[std::path::PathBuf],
        audio_path: Option<&std::path::Path>,
    ) -> Result<String, AppError> {
        let (text, _) = self
            .call_raw_with_usage(system_prompt, user_prompt, frames, audio_path)
            .await?;
        Ok(text)
    }

    pub async fn generate_metadata_with_usage(
        &self,
        req: AiGenerateRequest,
    ) -> Result<(AiGenerateResponse, AiUsageMetrics), AppError> {
        let user_prompt = build_user_prompt(&req);
        let (raw, usage) = self
            .call_raw_with_usage(
                &req.system_prompt,
                &user_prompt,
                &req.frame_paths,
                req.audio_path.as_deref(),
            )
            .await?;
        let parsed = parse_ai_response(&raw, req.frame_paths.len())?;
        Ok((parsed, usage))
    }

    /// Queries the provider API for models available to the configured API key / base URL.
    pub async fn list_models(&self) -> Result<Vec<String>, AppError> {
        if self.is_gemini() {
            let key = self.require_api_key()?;
            let url = format!("{}/v1beta/models", self.base_url);
            let res = self
                .http
                .get(&url)
                .header("x-goog-api-key", key)
                .send()
                .await
                .map_err(|e| {
                AppError::new(
                    ErrorModule::Ai,
                    "ai_models_network_error",
                    format!("Falha ao consultar modelos Gemini: {e}"),
                    "Verifique sua conexão com a internet.",
                )
            })?;
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            if !status.is_success() {
                return Err(map_http_status(status.as_u16(), &text));
            }
            let val: Value = serde_json::from_str(&text).unwrap_or_default();
            let mut models: Vec<String> = val["models"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter(|m| {
                            m["supportedGenerationMethods"]
                                .as_array()
                                .is_some_and(|methods| {
                                    methods.iter().any(|x| x.as_str() == Some("generateContent"))
                                })
                        })
                        .filter_map(|m| {
                            m["name"]
                                .as_str()
                                .map(|n| n.trim_start_matches("models/").to_string())
                        })
                        .collect()
                })
                .unwrap_or_default();
            models.sort();
            models.dedup();
            Ok(models)
        } else {
            let url = format!("{}/models", self.base_url);
            let mut req = self.http.get(&url);
            if let Some(key) = self.api_key.as_deref().filter(|s| !s.trim().is_empty()) {
                req = req.bearer_auth(key);
            }
            let res = req.send().await.map_err(|e| {
                AppError::new(
                    ErrorModule::Ai,
                    "ai_models_network_error",
                    format!("Falha ao consultar modelos em '{}': {e}", self.base_url),
                    "Confirme se o servidor (ex: Ollama) está acessível.",
                )
            })?;
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            if !status.is_success() {
                return Err(map_http_status(status.as_u16(), &text));
            }
            let val: Value = serde_json::from_str(&text).unwrap_or_default();
            let mut models: Vec<String> = val["data"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m["id"].as_str().map(ToString::to_string))
                        .collect()
                })
                .unwrap_or_default();
            models.sort();
            models.dedup();
            Ok(models)
        }
    }
}

fn map_http_status(code: u16, body: &str) -> AppError {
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

#[async_trait]
impl AiProvider for ApiAiProvider {
    fn name(&self) -> &str {
        if self.is_gemini() {
            "gemini"
        } else {
            "api"
        }
    }

    async fn generate_metadata(&self, req: AiGenerateRequest) -> Result<AiGenerateResponse, AppError> {
        let user_prompt = build_user_prompt(&req);
        let raw = self
            .call_raw(
                &req.system_prompt,
                &user_prompt,
                &req.frame_paths,
                req.audio_path.as_deref(),
            )
            .await?;
        parse_ai_response(&raw, req.frame_paths.len())
    }

    async fn test_connection(&self) -> Result<AiTestResult, AppError> {
        let start = Instant::now();
        let raw = self
            .call_raw("", "Responda apenas: OK", &[], None)
            .await?;
        Ok(AiTestResult {
            provider: self.name().to_string(),
            model: self.model.clone(),
            latency_ms: start.elapsed().as_millis() as u64,
            reply_preview: raw.trim().chars().take(60).collect(),
        })
    }
}
