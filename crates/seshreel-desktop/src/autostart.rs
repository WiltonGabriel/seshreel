use std::path::Path;

/// Builds the XDG autostart `.desktop` entry contents for Linux desktops.
#[cfg(any(target_os = "linux", test))]
pub fn build_linux_desktop_entry(exe_path: &Path) -> String {
    let exe = exe_path.display();
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=SeshReel\n\
         Comment=Gravação automática via OBS e Central de Upload\n\
         Exec=\"{exe}\" --minimized\n\
         Icon=seshreel\n\
         Terminal=false\n\
         Categories=AudioVideo;Video;Recorder;\n\
         StartupNotify=false\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

/// Synchronizes OS login autostart with the user's `launch_at_login` preference.
pub fn sync_autostart(enabled: bool) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    sync_autostart_for_exe(&exe, enabled);
}

#[cfg(target_os = "linux")]
pub fn sync_autostart_for_exe(exe_path: &Path, enabled: bool) {
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
        return;
    };
    let autostart_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
        .join("autostart");
    let desktop_file = autostart_dir.join("seshreel.desktop");

    if enabled {
        let _ = std::fs::create_dir_all(&autostart_dir);
        let content = build_linux_desktop_entry(exe_path);
        if let Err(e) = std::fs::write(&desktop_file, content) {
            tracing::warn!(
                module = "system",
                "Não foi possível configurar autostart em '{}': {e}",
                desktop_file.display()
            );
        }
    } else if desktop_file.exists() {
        let _ = std::fs::remove_file(&desktop_file);
    }
}

#[cfg(target_os = "windows")]
pub fn sync_autostart_for_exe(exe_path: &Path, enabled: bool) {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    let mut cmd = Command::new("reg");
    if enabled {
        let value = format!("\"{}\" --minimized", exe_path.display());
        cmd.args(["add", RUN_KEY, "/v", "SeshReel", "/t", "REG_SZ", "/d", &value, "/f"]);
    } else {
        cmd.args(["delete", RUN_KEY, "/v", "SeshReel", "/f"]);
    }
    let _ = cmd
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn sync_autostart_for_exe(_exe_path: &Path, _enabled: bool) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn builds_valid_linux_autostart_entry() {
        let entry = build_linux_desktop_entry(&PathBuf::from("/home/user/.local/bin/seshreel-desktop"));
        assert!(entry.contains("Exec=\"/home/user/.local/bin/seshreel-desktop\" --minimized"));
        assert!(entry.contains("X-GNOME-Autostart-enabled=true"));
        assert!(entry.contains("Terminal=false"));
    }
}
