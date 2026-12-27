use crate::audio::{
    GameAudioIsolator, ensure_scene_audio_sources, mute_global_obs_audio,
    restore_global_obs_audio, route_game_streams_to_sink,
};
use crate::scene::{DEFAULT_SCENE_NAME, DEFAULT_SOURCE_NAME, fit_scene_item_to_canvas};
use async_trait::async_trait;
use obws::Client;
use seshreel_core::{AppError, ObsConfig, ObsConnectionInfo, ObsController};
use std::sync::Arc;
use tokio::sync::Mutex;

/// Checks if an OBS version string (e.g. "30.2.3", "31.0.0") supports `SplitRecordFile`.
pub fn supports_record_split(obs_version: &str) -> bool {
    let mut parts = obs_version.split('.').filter_map(|p| p.parse::<u32>().ok());
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(0);
    (major > 30) || (major == 30 && minor >= 2)
}

pub struct ObsWsClient {
    config: ObsConfig,
    password: Option<String>,
    client: Arc<Mutex<Option<Client>>>,
    saved_global_mutes: Arc<Mutex<Vec<(String, bool)>>>,
    audio_isolator: Arc<Mutex<GameAudioIsolator>>,
}

impl ObsWsClient {
    pub fn new(config: ObsConfig, password: Option<String>) -> Self {
        Self {
            config,
            password,
            client: Arc::new(Mutex::new(None)),
            saved_global_mutes: Arc::new(Mutex::new(Vec::new())),
            audio_isolator: Arc::new(Mutex::new(GameAudioIsolator::new())),
        }
    }

    /// Pre-creates `seshreel_game_sink` before launching OBS so OBS never binds `pulse-input`
    /// to a missing monitor source during startup.
    pub async fn prepare_audio_isolation(&self) -> Result<bool, AppError> {
        let game_only = self.config.audio_mode.trim().eq_ignore_ascii_case("game_only");
        if !game_only {
            return Ok(false);
        }
        let active = self.audio_isolator.lock().await.activate()?;
        if active {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        Ok(active)
    }

    /// Re-creates `SeshReel Audio` in the active OBS scene to re-bind `pulse-input` cleanly.
    pub async fn repair_isolated_audio_source(
        &self,
        executables: &[String],
    ) -> Result<(), AppError> {
        let guard = self.client.lock().await;
        let client = guard.as_ref().ok_or_else(not_connected_err)?;
        let scene = self
            .config
            .capture_scene
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_SCENE_NAME);
        let _ = ensure_scene_audio_sources(client, scene, &self.config, executables, true).await?;
        Ok(())
    }

    /// One-shot connection test used by the UI Wizard and Settings screens.
    pub async fn test_connection(
        config: &ObsConfig,
        password: Option<&str>,
    ) -> Result<ObsConnectionInfo, AppError> {
        let mut client = Client::connect(&config.host, config.port, password)
            .await
            .map_err(|err| map_connect_err(&config.host, config.port, err))?;

        let version = client.general().version().await.map_err(|e| {
            AppError::obs(
                "obs_version_failed",
                format!("Falha ao consultar versão do OBS: {e}"),
                "Confirme se o OBS Studio está atualizado e respondendo na porta configurada.",
            )
        })?;

        let status = client.recording().status().await.map_err(|e| {
            AppError::obs(
                "obs_status_failed",
                format!("Falha ao consultar status de gravação do OBS: {e}"),
                "Verifique se a sessão do OBS não está travada ou abrindo um diálogo modal.",
            )
        })?;

        let obs_version = version.obs_version.to_string();
        let websocket_version = version.obs_web_socket_version.to_string();
        let split_supported = supports_record_split(&obs_version);
        let note = if !split_supported {
            Some("Esta versão do OBS não suporta corte automático nativo; a sessão seguirá contínua sem interromper a gravação.".to_string())
        } else {
            None
        };

        let _ = client.disconnect().await;

        Ok(ObsConnectionInfo {
            obs_version,
            websocket_version,
            is_recording: status.active,
            split_supported,
            note,
        })
    }
}

#[async_trait]
impl ObsController for ObsWsClient {
    async fn is_connected(&self) -> bool {
        let guard = self.client.lock().await;
        guard.is_some()
    }

    async fn connect(&self) -> Result<ObsConnectionInfo, AppError> {
        let client = Client::connect(&self.config.host, self.config.port, self.password.as_deref())
            .await
            .map_err(|err| map_connect_err(&self.config.host, self.config.port, err))?;

        let version = client.general().version().await.map_err(|e| {
            AppError::obs(
                "obs_version_failed",
                format!("Falha ao consultar versão do OBS: {e}"),
                "Confirme a versão do OBS Studio e reinicie o servidor WebSocket.",
            )
        })?;

        let status = client.recording().status().await.map_err(|e| {
            AppError::obs(
                "obs_status_failed",
                format!("Falha ao consultar gravação no OBS: {e}"),
                "Verifique se o OBS está pronto para gravar.",
            )
        })?;

        let obs_version = version.obs_version.to_string();
        let websocket_version = version.obs_web_socket_version.to_string();
        let split_supported = supports_record_split(&obs_version);

        let mut guard = self.client.lock().await;
        *guard = Some(client);

        Ok(ObsConnectionInfo {
            obs_version,
            websocket_version,
            is_recording: status.active,
            split_supported,
            note: if split_supported {
                None
            } else {
                Some("Corte automático nativo indisponível nesta versão do OBS.".to_string())
            },
        })
    }

