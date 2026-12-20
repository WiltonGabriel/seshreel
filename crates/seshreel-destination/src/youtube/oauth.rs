use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use rand::RngCore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use seshreel_core::{AppError, ErrorModule};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;

pub const SECRET_YT_CLIENT: &str = "youtube_oauth_client";
pub const SECRET_YT_TOKENS: &str = "youtube_oauth_tokens";
pub const YOUTUBE_SCOPES: &str = "https://www.googleapis.com/auth/youtube.upload https://www.googleapis.com/auth/youtube";
const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YoutubeClientCredentials {
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YoutubeOAuthTokens {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
}

impl YoutubeOAuthTokens {
    pub fn is_expired(&self) -> bool {
        let Some(raw) = self.expires_at.as_deref() else {
            return true;
        };
        let Ok(dt) = DateTime::parse_from_rfc3339(raw) else {
            return true;
        };
        dt.with_timezone(&Utc) <= Utc::now() + ChronoDuration::seconds(90)
    }
}

/// Parses Google's `client_secret.json` (`{"installed": ...}` or `{"web": ...}`)
/// or a direct `{"client_id": ..., "client_secret": ...}` JSON object.
pub fn parse_client_credentials(json_text: &str) -> Result<YoutubeClientCredentials, AppError> {
    let val: Value = serde_json::from_str(json_text.trim()).map_err(|e| {
        AppError::new(
            ErrorModule::Youtube,
            "yt_client_json_invalid",
            format!("JSON de credenciais YouTube inválido: {e}"),
            "Cole o conteúdo completo do arquivo client_secret.json baixado do Google Cloud.",
        )
    })?;

    let root = val
        .get("installed")
        .or_else(|| val.get("web"))
        .unwrap_or(&val);

    let client_id = root["client_id"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_client_id_missing",
                "Campo client_id ausente nas credenciais YouTube",
                "Verifique se o JSON é do tipo OAuth Client ID (App para computador).",
            )
        })?
        .to_string();

    let client_secret = root["client_secret"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_client_secret_missing",
                "Campo client_secret ausente nas credenciais YouTube",
                "Verifique se o client_secret.json contém client_secret.",
            )
        })?
        .to_string();

    Ok(YoutubeClientCredentials {
        client_id,
        client_secret,
    })
}

/// Generates a PKCE `(verifier, challenge)` pair using S256.
pub fn generate_pkce_pair() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    let verifier = URL_SAFE_NO_PAD.encode(bytes);
    let hash = Sha256::digest(verifier.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(hash);
    (verifier, challenge)
}

/// Runs the interactive loopback OAuth2 PKCE flow by opening the system browser
/// and waiting up to 3 minutes for the Google redirect on `127.0.0.1:<port>`.
pub async fn run_oauth_loopback_flow(
    creds: &YoutubeClientCredentials,
) -> Result<YoutubeOAuthTokens, AppError> {
    let listener = TcpListener::bind("127.0.0.1:0").await.map_err(|e| {
        AppError::new(
            ErrorModule::Youtube,
            "yt_loopback_bind_failed",
            format!("Falha ao abrir porta local para login Google: {e}"),
            "Verifique se o firewall local permite conexões em 127.0.0.1.",
        )
    })?;
    let port = listener
        .local_addr()
        .map_err(|e| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_loopback_addr_failed",
                format!("Falha ao ler porta local OAuth: {e}"),
                "Tente novamente.",
            )
        })?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}");
    let (verifier, challenge) = generate_pkce_pair();
    let state = {
        let mut s = [0u8; 16];
        rand::rng().fill_bytes(&mut s);
        URL_SAFE_NO_PAD.encode(s)
    };

    let mut auth_url = Url::parse(GOOGLE_AUTH_URL).map_err(|e| {
        AppError::new(ErrorModule::Youtube, "yt_auth_url_err", e.to_string(), "Tente novamente.")
    })?;
    auth_url
        .query_pairs_mut()
        .append_pair("client_id", &creds.client_id)
        .append_pair("redirect_uri", &redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", YOUTUBE_SCOPES)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent")
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", &state);

    let _ = open::that(auth_url.as_str());

    let code = tokio::time::timeout(Duration::from_secs(180), wait_for_oauth_code(&listener, &state))
        .await
        .map_err(|_| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_oauth_timeout",
                "Tempo esgotado aguardando autorização no navegador",
                "Clique em 'Conectar conta Google' e conclua o login em até 3 minutos.",
            )
        })??;

    exchange_code_for_tokens(creds, &code, &verifier, &redirect_uri).await
}

