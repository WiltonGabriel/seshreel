use super::SessionCoordinator;
use crate::segments::{discover_session_files, snapshot_video_files};
use seshreel_core::{AppError, ObsController, TestRecordingResult};
use seshreel_obs::ObsWsClient;
use seshreel_web::SECRET_OBS_PASSWORD;
use std::time::Duration;

impl SessionCoordinator {
    /// Records a quick ~5s sample via OBS into `data_dir/tmp/test_rec/`, checks video
    /// resolution / black screen and audio attachment / dB level, then deletes the temp file.
    pub(crate) async fn perform_test_obs_recording(&self) -> Result<TestRecordingResult, AppError> {
        {
            let active = self.active.lock().await;
            if active.is_some() {
                return Err(AppError::obs(
                    "obs_busy_recording",
                    "Já existe uma gravação ativa no momento.",
                    "Finalize a gravação atual antes de executar o teste de 5 segundos.",
                ));
            }
        }
        let _guard = self.transition_lock.lock().await;

        let cfg = self.db.settings().load_config().unwrap_or_default();
        let password = self.secrets.get(SECRET_OBS_PASSWORD).ok().flatten();
        let game_only = cfg.obs.audio_mode.trim().eq_ignore_ascii_case("game_only");
        let client = ObsWsClient::new(cfg.obs.clone(), password);
        let mut launched_by_us = false;

        if game_only {
            let _ = client.prepare_audio_isolation().await;
        }

        match client.connect().await {
            Ok(info) => {
                if info.is_recording {
                    let _ = client.disconnect().await;
                    return Err(AppError::obs(
                        "obs_manual_recording_active",
                        "O OBS já está gravando manualmente.",
                        "Pare a gravação manual no OBS antes de rodar o teste de 5s.",
                    ));
                }
            }
            Err(first_err) if cfg.obs.auto_launch => {
                let mut pm = self.obs_process.lock().await;
                match pm.launch_if_configured(&cfg.obs) {
                    Ok(true) => {
                        launched_by_us = true;
                        drop(pm);
                        let mut connected = false;
                        for _ in 0..24 {
                            tokio::time::sleep(Duration::from_millis(500)).await;
                            if client.connect().await.is_ok() {
                                connected = true;
                                break;
                            }
                            if self.obs_process.lock().await.has_exited() {
                                break;
                            }
                        }
                        if !connected {
                            let _ = client.disconnect().await;
                            self.obs_process
                                .lock()
                                .await
                                .stop_if_launched_by_us_async()
                                .await;
                            return Err(AppError::obs(
                                "obs_auto_launch_timeout",
                                format!(
                                    "OBS foi iniciado, mas não respondeu no WebSocket em 12s ({})",
                                    first_err.root_cause
                                ),
                                "Confirme se o servidor WebSocket está ativo no OBS.",
                            ));
                        }
                    }
                    Ok(false) => {
                        let _ = client.disconnect().await;
                        return Err(first_err);
                    }
                    Err(e) => {
                        let _ = client.disconnect().await;
                        return Err(e);
                    }
                }
            }
            Err(e) => {
                let _ = client.disconnect().await;
                return Err(e);
            }
        }

        let tmp_dir = self.data_dir.join("tmp").join("test_rec");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).map_err(|e| {
            AppError::storage(
                "test_rec_dir_failed",
                format!("Falha ao criar pasta temporária do teste: {e}"),
                "Verifique permissão de escrita na pasta de dados do SeshReel.",
            )
        })?;

        let prev_dir = client.record_directory().await.ok().flatten();
        let _ = client
            .set_record_directory(&tmp_dir.display().to_string())
            .await;
        let pre_existing = snapshot_video_files(Some(tmp_dir.as_path()));

