use seshreel_core::{AppError, ObsConfig};
use std::process::{Child, Command, Stdio};

/// Manages optional minimized launch and graceful close of OBS when SeshReel owns the process.
pub struct ObsProcessManager {
    child: Option<Child>,
}

impl ObsProcessManager {
    pub fn new() -> Self {
        Self { child: None }
    }

    pub fn build_command(config: &ObsConfig) -> Command {
        let bin = match config.executable_path.as_deref() {
            Some(p) if !p.trim().is_empty() => p,
            _ => default_obs_binary(),
        };

        let mut cmd = Command::new(bin);
        for arg in &config.launch_args {
            if !arg.trim().is_empty() {
                cmd.arg(arg);
            }
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        cmd
    }

    pub fn launch_if_configured(&mut self, config: &ObsConfig) -> Result<bool, AppError> {
        if !config.auto_launch {
            return Ok(false);
        }
        let mut cmd = Self::build_command(config);
        let child = cmd.spawn().map_err(|e| {
            AppError::obs(
                "obs_launch_failed",
                format!("Falha ao abrir o OBS automaticamente: {e}"),
                "Informe o caminho do executável do OBS em Ajustes > OBS ou abra o OBS manualmente.",
            )
        })?;
        self.child = Some(child);
        Ok(true)
    }

    pub fn has_exited(&mut self) -> bool {
        self.child
            .as_mut()
            .and_then(|c| c.try_wait().ok())
            .flatten()
            .is_some()
    }

    pub fn stop_if_launched_by_us(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };

        let pid = child.id().to_string();
        #[cfg(unix)]
        {
            let _ = Command::new("kill")
                .args(["-TERM", &pid])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            // Omit `/F` so Windows sends WM_CLOSE allowing Qt/OBS to remove its sentinel cleanly.
            let _ = Command::new("taskkill")
                .args(["/PID", &pid])
                .creation_flags(CREATE_NO_WINDOW)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }

        for _ in 0..50 {
            match child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
                Err(_) => break,
            }
        }

        let _ = child.kill();
        let _ = child.wait();
    }

    pub async fn stop_if_launched_by_us_async(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };

        let pid = child.id().to_string();
        #[cfg(unix)]
        {
            let _ = tokio::process::Command::new("kill")
                .args(["-TERM", &pid])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .await;
        }
        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let _ = tokio::process::Command::new("taskkill")
                .args(["/PID", &pid])
                .creation_flags(CREATE_NO_WINDOW)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .await;
        }

        for _ in 0..50 {
            match child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => tokio::time::sleep(std::time::Duration::from_millis(100)).await,
                Err(_) => break,
            }
        }

        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Default for ObsProcessManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Best-effort check for whether an OBS Studio process is currently running locally.
pub fn is_obs_process_running() -> bool {
    #[cfg(target_os = "linux")]
    {
        if Command::new("pgrep")
            .args(["-x", "obs"])
            .output()
            .is_ok_and(|o| o.status.success())
        {
            return true;
        }
        Command::new("pgrep")
            .args(["-f", "obs-studio"])
            .output()
            .is_ok_and(|o| o.status.success())
    }
    #[cfg(target_os = "windows")]
    {
        let Ok(out) = Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq obs64.exe"])
            .output()
        else {
            return false;
        };
        let text = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
        text.contains("obs64.exe") || text.contains("obs32.exe")
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        false
    }
}