async fn wait_for_oauth_code(listener: &TcpListener, expected_state: &str) -> Result<String, AppError> {
    loop {
        let (mut stream, _) = listener.accept().await.map_err(|e| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_oauth_accept_failed",
                format!("Falha ao receber retorno OAuth: {e}"),
                "Tente conectar novamente.",
            )
        })?;

        let mut buf = [0u8; 4096];
        let n = stream.read(&mut buf).await.unwrap_or(0);
        if n == 0 {
            // Browser speculative preconnect closed without sending data — keep waiting.
            continue;
        }
        let req = String::from_utf8_lossy(&buf[..n]);
        let first_line = req.lines().next().unwrap_or("");
        let path_and_query = first_line.split_whitespace().nth(1).unwrap_or("/");
        if path_and_query.starts_with("/favicon.ico")
            || (!path_and_query.starts_with("/callback") && !path_and_query.contains("code=") && !path_and_query.contains("error="))
        {
            let _ = stream
                .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .await;
            continue;
        }

        let parsed = Url::parse(&format!("http://127.0.0.1{path_and_query}")).ok();

        let mut code = None;
        let mut returned_state = None;
        let mut error = None;
        if let Some(u) = parsed {
            for (k, v) in u.query_pairs() {
                match k.as_ref() {
                    "code" => code = Some(v.into_owned()),
                    "state" => returned_state = Some(v.into_owned()),
                    "error" => error = Some(v.into_owned()),
                    _ => {}
                }
            }
        }

        let ok = error.is_none() && code.is_some() && returned_state.as_deref() == Some(expected_state);
        let html = if ok {
            "<!doctype html><html><body style='font-family:sans-serif;background:#0f172a;color:#f8fafc;display:grid;place-items:center;height:100vh;margin:0'><div style='text-align:center'><h2>Conta Google conectada</h2><p>Você já pode fechar esta aba e voltar ao SeshReel.</p></div></body></html>"
        } else {
            "<!doctype html><html><body style='font-family:sans-serif;background:#0f172a;color:#f8fafc;display:grid;place-items:center;height:100vh;margin:0'><div style='text-align:center'><h2>Falha na autorização</h2><p>Volte ao SeshReel e tente conectar novamente.</p></div></body></html>"
        };
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            html.len(),
            html
        );
        let _ = stream.write_all(resp.as_bytes()).await;

        if let Some(err) = error {
            return Err(AppError::new(
                ErrorModule::Youtube,
                "yt_oauth_denied",
                format!("Autorização Google recusada: {err}"),
                "Conclua a permissão do YouTube no navegador e tente novamente.",
            ));
        }

        if returned_state.as_deref() != Some(expected_state) {
            return Err(AppError::new(
                ErrorModule::Youtube,
                "yt_oauth_state_mismatch",
                "Estado OAuth inválido recebido do navegador",
                "Tente conectar sua conta novamente.",
            ));
        }

        return code.ok_or_else(|| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_oauth_code_missing",
                "Código de autorização ausente no retorno do Google",
                "Tente conectar sua conta novamente.",
            )
        });
    }
}