    async fn disconnect(&self) -> Result<(), AppError> {
        let saved = {
            let mut g = self.saved_global_mutes.lock().await;
            std::mem::take(&mut *g)
        };
        let client = {
            let mut guard = self.client.lock().await;
            guard.take()
        };
        if let Some(mut c) = client {
            if !saved.is_empty() {
                restore_global_obs_audio(&c, &saved).await;
            }
            let _ = c.disconnect().await;
        }
        self.audio_isolator.lock().await.deactivate();
        Ok(())
    }

    async fn is_recording(&self) -> Result<bool, AppError> {
        let guard = self.client.lock().await;
        let client = guard.as_ref().ok_or_else(not_connected_err)?;
        let status = client.recording().status().await.map_err(|e| {
            AppError::obs(
                "obs_status_failed",
                format!("Falha ao consultar status do OBS: {e}"),
                "Verifique se o OBS ainda está em execução.",
            )
        })?;
        Ok(status.active)
    }

    async fn start_record(&self) -> Result<(), AppError> {
        self.start_record_for_game("", &[]).await
    }

    async fn start_record_for_game(
        &self,
        game_name: &str,
        executables: &[String],
    ) -> Result<(), AppError> {
        let game_only = self.config.audio_mode.trim().eq_ignore_ascii_case("game_only");
        let isolated_active = if game_only {
            match self.audio_isolator.lock().await.activate() {
                Ok(active) => active,
                Err(e) => {
                    tracing::warn!(
                        module = "obs",
                        "Isolamento de áudio do jogo indisponível: {}",
                        e.root_cause
                    );
                    false
                }
            }
        } else {
            false
        };

        // Privacy first: NEVER silently fall back to full desktop audio on Linux when game_only fails.
        if game_only
            && cfg!(target_os = "linux")
            && !isolated_active
            && !self.config.fallback_to_desktop_audio
        {
            return Err(AppError::obs(
                "obs_audio_isolation_failed",
                "Isolamento de áudio 'Só o jogo' falhou e o fallback para áudio do desktop está desativado por privacidade.",
                "Verifique se o PipeWire/PulseAudio (pactl) está ativo, ou habilite o fallback opcional em Ajustes > OBS.",
            ));
        }

        if game_only && !isolated_active && self.config.fallback_to_desktop_audio {
            tracing::warn!(
                module = "obs",
                "Isolamento de áudio falhou; usando áudio do desktop conforme opção explícita em Ajustes > OBS."
            );
        }

        let guard = self.client.lock().await;
        let client = guard.as_ref().ok_or_else(not_connected_err)?;
        let scene = self
            .config
            .capture_scene
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_SCENE_NAME);

        // Switch to dedicated game-only capture scene when configured (non-fatal if absent).
        if self.config.auto_switch_scene
            && let Err(e) = client
                .scenes()
                .set_current_program_scene(obws::requests::scenes::SceneId::Name(scene))
                .await
        {
            tracing::warn!(
                module = "obs",
                "Cena dedicada '{}' não encontrada ao iniciar gravação ({e}); mantendo cena atual.",
                scene
            );
        }

        if self.config.auto_fit_canvas
            && let Err(e) = fit_scene_item_to_canvas(client, scene, DEFAULT_SOURCE_NAME).await
        {
            tracing::warn!(
                module = "obs",
                "Autoajuste de escala falhou (não fatal): {}",
                e.root_cause
            );
        }

        if let Err(e) = ensure_scene_audio_sources(
            client,
            scene,
            &self.config,
            executables,
            isolated_active,
        )
        .await
        {
            tracing::warn!(
                module = "obs",
                "Falha ao configurar fontes de áudio da cena (não fatal): {}",
                e.root_cause
            );
        }

        let saved = mute_global_obs_audio(client, self.config.record_microphone).await;
        *self.saved_global_mutes.lock().await = saved;

        let start_res = client.recording().start().await;
        if let Err(e) = start_res {
            let to_restore = {
                let mut g = self.saved_global_mutes.lock().await;
                std::mem::take(&mut *g)
            };
            restore_global_obs_audio(client, &to_restore).await;
            self.audio_isolator.lock().await.deactivate();
            return Err(AppError::obs(
                "obs_start_failed",
                format!("Não foi possível iniciar a gravação no OBS: {e}"),
                "Verifique se há espaço em disco e se a pasta de saída do OBS existe.",
            ));
        }

