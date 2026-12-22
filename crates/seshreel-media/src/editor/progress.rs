use seshreel_core::{AppError, ErrorModule};
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::watch;

#[derive(Debug, Clone, Default)]
pub struct FfmpegProgressUpdate {
    pub percent: f32,
    pub speed: Option<String>,
    pub fps: Option<f32>,
    pub eta_secs: Option<u64>,
    pub output_size_bytes: u64,
}

#[derive(Debug, Default)]
pub struct ProgressAccum {
    pub out_time_secs: f64,
    pub speed_ratio: Option<f64>,
    pub speed_str: Option<String>,
    pub fps: Option<f32>,
    pub total_size: u64,
}

#[derive(Clone, Default)]
pub struct FfmpegRunHooks {
    pub on_pid: Option<Arc<dyn Fn(u32) + Send + Sync>>,
    pub on_progress: Option<Arc<dyn Fn(FfmpegProgressUpdate) + Send + Sync>>,
    pub on_log_line: Option<Arc<dyn Fn(String) + Send + Sync>>,
    pub cancel_rx: Option<watch::Receiver<bool>>,
}

/// Parses one `key=value` line from FFmpeg `-progress pipe:1`.
/// Emits a structured update whenever `progress=continue` or `progress=end`.
pub fn parse_progress_kv(
    line: &str,
    state: &mut ProgressAccum,
    total_duration_secs: f64,
) -> Option<FfmpegProgressUpdate> {
    let trimmed = line.trim();
    let (key, val) = trimmed.split_once('=')?;
    match key {
        "out_time_us" | "out_time_ms" => {
            if let Ok(us) = val.parse::<i64>()
                && us >= 0
            {
                state.out_time_secs = us as f64 / 1_000_000.0;
            }
        }
        "fps" => {
            if let Ok(f) = val.parse::<f32>()
                && f.is_finite()
                && f >= 0.0
            {
                state.fps = Some(f);
            }
        }
        "speed" => {
            let s = val.trim();
            if s != "N/A" && !s.is_empty() {
                state.speed_str = Some(s.to_string());
                state.speed_ratio = s
                    .trim_end_matches('x')
                    .parse::<f64>()
                    .ok()
                    .filter(|r| r.is_finite() && *r > 0.0);
            }
        }
        "total_size" => {
            if let Ok(bytes) = val.parse::<u64>() {
                state.total_size = bytes;
            }
        }
        "progress" => {
            let is_end = val.trim() == "end";
            let percent = if is_end {
                100.0
            } else if total_duration_secs > 0.1 {
                ((state.out_time_secs / total_duration_secs) * 100.0).clamp(0.0, 99.9) as f32
            } else {
                0.0
            };
            let eta_secs = if is_end {
                Some(0)
            } else if total_duration_secs > 0.1
                && let Some(ratio) = state.speed_ratio
            {
                let rem = (total_duration_secs - state.out_time_secs).max(0.0);
                Some((rem / ratio).round() as u64)
            } else {
                None
            };
            return Some(FfmpegProgressUpdate {
                percent,
                speed: state.speed_str.clone(),
                fps: state.fps,
                eta_secs,
                output_size_bytes: state.total_size,
            });
        }
        _ => {}
    }
    None
}

/// Builds an FFmpeg command configured to run at low CPU priority so games and desktop UI stay responsive.
pub fn build_low_priority_ffmpeg_command(bin: &str) -> Command {
    #[cfg(unix)]
    {
        if command_exists_in_path("nice") {
            let mut cmd = Command::new("nice");
            cmd.args(["-n", "15", bin]);
            return cmd;
        }
        Command::new(bin)
    }

    #[cfg(windows)]
    {
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = Command::new(bin);
        cmd.creation_flags(BELOW_NORMAL_PRIORITY_CLASS | CREATE_NO_WINDOW);
        cmd
    }

    #[cfg(not(any(unix, windows)))]
    {
        Command::new(bin)
    }
}

#[cfg(unix)]
fn command_exists_in_path(name: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| dir.join(name).is_file())
}

