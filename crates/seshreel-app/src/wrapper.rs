use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

const LAUNCHER_WRAPPERS: &[&str] = &[
    "reaper",
    "steam-launch-wrapper",
    "gamemoderun",
    "mangohud",
    "obs-gamecapture",
    "env",
    "proton",
    "python",
    "python3",
    "sh",
    "bash",
    "steam.exe",
    "start.exe",
];

/// Non-blocking wrapper for Steam launch options (`seshreel run --game "Nome" -- %command%`).
/// NEVER prevents the target game from starting, even if the desktop app or OBS is unavailable.
pub async fn run_game_wrapper(port: u16, game_name: &str, command: &[String]) -> i32 {
    if command.is_empty() {
        eprintln!("[seshreel] nenhum comando informado após '--'");
        return 2;
    }

    let base_url = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(15_000))
        .build()
        .unwrap_or_default();

    let health_client = reqwest::Client::builder()
        .timeout(Duration::from_millis(800))
        .build()
        .unwrap_or_else(|_| client.clone());
    let daemon_running = health_client
        .get(format!("{base_url}/api/health"))
        .send()
        .await
        .is_ok();

    if !daemon_running && !is_recording_enabled_in_db() {
        eprintln!("[seshreel] gravação desligada — iniciando jogo normalmente sem gravar.");
        return launch_game_direct(command);
    }

    if !daemon_running {
        ensure_daemon_running(&client, &base_url, port).await;
    }

    let exe_hint = extract_exe_hint(command);

    let session_started = match client
        .post(format!("{base_url}/api/hooks/session/start"))
        .json(&serde_json::json!({
            "game_name": game_name,
            "executable": exe_hint,
        }))
        .send()
        .await
    {
        Ok(res) => match res.json::<serde_json::Value>().await {
            Ok(val) => val
                .get("started")
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
            Err(_) => true,
        },
        Err(_) => true,
    };

    if !session_started {
        eprintln!("[seshreel] gravação desligada no app — iniciando jogo normalmente sem gravar.");
        return launch_game_direct(command);
    }

    // Always launch the user's game/application directly inheriting stdio.
    // On Linux, transparently wrap with `obs-gamecapture` if installed on PATH and not already wrapped,
    // and route audio into `seshreel_game_sink` when active.
    let use_game_sink = cfg!(target_os = "linux") && has_seshreel_audio_sink();
    let wrap_vk = cfg!(target_os = "linux") && should_wrap_obs_gamecapture(command);
    let mut proc = if wrap_vk {
        let mut c = Command::new("obs-gamecapture");
        c.args(command);
        c
    } else {
        let mut c = Command::new(&command[0]);
        c.args(&command[1..]);
        c
    };
    if use_game_sink {
        proc.env("PULSE_SINK", "seshreel_game_sink");
    }
    let status = proc
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();

    let exit_code = match status {
        Ok(s) => s.code().unwrap_or(0),
        Err(e) => {
            eprintln!("[seshreel] falha ao iniciar '{}': {e}", command[0]);
            1
        }
    };

    let _ = client
        .post(format!("{base_url}/api/hooks/session/end"))
        .json(&serde_json::json!({ "game_name": game_name }))
        .send()
        .await;

    exit_code
}

fn launch_game_direct(command: &[String]) -> i32 {
    let status = Command::new(&command[0])
        .args(&command[1..])
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();
    match status {
        Ok(s) => s.code().unwrap_or(0),
        Err(e) => {
            eprintln!("[seshreel] falha ao iniciar '{}': {e}", command[0]);
            1
        }
    }
}

fn is_recording_enabled_in_db() -> bool {
    let Ok(paths) = seshreel_core::AppPaths::resolve() else {
        return true;
    };
    if !paths.db_path.is_file() {
        return true;
    }
    let Ok(db) = seshreel_db::Database::open(&paths.db_path) else {
        return true;
    };
    let Ok(cfg) = db.settings().load_config() else {
        return true;
    };
    cfg.mode != seshreel_core::AppMode::Creator && cfg.rules.recording_enabled
}

pub async fn print_status(port: u16) -> i32 {
    let url = format!("http://127.0.0.1:{port}/api/health");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(1000))
        .build()
        .unwrap_or_default();
    match client.get(url).send().await {
        Ok(res) if res.status().is_success() => {
            if let Ok(text) = res.text().await {
                println!("{text}");
            }
            0
        }
        _ => {
            eprintln!("SeshReel daemon não está respondendo em 127.0.0.1:{port}");
            1
        }
    }
}

