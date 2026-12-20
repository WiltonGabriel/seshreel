use std::process::{Command, Stdio};
use std::time::Duration;

/// Non-blocking wrapper for Steam launch options (`seshreel run --game "Nome" -- %command%`).
/// NEVER prevents the target game from starting, even if the daemon or OBS is unavailable.
pub async fn run_game_wrapper(port: u16, game_name: &str, command: &[String]) -> i32 {
    if command.is_empty() {
        eprintln!("[seshreel] nenhum comando informado após '--'");
        return 2;
    }

    let base_url = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(4000))
        .build()
        .unwrap_or_default();

    ensure_daemon_running(&client, &base_url, port).await;

    let exe_hint = std::path::Path::new(&command[0])
        .file_name()
        .and_then(|n| n.to_str());

    let _ = client
        .post(format!("{base_url}/api/hooks/session/start"))
        .json(&serde_json::json!({
            "game_name": game_name,
            "executable": exe_hint,
        }))
        .send()
        .await;

    // Always launch the user's game/application directly inheriting stdio.
    // On Linux, transparently wrap with `obs-gamecapture` if installed on PATH,
    // and route audio into `seshreel_game_sink` when active.
    let use_game_sink = cfg!(target_os = "linux") && has_seshreel_audio_sink();
    let mut proc = if cfg!(target_os = "linux") && has_obs_gamecapture() {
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

async fn ensure_daemon_running(client: &reqwest::Client, base_url: &str, port: u16) {
    if client
        .get(format!("{base_url}/api/health"))
        .send()
        .await
        .is_ok()
    {
        return;
    }

    if let Ok(exe) = std::env::current_exe() {
        let mut cmd = Command::new(exe);
        cmd.args(["daemon", "--headless", "--port", &port.to_string()])
            .stdin(Stdio::null())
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

    // Wait briefly (max ~2s) so we never noticeably delay launching the game.
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        if client
            .get(format!("{base_url}/api/health"))
            .send()
            .await
            .is_ok()
        {
            break;
        }
    }
}

fn has_obs_gamecapture() -> bool {
    Command::new("obs-gamecapture")
        .arg("--help")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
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
