#[cfg(target_os = "linux")]
use super::{SESHREEL_MONITOR_SOURCE, SESHREEL_SINK_NAME};
use seshreel_core::AppError;

#[derive(Default)]
pub struct GameAudioIsolator {
    null_sink_module: Option<String>,
    loopback_module: Option<String>,
}

impl GameAudioIsolator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        self.null_sink_module.is_some()
    }

    #[cfg(target_os = "linux")]
    pub fn activate(&mut self) -> Result<bool, AppError> {
        use std::process::Command;

        if self.null_sink_module.is_some() {
            return Ok(true);
        }

        let pactl_ok = Command::new("pactl")
            .arg("info")
            .output()
            .is_ok_and(|o| o.status.success());
        if !pactl_ok {
            tracing::warn!(
                module = "obs",
                "pactl indisponível; captura de áudio seguirá usando saída padrão do sistema."
            );
            return Ok(false);
        }

        cleanup_stale_seshreel_modules();

        let sink_out = Command::new("pactl")
            .args([
                "load-module",
                "module-null-sink",
                &format!("sink_name={SESHREEL_SINK_NAME}"),
                "sink_properties=device.description=SeshReel_Game_Audio",
            ])
            .output()
            .map_err(|e| {
                AppError::obs(
                    "obs_audio_sink_failed",
                    format!("Falha ao criar sink isolado de áudio do jogo: {e}"),
                    "Verifique se o PipeWire/PulseAudio está em execução.",
                )
            })?;

        if !sink_out.status.success() {
            let err = String::from_utf8_lossy(&sink_out.stderr);
            return Err(AppError::obs(
                "obs_audio_sink_failed",
                format!("pactl recusou criar sink isolado: {}", err.trim()),
                "Confirme suporte a module-null-sink no PipeWire.",
            ));
        }

        let sink_id = String::from_utf8_lossy(&sink_out.stdout).trim().to_string();
        if sink_id.is_empty() {
            return Ok(false);
        }
        self.null_sink_module = Some(sink_id);

        // Omit explicit `sink=` so PipeWire dynamically follows @DEFAULT_SINK@ (e.g. headset switch).
        let loop_out = Command::new("pactl")
            .args([
                "load-module",
                "module-loopback",
                &format!("source={SESHREEL_MONITOR_SOURCE}"),
                "latency_msec=20",
            ])
            .output();

        match loop_out {
            Ok(out) if out.status.success() => {
                let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !id.is_empty() {
                    self.loopback_module = Some(id);
                }
            }
            Ok(out) => {
                let err = String::from_utf8_lossy(&out.stderr);
                tracing::warn!(
                    module = "obs",
                    "Loopback do sink isolado falhou ({}); você pode não ouvir o jogo no fone.",
                    err.trim()
                );
            }
            Err(e) => {
                tracing::warn!(
                    module = "obs",
                    "Falha ao executar module-loopback: {e}"
                );
            }
        }

        tracing::info!(
            module = "obs",
            "Isolamento de áudio do jogo ativado ({SESHREEL_SINK_NAME})."
        );
        Ok(true)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn activate(&mut self) -> Result<bool, AppError> {
        Ok(false)
    }

    pub fn deactivate(&mut self) {
        #[cfg(target_os = "linux")]
        {
            use std::process::Command;
            // Move any active streams off `seshreel_game_sink` back to `@DEFAULT_SINK@` before unloading
            // so a still-running game doesn't lose audio on manual stop.
            restore_streams_from_seshreel_sink();
            if let Some(id) = self.loopback_module.take() {
                let _ = Command::new("pactl").args(["unload-module", &id]).output();
            }
            if let Some(id) = self.null_sink_module.take() {
                let _ = Command::new("pactl").args(["unload-module", &id]).output();
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.loopback_module = None;
            self.null_sink_module = None;
        }
    }
}

impl Drop for GameAudioIsolator {
    fn drop(&mut self) {
        self.deactivate();
    }
}

#[cfg(target_os = "linux")]
fn restore_streams_from_seshreel_sink() {
    use std::process::Command;
    let Some(target_sink_idx) = super::routing::find_sink_index(SESHREEL_SINK_NAME) else {
        return;
    };
    let Ok(out) = Command::new("pactl")
        .args(["-f", "json", "list", "sink-inputs"])
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }
    let Ok(serde_json::Value::Array(inputs)) =
        serde_json::from_slice::<serde_json::Value>(&out.stdout)
    else {
        return;
    };
    for si in inputs {
        if si.get("sink").and_then(|v| v.as_u64()) != Some(target_sink_idx) {
            continue;
        }
        if let Some(index) = si.get("index").and_then(|v| v.as_u64()) {
            let _ = Command::new("pactl")
                .args(["move-sink-input", &index.to_string(), "@DEFAULT_SINK@"])
                .output();
        }
    }
}

/// Restores any audio streams routed to `seshreel_game_sink` back to `@DEFAULT_SINK@`
/// and unloads leftover SeshReel null-sink/loopback modules (e.g. after a crash or `kill -9`).
pub fn cleanup_orphaned_game_sink() {
    #[cfg(target_os = "linux")]
    {
        restore_streams_from_seshreel_sink();
        cleanup_stale_seshreel_modules();
    }
}

#[cfg(target_os = "linux")]
fn cleanup_stale_seshreel_modules() {
    use std::process::Command;
    let Ok(out) = Command::new("pactl")
        .args(["list", "short", "modules"])
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut loopbacks = Vec::new();
    let mut sinks = Vec::new();
    for line in text.lines() {
        let mut cols = line.split('\t');
        let Some(id) = cols.next().map(str::trim) else {
            continue;
        };
        let rest = cols.collect::<Vec<_>>().join("\t");
        if rest.contains(&format!("source={SESHREEL_MONITOR_SOURCE}")) {
            loopbacks.push(id.to_string());
        } else if rest.contains(&format!("sink_name={SESHREEL_SINK_NAME}")) {
            sinks.push(id.to_string());
        }
    }
    for id in loopbacks.into_iter().chain(sinks) {
        let _ = Command::new("pactl").args(["unload-module", &id]).output();
    }
}