async fn exchange_code_for_tokens(
    creds: &YoutubeClientCredentials,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<YoutubeOAuthTokens, AppError> {
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap_or_default();

    let res = client
        .post(GOOGLE_TOKEN_URL)
        .form(&[
            ("client_id", creds.client_id.as_str()),
            ("client_secret", creds.client_secret.as_str()),
            ("code", code),
            ("code_verifier", verifier),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect_uri),
        ])
        .send()
        .await
        .map_err(|e| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_token_network_error",
                format!("Falha de rede ao trocar token OAuth: {e}"),
                "Verifique sua conexão com a internet.",
            )
        })?;

    let status = res.status();
    let text = res.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(AppError::new(
            ErrorModule::Youtube,
            "yt_token_exchange_failed",
            format!("Google rejeitou troca de token ({status}): {}", text.chars().take(180).collect::<String>()),
            "Confirme se o Client ID e Secret estão corretos e se a API YouTube Data v3 está ativa.",
        ));
    }

    let val: Value = serde_json::from_str(&text).map_err(|e| {
        AppError::new(ErrorModule::Youtube, "yt_token_parse_error", e.to_string(), "Tente novamente.")
    })?;

    let access_token = val["access_token"]
        .as_str()
        .ok_or_else(|| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_access_token_missing",
                "Resposta OAuth sem access_token",
                "Tente novamente.",
            )
        })?
        .to_string();
    let refresh_token = val["refresh_token"].as_str().map(ToString::to_string);
    let expires_in = val["expires_in"].as_i64().unwrap_or(3600);
    let expires_at = (Utc::now() + ChronoDuration::seconds(expires_in)).to_rfc3339();

    Ok(YoutubeOAuthTokens {
        access_token,
        refresh_token,
        expires_at: Some(expires_at),
    })
}

/// Refreshes an expired access token using the stored refresh token.
pub async fn refresh_access_token(
    creds: &YoutubeClientCredentials,
    existing: &YoutubeOAuthTokens,
) -> Result<YoutubeOAuthTokens, AppError> {
    let refresh = existing.refresh_token.as_deref().ok_or_else(|| {
        AppError::new(
            ErrorModule::Youtube,
            "yt_refresh_missing",
            "Sessão YouTube expirada sem refresh_token",
            "Reconecte sua conta Google em Ajustes > Destino.",
        )
    })?;

    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap_or_default();

    let res = client
        .post(GOOGLE_TOKEN_URL)
        .form(&[
            ("client_id", creds.client_id.as_str()),
            ("client_secret", creds.client_secret.as_str()),
            ("refresh_token", refresh),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(|e| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_refresh_network_error",
                format!("Falha de rede ao renovar token YouTube: {e}"),
                "Verifique sua conexão com a internet.",
            )
        })?;

    let status = res.status();
    let text = res.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(AppError::new(
            ErrorModule::Youtube,
            "yt_refresh_failed",
            format!("Falha ao renovar login YouTube ({status}): {}", text.chars().take(180).collect::<String>()),
            "Reconecte sua conta Google em Ajustes > Destino.",
        ));
    }

    let val: Value = serde_json::from_str(&text).map_err(|e| {
        AppError::new(ErrorModule::Youtube, "yt_refresh_parse_error", e.to_string(), "Reconecte sua conta.")
    })?;
    let access_token = val["access_token"]
        .as_str()
        .ok_or_else(|| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_access_token_missing",
                "Resposta de renovação sem access_token",
                "Reconecte sua conta.",
            )
        })?
        .to_string();
    let expires_in = val["expires_in"].as_i64().unwrap_or(3600);
    let expires_at = (Utc::now() + ChronoDuration::seconds(expires_in)).to_rfc3339();

    Ok(YoutubeOAuthTokens {
        access_token,
        refresh_token: val["refresh_token"]
            .as_str()
            .map(ToString::to_string)
            .or_else(|| existing.refresh_token.clone()),
        expires_at: Some(expires_at),
    })
}
