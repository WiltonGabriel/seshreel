use super::SESHREEL_SINK_NAME;

const IGNORED_AUDIO_APPS: &[&str] = &[
    "firefox",
    "chromium",
    "chrome",
    "brave",
    "discord",
    "vesktop",
    "spotify",
    "vlc",
    "mpv",
    "obs",
    "pipewire",
];

pub fn matches_game_sink_input(
    app_name: &str,
    process_binary: &str,
    media_name: &str,
    game_name: &str,
    executables: &[String],
) -> bool {
    let app_l = app_name.to_ascii_lowercase();
    let bin_l = process_binary.to_ascii_lowercase();
    let media_l = media_name.to_ascii_lowercase();

    for ignored in IGNORED_AUDIO_APPS {
        if bin_l == *ignored
            || bin_l.starts_with(&format!("{ignored}-"))
            || app_l == *ignored
            || app_l.starts_with(&format!("{ignored} "))
        {
            return false;
        }
    }

    let is_exe_game = executables
        .iter()
        .any(|e| e.trim().to_ascii_lowercase().ends_with(".exe"));

    let mut tokens: Vec<String> = Vec::new();
    for exe in executables {
        let trimmed = exe.trim().trim_matches(|c| c == '"' || c == '\'');
        let base = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
        let lower = base.to_ascii_lowercase();
        if lower.len() >= 3 {
            tokens.push(lower.clone());
        }
        if let Some(stem) = lower.strip_suffix(".exe")
            && stem.len() >= 3
        {
            tokens.push(stem.to_string());
        }
    }
    for word in game_name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 4)
    {
        tokens.push(word.to_ascii_lowercase());
    }

    let haystack = format!("{app_l} {bin_l} {media_l}");
    if tokens.iter().any(|t| haystack.contains(t)) {
        return true;
    }

    if is_exe_game {
        const WINE_AUDIO_HINTS: &[&str] = &[
            "wine64-preloader",
            "wine-preloader",
            "wine",
            "fmod",
            "openal",
            "sdl",
        ];
        if WINE_AUDIO_HINTS
            .iter()
            .any(|h| bin_l.contains(h) || app_l.contains(h))
        {
            return true;
        }
    }

    false
}

/// Resolves the numeric PulseAudio/PipeWire sink index for a sink name via `pactl list short sinks`.
#[cfg(target_os = "linux")]
pub(crate) fn find_sink_index(sink_name: &str) -> Option<u64> {
    let out = std::process::Command::new("pactl")
        .args(["list", "short", "sinks"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let mut cols = line.split('\t');
        let idx = cols.next()?.trim().parse::<u64>().ok()?;
        let name = cols.next()?.trim();
        if name == sink_name {
            return Some(idx);
        }
    }
    None
}

/// Moves matching active game audio streams into `seshreel_game_sink` on Linux.
#[cfg(target_os = "linux")]
pub fn route_game_streams_to_sink(game_name: &str, executables: &[String]) -> usize {
    use std::process::Command;

    let sink_idx = find_sink_index(SESHREEL_SINK_NAME);

    let Ok(out) = Command::new("pactl")
        .args(["-f", "json", "list", "sink-inputs"])
        .output()
    else {
        return 0;
    };
    if !out.status.success() {
        return 0;
    }
    let Ok(serde_json::Value::Array(inputs)) =
        serde_json::from_slice::<serde_json::Value>(&out.stdout)
    else {
        return 0;
    };

    let mut moved = 0usize;
    for si in inputs {
        let Some(index) = si.get("index").and_then(|v| v.as_u64()) else {
            continue;
        };
        if let Some(target_idx) = sink_idx
            && si.get("sink").and_then(|v| v.as_u64()) == Some(target_idx)
        {
            continue;
        }
        let props = si.get("properties");
        let get_prop = |key: &str| {
            props
                .and_then(|p| p.get(key))
                .and_then(|v| v.as_str())
                .unwrap_or("")
        };
        let app_name = get_prop("application.name");
        let bin = get_prop("application.process.binary");
        let media = get_prop("media.name");
        if matches_game_sink_input(app_name, bin, media, game_name, executables) {
            let status = Command::new("pactl")
                .args(["move-sink-input", &index.to_string(), SESHREEL_SINK_NAME])
                .output();
            if status.is_ok_and(|o| o.status.success()) {
                moved += 1;
            }
        }
    }
    moved
}

#[cfg(not(target_os = "linux"))]
pub fn route_game_streams_to_sink(_game_name: &str, _executables: &[String]) -> usize {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_game_streams_and_rejects_chat_or_browser() {
        let exes = vec![r"C:\Games\SampleGame.exe".to_string()];
        assert!(matches_game_sink_input(
            "SampleGame.exe",
            "wine64-preloader",
            "Audio Stream",
            "Sample Game",
            &exes
        ));
        assert!(matches_game_sink_input(
            "FMOD Ex App",
            "wine64-preloader",
            "FMOD",
            "Sample Game",
            &exes
        ));
        assert!(!matches_game_sink_input(
            "Discord",
            "discord",
            "Playback",
            "Sample Game",
            &exes
        ));
        assert!(!matches_game_sink_input(
            "Firefox",
            "firefox",
            "YouTube",
            "Sample Game",
            &exes
        ));
        assert!(!matches_game_sink_input(
            "Spotify",
            "spotify",
            "Track",
            "Sample Game",
            &exes
        ));
        assert!(!matches_game_sink_input(
            "OBS",
            "obs",
            "Monitor",
            "Sample Game",
            &exes
        ));
    }
}
