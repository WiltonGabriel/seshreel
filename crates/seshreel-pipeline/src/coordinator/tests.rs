use super::*;
use seshreel_core::{AppError, AppKind, DestinationMode, EpisodeState, GameInput, SessionState};
use seshreel_web::CoordinatorHandle;
use std::path::Path;

struct MemSecrets;
impl SecretStore for MemSecrets {
    fn get(&self, _key: &str) -> Result<Option<String>, AppError> {
        Ok(None)
    }
    fn set(&self, _key: &str, _value: &str) -> Result<(), AppError> {
        Ok(())
    }
    fn delete(&self, _key: &str) -> Result<(), AppError> {
        Ok(())
    }
}

fn unique_tmp_dir(prefix: &str) -> PathBuf {
    let nanos = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    std::env::temp_dir().join(format!("seshreel-{prefix}-{}-{nanos}", std::process::id()))
}

fn make_coordinator(tmp: &Path) -> SessionCoordinator {
    let db = Database::open_in_memory().expect("in-memory db");
    SessionCoordinator::new(db, Arc::new(MemSecrets), tmp.to_path_buf())
}

fn sample_game_input(name: &str, exe: &str) -> GameInput {
    GameInput {
        name: name.into(),
        app_kind: AppKind::Game,
        executables: vec![exe.into()],
        match_cmdline: true,
        enabled: true,
        destination_override: None,
        auto_playlist: false,
        next_episode_number: 1,
        custom_ai_prompt: None,
        local_folder_name: None,
        editing_preset_override: None,
        thumbnail_style_override: None,
        youtube_privacy_override: None,
        start_delay_secs_override: None,
    }
}

