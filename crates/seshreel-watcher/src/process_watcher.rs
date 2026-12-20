use crate::matcher::process_matches_game;
use seshreel_core::{Game, RunningProcessCandidate};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, RefreshKind, System, UpdateKind};
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub enum WatcherEvent {
    GameStarted { game_id: i64, game_name: String },
    GameStopped { game_id: i64, game_name: String },
}

/// Passive, non-invasive process monitor using `sysinfo` (zero injection or hooking).
pub fn spawn_process_watcher(
    load_games: impl Fn() -> Vec<Game> + Send + Sync + 'static,
    poll_interval: Duration,
    exit_debounce: Duration,
    tx: mpsc::Sender<WatcherEvent>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut sys = System::new_with_specifics(
            RefreshKind::nothing().with_processes(
                ProcessRefreshKind::nothing()
                    .with_exe(UpdateKind::OnlyIfNotSet)
                    .with_cmd(UpdateKind::OnlyIfNotSet),
            ),
        );
        let mut active: HashMap<i64, String> = HashMap::new();
        let mut missing_since: HashMap<i64, Instant> = HashMap::new();
        let mut ticker = tokio::time::interval(poll_interval);

        loop {
            ticker.tick().await;
            let games = load_games();
            if games.is_empty() {
                continue;
            }

            sys.refresh_processes_specifics(
                sysinfo::ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing()
                    .with_exe(UpdateKind::OnlyIfNotSet)
                    .with_cmd(UpdateKind::OnlyIfNotSet),
            );

            let mut matched_now: HashSet<i64> = HashSet::new();
            for proc_info in sys.processes().values() {
                let proc_name = proc_info.name().to_string_lossy();
                let exe_path = proc_info.exe().map(|p| p.to_string_lossy().to_string());
                let cmdline = proc_info
                    .cmd()
                    .iter()
                    .map(|s| s.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" ");

                for game in &games {
                    if !game.enabled || matched_now.contains(&game.id) {
                        continue;
                    }
                    if process_matches_game(game, &proc_name, exe_path.as_deref(), &cmdline) {
                        matched_now.insert(game.id);
                    }
                }
            }

            for game in &games {
                if matched_now.contains(&game.id) {
                    missing_since.remove(&game.id);
                    if !active.contains_key(&game.id) {
                        active.insert(game.id, game.name.clone());
                        let _ = tx
                            .send(WatcherEvent::GameStarted {
                                game_id: game.id,
                                game_name: game.name.clone(),
                            })
                            .await;
                    }
                } else if active.contains_key(&game.id) {
                    let first_missing = *missing_since.entry(game.id).or_insert_with(Instant::now);
                    if first_missing.elapsed() >= exit_debounce {
                        missing_since.remove(&game.id);
                        if let Some(name) = active.remove(&game.id) {
                            let _ = tx
                                .send(WatcherEvent::GameStopped {
                                    game_id: game.id,
                                    game_name: name,
                                })
                                .await;
                        }
                    }
                }
            }
        }
    })
}

