use seshreel_core::Game;
use std::path::Path;

/// Pure matching logic comparing a running process name and command line against a `Game`.
/// Supports native Linux/Windows binaries as well as Windows `.exe` names running via Proton/Wine.
pub fn process_matches_game(game: &Game, proc_name: &str, exe_path: Option<&str>, cmdline: &str) -> bool {
    if !game.enabled || game.executables.is_empty() {
        return false;
    }

    let name_lower = proc_name.to_ascii_lowercase();
    let exe_base_lower = exe_path
        .and_then(|p| Path::new(p).file_name().and_then(|n| n.to_str()))
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let cmd_lower = cmdline.to_ascii_lowercase();

    for target_raw in &game.executables {
        let target = target_raw.trim().to_ascii_lowercase();
        if target.is_empty() {
            continue;
        }
        let target_base = Path::new(&target)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&target);

        if name_lower == target_base || (!exe_base_lower.is_empty() && exe_base_lower == target_base)
        {
            return true;
        }

        if game.match_cmdline && contains_exe_token(&cmd_lower, target_base) {
            return true;
        }
    }

    false
}

fn contains_exe_token(cmd_lower: &str, target_base: &str) -> bool {
    cmd_lower.split([' ', '"', '\'', '/', '\\']).any(|tok| tok == target_base)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_game(exes: Vec<&str>, match_cmdline: bool) -> Game {
        Game {
            id: 1,
            name: "Elden Ring".into(),
            slug: "elden-ring".into(),
            app_kind: seshreel_core::AppKind::Game,
            executables: exes.into_iter().map(String::from).collect(),
            match_cmdline,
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
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn matches_native_windows_and_linux_executables() {
        let g = sample_game(vec!["EldenRing.exe", "blender"], false);
        assert!(process_matches_game(&g, "eldenring.exe", None, ""));
        assert!(process_matches_game(&g, "blender", Some("/usr/bin/blender"), ""));
        assert!(!process_matches_game(&g, "firefox", Some("/usr/bin/firefox"), ""));
    }

    #[test]
    fn matches_proton_wine_via_cmdline() {
        let g = sample_game(vec!["eldenring.exe"], true);
        let cmd = "Z:\\home\\user\\.steam\\steamapps\\common\\ELDEN RING\\Game\\eldenring.exe --windowed";
        assert!(process_matches_game(&g, "wine64-preloader", Some("/usr/lib/wine"), cmd));

        let g_no_cmd = sample_game(vec!["eldenring.exe"], false);
        assert!(!process_matches_game(&g_no_cmd, "wine64-preloader", Some("/usr/lib/wine"), cmd));
    }

    #[test]
    fn ignores_disabled_games() {
        let mut g = sample_game(vec!["blender"], true);
        g.enabled = false;
        assert!(!process_matches_game(&g, "blender", None, "blender"));
    }
}
