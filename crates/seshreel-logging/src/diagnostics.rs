use chrono::Utc;
use seshreel_core::{AppError, LogEvent, SanitizedConfig};
use std::io::{Cursor, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

/// Builds a sanitized diagnostics `.zip` archive safe to share in GitHub issues.
/// Never includes secrets, OAuth tokens, passwords, or API keys.
pub fn export_diagnostics_zip(
    sanitized_config: &SanitizedConfig,
    events: &[LogEvent],
    logs_dir: &Path,
) -> Result<Vec<u8>, AppError> {
    let mut buffer = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buffer);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        let system_info = serde_json::json!({
            "app": "SeshReel",
            "version": env!("CARGO_PKG_VERSION"),
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "exported_at": Utc::now().to_rfc3339(),
            "event_count": events.len(),
        });

        write_zip_json(&mut zip, "system.json", &system_info, opts)?;
        write_zip_json(&mut zip, "config.sanitized.json", sanitized_config, opts)?;
        write_zip_json(&mut zip, "events.json", events, opts)?;

        if logs_dir.is_dir()
            && let Ok(entries) = std::fs::read_dir(logs_dir)
        {
            for entry in entries.flatten().take(5) {
                let path = entry.path();
                if path.is_file()
                    && let Some(name) = path.file_name().and_then(|n| n.to_str())
                    && let Ok(content) = std::fs::read(&path)
                {
                    let tail_start = content.len().saturating_sub(256 * 1024);
                    let entry_name = format!("logs/{name}");
                    let _ = zip.start_file(entry_name, opts);
                    let _ = zip.write_all(&content[tail_start..]);
                }
            }
        }

        zip.finish().map_err(|e| {
            AppError::system(
                "diagnostics_zip_finish_failed",
                format!("Falha ao finalizar pacote de diagnóstico: {e}"),
                "Verifique espaço em disco e tente exportar novamente.",
            )
        })?;
    }

    Ok(buffer.into_inner())
}

/// Builds a concise, human-readable sanitized text diagnostics report suitable for clipboard copy.
/// Never includes secrets, OAuth tokens, passwords, or API keys.
pub fn export_diagnostics_text(
    sanitized_config: &SanitizedConfig,
    events: &[LogEvent],
) -> String {
    let cfg = &sanitized_config.config;
    let mut out = String::new();
    out.push_str(&format!(
        "=== SeshReel Diagnostics ===\n\
         Version: v{}\n\
         OS/Arch: {} / {}\n\
         Exported: {}\n\
         Mode: {:?}\n\
         OBS: audio_mode={}, fallback_desktop_audio={}, auto_launch={}, auto_close={}\n\
         Rules: start_delay={}s, split={}m, discard={}s, folder_layout={:?}, output_dir={}\n\
         Destination: {:?} (YouTube privacy: {:?})\n\
         AI: {:?} (preset: {:?} / {}, audio: {})\n\
         Editing: preset={:?}, subtitles={} | Thumbnail: {:?}\n\
         Lifecycle: launch_at_login={}, auto_exit={}\n\
         Configured secrets (names only): {}\n\n\
         --- Recent Events ({}) ---\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        Utc::now().to_rfc3339(),
        cfg.mode,
        cfg.obs.audio_mode,
        cfg.obs.fallback_to_desktop_audio,
        cfg.obs.auto_launch,
        cfg.obs.auto_close,
        cfg.rules.start_delay_secs,
        cfg.rules.split_interval_mins,
        cfg.rules.min_session_discard_secs,
        cfg.destination.folder_layout,
        cfg.destination.local_output_dir.as_deref().unwrap_or("<default>"),
        cfg.destination.mode,
        cfg.destination.youtube_privacy,
        cfg.ai.provider,
        cfg.ai.cli_preset,
        cfg.ai.api_model,
        cfg.ai.analyze_audio,
        cfg.editing.preset,
        cfg.editing.subtitles_enabled,
        cfg.thumbnail.style,
        cfg.ui.launch_at_login,
        cfg.ui.auto_exit_after_session,
        if sanitized_config.secrets_configured.is_empty() {
            "none".to_string()
        } else {
            sanitized_config.secrets_configured.join(", ")
        },
        events.len().min(80)
    ));

    for ev in events.iter().take(80) {
        out.push_str(&format!(
            "[{}] {:?} [{}]{} {}\n",
            ev.timestamp,
            ev.level,
            ev.module,
            ev.error_code
                .as_deref()
                .map(|c| format!(" ({c})"))
                .unwrap_or_default(),
            ev.message
        ));
        if let Some(action) = ev.suggested_action.as_deref().filter(|s| !s.trim().is_empty()) {
            out.push_str(&format!("  -> Ação: {action}\n"));
        }
    }
    out
}

