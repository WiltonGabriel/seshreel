use seshreel_core::Game;

/// Pure matching logic comparing a running process name, executable path, and argv against a `Game`.
/// Supports native Linux/Windows binaries as well as Windows `.exe` names running via Proton/Wine,
/// including Linux 15-char `/proc/<pid>/comm` truncation and paths with backslashes or spaces.
pub fn process_matches_game(
    game: &Game,
    proc_name: &str,
    exe_path: Option<&str>,
    cmdline: &str,
) -> bool {
    let args: Vec<&str> = if cmdline.is_empty() {
        Vec::new()
    } else {
        vec![cmdline]
    };
    process_matches_game_args(game, proc_name, exe_path, &args)
}

/// Argv-aware variant that avoids splitting on whitespace inside individual arguments
/// (so Windows `.exe` paths containing spaces still match accurately).
pub fn process_matches_game_args(
    game: &Game,
    proc_name: &str,
    exe_path: Option<&str>,
    cmd_args: &[&str],
) -> bool {
    if !game.enabled || game.executables.is_empty() {
        return false;
    }

    let name_lower = proc_name.trim().to_ascii_lowercase();
    let exe_base_lower = exe_path
        .map(|p| basename_any_os(p).to_ascii_lowercase())
        .unwrap_or_default();

    for target_raw in &game.executables {
        let target = target_raw.trim().to_ascii_lowercase();
        if target.is_empty() {
            continue;
        }
        let target_base = basename_any_os(&target);

        if name_lower == target_base
            || (!exe_base_lower.is_empty() && exe_base_lower == target_base)
            || is_linux_comm_truncated_match(&name_lower, target_base)
        {
            return true;
        }

        if game.match_cmdline && cmd_args_contain_exe(cmd_args, target_base) {
            return true;
        }
    }

    false
}

/// Extracts basename handling both POSIX (`/`) and Windows (`\`) separators on every OS.
pub fn basename_any_os(path: &str) -> &str {
    path.trim_matches(|c| c == '"' || c == '\'')
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
}

/// Linux truncates `/proc/<pid>/comm` to 15 bytes (e.g., `PathOfExileSteam.exe` -> `PathOfExileStea`).
fn is_linux_comm_truncated_match(name_lower: &str, target_base: &str) -> bool {
    target_base.len() > 15 && name_lower.len() == 15 && target_base.starts_with(name_lower)
}

fn cmd_args_contain_exe(cmd_args: &[&str], target_base: &str) -> bool {
    for arg in cmd_args {
        let lower = arg.to_ascii_lowercase();
        let base = basename_any_os(&lower);
        if base == target_base {
            return true;
        }
        // Also handle quoted/concatenated command strings passed as a single argument (e.g. `wine "C:\Path\Game.exe" --arg`).
        if lower.contains(target_base)
            && lower
                .split(['"', '\'', '/', '\\'])
                .any(|tok| tok.trim() == target_base)
        {
            return true;
        }
        // Fallback for unquoted whitespace-separated strings inside a single arg.
        if lower
            .split([' ', '"', '\'', '/', '\\'])
            .any(|tok| tok == target_base)
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_game(exes: Vec<&str>, match_cmdline: bool) -> Game {
        Game {
            id: 1,
            name: "Path of Exile 2".into(),
            slug: "path-of-exile-2".into(),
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
            start_delay_secs_override: None,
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
    fn matches_linux_15_char_truncated_comm() {
        let g = sample_game(vec!["PathOfExileSteam.exe"], false);
        assert!(process_matches_game(&g, "PathOfExileStea", None, ""));
        assert!(!process_matches_game(&g, "PathOfExile", None, ""));
    }

    #[test]
    fn matches_windows_backslash_target_on_linux() {
        let g = sample_game(vec![r"C:\Games\PoE2\PathOfExileSteam.exe"], true);
        let cmd = r"Z:\home\user\.local\share\Steam\steamapps\common\Path of Exile 2\PathOfExileSteam.exe --nosound";
        assert!(process_matches_game(&g, "wine64-preloader", Some("/usr/lib/wine"), cmd));
    }

    #[test]
    fn matches_exe_names_containing_spaces_in_argv() {
        let g = sample_game(vec!["Project Doors.exe"], true);
        let args = [
            "wine64-preloader",
            r"Z:\games\Project Doors\Project Doors.exe",
            "--fullscreen",
        ];
        assert!(process_matches_game_args(&g, "wine64-preloader", None, &args));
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
