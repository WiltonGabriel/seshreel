use serde_json::json;
use seshreel_core::{AppError, ErrorModule, NotificationConfig, SecretStore};
use std::process::{Command, Stdio};
use std::time::Duration;

/// Builds a compact Discord webhook embed payload.
pub fn build_discord_payload(title: &str, body: &str, is_error: bool) -> serde_json::Value {
    let color = if is_error { 0xFF6B4A } else { 0x6D5DFC };
    json!({
        "username": "SeshReel",
        "embeds": [{
            "title": title,
            "description": body,
            "color": color
        }]
    })
}

/// Sends a best-effort native OS desktop notification (never fails the caller).
pub fn send_desktop_notification(title: &str, body: &str, is_error: bool) {
    #[cfg(target_os = "linux")]
    {
        let urgency = if is_error { "critical" } else { "normal" };
        let title = title.to_string();
        let body = body.to_string();
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let _ = tokio::process::Command::new("notify-send")
                    .args(["--app-name", "SeshReel", "--urgency", urgency, &title, &body])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .await;
            });
        } else {
            let _ = Command::new("notify-send")
                .args(["--app-name", "SeshReel", "--urgency", urgency, &title, &body])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }

    #[cfg(target_os = "windows")]
    {
        let _ = is_error;
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let t = title.replace('\'', "''");
        let b = body.replace('\'', "''");
        let script = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; \
             $template = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
             $text = $template.GetElementsByTagName('text'); \
             $text.Item(0).AppendChild($template.CreateTextNode('{t}')) > $null; \
             $text.Item(1).AppendChild($template.CreateTextNode('{b}')) > $null; \
             $toast = [Windows.UI.Notifications.ToastNotification]::new($template); \
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('SeshReel').Show($toast);"
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (title, body, is_error);
    }
}

/// Sends a notification to Discord or ntfy webhook.
pub async fn send_webhook_notification(
    kind: &str,
    url: &str,
    title: &str,
    body: &str,
    is_error: bool,
) -> Result<(), AppError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(AppError::new(
            ErrorModule::System,
            "webhook_url_empty",
            "URL do webhook não informada",
            "Informe a URL do Discord ou ntfy em Ajustes > Alertas.",
        ));
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| {
            AppError::system(
                "webhook_client_failed",
                format!("Falha ao inicializar cliente HTTP de webhook: {e}"),
                "Tente novamente.",
            )
        })?;

    let resp = if kind.eq_ignore_ascii_case("ntfy") {
        let priority = if is_error { "high" } else { "default" };
        client
            .post(trimmed)
            .header("Title", title)
            .header("Priority", priority)
            .body(body.to_string())
            .send()
            .await
    } else {
        let payload = build_discord_payload(title, body, is_error);
        client.post(trimmed).json(&payload).send().await
    }
    .map_err(|e| {
        AppError::system(
            "webhook_send_failed",
            format!("Falha ao enviar webhook ({kind}): {e}"),
            "Verifique a URL do webhook e sua conexão com a internet.",
        )
    })?;

    if !resp.status().is_success() {
        return Err(AppError::system(
            "webhook_http_error",
            format!("Webhook ({kind}) retornou HTTP {}", resp.status()),
            "Confirme se o endpoint do webhook está ativo e válido.",
        ));
    }

    Ok(())
}

/// Dispatches all enabled notification channels without ever crashing the recording/processing pipeline.
pub async fn notify_event(
    cfg: &NotificationConfig,
    secrets: &dyn SecretStore,
    title: &str,
    body: &str,
    is_error: bool,
) {
    if cfg.desktop_enabled {
        send_desktop_notification(title, body, is_error);
    }

    if cfg.webhook_enabled
        && let Ok(Some(url)) = secrets.get("webhook_url")
        && let Err(e) = send_webhook_notification(&cfg.webhook_kind, &url, title, body, is_error).await
    {
        tracing::warn!(
            module = "system",
            error_code = %e.code,
            "Falha ao enviar notificação webhook: {}",
            e.root_cause
        );
    }
}

/// Explicitly tests enabled notification channels for the Settings UI.
pub async fn test_notifications(
    cfg: &NotificationConfig,
    webhook_url: Option<&str>,
) -> Result<String, AppError> {
    let mut sent = Vec::new();
    let title = "SeshReel — Teste de alerta";
    let body = "As notificações estão configuradas corretamente.";

    if cfg.desktop_enabled {
        send_desktop_notification(title, body, false);
        sent.push("desktop");
    }

    if cfg.webhook_enabled {
        let url = webhook_url.unwrap_or("");
        send_webhook_notification(&cfg.webhook_kind, url, title, body, false).await?;
        sent.push(cfg.webhook_kind.as_str());
    }

    if sent.is_empty() {
        return Err(AppError::system(
            "no_notification_channel",
            "Nenhum canal de alerta está ativado",
            "Ative Notificações desktop ou Webhook antes de testar.",
        ));
    }

    Ok(format!("Alerta enviado: {}", sent.join(" + ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_discord_embed_payload() {
        let ok = build_discord_payload("Concluído", "Episódio #01 pronto.", false);
        assert_eq!(ok["username"], "SeshReel");
        assert_eq!(ok["embeds"][0]["title"], "Concluído");
        assert_eq!(ok["embeds"][0]["color"], 0x6D5DFC);

        let err = build_discord_payload("Erro", "Falhou", true);
        assert_eq!(err["embeds"][0]["color"], 0xFF6B4A);
    }
}
