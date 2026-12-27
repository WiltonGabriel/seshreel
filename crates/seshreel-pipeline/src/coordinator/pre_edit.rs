use super::SessionCoordinator;
use super::lifecycle::InFlightGuard;
use super::progress::PreEditCommand;
use crate::notifications::notify_event;
use seshreel_core::{AppConfig, EpisodeState, PostRecordEditMode};
use seshreel_watcher::check_smart_pause;
use std::time::Duration;

impl SessionCoordinator {
    /// Schedules recorded episodes through the pre-edit wait state (`AutoDelay` or `WaitConfirmation`)
    /// so the user can inspect raw video, change preset, add context, snooze, or discard before CPU work begins.
    pub(crate) fn enqueue_recorded_episodes(
        &self,
        episode_ids: Vec<String>,
        game_name: String,
        cfg: &AppConfig,
    ) {
        if episode_ids.is_empty() {
            return;
        }
        let db = self.db.clone();
        let secrets = self.secrets.clone();
        let data_dir = self.data_dir.clone();
        let registry = self.progress_registry.clone();
        let focus_tx = self.focus_tx.get().cloned();
        let mode = cfg.rules.post_record_edit_mode;
        let delay_secs = cfg.rules.edit_start_delay_secs as u64;
        let notif_cfg = cfg.notifications.clone();
        let should_focus = cfg.rules.focus_window_on_record_end;
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);