/// Extracts the real game executable name from a Steam/Proton command line,
/// skipping launcher wrappers (`reaper`, `gamemoderun`, `obs-gamecapture`, flags, `KEY=VALUE`).
pub fn extract_exe_hint(command: &[String]) -> Option<String> {
    let is_wrapper = |base: &str| {
        let lower = base.to_ascii_lowercase();
        LAUNCHER_WRAPPERS.contains(&lower.as_str())
            || lower.starts_with("python")
            || lower.starts_with("wine")
    };

    // Prefer the last non-wrapper `.exe` token (covers Proton/Wine).
    if let Some(exe) = command.iter().rev().find_map(|arg| {
        let trimmed = arg.trim_matches(|c| c == '"' || c == '\'');
        let base = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
        let lower = base.to_ascii_lowercase();
        if lower.ends_with(".exe") && !is_wrapper(base) {
            Some(base.to_string())
        } else {
            None
        }
    }) {
        return Some(exe);
    }

    // Fallback: first non-flag, non-env, non-wrapper token.
    command.iter().find_map(|arg| {
        let trimmed = arg.trim();
        if trimmed.is_empty()
            || trimmed == "--"
            || trimmed.starts_with('-')
            || (trimmed.contains('=') && !trimmed.contains('/') && !trimmed.contains('\\'))
        {
            return None;
        }
        let base = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
        if is_wrapper(base) {
            None
        } else {
            Some(base.to_string())
        }
    })
}

pub fn should_wrap_obs_gamecapture(command: &[String]) -> bool {
    let already_wrapped = command
        .iter()
        .any(|a| a == "obs-gamecapture" || a.ends_with("/obs-gamecapture"));
    !already_wrapped && command_in_path("obs-gamecapture")
}

fn command_in_path(name: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| {
        let candidate = dir.join(name);
        candidate.is_file()
    })
}

async fn ensure_daemon_running(client: &reqwest::Client, base_url: &str, port: u16) {
    let health_client = reqwest::Client::builder()
        .timeout(Duration::from_millis(800))
        .build()
        .unwrap_or_else(|_| client.clone());

    if health_client
        .get(format!("{base_url}/api/health"))
        .send()
        .await
        .is_ok()
    {
        return;
    }

    if let Ok(exe) = std::env::current_exe() {
        let desktop_name = if cfg!(target_os = "windows") {
            "seshreel-desktop.exe"
        } else {
            "seshreel-desktop"
        };
        let sibling_desktop = exe.parent().map(|dir| dir.join(desktop_name));

        // Prefer starting the desktop app minimized to tray so the user keeps full UI + tray access.
        let mut cmd = if let Some(desktop_exe) = sibling_desktop.filter(|p| Path::new(p).is_file()) {
            let mut c = Command::new(desktop_exe);
            c.arg("--minimized");
            c
        } else {
            let mut c = Command::new(exe);
            c.args(["daemon", "--headless", "--port", &port.to_string()]);
            c
        };

        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let _ = cmd.spawn();
    }

    // Wait briefly (max ~3s) so we never noticeably delay launching the game.
    for _ in 0..12 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        if health_client
            .get(format!("{base_url}/api/health"))
            .send()
            .await
            .is_ok()
        {
            break;
        }
    }
}

fn has_seshreel_audio_sink() -> bool {
    let Ok(out) = Command::new("pactl")
        .args(["list", "short", "sinks"])
        .output()
    else {
        return false;
    };
    out.status.success()
        && String::from_utf8_lossy(&out.stdout).contains("seshreel_game_sink")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_steam_reaper_and_wrappers_for_exe_hint() {
        let cmd: Vec<String> = [
            "gamemoderun",
            "/home/user/.local/share/Steam/ubuntu12_32/reaper",
            "SteamLaunch",
            "AppId=2694490",
            "--",
            "/home/user/.local/share/Steam/ubuntu12_32/steam-launch-wrapper",
            "--",
            "proton",
            "waitforexitandrun",
            "Z:\\home\\user\\Path of Exile 2\\PathOfExileSteam.exe",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(extract_exe_hint(&cmd), Some("PathOfExileSteam.exe".to_string()));
    }

    #[test]
    fn detects_existing_obs_gamecapture_wrapper() {
        let already: Vec<String> = vec!["gamemoderun".into(), "obs-gamecapture".into(), "game".into()];
        assert!(!should_wrap_obs_gamecapture(&already));
    }
}
