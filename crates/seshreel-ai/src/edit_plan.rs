use crate::api_provider::ApiAiProvider;
use crate::cli_provider::CliAiProvider;
use seshreel_core::{
    AiConfig, AiEditPlan, AiEditPlanRequest, AiEditSegment, AiProviderKind, AiUsageMetrics,
    AppError, ErrorModule,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct RawEditPlan {
    #[serde(default)]
    keep_segments: Vec<AiEditSegment>,
    #[serde(default)]
    lower_third_title: Option<String>,
    #[serde(default)]
    lower_third_subtitle: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    skip_recommended: bool,
    #[serde(default)]
    skip_reason: Option<String>,
}

pub fn build_edit_plan_user_prompt(req: &AiEditPlanRequest) -> String {
    let mut out = format!(
        "Duração total do vídeo: {:.2}s\nFormato: {}\n",
        req.duration_secs,
        if req.is_short {
            "Curto (YouTube Shorts / TikTok)"
        } else {
            "Longo (YouTube 16:9)"
        }
    );

    if let Some(ctx) = req.user_context.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("Contexto do usuário: {}\n", ctx.trim()));
    }

    if let Some(audio) = req.audio_path.as_deref() {
        let name = audio
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("audio_pre_edit.mp3");
        out.push_str(&format!("Áudio anexado: SIM (arquivo: {name}).\n"));
    }

    if req.silences.is_empty() {
        out.push_str("Silêncios detectados: nenhum relevante.\n");
    } else {
        out.push_str("Silêncios detectados (início -> fim em segundos):\n");
        for (s, e) in req.silences.iter().take(40) {
            out.push_str(&format!("- {:.2}s -> {:.2}s ({:.2}s)\n", s, e, e - s));
        }
    }

    if req.freezes.is_empty() {
        out.push_str("Trechos de tela parada/loading/AFK detectados: nenhum.\n");
    } else {
        out.push_str("Trechos de tela parada/loading/AFK detectados (início -> fim em segundos):\n");
        for (s, e) in req.freezes.iter().take(40) {
            out.push_str(&format!("- {:.2}s -> {:.2}s ({:.2}s)\n", s, e, e - s));
        }
    }

    if !req.frame_paths.is_empty() {
        out.push_str("\nFrames de prévia (índice -> timestamp):\n");
        for (idx, path) in req.frame_paths.iter().enumerate() {
            let label = req
                .frame_labels
                .get(idx)
                .map(String::as_str)
                .unwrap_or("?");
            let fname = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("frame.webp");
            out.push_str(&format!("- índice {idx}: {label} (arquivo: {fname})\n"));
        }
    }

    out.push_str(
        "\nVocê tem liberdade editorial para cortar telas de loading, menus parados, momentos AFK e trechos mortos.\n\
Se o vídeo inteiro for apenas tela parada/loading sem conteúdo útil, defina \"skip_recommended\": true e explique em \"skip_reason\".\n\
Retorne exclusivamente o JSON com keep_segments, lower_third_title, lower_third_subtitle, notes, skip_recommended e skip_reason.",
    );
    out
}

/// Parses and sanitizes an AI-generated EDL edit plan, clamping bounds and sorting segments.
pub fn parse_edit_plan(raw: &str, total_duration_secs: f64) -> Result<AiEditPlan, AppError> {
    let trimmed = raw.trim();
    let candidate = extract_json(trimmed).unwrap_or(trimmed);

    let parsed: RawEditPlan = serde_json::from_str(candidate).map_err(|e| {
        AppError::new(
            ErrorModule::Ai,
            "ai_edit_plan_invalid_json",
            format!("Plano de edição da IA em JSON inválido: {e}"),
            "Verifique o prompt de edição em Ajustes > Estúdio.",
        )
    })?;

    let mut clean: Vec<AiEditSegment> = parsed
        .keep_segments
        .into_iter()
        .filter_map(|seg| {
            let start = seg.start_secs.clamp(0.0, total_duration_secs);
            let end = seg.end_secs.clamp(0.0, total_duration_secs);
            if end - start >= 0.4 {
                Some(AiEditSegment {
                    start_secs: start,
                    end_secs: end,
                    reason: seg.reason,
                })
            } else {
                None
            }
        })
        .collect();

    clean.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));

    // Merge overlapping segments
    let mut merged: Vec<AiEditSegment> = Vec::new();
    for seg in clean {
        if let Some(last) = merged.last_mut()
            && seg.start_secs <= last.end_secs + 0.05
        {
            last.end_secs = last.end_secs.max(seg.end_secs);
        } else {
            merged.push(seg);
        }
    }

    Ok(AiEditPlan {
        keep_segments: merged,
        lower_third_title: parsed.lower_third_title.filter(|s| !s.trim().is_empty()),
        lower_third_subtitle: parsed.lower_third_subtitle.filter(|s| !s.trim().is_empty()),
        notes: parsed.notes.filter(|s| !s.trim().is_empty()),
        skip_recommended: parsed.skip_recommended,
        skip_reason: parsed.skip_reason.filter(|s| !s.trim().is_empty()),
    })
}