        tokio::spawn(async move {
            let _guard = guard;

            let initial_substate = if mode == PostRecordEditMode::WaitConfirmation {
                "awaiting_edit_confirm"
            } else {
                "waiting_edit"
            };

            let mut receivers = Vec::new();
            for (idx, ep_id) in episode_ids.iter().enumerate() {
                let is_first = idx == 0;
                let substate = if is_first { initial_substate } else { "queued" };
                let _ = db
                    .episodes()
                    .update_state(ep_id, EpisodeState::Processing, Some(substate));
                let rx = registry.register_pre_edit(ep_id).await;
                registry
                    .update_progress(ep_id, |p| {
                        p.stage = substate.to_string();
                        p.awaiting_confirmation =
                            is_first && mode == PostRecordEditMode::WaitConfirmation;
                        p.wait_remaining_secs =
                            if is_first && mode == PostRecordEditMode::AutoDelay {
                                Some(delay_secs)
                            } else {
                                None
                            };
                    })
                    .await;
                receivers.push((ep_id.clone(), rx));
            }

            let notify_body = if mode == PostRecordEditMode::WaitConfirmation {
                format!(
                    "Gravação de '{game_name}' salva. Abra o SeshReel para conferir o vídeo bruto e iniciar a edição."
                )
            } else {
                format!(
                    "Gravação de '{game_name}' salva. A edição começará em {delay_secs}s (abra outro jogo para pausar)."
                )
            };
            notify_event(
                &notif_cfg,
                secrets.as_ref(),
                "SeshReel — Gravação salva",
                &notify_body,
                false,
            )
            .await;

            if should_focus && let Some(tx) = focus_tx {
                let _ = tx.send(());
            }

            for (idx, (ep_id, mut rx)) in receivers.into_iter().enumerate() {
                let mut remaining = if mode == PostRecordEditMode::AutoDelay {
                    Some(delay_secs)
                } else {
                    None
                };
                let mut discarded = false;

                // Drain any early Discard received while an earlier segment was processing.
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        PreEditCommand::Discard { delete_file } => {
                            discard_episode_row(&db, &data_dir, &ep_id, delete_file);
                            discarded = true;
                        }
                        PreEditCommand::StartNow {
                            editing_preset,
                            user_context,
                        } => {
                            apply_pre_edit_overrides(&db, &ep_id, editing_preset, user_context);
                            remaining = Some(0);
                        }
                        PreEditCommand::Snooze(extra) => {
                            remaining = Some(remaining.unwrap_or(0) + extra);
                        }
                    }
                }
                if discarded {
                    registry.remove(&ep_id).await;
                    continue;
                }

                if idx >= 1 {
                    let _ = db.episodes().update_state(
                        &ep_id,
                        EpisodeState::Processing,
                        Some(initial_substate),
                    );
                    let rem = remaining;
                    registry
                        .update_progress(&ep_id, |p| {
                            p.stage = initial_substate.to_string();
                            p.awaiting_confirmation = mode == PostRecordEditMode::WaitConfirmation;
                            p.wait_remaining_secs = rem;
                        })
                        .await;
                }

                loop {
                    // Check for immediate user command first.
                    while let Ok(cmd) = rx.try_recv() {
                        match cmd {
                            PreEditCommand::StartNow {
                                editing_preset,
                                user_context,
                            } => {
                                apply_pre_edit_overrides(&db, &ep_id, editing_preset, user_context);
                                remaining = Some(0);
                            }
                            PreEditCommand::Snooze(extra) => {
                                remaining = Some(remaining.unwrap_or(0) + extra);
                                let _ = db.episodes().update_state(
                                    &ep_id,
                                    EpisodeState::Processing,
                                    Some("waiting_edit"),
                                );
                                let rem = remaining;
                                registry
                                    .update_progress(&ep_id, |p| {
                                        p.stage = "waiting_edit".to_string();
                                        p.awaiting_confirmation = false;
                                        p.wait_remaining_secs = rem;
                                    })
                                    .await;
                            }
                            PreEditCommand::Discard { delete_file } => {
                                discard_episode_row(&db, &data_dir, &ep_id, delete_file);
                                discarded = true;
                            }
                        }
                    }

                    if discarded {
                        registry.remove(&ep_id).await;
                        break;
                    }

                    let user_paused = registry.is_user_paused(&ep_id).await;
                    if remaining == Some(0) && !user_paused {
                        break;
                    }

                    let current_cfg = db.settings().load_config().unwrap_or_default();
                    let game_running = if current_cfg.rules.smart_pause_on_game {
                        let games = db.games().list().unwrap_or_default();
                        let rules = current_cfg.rules.clone();
                        tokio::task::spawn_blocking(move || {
                            check_smart_pause(&rules, &games, false).active_game.is_some()
                        })
                        .await
                        .unwrap_or(false)
                    } else {
                        false
                    };

                    if user_paused {
                        let _ = db.episodes().update_state(
                            &ep_id,
                            EpisodeState::Processing,
                            Some("paused_user"),
                        );
                        registry
                            .update_progress(&ep_id, |p| {
                                p.paused_by_user = true;
                                p.paused_by_game = game_running;
                            })
                            .await;
                    } else if let Some(ref mut secs) = remaining {
                        let _ = db.episodes().update_state(
                            &ep_id,
                            EpisodeState::Processing,
                            Some("waiting_edit"),
                        );
                        registry
                            .update_progress(&ep_id, |p| {
                                p.stage = "waiting_edit".to_string();
                                p.awaiting_confirmation = false;
                                p.paused_by_user = false;
                                p.paused_by_game = game_running;
                                p.wait_remaining_secs = Some(*secs);
                            })
                            .await;

                        if !game_running && *secs > 0 {
                            *secs -= 1;
                        }
                    } else {
                        let _ = db.episodes().update_state(
                            &ep_id,
                            EpisodeState::Processing,
                            Some("awaiting_edit_confirm"),
                        );
                        registry
                            .update_progress(&ep_id, |p| {
                                p.stage = "awaiting_edit_confirm".to_string();
                                p.awaiting_confirmation = true;
                                p.paused_by_user = false;
                                p.paused_by_game = game_running;
                                p.wait_remaining_secs = None;
                            })
                            .await;
                    }

                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(1)) => {}
                        maybe_cmd = rx.recv() => {
                            if let Some(cmd) = maybe_cmd {
                                match cmd {
                                    PreEditCommand::StartNow { editing_preset, user_context } => {
                                        apply_pre_edit_overrides(&db, &ep_id, editing_preset, user_context);
                                        break;
                                    }
                                    PreEditCommand::Snooze(extra) => {
                                        remaining = Some(remaining.unwrap_or(0) + extra);
                                        let _ = db.episodes().update_state(
                                            &ep_id,
                                            EpisodeState::Processing,
                                            Some("waiting_edit"),
                                        );
                                    }
                                    PreEditCommand::Discard { delete_file } => {
                                        discard_episode_row(&db, &data_dir, &ep_id, delete_file);
                                        discarded = true;
                                        registry.remove(&ep_id).await;
                                        break;
                                    }
                                }
                            } else {
                                break;
                            }
                        }
                    }
                }

                if discarded {
                    continue;
                }

                registry.clear_pre_edit(&ep_id).await;
                let _ = crate::processor::process_episode_with_registry(
                    db.clone(),
                    secrets.clone(),
                    data_dir.clone(),
                    ep_id.clone(),
                    true,
                    Some(registry.clone()),
                    true,
                )
                .await;
                registry.remove(&ep_id).await;
            }
        });
    }
}

pub(super) fn apply_pre_edit_overrides(
    db: &seshreel_db::Database,
    ep_id: &str,
    editing_preset: Option<seshreel_core::EditingPreset>,
    user_context: Option<String>,
) {
    if let Ok(Some(ep)) = db.episodes().get(ep_id) {
        let mut overrides = ep.processing_overrides.unwrap_or_default();
        if let Some(preset) = editing_preset {
            overrides.editing_preset_override = Some(preset);
        }
        let next_ctx = user_context.or(ep.user_context);
        let _ = db
            .episodes()
            .update_pre_edit_options(ep_id, next_ctx.as_deref(), Some(&overrides));
    }
}

fn discard_episode_row(
    db: &seshreel_db::Database,
    data_dir: &std::path::Path,
    ep_id: &str,
    delete_file: bool,
) {
    if let Ok(Some(ep)) = db.episodes().get(ep_id) {
        if delete_file {
            let _ = std::fs::remove_file(&ep.source_file_path);
        }
        let _ = db.episodes().delete(ep_id);
        tracing::info!(
            module = "system",
            episode_id = %ep_id,
            "Episódio descartado durante a espera pré-edição (arquivo removido: {delete_file})."
        );
    }
    let _ = std::fs::remove_dir_all(data_dir.join("tmp").join(ep_id));
}
