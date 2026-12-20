use crate::state::{WebState, app_error_response};
use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::stream::Stream;
use seshreel_core::LogFilter;
use std::convert::Infallible;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

pub async fn get_logs(State(state): State<WebState>, Query(filter): Query<LogFilter>) -> Response {
    match state.db.logs().query(&filter) {
        Ok(events) => (StatusCode::OK, Json(events)).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn clear_logs(State(state): State<WebState>) -> Response {
    match state.db.logs().clear() {
        Ok(deleted) => (StatusCode::OK, Json(serde_json::json!({ "deleted": deleted }))).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn stream_logs(
    State(state): State<WebState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.logs.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|item| match item {
        Ok(log_event) => serde_json::to_string(&log_event)
            .ok()
            .map(|json| Ok(Event::default().data(json))),
        Err(_) => None,
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}
