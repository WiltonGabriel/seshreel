use super::SessionCoordinator;
use super::lifecycle::InFlightGuard;
use chrono::Utc;
use seshreel_core::{
    AppError, DestinationMode, ImportVideoOptions, SessionState, TriggerMode,
    UploadProcessingMode, VideoFormatOverride,
};
use seshreel_media::{detect_is_short, probe_video};
use std::path::PathBuf;

impl SessionCoordinator {
    pub(crate) async fn perform_import_video_path(
        &self,
        file_path: PathBuf,
        options: ImportVideoOptions,
    ) -> Result<String, AppError> {
        if !file_path.exists() {
            return Err(AppError::storage(
                "import_file_missing",
                format!("Arquivo não encontrado: {}", file_path.display()),
                "Selecione um arquivo de vídeo válido.",
            ));
        }

        let cfg = self.db.settings().load_config().unwrap_or_default();
        let game = match options.game_id {
            Some(id) => self.db.games().get(id)?.ok_or_else(|| {
                AppError::storage(
                    "game_not_found",
                    format!("App/projeto {id} não encontrado"),
                    "Selecione um app/projeto válido.",
                )
            })?,
            None => self.db.games().ensure_by_name("Uploads", None)?,
        };

        let target_path = if options.copy_into_imports {
            let imports_dir = self.data_dir.join("imports");
            let _ = tokio::fs::create_dir_all(&imports_dir).await;
            let fname = file_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("video.mp4");
            let dest = imports_dir.join(format!("{}_{}", Utc::now().timestamp_millis(), fname));
            tokio::fs::copy(&file_path, &dest).await.map_err(|e| {
                AppError::storage(
                    "import_copy_failed",
                    format!("Falha ao copiar vídeo para imports: {e}"),
                    "Verifique o espaço em disco.",
                )
            })?;
            dest
        } else {
            file_path
        };

        let is_short = match options.video_format {
            VideoFormatOverride::Short => true,
            VideoFormatOverride::Long => false,
            VideoFormatOverride::Auto => {
                if cfg.editing.auto_detect_shorts {
                    probe_video(&target_path)
                        .await
                        .map(|p| {
                            detect_is_short(
                                &p,
                                cfg.editing.short_max_duration_secs,
                                cfg.editing.short_require_vertical,
                            )
                        })
                        .unwrap_or(false)
                } else {
                    false
                }
            }
        };

        let session = self.db.sessions().create(game.id, TriggerMode::Manual, false)?;
        let ep_num = self.db.games().increment_episode_number(game.id)?;
        let dest = if options.upload_mode == UploadProcessingMode::EditOnly {
            DestinationMode::Local
        } else {
            game.destination_override.unwrap_or(cfg.destination.mode)
        };
        let overrides = options.to_processing_overrides();
        let ep = self.db.episodes().create_with_overrides(
            &session.id,
            game.id,
            ep_num,
            &target_path.display().to_string(),
            dest,
            options.user_context.as_deref(),
            is_short,
            Some(&overrides),
        )?;
        let _ = self
            .db
            .sessions()
            .finish(&session.id, SessionState::Processing, 0);

        self.invalidate_storage_cache().await;

        let ep_id = ep.id.clone();
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let registry_c = self.progress_registry.clone();
        let use_ai = options.use_ai;
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);
        tokio::spawn(async move {
            let _guard = guard;
            let _ = crate::processor::process_episode_with_registry(
                db_c,
                secrets_c,
                data_c,
                ep_id.clone(),
                use_ai,
                Some(registry_c.clone()),
                false,
            )
            .await;
            registry_c.remove(&ep_id).await;
        });

        tracing::info!(
            module = "system",
            episode_id = %ep.id,
            "Vídeo importado para a fila ({}): {}",
            if is_short { "Short/TikTok" } else { "Longo" },
            target_path.display()
        );

        Ok(ep.id)
    }
}
