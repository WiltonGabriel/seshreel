use chrono::Utc;
use serde::{Deserialize, Serialize};
use seshreel_core::{AiGenerateResponse, AppError, FolderLayout, Game};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalPublishResult {
    pub game_dir: PathBuf,
    pub video_path: PathBuf,
    pub thumbnail_path: Option<PathBuf>,
    pub metadata_txt_path: PathBuf,
    pub metadata_json_path: PathBuf,
}

/// Removes characters invalid on Windows or Linux filesystems.
pub fn sanitize_filename(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => out.push('-'),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    let trimmed = out.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        "episodio".to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}

pub fn format_episode_stem(template: &str, episode_number: i64, title: &str) -> String {
    let ep_padded = format!("{episode_number:02}");
    let raw = template
        .replace("{ep:02}", &ep_padded)
        .replace("{ep}", &episode_number.to_string())
        .replace("{title}", title);
    sanitize_filename(&raw)
}

/// Resolves the target directory according to the configured `FolderLayout`.
pub fn resolve_layout_dir(
    base_dir: &Path,
    layout: FolderLayout,
    game_name: &str,
    local_folder_override: Option<&str>,
) -> PathBuf {
    let month = Utc::now().format("%Y-%m").to_string();
    let folder_name = local_folder_override
        .filter(|s| !s.trim().is_empty())
        .map(sanitize_filename)
        .unwrap_or_else(|| sanitize_filename(game_name));

    match layout {
        FolderLayout::AppRoot => base_dir.to_path_buf(),
        FolderLayout::ByGame => base_dir.join(folder_name),
        FolderLayout::ByGameDate => base_dir.join(folder_name).join(month),
        FolderLayout::ByDate => base_dir.join(month),
    }
}

/// Organizes video, thumbnail, and metadata sidecars according to `layout`.
#[allow(clippy::too_many_arguments)]
pub fn publish_local(
    base_dir: &Path,
    layout: FolderLayout,
    filename_template: &str,
    game: &Game,
    episode_number: i64,
    source_video: &Path,
    thumbnail_src: Option<&Path>,
    metadata: &AiGenerateResponse,
) -> Result<LocalPublishResult, AppError> {
    let game_dir = resolve_layout_dir(
        base_dir,
        layout,
        &game.name,
        game.local_folder_name.as_deref(),
    );
    std::fs::create_dir_all(&game_dir).map_err(|e| {
        AppError::storage(
            "local_dir_failed",
            format!("Falha ao criar pasta local '{}': {e}", game_dir.display()),
            "Verifique as permissões de escrita da pasta de destino em Ajustes > Destino.",
        )
    })?;

    let stem = format_episode_stem(filename_template, episode_number, &metadata.title);
    let ext = source_video
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4");
    let video_dest = game_dir.join(format!("{stem}.{ext}"));

    if source_video != video_dest {
        move_or_copy_file(source_video, &video_dest)?;
    }

    let thumb_dest = if let Some(src) = thumbnail_src.filter(|p| p.exists()) {
        let dest = game_dir.join(format!("{stem}.png"));
        std::fs::copy(src, &dest).map_err(|e| {
            AppError::storage(
                "local_thumb_copy_failed",
                format!("Falha ao copiar thumbnail para '{}': {e}", dest.display()),
                "Verifique espaço em disco na pasta de destino.",
            )
        })?;
        Some(dest)
    } else {
        None
    };

    let mut txt = format!("{}\n\n{}\n", metadata.title, metadata.description);
    if !metadata.chapters.is_empty() && !metadata.description.contains("Capítulos") {
        txt.push_str("\nCapítulos:\n");
        for ch in &metadata.chapters {
            txt.push_str(&format!("{} {}\n", ch.timestamp, ch.title));
        }
    }
    let metadata_txt_path = game_dir.join(format!("{stem}.txt"));
    std::fs::write(&metadata_txt_path, txt).map_err(|e| {
        AppError::storage(
            "local_txt_failed",
            format!("Falha ao salvar resumo '{}': {e}", metadata_txt_path.display()),
            "Verifique permissões de escrita.",
        )
    })?;

    let metadata_json_path = game_dir.join(format!("{stem}.json"));
    let json = serde_json::to_string_pretty(metadata).unwrap_or_else(|_| "{}".into());
    std::fs::write(&metadata_json_path, json).map_err(|e| {
        AppError::storage(
            "local_json_failed",
            format!("Falha ao salvar JSON '{}': {e}", metadata_json_path.display()),
            "Verifique permissões de escrita.",
        )
    })?;

    Ok(LocalPublishResult {
        game_dir,
        video_path: video_dest,
        thumbnail_path: thumb_dest,
        metadata_txt_path,
        metadata_json_path,
    })
}

