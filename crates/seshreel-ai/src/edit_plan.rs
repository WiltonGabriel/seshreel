use crate::api_provider::ApiAiProvider;
use crate::cli_provider::CliAiProvider;
use seshreel_core::{
    AiConfig, AiEditPlan, AiEditPlanRequest, AiEditSegment, AiGenerateRequest, AiProvider,
    AiProviderKind, AppError, ErrorModule,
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

    if req.silences.is_empty() {
        out.push_str("Silêncios detectados: nenhum relevante.\n");
    } else {
        out.push_str("Silêncios detectados (início -> fim em segundos):\n");
        for (s, e) in req.silences.iter().take(40) {
            out.push_str(&format!("- {:.2}s -> {:.2}s ({:.2}s)\n", s, e, e - s));
        }
    }

    out.push_str("\nRetorne exclusivamente o JSON com keep_segments, lower_third_title, lower_third_subtitle e notes.");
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
    })
}

/// Generates an AI-directed Edit Decision List using the configured API or local CLI provider.
pub async fn generate_edit_plan(
    cfg: &AiConfig,
    api_key: Option<String>,
    req: AiEditPlanRequest,
) -> Result<AiEditPlan, AppError> {
    let user_prompt = build_edit_plan_user_prompt(&req);
    let raw = match cfg.provider {
        AiProviderKind::Api => {
            let api = ApiAiProvider::new(
                cfg.api_provider_preset.clone(),
                cfg.api_base_url.clone(),
                cfg.api_model.clone(),
                api_key,
            );
            api.call_raw(
                &req.system_prompt,
                &user_prompt,
                &req.frame_paths,
                req.audio_path.as_deref(),
            )
            .await?
        }
        AiProviderKind::Cli => {
            // Re-use CLI provider via standard request envelope; falls back on parse error cleanly.
            let cli = CliAiProvider::new(cfg.cli_command.clone(), cfg.cli_timeout_secs);
            let fake = AiGenerateRequest {
                system_prompt: req.system_prompt.clone(),
                game_name: "edit_plan".into(),
                episode_number: 1,
                duration_secs: req.duration_secs.round() as u64,
                custom_prompt: Some(user_prompt),
                recent_memory: vec![],
                frame_paths: req.frame_paths.clone(),
                frame_labels: vec![],
                audio_path: None,
                user_context: req.user_context.clone(),
                is_short: req.is_short,
            };
            let _ = cli.name();
            let resp = cli.generate_metadata(fake).await?;
            serde_json::json!({
                "keep_segments": [],
                "lower_third_title": resp.thumbnail_headline,
                "lower_third_subtitle": null,
                "notes": resp.memory_summary
            })
            .to_string()
        }
    };

    parse_edit_plan(&raw, req.duration_secs)
}

fn extract_json(s: &str) -> Option<&str> {
    let start = s.find('{')?;
    let end = s.rfind('}')?;
    if end > start { Some(&s[start..=end]) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_clamps_and_merges_edit_plan_segments() {
        let raw = r#"```json
{"keep_segments":[{"start_secs":-1.0,"end_secs":10.0,"reason":"a"},{"start_secs":9.98,"end_secs":25.0,"reason":"b"},{"start_secs":30.0,"end_secs":999.0,"reason":"c"}],"lower_third_title":"Vereador Teste","notes":"ok"}
```"#;
        let plan = parse_edit_plan(raw, 60.0).expect("parse");
        assert_eq!(plan.keep_segments.len(), 2);
        assert_eq!(plan.keep_segments[0].start_secs, 0.0);
        assert_eq!(plan.keep_segments[0].end_secs, 25.0);
        assert_eq!(plan.keep_segments[1].end_secs, 60.0);
        assert_eq!(plan.lower_third_title.as_deref(), Some("Vereador Teste"));
    }
}
