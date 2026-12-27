use crate::diagnostics::{clear_stale_obs_sentinels, obs_collection_exists};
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
        let mut has_collection_arg = false;
        let mut has_missing_files_flag = false;
        for arg in &config.launch_args {
            if !arg.trim().is_empty() {
                if arg == "--collection" || arg.starts_with("--collection=") {
                    has_collection_arg = true;
                }
                if arg == "--disable-missing-files-check" {
                    has_missing_files_flag = true;
                }
                cmd.arg(arg);
            }
        }
        if !has_missing_files_flag {
            cmd.arg("--disable-missing-files-check");
        }
        if config.use_isolated_collection && !has_collection_arg {
            let col_name = config
                .scene_collection_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("SeshReel");
            if obs_collection_exists(col_name) {
                cmd.args(["--collection", col_name]);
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
        clear_stale_obs_sentinels();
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
        clear_stale_obs_sentinels();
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
        clear_stale_obs_sentinels();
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
            use_isolated_collection: false,
            ..ObsConfig::default()
        };
        let cmd = ObsProcessManager::build_command(&cfg);
        assert_eq!(cmd.get_program(), "obs");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, vec!["--minimize-to-tray", "--disable-missing-files-check"]);

        let cfg_with_flag = ObsConfig {
            executable_path: Some("obs".into()),
            launch_args: vec![
                "--minimize-to-tray".into(),
                "--disable-missing-files-check".into(),
            ],
            use_isolated_collection: false,
            ..ObsConfig::default()
        };
        let cmd2 = ObsProcessManager::build_command(&cfg_with_flag);
        let args2: Vec<_> = cmd2.get_args().collect();
        assert_eq!(
            args2,
            vec!["--minimize-to-tray", "--disable-missing-files-check"]
        );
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
}