#[tokio::test]
async fn recording_enabled_toggle_blocks_auto_cli_and_manual_recording() {
    let tmp = unique_tmp_dir("toggle");
    let _ = std::fs::create_dir_all(&tmp);
    let coord = make_coordinator(&tmp);

    let game = coord
        .db
        .games()
        .create(&sample_game_input("Test Game", "testgame.exe"))
        .expect("create game");

    assert!(coord.live_status().await.recording_enabled);
    assert!(!coord.set_recording_enabled(false).await.expect("disable"));
    assert!(
        !coord
            .db
            .settings()
            .load_config()
            .unwrap()
            .rules
            .recording_enabled
    );
    assert!(!coord.live_status().await.recording_enabled);

    let cli_res = coord
        .start_cli_session("Test Game", Some("testgame.exe"))
        .await
        .expect("cli session");
    assert_eq!(cli_res, "recording_disabled");
    assert!(coord.active.lock().await.is_none());
    assert!(coord.pending_start.lock().await.is_none());

    coord
        .handle_watcher_event(WatcherEvent::GameStarted {
            game_id: game.id,
            game_name: game.name.clone(),
        })
        .await;
    assert!(coord.active.lock().await.is_none());
    assert!(coord.pending_start.lock().await.is_none());

    let manual_err = coord
        .start_manual_recording(game.id)
        .await
        .expect_err("manual should fail when disabled");
    assert_eq!(manual_err.code, "recording_disabled");

    let _ = std::fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn discard_episode_cleans_db_tmp_and_optionally_source_file() {
    let tmp = unique_tmp_dir("discard");
    let _ = std::fs::create_dir_all(&tmp);
    let coord = make_coordinator(&tmp);

    let game = coord
        .db
        .games()
        .create(&sample_game_input("Discard Game", "dg.exe"))
        .expect("create game");

    // Case 1: delete_file = false keeps source file, removes DB row + tmp dir + hides from progress map
    let sess1 = coord
        .db
        .sessions()
        .create(game.id, TriggerMode::Manual, false)
        .unwrap();
    let src1 = tmp.join("keep.mp4");
    std::fs::write(&src1, b"video1").unwrap();
    let ep1 = coord
        .db
        .episodes()
        .create(
            &sess1.id,
            game.id,
            1,
            &src1.display().to_string(),
            DestinationMode::Local,
        )
        .unwrap();
    let tmp1 = tmp.join("tmp").join(&ep1.id);
    std::fs::create_dir_all(&tmp1).unwrap();
    coord.progress_registry.ensure_job(&ep1.id, "editing").await;
    assert!(coord.episode_progress_map().await.contains_key(&ep1.id));

    coord
        .discard_episode(&ep1.id, false)
        .await
        .expect("discard keep");
    assert!(coord.db.episodes().get(&ep1.id).unwrap().is_none());
    assert!(!tmp1.exists());
    assert!(src1.exists());
    assert!(coord.progress_registry.is_discarded(&ep1.id).await);
    assert!(!coord.episode_progress_map().await.contains_key(&ep1.id));

    // Case 2: delete_file = true also deletes the source file
    let sess2 = coord
        .db
        .sessions()
        .create(game.id, TriggerMode::Manual, false)
        .unwrap();
    let src2 = tmp.join("delete.mp4");
    std::fs::write(&src2, b"video2").unwrap();
    let ep2 = coord
        .db
        .episodes()
        .create(
            &sess2.id,
            game.id,
            2,
            &src2.display().to_string(),
            DestinationMode::Local,
        )
        .unwrap();
    let tmp2 = tmp.join("tmp").join(&ep2.id);
    std::fs::create_dir_all(&tmp2).unwrap();

    coord
        .discard_episode(&ep2.id, true)
        .await
        .expect("discard delete");
    assert!(coord.db.episodes().get(&ep2.id).unwrap().is_none());
    assert!(!tmp2.exists());
    assert!(!src2.exists());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn recover_stale_sessions_marks_old_processing_failed_without_touching_recovered_recording() {
    let tmp = unique_tmp_dir("recovery-race");
    let out_dir = tmp.join("recordings");
    std::fs::create_dir_all(&out_dir).unwrap();
    let coord = make_coordinator(&tmp);

    let mut cfg = coord.db.settings().load_config().unwrap_or_default();
    cfg.destination.local_output_dir = Some(out_dir.display().to_string());
    coord.db.settings().save_config(&cfg).unwrap();

    let game = coord
        .db
        .games()
        .create(&sample_game_input("Recovery Game", "rg.exe"))
        .expect("create game");

    // Pre-existing stuck processing episode should be marked failed.
    let old_sess = coord
        .db
        .sessions()
        .create(game.id, TriggerMode::Manual, false)
        .unwrap();
    let _ = coord
        .db
        .sessions()
        .finish(&old_sess.id, SessionState::Processing, 100);
    let old_ep = coord
        .db
        .episodes()
        .create(
            &old_sess.id,
            game.id,
            1,
            &out_dir.join("old.mp4").display().to_string(),
            DestinationMode::Local,
        )
        .unwrap();

    // Interrupted recording session with an untracked video file on disk.
    let rec_sess = coord
        .db
        .sessions()
        .create(game.id, TriggerMode::Watcher, false)
        .unwrap();
    let rec_file = out_dir.join("recovered.mp4");
    std::fs::write(&rec_file, vec![0u8; 200_000]).unwrap();

    coord.recover_stale_sessions();

    // Pre-existing processing episode must be failed with `recovered_after_crash`.
    let old_after = coord.db.episodes().get(&old_ep.id).unwrap().unwrap();
    assert_eq!(old_after.state, EpisodeState::Failed);
    assert_eq!(
        old_after.error_code.as_deref(),
        Some("recovered_after_crash")
    );

    // Recovered episode for `rec_sess` must exist and NOT be stamped `recovered_after_crash`.
    let queue = coord.db.episodes().list_queue().unwrap();
    let recovered_ep = queue
        .iter()
        .find(|e| e.session_id == rec_sess.id)
        .expect("recovered episode created");
    assert_ne!(
        recovered_ep.error_code.as_deref(),
        Some("recovered_after_crash")
    );
    assert_ne!(recovered_ep.state, EpisodeState::Failed);

    let _ = std::fs::remove_dir_all(&tmp);
}