        if let Err(e) = client.start_record_for_game("SeshReel Test", &[]).await {
            if let Some(prev) = prev_dir.as_deref() {
                let _ = client.set_record_directory(prev).await;
            }
            let _ = client.disconnect().await;
            if launched_by_us && cfg.obs.auto_close {
                self.obs_process
                    .lock()
                    .await
                    .stop_if_launched_by_us_async()
                    .await;
            }
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(e);
        }

        tokio::time::sleep(Duration::from_secs(3)).await;
        let obs_audio_attached = if game_only && cfg!(target_os = "linux") {
            tokio::task::spawn_blocking(seshreel_obs::is_obs_capturing_seshreel_sink)
                .await
                .unwrap_or(false)
        } else {
            true
        };
        tokio::time::sleep(Duration::from_secs(2)).await;

        let stop_path = client.stop_record().await.ok().flatten();
        if let Some(prev) = prev_dir.as_deref() {
            let _ = client.set_record_directory(prev).await;
        }
        let _ = client.disconnect().await;
        if launched_by_us && cfg.obs.auto_close {
            self.obs_process
                .lock()
                .await
                .stop_if_launched_by_us_async()
                .await;
        }

        tokio::time::sleep(Duration::from_millis(450)).await;
        let file_path = stop_path
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_file())
            .or_else(|| {
                discover_session_files(Some(tmp_dir.as_path()), &pre_existing, None)
                    .into_iter()
                    .next()
            });

        let Some(path) = file_path else {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(AppError::obs(
                "test_rec_file_missing",
                "O OBS gravou por 5s, mas nenhum arquivo de vídeo foi encontrado.",
                "Verifique o formato e caminho de gravação em OBS > Configurações > Saída > Gravação.",
            ));
        };

        let verification = seshreel_media::analyze_test_recording(&path).await;
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let v = verification?;

        let mut warnings = Vec::new();
        let mut ok = v.has_video;

        if !v.has_video {
            warnings.push("Nenhuma faixa de vídeo válida foi detectada no arquivo.".to_string());
        } else if v.is_black_screen {
            warnings.push(
                "A imagem ficou preta (normal se nenhum jogo estava aberto ou em foco durante os 5s)."
                    .to_string(),
            );
        }

        if !obs_audio_attached {
            ok = false;
            warnings.push(
                "O OBS NÃO conectou à fonte isolada 'SeshReel Audio' (o vídeo gravaria mudo)."
                    .to_string(),
            );
        } else if !v.has_audio_stream {
            ok = false;
            warnings.push(
                "Nenhuma faixa de áudio foi gravada. Confirme se a Faixa 1 está marcada em OBS > Saída > Gravação."
                    .to_string(),
            );
        } else if v.audio_silent {
            warnings.push(
                "Canal de áudio conectado, mas só houve silêncio nos 5s (normal se nenhum jogo estava emitindo som)."
                    .to_string(),
            );
        }

        let audio_desc = if !obs_audio_attached {
            "Áudio isolado DESCONECTADO".to_string()
        } else if let Some(db) = v.max_volume_db {
            if v.audio_silent {
                format!("Áudio conectado (silêncio: {db:.1} dB)")
            } else {
                format!("Áudio OK (pico: {db:.1} dB)")
            }
        } else {
            "Sem faixa de áudio".to_string()
        };

        let video_desc = if v.has_video {
            format!(
                "{}x{} · {:.1}s{}",
                v.width,
                v.height,
                v.duration_secs,
                if v.is_black_screen { " (tela preta)" } else { "" }
            )
        } else {
            "Sem vídeo".to_string()
        };

        let summary = format!("{video_desc} · {audio_desc}");
        tracing::info!(module = "obs", "Teste de gravação (5s): {summary}");

        Ok(TestRecordingResult {
            ok,
            width: v.width,
            height: v.height,
            duration_secs: v.duration_secs,
            is_black_screen: v.is_black_screen,
            has_audio_stream: v.has_audio_stream,
            max_volume_db: v.max_volume_db,
            audio_silent: v.audio_silent,
            obs_audio_attached,
            summary,
            warnings,
        })
    }
}
