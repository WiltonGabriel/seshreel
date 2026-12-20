use seshreel_core::{AiChapter, AiGenerateResponse, AppError, ErrorModule};
use serde::Deserialize;

#[derive(Deserialize)]
struct RawAiResponse {
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    chapters: Vec<AiChapter>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    memory_summary: String,
    #[serde(default)]
    thumbnail_frame_index: usize,
    #[serde(default)]
    thumbnail_headline: Option<String>,
}

/// Tolerantly parses JSON output from either a local CLI or remote LLM API.
/// Strips markdown code fences and extracts the outermost JSON object if surrounded by prose.
pub fn parse_ai_response(raw: &str, frame_count: usize) -> Result<AiGenerateResponse, AppError> {
    let trimmed = raw.trim();
    let candidate = extract_json_object(trimmed).unwrap_or(trimmed);

    let parsed: RawAiResponse = serde_json::from_str(candidate).map_err(|e| {
        AppError::new(
            ErrorModule::Ai,
            "ai_invalid_json",
            format!("A IA não retornou um JSON válido: {e}"),
            "Verifique o prompt do sistema em Ajustes > IA ou tente outro modelo.",
        )
    })?;

    let title = parsed.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::new(
            ErrorModule::Ai,
            "ai_empty_title",
            "A resposta da IA veio sem título",
            "Clique em Retentar ou ajuste o prompt do sistema em Ajustes > IA.",
        ));
    }

    let max_idx = frame_count.saturating_sub(1);
    let thumbnail_frame_index = parsed.thumbnail_frame_index.min(max_idx);

    Ok(AiGenerateResponse {
        title,
        description: parsed.description.trim().to_string(),
        chapters: parsed.chapters,
        tags: parsed.tags,
        memory_summary: parsed.memory_summary.trim().to_string(),
        thumbnail_frame_index,
        thumbnail_headline: parsed
            .thumbnail_headline
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
    })
}

fn extract_json_object(s: &str) -> Option<&str> {
    let start = s.find('{')?;
    let end = s.rfind('}')?;
    if end > start {
        Some(&s[start..=end])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fenced_and_prose_wrapped_json_and_clamps_index() {
        let raw = "Aqui está o resultado:\n```json\n{\"title\":\"Elden Ring #01 — Limgrave\",\"description\":\"Sessão inicial.\",\"chapters\":[{\"timestamp\":\"00:00\",\"title\":\"Início\"}],\"tags\":[\"elden-ring\"],\"memory_summary\":\"Parou em Margit.\",\"thumbnail_frame_index\":99}\n```\nPronto!";
        let parsed = parse_ai_response(raw, 12).expect("parse");
        assert_eq!(parsed.title, "Elden Ring #01 — Limgrave");
        assert_eq!(parsed.thumbnail_frame_index, 11);
        assert_eq!(parsed.chapters.len(), 1);
    }

    #[test]
    fn rejects_invalid_json() {
        let err = parse_ai_response("sem json aqui", 12).unwrap_err();
        assert_eq!(err.code, "ai_invalid_json");
    }
}
