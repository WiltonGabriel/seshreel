use crate::commands::DesktopState;
use seshreel_web::CoordinatorHandle;
use std::time::Duration;
use tauri::{AppHandle, Manager, tray::TrayIcon};

pub fn spawn_tray_tooltip_loop(app_handle: AppHandle, tray: TrayIcon) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(3));
        loop {
            ticker.tick().await;
            let Some(state) = app_handle.try_state::<DesktopState>() else {
                continue;
            };
            let live = state.coordinator.live_status().await;
            let label = if live.active {
                format!(
                    "SeshReel — Gravando {}",
                    live.game_name.as_deref().unwrap_or("sessão")
                )
            } else if let Some(ref f) = live.finalizing {
                if f.stage == "merging" {
                    match f.percent {
                        Some(pct) => format!("SeshReel — Unindo partes ({pct:.0}%)"),
                        None => "SeshReel — Unindo partes...".to_string(),
                    }
                } else {
                    "SeshReel — Finalizando gravação...".to_string()
                }
            } else if let Some(secs) = live.pending_start_in_secs {
                format!("SeshReel — Iniciando gravação ({secs}s)")
            } else {
                let progress = state.coordinator.episode_progress_map().await;
                if let Some(p) = progress.values().next() {
                    if p.awaiting_confirmation {
                        "SeshReel — Aguardando confirmação para editar".to_string()
                    } else if let Some(rem) = p.wait_remaining_secs {
                        format!("SeshReel — Edição em {rem}s")
                    } else if p.stage == "uploading" {
                        format!("SeshReel — Enviando {:.0}%", p.percent)
                    } else if p.stage == "merging" {
                        format!("SeshReel — Unindo partes {:.0}%", p.percent)
                    } else if p.paused_by_game || p.paused_by_user {
                        "SeshReel — Edição pausada".to_string()
                    } else if p.stage == "editing" || p.stage == "subtitling" {
                        format!("SeshReel — Editando {:.0}%", p.percent)
                    } else {
                        "SeshReel — Processando...".to_string()
                    }
                } else if !live.recording_enabled {
                    "SeshReel — Desligado (não grava)".to_string()
                } else {
                    "SeshReel — Pronto".to_string()
                }
            };
            let _ = tray.set_tooltip(Some(label));
        }
    });
}