fn move_or_copy_file(src: &Path, dst: &Path) -> Result<(), AppError> {
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    std::fs::copy(src, dst).map_err(|e| {
        AppError::storage(
            "local_move_failed",
            format!("Falha ao mover '{}' para '{}': {e}", src.display(), dst.display()),
            "Verifique espaço em disco e permissões da pasta de destino.",
        )
    })?;
    let _ = std::fs::remove_file(src);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use seshreel_core::AiChapter;

    #[test]
    fn sanitizes_names_and_publishes_local_bundle() {
        assert_eq!(sanitize_filename("Elden: Ring / #01?"), "Elden- Ring - #01-");

        let tmp = std::env::temp_dir().join(format!("seshreel-local-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let src_video = tmp.join("raw.mp4");
        let src_thumb = tmp.join("thumb.png");
        std::fs::write(&src_video, b"fake-video").unwrap();
        std::fs::write(&src_thumb, b"fake-thumb").unwrap();

        let game = Game {
            id: 1,
            name: "Elden Ring".into(),
            slug: "elden-ring".into(),
            app_kind: seshreel_core::AppKind::Game,
            executables: vec!["eldenring.exe".into()],
            match_cmdline: true,
            enabled: true,
            destination_override: None,
            youtube_playlist_id: None,
            auto_playlist: true,
            next_episode_number: 1,
            custom_ai_prompt: None,
            local_folder_name: None,
            editing_preset_override: None,
            thumbnail_style_override: None,
            youtube_privacy_override: None,
            start_delay_secs_override: None,
            created_at: String::new(),
            updated_at: String::new(),
        };

        let meta = AiGenerateResponse {
            title: "Elden Ring #01 — Limgrave".into(),
            description: "Primeira sessão.".into(),
            chapters: vec![AiChapter {
                timestamp: "00:00".into(),
                title: "Início".into(),
            }],
            tags: vec!["elden-ring".into()],
            memory_summary: "Parou em Margit.".into(),
            thumbnail_frame_index: 0,
            thumbnail_headline: None,
        };

        let out_dir = tmp.join("output");
        let res = publish_local(
            &out_dir,
            FolderLayout::ByGame,
            "{ep:02} - {title}",
            &game,
            1,
            &src_video,
            Some(&src_thumb),
            &meta,
        )
        .expect("publish");

        assert!(res.video_path.exists());
        assert!(res.thumbnail_path.unwrap().exists());
        assert!(res.metadata_txt_path.exists());
        assert!(res.metadata_json_path.exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn resolves_all_folder_layouts() {
        let base = Path::new("/tmp/SeshReel");
        let month = Utc::now().format("%Y-%m").to_string();
        assert_eq!(
            resolve_layout_dir(base, FolderLayout::AppRoot, "PoE2", None),
            base
        );
        assert_eq!(
            resolve_layout_dir(base, FolderLayout::ByGame, "Path: Exile 2", None),
            base.join("Path- Exile 2")
        );
        assert_eq!(
            resolve_layout_dir(base, FolderLayout::ByGameDate, "PoE2", Some("Custom")),
            base.join("Custom").join(&month)
        );
        assert_eq!(
            resolve_layout_dir(base, FolderLayout::ByDate, "PoE2", None),
            base.join(&month)
        );
    }
}
