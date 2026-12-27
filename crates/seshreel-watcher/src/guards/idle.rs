#[cfg(target_os = "linux")]
use std::process::Command;

/// Parses a `dbus-send --print-reply` output line containing `uint64 <ms>` or `uint32 <secs>`
/// into milliseconds.
pub fn parse_dbus_idle_ms(stdout: &str) -> Option<u64> {
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("uint64 ")
            && let Ok(ms) = rest.trim().parse::<u64>()
        {
            return Some(ms);
        }
        if let Some(rest) = trimmed.strip_prefix("uint32 ")
            && let Ok(secs) = rest.trim().parse::<u64>()
        {
            return Some(secs.saturating_mul(1000));
        }
    }
    None
}

/// Parses `xprintidle` stdout (milliseconds as plain integer).
pub fn parse_xprintidle_ms(stdout: &str) -> Option<u64> {
    stdout.trim().parse::<u64>().ok()
}

/// Returns best-effort user input idle duration in seconds, or `None` if the current
/// display server/OS does not expose idle time cleanly.
pub fn system_idle_secs() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = Command::new("dbus-send")
            .args([
                "--print-reply",
                "--dest=org.gnome.Mutter.IdleMonitor",
                "/org/gnome/Mutter/IdleMonitor/Core",
                "org.gnome.Mutter.IdleMonitor.GetIdletime",
            ])
            .output()
            && out.status.success()
            && let Some(ms) = parse_dbus_idle_ms(&String::from_utf8_lossy(&out.stdout))
        {
            return Some(ms / 1000);
        }

        if let Ok(out) = Command::new("dbus-send")
            .args([
                "--print-reply",
                "--dest=org.freedesktop.ScreenSaver",
                "/ScreenSaver",
                "org.freedesktop.ScreenSaver.GetSessionIdleTime",
            ])
            .output()
            && out.status.success()
            && let Some(ms) = parse_dbus_idle_ms(&String::from_utf8_lossy(&out.stdout))
        {
            return Some(ms / 1000);
        }

        if let Ok(out) = Command::new("xprintidle").output()
            && out.status.success()
            && let Some(ms) = parse_xprintidle_ms(&String::from_utf8_lossy(&out.stdout))
        {
            return Some(ms / 1000);
        }

        None
    }

    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        #[allow(clippy::upper_case_acronyms)]
        struct LASTINPUTINFO {
            cb_size: u32,
            dw_time: u32,
        }
        unsafe extern "system" {
            fn GetLastInputInfo(plii: *mut LASTINPUTINFO) -> i32;
            fn GetTickCount() -> u32;
        }
        let mut lii = LASTINPUTINFO {
            cb_size: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dw_time: 0,
        };
        let ok = unsafe { GetLastInputInfo(&mut lii) };
        if ok != 0 {
            let now = unsafe { GetTickCount() };
            let elapsed_ms = now.wrapping_sub(lii.dw_time);
            return Some((elapsed_ms / 1000) as u64);
        }
        None
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mutter_and_freedesktop_dbus_idle_outputs() {
        let mutter = "method return time=123 sender=:1.12\n   uint64 90500\n";
        assert_eq!(parse_dbus_idle_ms(mutter), Some(90_500));

        let screensaver = "method return time=123 sender=:1.12\n   uint32 120\n";
        assert_eq!(parse_dbus_idle_ms(screensaver), Some(120_000));

        assert_eq!(parse_dbus_idle_ms("invalid output"), None);
    }

    #[test]
    fn parses_xprintidle_output() {
        assert_eq!(parse_xprintidle_ms("45000\n"), Some(45_000));
        assert_eq!(parse_xprintidle_ms("not-a-number"), None);
    }
}
