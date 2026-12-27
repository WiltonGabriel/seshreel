use seshreel_core::AiGenerateRequest;

pub fn build_user_prompt(req: &AiGenerateRequest) -> String {
    let mins = req.duration_secs / 60;
    let secs = req.duration_secs % 60;

    let mut out = format!(
        "Projeto/App: {}\nEpisódio: #{:02}\nDuração: {:02}:{:02}\nFormato: {}\nTotal de frames: {}\n",
        req.game_name,
        req.episode_number,
        mins,
        secs,
        if req.is_short {
            "Curto (YouTube Shorts / TikTok — título direto, descrição curta, sem capítulos longos)"
        } else {
            "Longo (YouTube padrão — com capítulos)"
        },
        req.frame_paths.len()
    );

    if let Some(audio) = req.audio_path.as_deref() {
        let name = audio
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("audio.mp3");
        out.push_str(&format!(
            "Áudio anexado: SIM (arquivo: {name}; use a fala para entender o conteúdo exato do vídeo).\n"
        ));
    }

    if let Some(ctx) = req.user_context.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("\nContexto fornecido pelo usuário:\n{}\n", ctx.trim()));
    }

    if !req.recent_memory.is_empty() {
        out.push_str("\nMemória dos episódios anteriores (use para continuidade):\n");
        for mem in req.recent_memory.iter().rev() {
            out.push_str(&format!(
                "- #{:02} {} — {}\n",
                mem.episode_number, mem.title, mem.memory_summary
            ));
        }
    }

    if !req.frame_labels.is_empty() {
        out.push_str("\nFrames extraídos (índice -> timestamp):\n");
        for (idx, label) in req.frame_labels.iter().enumerate() {
            if let Some(fname) = req
                .frame_paths
                .get(idx)
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
            {
                out.push_str(&format!("- índice {idx}: {label} (arquivo: {fname})\n"));
            } else {
                out.push_str(&format!("- índice {idx}: {label}\n"));
            }
        }
    }

    if let Some(custom) = req.custom_prompt.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("\nInstruções extras deste jogo/app:\n{}\n", custom.trim()));
    }

    out.push_str("\nRetorne apenas o JSON pedido.");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use seshreel_core::EpisodeMemory;

    #[test]
    fn prompt_includes_memory_and_frame_timestamps() {
        let req = AiGenerateRequest {
            system_prompt: "system".into(),
            game_name: "Elden Ring".into(),
            episode_number: 2,
            duration_secs: 1860,
            custom_prompt: Some("Focar em chefes".into()),
            recent_memory: vec![EpisodeMemory {
                episode_number: 1,
                title: "Elden Ring #01 — Limgrave".into(),
                memory_summary: "Parou em Margit".into(),
            }],
            frame_paths: vec![],
            frame_labels: vec!["05:00".into(), "15:00".into()],
            audio_path: None,
            user_context: Some("Luta no portão".into()),
            is_short: false,
        };
        let prompt = build_user_prompt(&req);
        assert!(prompt.contains("Episódio: #02"));
        assert!(prompt.contains("Parou em Margit"));
        assert!(prompt.contains("índice 0: 05:00"));
        assert!(prompt.contains("Focar em chefes"));
    }
}