/// Spawns an FFmpeg command, streams stdout progress (`-progress pipe:1`) and stderr logs concurrently,
/// notifies `on_pid`, supports cancellation via `cancel_rx`, and returns collected stderr on exit.
pub async fn run_ffmpeg_streaming(
    cmd: &mut Command,
    total_duration_secs: f64,
    hooks: Option<&FfmpegRunHooks>,
) -> Result<String, AppError> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().map_err(|e| {
        AppError::new(
            ErrorModule::Ffmpeg,
            "edit_ffmpeg_missing",
            format!("Falha ao executar FFmpeg: {e}"),
            "Verifique se o FFmpeg está instalado e disponível no PATH.",
        )
    })?;

    if let Some(pid) = child.id()
        && let Some(cb) = hooks.and_then(|h| h.on_pid.as_ref())
    {
        cb(pid);
    }

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let on_prog = hooks.and_then(|h| h.on_progress.clone());
    let stdout_task = tokio::spawn(async move {
        let Some(out) = stdout else {
            return;
        };
        let mut lines = BufReader::new(out).lines();
        let mut acc = ProgressAccum::default();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(update) = parse_progress_kv(&line, &mut acc, total_duration_secs)
                && let Some(cb) = &on_prog
            {
                cb(update);
            }
        }
    });

    let on_log = hooks.and_then(|h| h.on_log_line.clone());
    let stderr_task = tokio::spawn(async move {
        let mut collected = String::new();
        let Some(err) = stderr else {
            return collected;
        };
        let mut lines = BufReader::new(err).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if collected.len() < 128 * 1024 {
                collected.push_str(&line);
                collected.push('\n');
            }
            if let Some(cb) = &on_log {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    cb(trimmed.to_string());
                }
            }
        }
        collected
    });

    let mut cancelled = false;
    let status = if let Some(mut cancel_rx) = hooks.and_then(|h| h.cancel_rx.clone()) {
        if *cancel_rx.borrow() {
            cancelled = true;
            let _ = child.kill().await;
            child.wait().await
        } else {
            tokio::select! {
                res = child.wait() => res,
                _ = async {
                    while cancel_rx.changed().await.is_ok() {
                        if *cancel_rx.borrow_and_update() {
                            break;
                        }
                    }
                } => {
                    cancelled = true;
                    let _ = child.kill().await;
                    child.wait().await
                }
            }
        }
    } else {
        child.wait().await
    };

    let _ = stdout_task.await;
    let stderr_text = stderr_task.await.unwrap_or_default();

    if cancelled {
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "ffmpeg_cancelled",
            "Processo FFmpeg cancelado pelo usuário",
            "Prosseguindo sem a etapa cancelada.",
        ));
    }

    let exit_status = status.map_err(|e| {
        AppError::new(
            ErrorModule::Ffmpeg,
            "ffmpeg_wait_failed",
            format!("Falha ao aguardar FFmpeg: {e}"),
            "Verifique o status do processo.",
        )
    })?;

    if !exit_status.success() {
        let preview: String = stderr_text.chars().take(280).collect();
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "edit_render_failed",
            format!("FFmpeg retornou erro ({exit_status}): {preview}"),
            "Verifique os detalhes no console da Fila.",
        ));
    }

    Ok(stderr_text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ffmpeg_progress_stream_with_eta() {
        let mut acc = ProgressAccum::default();
        assert!(parse_progress_kv("fps=58.5", &mut acc, 100.0).is_none());
        assert!(parse_progress_kv("out_time_us=50000000", &mut acc, 100.0).is_none());
        assert!(parse_progress_kv("speed=2.0x", &mut acc, 100.0).is_none());
        assert!(parse_progress_kv("total_size=1048576", &mut acc, 100.0).is_none());

        let update = parse_progress_kv("progress=continue", &mut acc, 100.0).expect("update");
        assert!((update.percent - 50.0).abs() < 0.1);
        assert_eq!(update.speed.as_deref(), Some("2.0x"));
        assert_eq!(update.fps, Some(58.5));
        assert_eq!(update.eta_secs, Some(25));
        assert_eq!(update.output_size_bytes, 1_048_576);

        let end = parse_progress_kv("progress=end", &mut acc, 100.0).expect("end");
        assert_eq!(end.percent, 100.0);
        assert_eq!(end.eta_secs, Some(0));
    }
}