/// Filters out OS background daemons, tray services, and system helpers so the picker
/// surfaces only user-facing games and applications.
pub fn is_system_daemon_process(name: &str, exe_path: Option<&str>, is_proton_or_wine: bool) -> bool {
    let n = name.trim().to_ascii_lowercase();
    if n.is_empty() || n.starts_with('(') || n.starts_with("kworker") || n.starts_with("systemd") {
        return true;
    }

    const BLOCKED_EXACT: &[&str] = &[
        "dbus",
        "dbus-daemon",
        "dbus-broker",
        "dbus-broker-launch",
        "pipewire",
        "pipewire-pulse",
        "wireplumber",
        "polkitd",
        "udisksd",
        "upowerd",
        "rtkit-daemon",
        "accounts-daemon",
        "bluetoothd",
        "cupsd",
        "networkmanager",
        "avahi-daemon",
        "gvfsd",
        "xdg-desktop-portal",
        "xdg-document-portal",
        "xdg-permission-store",
        "svchost.exe",
        "conhost.exe",
        "runtimebroker.exe",
        "dwm.exe",
        "explorer.exe",
        "csrss.exe",
        "wininit.exe",
        "winlogon.exe",
        "services.exe",
        "lsass.exe",
        "fontdrvhost.exe",
    ];
    if BLOCKED_EXACT.contains(&n.as_str()) {
        return true;
    }

    const BLOCKED_PREFIXES: &[&str] = &["at-spi", "xdg-", "gvfs", "gnome-", "kded", "kwin", "plasmashell"];
    if BLOCKED_PREFIXES.iter().any(|p| n.starts_with(p)) {
        return true;
    }

    const BLOCKED_SUFFIXES: &[&str] = &["-daemon", "-tray", "-agent", "-launcher", "-helper", "-broker", "-service"];
    if BLOCKED_SUFFIXES.iter().any(|s| n.ends_with(s)) {
        return true;
    }

    if !is_proton_or_wine
        && let Some(p) = exe_path
    {
        let pl = p.to_ascii_lowercase();
        if pl.starts_with("/usr/lib/")
            || pl.starts_with("/usr/libexec/")
            || pl.starts_with("/lib/")
            || pl.starts_with("/sbin/")
            || pl.starts_with("/usr/sbin/")
        {
            return true;
        }
    }

    false
}

/// Lists deduplicated running user processes to help pick executables from the UI.
pub fn list_running_candidates() -> Vec<RunningProcessCandidate> {
    let mut sys = System::new_with_specifics(
        RefreshKind::nothing().with_processes(
            ProcessRefreshKind::nothing()
                .with_exe(UpdateKind::OnlyIfNotSet)
                .with_cmd(UpdateKind::OnlyIfNotSet),
        ),
    );
    sys.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet),
    );

    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();

    for (pid, proc_info) in sys.processes() {
        let name = proc_info.name().to_string_lossy().to_string();
        let exe_path = proc_info.exe().map(|p| p.to_string_lossy().to_string());
        let cmdline = proc_info
            .cmd()
            .iter()
            .map(|s| s.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ");
        let cmd_lower = cmdline.to_ascii_lowercase();
        let is_proton = name.to_ascii_lowercase().contains("wine") || cmd_lower.contains(".exe");

        if is_system_daemon_process(&name, exe_path.as_deref(), is_proton) {
            continue;
        }

        let exe_hint = if is_proton {
            cmdline
                .split([' ', '"', '\'', '/', '\\'])
                .find(|tok| tok.to_ascii_lowercase().ends_with(".exe"))
                .map(|s| s.to_string())
        } else {
            proc_info
                .exe()
                .and_then(|p| Path::new(p).file_name())
                .map(|n| n.to_string_lossy().to_string())
        };

        let executable = exe_hint.unwrap_or_else(|| name.clone());
        if is_system_daemon_process(&executable, exe_path.as_deref(), is_proton) {
            continue;
        }
        let key = executable.to_ascii_lowercase();
        if key.is_empty() || !seen.insert(key) {
            continue;
        }

        out.push(RunningProcessCandidate {
            pid: pid.as_u32(),
            name,
            executable,
            cmdline_hint: if cmdline.is_empty() {
                None
            } else {
                Some(cmdline.chars().take(120).collect())
            },
            is_proton_or_wine: is_proton,
        });
    }

    out.sort_by(|a, b| a.executable.to_lowercase().cmp(&b.executable.to_lowercase()));
    out.truncate(60);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_out_os_daemons_and_keeps_games_and_apps() {
        assert!(is_system_daemon_process("(sd-pam)", None, false));
        assert!(is_system_daemon_process("accounts-daemon", None, false));
        assert!(is_system_daemon_process("at-spi-bus-launcher", None, false));
        assert!(is_system_daemon_process("example-tray", None, false));
        assert!(is_system_daemon_process("example-daemon", None, false));
        assert!(is_system_daemon_process("svchost.exe", None, true));

        assert!(!is_system_daemon_process("eldenring.exe", None, true));
        assert!(!is_system_daemon_process("Hades2.exe", None, true));
        assert!(!is_system_daemon_process("blender", Some("/usr/bin/blender"), false));
        assert!(!is_system_daemon_process("obs", Some("/usr/bin/obs"), false));
    }
}
