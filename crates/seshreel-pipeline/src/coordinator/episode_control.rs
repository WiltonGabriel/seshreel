use super::lifecycle::InFlightGuard;
use super::progress::PreEditCommand;
use super::SessionCoordinator;
use seshreel_core::{AppError, EditingPreset, EpisodeState};
use std::path::{Path, PathBuf};

impl SessionCoordinator {
    pub(crate) async fn handle_retry_episode_ai(&self, episode_id: &str) -> Result<(), AppError> {
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let registry_c = self.progress_registry.clone();
        let ep_id = episode_id.to_string();
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);
        tokio::spawn(async move {
            let _guard = guard;
            let _ = crate::processor::process_episode_with_registry(
                db_c,
                secrets_c,
                data_c,
                ep_id.clone(),
                true,
                Some(registry_c.clone()),
                false,
            )
            .await;
            registry_c.remove(&ep_id).await;
        });
        Ok(())
    }

    pub(crate) async fn handle_publish_episode_without_ai(
        &self,
        episode_id: &str,
    ) -> Result<(), AppError> {
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let registry_c = self.progress_registry.clone();
        let ep_id = episode_id.to_string();
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);
        tokio::spawn(async move {
            let _guard = guard;
            let _ = crate::processor::process_episode_with_registry(
                db_c,
                secrets_c,
                data_c,
                ep_id.clone(),
                false,
                Some(registry_c.clone()),
                false,
            )
            .await;
            registry_c.remove(&ep_id).await;
        });
        Ok(())
    }

    pub(crate) async fn handle_approve_episode(
        &self,
        episode_id: &str,
        title: Option<String>,
        description: Option<String>,
    ) -> Result<(), AppError> {
        let _ = self
            .db
            .episodes()
            .update_state(episode_id, EpisodeState::Processing, Some("publishing"));
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let registry_c = self.progress_registry.clone();
        let ep_id = episode_id.to_string();
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);
        tokio::spawn(async move {
            let _guard = guard;
            let _ = crate::processor::approve_and_publish_episode(
                db_c,
                secrets_c,
                data_c,
                ep_id.clone(),
                title,
                description,
                Some(registry_c.clone()),
            )
            .await;
            registry_c.remove(&ep_id).await;
        });
        Ok(())
    }

    pub(crate) async fn handle_start_episode_now(
        &self,
        episode_id: &str,
        editing_preset: Option<EditingPreset>,
        user_context: Option<String>,
    ) -> Result<(), AppError> {
        let send_res = self
            .progress_registry
            .send_pre_edit(
                episode_id,
                PreEditCommand::StartNow {
                    editing_preset,
                    user_context: user_context.clone(),
                },
            )
            .await;

        if send_res.is_ok() {
            return Ok(());
        }

        // Fallback for episodes persisted in `awaiting_edit_confirm` across app restarts
        // where no in-memory pre-edit channel exists anymore.
        let ep = self.db.episodes().get(episode_id)?.ok_or_else(|| {
            AppError::storage(
                "episode_not_found",
                format!("Episódio '{episode_id}' não encontrado"),
                "Atualize a fila e tente novamente.",
            )
        })?;
        if ep.substate.as_deref() != Some("awaiting_edit_confirm") {
            return send_res;
        }

        super::pre_edit::apply_pre_edit_overrides(
            &self.db,
            episode_id,
            editing_preset,
            user_context,
        );
        let _ = self
            .db
            .episodes()
            .update_state(episode_id, EpisodeState::Processing, Some("queued"));

        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let registry_c = self.progress_registry.clone();
        let ep_id = episode_id.to_string();
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);
        tokio::spawn(async move {
            let _guard = guard;
            let _ = crate::processor::process_episode_with_registry(
                db_c,
                secrets_c,
                data_c,
                ep_id.clone(),
                true,
                Some(registry_c.clone()),
                true,
            )
            .await;
            registry_c.remove(&ep_id).await;
        });
        Ok(())
    }

    pub(crate) async fn handle_toggle_episode_pause(
        &self,
        episode_id: &str,
    ) -> Result<bool, AppError> {
        if self.progress_registry.has_job(episode_id).await {
            let paused = self.progress_registry.toggle_pause(episode_id).await?;
            if let Ok(Some(ep)) = self.db.episodes().get(episode_id) {
                if paused {
                    let _ = self
                        .db
                        .episodes()
                        .update_state(episode_id, ep.state, Some("paused_user"));
                } else {
                    let resume_sub = self
                        .progress_registry
                        .current_stage(episode_id)
                        .await
                        .unwrap_or_else(|| "processing".to_string());
                    let _ = self
                        .db
                        .episodes()
                        .update_state(episode_id, ep.state, Some(&resume_sub));
                }
            }
            return Ok(paused);
        }

        let ep = self.db.episodes().get(episode_id)?.ok_or_else(|| {
            AppError::storage(
                "episode_not_found",
                format!("Episódio '{episode_id}' não encontrado"),
                "Atualize a fila e tente novamente.",
            )
        })?;
        match ep.substate.as_deref() {
            Some("paused_user") | Some("paused_quota") => {
                let _ = self.db.episodes().update_state(
                    episode_id,
                    EpisodeState::Processing,
                    Some("queued"),
                );
                let db_c = self.db.clone();
                let secrets_c = self.secrets.clone();
                let data_c = self.data_dir.clone();
                let registry_c = self.progress_registry.clone();
                let ep_id = episode_id.to_string();
                let guard = InFlightGuard::acquire(&self.in_flight_tasks);
                tokio::spawn(async move {
                    let _guard = guard;
                    let _ = crate::processor::process_episode_with_registry(
                        db_c,
                        secrets_c,
                        data_c,
                        ep_id.clone(),
                        true,
                        Some(registry_c.clone()),
                        false,
                    )
                    .await;
                    registry_c.remove(&ep_id).await;
                });
                Ok(false)
            }
            _ if matches!(ep.state, EpisodeState::Processing | EpisodeState::Uploading) => {
                let _ = self
                    .db
                    .episodes()
                    .update_state(episode_id, ep.state, Some("paused_user"));
                Ok(true)
            }
            _ => Err(AppError::storage(
                "episode_not_pausable",
                "Este episódio não pode ser pausado no estado atual",
                "Atualize a fila e tente novamente.",
            )),
        }
    }

    pub(crate) async fn handle_discard_episode(
        &self,
        episode_id: &str,
        delete_file: bool,
    ) -> Result<(), AppError> {
        let ep = self.db.episodes().get(episode_id)?;
        let mut paths_to_delete: Vec<PathBuf> = Vec::new();
        if delete_file && let Some(ref e) = ep {
            paths_to_delete.push(PathBuf::from(&e.source_file_path));
            if let Some(ref final_path) = e.final_file_path
                && final_path != &e.source_file_path
            {
                paths_to_delete.push(PathBuf::from(final_path));
            }
        }

        let had_job = self
            .progress_registry
            .mark_discarded(episode_id, delete_file, paths_to_delete.clone())
            .await;

        let _ = self.db.episodes().delete(episode_id);
        if let Some(ref e) = ep {
            crate::processor::sync_session_state(&self.db, &e.session_id);
        }

        let _ = std::fs::remove_dir_all(self.data_dir.join("tmp").join(episode_id));
        if delete_file {
            for p in &paths_to_delete {
                let _ = std::fs::remove_file(p);
            }
        }

        if !had_job {
            self.progress_registry.remove(episode_id).await;
        }
        self.invalidate_storage_cache().await;

        tracing::info!(
            module = "system",
            episode_id = %episode_id,
            "Episódio cancelado na fila (arquivo removido: {delete_file})."
        );
        Ok(())
    }

    pub(crate) async fn handle_open_episode_file(
        &self,
        episode_id: &str,
        kind: &str,
    ) -> Result<(), AppError> {
        let ep = self.db.episodes().get(episode_id)?.ok_or_else(|| {
            AppError::storage(
                "episode_not_found",
                format!("Episódio '{episode_id}' não encontrado"),
                "Atualize a lista.",
            )
        })?;
        let pending_edited = self.data_dir.join("tmp").join(episode_id).join("edited.mp4");
        let best_edited_or_source = || {
            if let Some(ref final_path) = ep.final_file_path
                && Path::new(final_path).exists()
            {
                return final_path.clone();
            }
            if pending_edited.exists() {
                return pending_edited.display().to_string();
            }
            ep.source_file_path.clone()
        };
        let target = match kind {
            "edited" | "final" => best_edited_or_source(),
            "folder" => {
                let file_str = best_edited_or_source();
                Path::new(&file_str)
                    .parent()
                    .map(|p| p.display().to_string())
                    .unwrap_or(file_str)
            }
            _ => ep.source_file_path,
        };
        open::that(&target).map_err(|e| {
            AppError::storage(
                "open_file_failed",
                format!("Falha ao abrir '{target}': {e}"),
                "Verifique se o arquivo ainda existe no disco.",
            )
        })
    }
}
