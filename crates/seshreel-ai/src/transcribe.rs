use crate::providers::ApiAiProvider;
use seshreel_core::{AiConfig, AiProviderKind, AiUsageMetrics, AppError, ErrorModule};
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct SubtitleCue {
    pub start_secs: f64,
    pub end_secs: f64,
    pub text: String,
}

#[derive(Deserialize)]
struct RawTranscription {
    #[serde(default)]
    cues: Vec<RawCue>,
}

#[derive(Deserialize)]
struct RawCue {
    start_secs: f64,
    end_secs: f64,
    text: String,
}

const TRANSCRIBE_SYSTEM_PROMPT: &str = "\
Você é um legendador profissional. Transcreva fielmente o áudio enviado em trechos curtos e legíveis, sincronizados com a fala.
Mantenha o idioma falado no áudio (ex.: português do Brasil).
Cada trecho deve ter no máximo ~70 caracteres e duração natural (1 a 5 segundos).

Responda EXCLUSIVAMENTE com um objeto JSON válido neste formato:
{\"cues\":[{\"start_secs\":0.0,\"end_secs\":2.8,\"text\":\"texto da fala\"}]}
Se não houver fala audível, responda {\"cues\":[]}.";

/// Transcribes an extracted audio file into time-synced subtitle cues using the configured AI API,
/// returning both cues and token usage metrics.
pub async fn transcribe_audio_to_cues_with_usage(
    cfg: &AiConfig,
    api_key: Option<String>,
    audio_path: &Path,
    duration_secs: f64,
) -> Result<(Vec<SubtitleCue>, AiUsageMetrics), AppError> {
    if cfg.provider != AiProviderKind::Api {
        return Err(AppError::new(
            ErrorModule::Ai,
            "subtitles_requires_api",
            "Transcrição de legendas requer provedor de IA via API (ex.: Gemini)",
            "Configure um provedor de API em Ajustes > IA ou desative 'Legendas automáticas'.",
        ));
    }

    let api = ApiAiProvider::new(
        cfg.api_provider_preset.clone(),
        cfg.api_base_url.clone(),
        cfg.api_model.clone(),
        api_key,
    );
    let user_prompt = format!(
        "Duração total do áudio: {:.2}s. Transcreva toda a fala com timestamps precisos em JSON.",
        duration_secs.max(0.0)
    );
    let (raw, usage) = api
        .call_raw_with_usage(TRANSCRIBE_SYSTEM_PROMPT, &user_prompt, &[], Some(audio_path))
        .await?;
    let cues = parse_subtitle_cues(&raw, duration_secs)?;
    Ok((cues, usage))
}

/// Transcribes an extracted audio file into time-synced subtitle cues using the configured AI API.
pub async fn transcribe_audio_to_cues(
    cfg: &AiConfig,
    api_key: Option<String>,
    audio_path: &Path,
    duration_secs: f64,
) -> Result<Vec<SubtitleCue>, AppError> {
    let (cues, _) = transcribe_audio_to_cues_with_usage(cfg, api_key, audio_path, duration_secs).await?;
    Ok(cues)
}

/// Parses and sanitizes AI transcription JSON, clamping bounds, sorting, and preventing overlaps.
pub fn parse_subtitle_cues(raw: &str, duration_secs: f64) -> Result<Vec<SubtitleCue>, AppError> {
    let trimmed = raw.trim();
    let candidate = extract_json(trimmed).unwrap_or(trimmed);

    let parsed: RawTranscription = serde_json::from_str(candidate).map_err(|e| {
        AppError::new(
            ErrorModule::Ai,
            "subtitles_invalid_json",
            format!("Resposta de transcrição da IA em JSON inválido: {e}"),
            "Verifique o modelo selecionado em Ajustes > IA.",
        )
    })?;

    let max_dur = if duration_secs > 0.0 {
        duration_secs
    } else {
        f64::MAX
    };

    let mut cues: Vec<SubtitleCue> = parsed
        .cues
        .into_iter()
        .filter_map(|c| {
            let text = c.text.split_whitespace().collect::<Vec<_>>().join(" ");
            if text.is_empty() {
                return None;
            }
            let start = c.start_secs.clamp(0.0, max_dur);
            let end = c.end_secs.clamp(0.0, max_dur);
            if end - start < 0.15 {
                return None;
            }
            Some(SubtitleCue {
                start_secs: start,
                end_secs: end,
                text,
            })
        })
        .collect();

    cues.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));

    // Resolve overlaps cleanly so captions never collide on screen.
    for i in 1..cues.len() {
        let prev_end = cues[i - 1].end_secs;
        if cues[i].start_secs < prev_end {
            cues[i - 1].end_secs = cues[i].start_secs.max(cues[i - 1].start_secs + 0.15);
            if cues[i].start_secs < cues[i - 1].end_secs {
                cues[i].start_secs = cues[i - 1].end_secs;
            }
        }
    }
    cues.retain(|c| c.end_secs - c.start_secs >= 0.15);

    Ok(cues)
}

/// Formats subtitle cues as standard UTF-8 SubRip (`.srt`) with 2-line wrapping for readability.
pub fn format_srt(cues: &[SubtitleCue]) -> String {
    let mut out = String::new();
    for (idx, cue) in cues.iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            idx + 1,
            format_srt_timestamp(cue.start_secs),
            format_srt_timestamp(cue.end_secs),
            wrap_caption_text(&cue.text, 42)
        ));
    }
    out
}

fn format_srt_timestamp(secs: f64) -> String {
    let total_ms = (secs.max(0.0) * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_s = total_ms / 1000;
    let s = total_s % 60;
    let m = (total_s / 60) % 60;
    let h = total_s / 3600;
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

fn wrap_caption_text(text: &str, max_line: usize) -> String {
    if text.chars().count() <= max_line {
        return text.to_string();
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= 1 {
        return text.to_string();
    }
    let target = text.chars().count() / 2;
    let mut line1 = String::new();
    let mut line2 = String::new();
    for word in words {
        if line1.is_empty() || (line2.is_empty() && line1.chars().count() + 1 + word.chars().count() <= target + 6) {
            if !line1.is_empty() {
                line1.push(' ');
            }
            line1.push_str(word);
        } else {
            if !line2.is_empty() {
                line2.push(' ');
            }
            line2.push_str(word);
        }
    }
    if line2.is_empty() {
        line1
    } else {
        format!("{line1}\n{line2}")
    }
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
    fn parses_clamps_and_resolves_overlapping_cues() {
        let raw = r#"```json
{"cues":[
  {"start_secs":-0.5,"end_secs":3.0,"text":"Olá pessoal tudo bem"},
  {"start_secs":2.5,"end_secs":5.0,"text":"Hoje vamos testar"},
  {"start_secs":6.0,"end_secs":6.05,"text":"curto demais"},
  {"start_secs":7.0,"end_secs":99.0,"text":"  "}
]}
```"#;
        let cues = parse_subtitle_cues(raw, 10.0).expect("parse cues");
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].start_secs, 0.0);
        assert_eq!(cues[0].end_secs, 2.5);
        assert_eq!(cues[1].start_secs, 2.5);
        assert_eq!(cues[1].end_secs, 5.0);
    }

    #[test]
    fn formats_srt_timestamps_and_wraps_long_lines() {
        let srt = format_srt(&[SubtitleCue {
            start_secs: 61.234,
            end_secs: 65.5,
            text: "Esta é uma frase relativamente longa para testar a quebra em duas linhas".into(),
        }]);
        assert!(srt.contains("00:01:01,234 --> 00:01:05,500"));
        assert!(srt.contains('\n'));
    }
}
