use super::SessionCoordinator;
use seshreel_core::{AppError, ErrorModule, YoutubeAuthStatus};
use seshreel_destination::{
    SECRET_YT_CLIENT, SECRET_YT_TOKENS, YoutubeClient, YoutubeClientCredentials,
    parse_client_credentials, run_oauth_loopback_flow,
};

impl SessionCoordinator {
    pub(crate) async fn query_youtube_status(&self) -> YoutubeAuthStatus {
        let configured = self
            .secrets
            .get(SECRET_YT_CLIENT)
            .ok()
            .flatten()
            .is_some();
        let connected = self
            .secrets
            .get(SECRET_YT_TOKENS)
            .ok()
            .flatten()
            .is_some();
        let meta = self.db.oauth().get("youtube").ok().flatten();
        YoutubeAuthStatus {
            configured,
            connected,
            channel_title: meta.as_ref().and_then(|m| m.channel_title.clone()),
            account_email: meta.as_ref().and_then(|m| m.account_email.clone()),
            redirect_uri: Some("http://127.0.0.1 (porta automática loopback)".to_string()),
        }
    }

    pub(crate) async fn perform_save_youtube_credentials(
        &self,
        client_json: Option<String>,
        client_id: Option<String>,
        client_secret: Option<String>,
    ) -> Result<YoutubeAuthStatus, AppError> {
        let creds = if let Some(raw) = client_json.filter(|s| !s.trim().is_empty()) {
            parse_client_credentials(&raw)?
        } else {
            let cid = client_id.unwrap_or_default().trim().to_string();
            let csec = client_secret.unwrap_or_default().trim().to_string();
            if cid.is_empty() || csec.is_empty() {
                return Err(AppError::new(
                    ErrorModule::Youtube,
                    "yt_creds_empty",
                    "Informe o client_secret.json ou Client ID + Client Secret",
                    "Baixe o arquivo OAuth do Google Cloud Console e cole aqui.",
                ));
            }
            YoutubeClientCredentials {
                client_id: cid,
                client_secret: csec,
            }
        };

        let serialized = serde_json::to_string(&creds).map_err(|e| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_creds_serialize",
                e.to_string(),
                "Tente novamente.",
            )
        })?;
        self.secrets.set(SECRET_YT_CLIENT, &serialized)?;
        tracing::info!(module = "youtube", "Credenciais OAuth do YouTube salvas no cofre.");
        Ok(self.query_youtube_status().await)
    }

    pub(crate) async fn perform_start_youtube_auth(&self) -> Result<YoutubeAuthStatus, AppError> {
        let raw = self.secrets.get(SECRET_YT_CLIENT)?.ok_or_else(|| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_not_configured",
                "Salve o client_secret.json antes de conectar a conta Google",
                "Preencha as credenciais OAuth acima e clique em Salvar credenciais.",
            )
        })?;
        let creds: YoutubeClientCredentials = serde_json::from_str(&raw).map_err(|e| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_creds_corrupt",
                e.to_string(),
                "Salve novamente.",
            )
        })?;

        let tokens = run_oauth_loopback_flow(&creds).await?;
        let yt = YoutubeClient::new();
        let channel_title = yt
            .fetch_channel_title(&tokens.access_token)
            .await
            .ok()
            .flatten();

        let serialized = serde_json::to_string(&tokens).map_err(|e| {
            AppError::new(
                ErrorModule::Youtube,
                "yt_tokens_serialize",
                e.to_string(),
                "Tente novamente.",
            )
        })?;
        self.secrets.set(SECRET_YT_TOKENS, &serialized)?;
        let _ = self.db.oauth().upsert(
            "youtube",
            None,
            channel_title.as_deref(),
            tokens.expires_at.as_deref(),
        );
        tracing::info!(
            module = "youtube",
            "Conta Google conectada: {}",
            channel_title.as_deref().unwrap_or("YouTube")
        );
        Ok(self.query_youtube_status().await)
    }

    pub(crate) async fn perform_disconnect_youtube(&self) -> Result<(), AppError> {
        let _ = self.secrets.delete(SECRET_YT_TOKENS);
        let _ = self.db.oauth().delete("youtube");
        tracing::info!(module = "youtube", "Conta Google desconectada.");
        Ok(())
    }
}