/// Generates an AI-directed Edit Decision List using the configured API or local CLI provider,
/// returning both the parsed plan and token usage metrics.
pub async fn generate_edit_plan_with_usage(
    cfg: &AiConfig,
    api_key: Option<String>,
    req: AiEditPlanRequest,
) -> Result<(AiEditPlan, AiUsageMetrics), AppError> {
    let user_prompt = build_edit_plan_user_prompt(&req);
    let (raw, usage) = match cfg.provider {
        AiProviderKind::Api => {
            let api = ApiAiProvider::new(
                cfg.api_provider_preset.clone(),
                cfg.api_base_url.clone(),
                cfg.api_model.clone(),
                api_key,
            );
            api.call_raw_with_usage(
                &req.system_prompt,
                &user_prompt,
                &req.frame_paths,
                req.audio_path.as_deref(),
            )
            .await?
        }
        AiProviderKind::Cli => {
            let cli = CliAiProvider::new(cfg.cli_command.clone(), cfg.cli_timeout_secs);
            let work_dir = req.frame_paths.first().and_then(|p| p.parent());
            cli.call_raw(&req.system_prompt, &user_prompt, work_dir)
                .await?
        }
    };

    let plan = parse_edit_plan(&raw, req.duration_secs)?;
    Ok((plan, usage))
}

/// Generates an AI-directed Edit Decision List using the configured API or local CLI provider.
pub async fn generate_edit_plan(
    cfg: &AiConfig,
    api_key: Option<String>,
    req: AiEditPlanRequest,
) -> Result<AiEditPlan, AppError> {
    let (plan, _) = generate_edit_plan_with_usage(cfg, api_key, req).await?;
    Ok(plan)
}

fn extract_json(s: &str) -> Option<&str> {
    let start = s.find('{')?;
    let end = s.rfind('}')?;
    if end > start { Some(&s[start..=end]) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn parses_clamps_and_merges_edit_plan_segments() {
        let raw = r#"```json
{"keep_segments":[{"start_secs":-1.0,"end_secs":10.0,"reason":"a"},{"start_secs":9.98,"end_secs":25.0,"reason":"b"},{"start_secs":30.0,"end_secs":999.0,"reason":"c"}],"lower_third_title":"Vereador Teste","notes":"ok","skip_recommended":false}
```"#;
        let plan = parse_edit_plan(raw, 60.0).expect("parse");
        assert_eq!(plan.keep_segments.len(), 2);
        assert_eq!(plan.keep_segments[0].start_secs, 0.0);
        assert_eq!(plan.keep_segments[0].end_secs, 25.0);
        assert_eq!(plan.keep_segments[1].end_secs, 60.0);
        assert_eq!(plan.lower_third_title.as_deref(), Some("Vereador Teste"));
        assert!(!plan.skip_recommended);
    }

    #[test]
    fn parses_skip_recommended_for_static_loading_screen() {
        let raw = r#"{"keep_segments":[],"skip_recommended":true,"skip_reason":"Apenas tela de loading"}"#;
        let plan = parse_edit_plan(raw, 120.0).expect("parse");
        assert!(plan.skip_recommended);
        assert_eq!(plan.skip_reason.as_deref(), Some("Apenas tela de loading"));
    }

    #[test]
    fn edit_prompt_includes_freezes_and_frame_filenames() {
        let req = AiEditPlanRequest {
            system_prompt: "sys".into(),
            duration_secs: 600.0,
            silences: vec![(0.0, 12.0)],
            freezes: vec![(120.0, 300.0)],
            user_context: Some("Chefe".into()),
            is_short: false,
            audio_path: Some(PathBuf::from("/tmp/audio_pre_edit.mp3")),
            frame_paths: vec![PathBuf::from("/tmp/frame_00_00-01-00.webp")],
            frame_labels: vec!["01:00".into()],
        };
        let prompt = build_edit_plan_user_prompt(&req);
        assert!(prompt.contains("120.00s -> 300.00s"));
        assert!(prompt.contains("frame_00_00-01-00.webp"));
        assert!(prompt.contains("audio_pre_edit.mp3"));
        assert!(prompt.contains("skip_recommended"));
    }
}