        if isolated_active {
            let _ = route_game_streams_to_sink(game_name, executables);
        }
        Ok(())
    }

    async fn split_record_file(&self) -> Result<(), AppError> {
        let guard = self.client.lock().await;
        let client = guard.as_ref().ok_or_else(not_connected_err)?;
        if let Ok(()) = client.recording().split_file().await {
            return Ok(());
        }

        // Audio-safe Stop + Restart fallback when OBS rejects native SplitRecordFile
        // (e.g. hybrid_mp4/manual settings without OBS auto-split enabled).
        // Intentionally preserves `saved_global_mutes` and `audio_isolator` so game audio never breaks.
        tracing::info!(
            module = "obs",
            "SplitRecordFile nativo indisponível no OBS — rotacionando segmento via Parar + Iniciar (áudio isolado preservado)."
        );

        client.recording().stop().await.map_err(|e| {
            AppError::obs(
                "obs_split_restart_failed",
                format!("Falha ao parar gravação para corte automático: {e}"),
                "Verifique o status da gravação no OBS.",
            )
        })?;

        let mut stopped = false;
        for _ in 0..40 {
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            if let Ok(status) = client.recording().status().await
                && !status.active
            {
                stopped = true;
                break;
            }
        }
        if !stopped {
            return Err(AppError::obs(
                "obs_split_restart_failed",
                "OBS não confirmou parada dentro de 6s durante corte automático",
                "Verifique se o OBS está respondendo normalmente.",
            ));
        }

        // Advance >= 1s so OBS timestamped filenames (%YYYY-%MM-%DD %HH-%mm-%ss) never collide.
        tokio::time::sleep(std::time::Duration::from_millis(1100)).await;

        client.recording().start().await.map_err(|e| {
            AppError::obs(
                "obs_split_restart_failed",
                format!("Falha ao retomar gravação após corte automático: {e}"),
                "Verifique se há espaço em disco e se o OBS está pronto para gravar.",
            )
        })?;

        // Wait until OBS reports `status.active == true` so the watchdog never sees
        // a transient false right after Stop+Restart fallback.
        let mut resumed = false;
        for _ in 0..30 {
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            if let Ok(status) = client.recording().status().await
                && status.active
            {
                resumed = true;
                break;
            }
        }
        if !resumed {
            tracing::warn!(
                module = "obs",
                "OBS não confirmou gravação ativa em 4.5s após corte automático; aguardando janela de tolerância."
            );
        }
        Ok(())
    }

    async fn stop_record(&self) -> Result<Option<String>, AppError> {
        let guard = self.client.lock().await;
        let client = guard.as_ref().ok_or_else(not_connected_err)?;
        let res = client.recording().stop().await;
        let saved = {
            let mut g = self.saved_global_mutes.lock().await;
            std::mem::take(&mut *g)
        };
        if !saved.is_empty() {
            restore_global_obs_audio(client, &saved).await;
        }
        self.audio_isolator.lock().await.deactivate();

        let path = res.map_err(|e| {
            AppError::obs(
                "obs_stop_failed",
                format!("Falha ao parar a gravação no OBS: {e}"),
                "Confira o status da gravação diretamente na janela do OBS.",
            )
        })?;
        Ok(Some(path))
    }

    async fn record_directory(&self) -> Result<Option<String>, AppError> {
        let guard = self.client.lock().await;
        let Some(client) = guard.as_ref() else {
            return Ok(None);
        };
        Ok(client.config().record_directory().await.ok())
    }

    async fn set_record_directory(&self, dir: &str) -> Result<(), AppError> {
        let guard = self.client.lock().await;
        let Some(client) = guard.as_ref() else {
            return Err(not_connected_err());
        };
        client
            .config()
            .set_record_directory(dir)
            .await
            .map_err(|e| {
                AppError::obs(
                    "obs_set_record_dir_failed",
                    format!("Falha ao definir pasta de gravação no OBS ('{dir}'): {e}"),
                    "Você também pode ajustar manualmente em OBS > Configurações > Saída > Gravação > Caminho de gravação.",
                )
            })
    }
}

fn not_connected_err() -> AppError {
    AppError::obs(
        "obs_not_connected",
        "Cliente OBS WebSocket ainda não conectado",
        "Verifique se o OBS está aberto com WebSocket v5 ativado.",
    )
}

fn map_connect_err(host: &str, port: u16, err: obws::error::Error) -> AppError {
    let is_local = matches!(
        host.trim().to_ascii_lowercase().as_str(),
        "127.0.0.1" | "localhost" | "::1"
    );
    if is_local && !crate::process::is_obs_process_running() {
        return AppError::obs(
            "obs_not_running",
            "OBS Studio está fechado no momento",
            "Isso é normal — o SeshReel abre o OBS automaticamente quando um jogo iniciar. Abra o OBS apenas se quiser testar a conexão agora.",
        );
    }
    AppError::obs(
        "obs_ws_unreachable",
        format!("OBS Studio não respondeu em {host}:{port} ({err})"),
        "Confirme se o servidor WebSocket está ativado no OBS em Ferramentas > Configurações do Servidor WebSocket, com a porta e senha corretas.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_split_support_by_obs_version() {
        assert!(!supports_record_split("29.1.3"));
        assert!(!supports_record_split("30.1.2"));
        assert!(supports_record_split("30.2.0"));
        assert!(supports_record_split("30.2.3"));
        assert!(supports_record_split("31.0.0"));
    }
}