/// Parses an OBS `basic.ini` file (read-only) and returns a calm amber tip if recording uses CPU `x264`.
pub fn parse_obs_encoder_hint_from_ini(content: &str) -> Option<String> {
    let mut section = "";
    let mut mode: Option<&str> = None;
    let mut simple_rec_quality: Option<&str> = None;
    let mut simple_stream_encoder: Option<&str> = None;
    let mut adv_rec_encoder: Option<&str> = None;

    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = &line[1..line.len() - 1];
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            match (section, key) {
                ("Output", "Mode") => mode = Some(val),
                ("SimpleOutput", "RecQuality") => simple_rec_quality = Some(val),
                ("SimpleOutput", "StreamEncoder") => simple_stream_encoder = Some(val),
                ("AdvOut", "RecEncoder") => adv_rec_encoder = Some(val),
                _ => {}
            }
        }
    }

    let is_advanced = mode.is_some_and(|m| m.eq_ignore_ascii_case("Advanced"));
    let uses_x264 = if is_advanced {
        adv_rec_encoder.is_some_and(|e| e.to_ascii_lowercase().contains("x264"))
    } else {
        let quality = simple_rec_quality.unwrap_or("Stream");
        if quality.eq_ignore_ascii_case("Stream") {
            simple_stream_encoder
                .unwrap_or("x264")
                .to_ascii_lowercase()
                .contains("x264")
        } else {
            false
        }
    };

    if uses_x264 {
        Some(
            "O OBS está gravando via CPU (x264), o que pode causar travamentos em jogos. Recomendado: em OBS > Configurações > Saída > Modo de saída: Avançado > Gravação, escolha o encoder da sua GPU (VAAPI / NVENC / AMF)."
                .to_string(),
        )
    } else {
        None
    }
}

/// Inspects local OBS Studio profiles (read-only) and warns if recording is configured for CPU `x264`.
pub fn detect_obs_software_encoder_hint() -> Option<String> {
    let profiles_root = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .map(|a| std::path::PathBuf::from(a).join("obs-studio/basic/profiles"))
    } else {
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| home.map(|h| h.join(".config")))
            .map(|c| c.join("obs-studio/basic/profiles"))
    }?;

    let entries = std::fs::read_dir(profiles_root).ok()?;
    for entry in entries.flatten() {
        let ini_path = entry.path().join("basic.ini");
        if let Ok(text) = std::fs::read_to_string(ini_path)
            && let Some(hint) = parse_obs_encoder_hint_from_ini(&text)
        {
            return Some(hint);
        }
    }
    None
}

fn default_obs_binary() -> &'static str {
    if cfg!(target_os = "windows") {
        "obs64.exe"
    } else {
        "obs"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_obs_command_with_launch_args() {
        let cfg = ObsConfig {
            executable_path: Some("obs".into()),
            launch_args: vec!["--minimize-to-tray".into()],
            ..ObsConfig::default()
        };
        let cmd = ObsProcessManager::build_command(&cfg);
        assert_eq!(cmd.get_program(), "obs");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, vec!["--minimize-to-tray"]);
    }

    #[cfg(unix)]
    #[test]
    fn stops_child_gracefully_without_hanging() {
        let child = Command::new("sleep").arg("10").spawn().unwrap();
        let mut mgr = ObsProcessManager { child: Some(child) };
        let start = std::time::Instant::now();
        mgr.stop_if_launched_by_us();
        assert!(start.elapsed() < std::time::Duration::from_secs(3));
        assert!(mgr.child.is_none());
    }

    #[test]
    fn detects_x264_and_allows_hardware_encoders() {
        let adv_x264 = "[Output]\nMode=Advanced\n[AdvOut]\nRecEncoder=obs_x264\n";
        assert!(parse_obs_encoder_hint_from_ini(adv_x264).is_some());

        let adv_vaapi = "[Output]\nMode=Advanced\n[AdvOut]\nRecEncoder=ffmpeg_vaapi_tex\n";
        assert!(parse_obs_encoder_hint_from_ini(adv_vaapi).is_none());

        let simple_stream_x264 =
            "[Output]\nMode=Simple\n[SimpleOutput]\nRecQuality=Stream\nStreamEncoder=x264\n";
        assert!(parse_obs_encoder_hint_from_ini(simple_stream_x264).is_some());

        let simple_stream_nvenc =
            "[Output]\nMode=Simple\n[SimpleOutput]\nRecQuality=Stream\nStreamEncoder=nvenc\n";
        assert!(parse_obs_encoder_hint_from_ini(simple_stream_nvenc).is_none());
    }
}