fn write_zip_json<T: serde::Serialize + ?Sized>(
    zip: &mut ZipWriter<&mut Cursor<Vec<u8>>>,
    name: &str,
    value: &T,
    opts: SimpleFileOptions,
) -> Result<(), AppError> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| {
        AppError::system(
            "diagnostics_json_failed",
            format!("Falha ao serializar {name}: {e}"),
            "Tente exportar novamente.",
        )
    })?;
    zip.start_file(name, opts).map_err(|e| {
        AppError::system(
            "diagnostics_entry_failed",
            format!("Falha ao adicionar {name} ao ZIP: {e}"),
            "Tente exportar novamente.",
        )
    })?;
    zip.write_all(&bytes).map_err(|e| {
        AppError::system(
            "diagnostics_write_failed",
            format!("Falha ao gravar {name} no ZIP: {e}"),
            "Tente exportar novamente.",
        )
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use seshreel_core::{AppConfig, LogLevel};
    use std::io::Read;

    #[test]
    fn diagnostics_zip_contains_expected_files_and_no_secrets() {
        let cfg = AppConfig::default().sanitized(vec!["obs_password".into()]);
        let events = vec![LogEvent {
            id: 1,
            timestamp: "2026-12-20T00:00:00Z".into(),
            level: LogLevel::Info,
            module: "system".into(),
            message: "Daemon started".into(),
            error_code: None,
            suggested_action: None,
            session_id: None,
            episode_id: None,
            fields_json: None,
        }];
        let zip_bytes =
            export_diagnostics_zip(&cfg, &events, Path::new("/nonexistent-seshreel-logs"))
                .expect("zip");
        assert!(!zip_bytes.is_empty());

        let mut archive = zip::ZipArchive::new(Cursor::new(zip_bytes)).expect("open zip");
        let mut names = Vec::new();
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).unwrap();
            let entry_name = file.name().expect("valid zip entry name").into_owned();
            names.push(entry_name.clone());
            if entry_name == "config.sanitized.json" {
                let mut text = String::new();
                file.read_to_string(&mut text).unwrap();
                assert!(text.contains("obs_password"));
                assert!(!text.contains("super-secret"));
            }
        }
        assert!(names.contains(&"system.json".to_string()));
        assert!(names.contains(&"config.sanitized.json".to_string()));
        assert!(names.contains(&"events.json".to_string()));
    }

    #[test]
    fn diagnostics_text_is_readable_and_omits_secret_values() {
        let cfg = AppConfig::default().sanitized(vec!["obs_password".into()]);
        let events = vec![LogEvent {
            id: 1,
            timestamp: "2026-12-20T00:00:00Z".into(),
            level: LogLevel::Error,
            module: "ai".into(),
            message: "Timeout".into(),
            error_code: Some("ai_cli_timeout".into()),
            suggested_action: Some("Check login".into()),
            session_id: None,
            episode_id: None,
            fields_json: None,
        }];
        let txt = export_diagnostics_text(&cfg, &events);
        assert!(txt.contains("SeshReel Diagnostics"));
        assert!(txt.contains("fallback_desktop_audio=false"));
        assert!(txt.contains("start_delay="));
        assert!(txt.contains("obs_password"));
        assert!(txt.contains("ai_cli_timeout"));
        assert!(!txt.contains("super-secret"));
    }
}
