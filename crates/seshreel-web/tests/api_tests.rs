use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use seshreel_core::{AppError, DiskStatus, LiveRecordingStatus, SecretStore};
use seshreel_db::Database;
use seshreel_logging::LogHandle;
use seshreel_web::{CoordinatorHandle, WebState, build_router};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

struct DummySecrets(Mutex<Option<String>>);
impl SecretStore for DummySecrets {
    fn get(&self, _key: &str) -> Result<Option<String>, AppError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn set(&self, _key: &str, value: &str) -> Result<(), AppError> {
        *self.0.lock().unwrap() = Some(value.to_string());
        Ok(())
    }
    fn delete(&self, _key: &str) -> Result<(), AppError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

struct DummyCoordinator;
#[async_trait]
impl CoordinatorHandle for DummyCoordinator {
    async fn live_status(&self) -> LiveRecordingStatus {
        LiveRecordingStatus::default()
    }
    async fn stop_active_recording(&self) -> Result<(), AppError> {
        Ok(())
    }
    async fn start_manual_recording(&self, game_id: i64) -> Result<String, AppError> {
        Ok(format!("manual-{game_id}"))
    }
    async fn retry_episode_ai(&self, _episode_id: &str) -> Result<(), AppError> {
        Ok(())
    }
    async fn publish_episode_without_ai(&self, _episode_id: &str) -> Result<(), AppError> {
        Ok(())
    }
    async fn start_cli_session(&self, game_name: &str, _exe: Option<&str>) -> Result<String, AppError> {
        Ok(format!("sess-{game_name}"))
    }
    async fn end_cli_session(&self, _game_name: &str) -> Result<(), AppError> {
        Ok(())
    }
    async fn disk_status(&self) -> DiskStatus {
        DiskStatus {
            path: "/".into(),
            free_bytes: 50_000_000_000,
            total_bytes: 100_000_000_000,
            free_gb: 46.5,
            min_guard_gb: 10,
            is_low: false,
        }
    }
}

fn test_router() -> axum::Router {
    let state = WebState {
        db: Database::open_in_memory().expect("db"),
        secrets: Arc::new(DummySecrets(Mutex::new(Some("top-secret-password".into())))),
        logs: LogHandle::new_for_test(),
        coordinator: Arc::new(DummyCoordinator),
        logs_dir: PathBuf::from("/nonexistent"),
        focus_tx: None,
    };
    build_router(state)
}

#[tokio::test]
async fn health_games_hooks_and_diagnostics_endpoints_work() {
    let app = test_router();

    // Health
    let res = app
        .clone()
        .oneshot(Request::builder().uri("/api/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let health_bytes = res.into_body().collect().await.unwrap().to_bytes();
    let health_text = String::from_utf8(health_bytes.to_vec()).unwrap();
    assert!(health_text.contains("app_storage"));

    // YouTube status
    let res = app
        .clone()
        .oneshot(Request::builder().uri("/api/youtube/status").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let yt_bytes = res.into_body().collect().await.unwrap().to_bytes();
    let yt_text = String::from_utf8(yt_bytes.to_vec()).unwrap();
    assert!(yt_text.contains("configured"));

    // Storage cleanup uploaded
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/storage/cleanup-uploaded")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let clean_bytes = res.into_body().collect().await.unwrap().to_bytes();
    let clean_text = String::from_utf8(clean_bytes.to_vec()).unwrap();
    assert!(clean_text.contains("removed_count"));

    // Create game
    let body = serde_json::json!({
        "name": "Hades II",
        "executables": ["Hades2.exe"],
        "match_cmdline": true,
        "enabled": true,
        "next_episode_number": 1
    });
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/games")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);

    // List games
    let res = app
        .clone()
        .oneshot(Request::builder().uri("/api/games").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(text.contains("Hades II"));

    // Hook session start
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/hooks/session/start")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"game_name":"Hades II"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // Diagnostics export zip
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/diagnostics/export")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        res.headers().get("content-type").unwrap().to_str().unwrap(),
        "application/zip"
    );
    let zip_bytes = res.into_body().collect().await.unwrap().to_bytes();
    assert!(!zip_bytes.is_empty());

    // Toggle recording enabled
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/recording/enabled")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"enabled":false}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(text.contains("\"recording_enabled\":false"));

    // Cancel recording
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/recording/cancel")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"delete_file":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(text.contains("\"cancelled\":true"));

    // Queue returns completed_today list
    let res = app
        .clone()
        .oneshot(Request::builder().uri("/api/queue").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let q_bytes = res.into_body().collect().await.unwrap().to_bytes();
    let q_text = String::from_utf8(q_bytes.to_vec()).unwrap();
    assert!(q_text.contains("\"completed_today\""));

    // Quota returns AI token/quota summary
    let res = app
        .clone()
        .oneshot(Request::builder().uri("/api/quota").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let qta_bytes = res.into_body().collect().await.unwrap().to_bytes();
    let qta_text = String::from_utf8(qta_bytes.to_vec()).unwrap();
    assert!(qta_text.contains("\"ai\""));

    // Recovery open / delete endpoints respond cleanly
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/recovery/open")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"file_path":"/tmp/sample.mp4"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/recovery/delete")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"file_path":"/tmp/sample.mp4"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}
