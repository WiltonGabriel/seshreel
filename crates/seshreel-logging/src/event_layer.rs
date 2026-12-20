use chrono::Utc;
use serde_json::{Map, Value};
use seshreel_core::{LogEvent, LogLevel};
use std::fmt;
use std::sync::atomic::{AtomicI64, Ordering};
use tokio::sync::{broadcast, mpsc};

static LIVE_EVENT_SEQ: AtomicI64 = AtomicI64::new(1_000_000);
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

/// Custom `tracing` layer that captures structured events, persists them asynchronously
/// into SQLite via a bounded channel, and fans them out to live SSE subscribers.
pub struct EventBusLayer {
    db_tx: mpsc::Sender<LogEvent>,
    sse_tx: broadcast::Sender<LogEvent>,
}

impl EventBusLayer {
    pub fn new(db_tx: mpsc::Sender<LogEvent>, sse_tx: broadcast::Sender<LogEvent>) -> Self {
        Self { db_tx, sse_tx }
    }
}

#[derive(Default)]
struct EventVisitor {
    message: String,
    module: Option<String>,
    error_code: Option<String>,
    suggested_action: Option<String>,
    session_id: Option<String>,
    episode_id: Option<String>,
    extras: Map<String, Value>,
}

impl Visit for EventVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "message" => self.message = value.to_string(),
            "module" => self.module = Some(value.to_lowercase()),
            "error_code" => self.error_code = Some(value.to_string()),
            "suggested_action" => self.suggested_action = Some(value.to_string()),
            "session_id" => self.session_id = Some(value.to_string()),
            "episode_id" => self.episode_id = Some(value.to_string()),
            other => {
                self.extras
                    .insert(other.to_string(), Value::String(value.to_string()));
            }
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        let rendered = format!("{value:?}");
        let trimmed = rendered.trim_matches('"').to_string();
        match field.name() {
            "message" => self.message = trimmed,
            "module" => self.module = Some(trimmed.to_lowercase()),
            "error_code" => self.error_code = Some(trimmed),
            "suggested_action" => self.suggested_action = Some(trimmed),
            "session_id" => self.session_id = Some(trimmed),
            "episode_id" => self.episode_id = Some(trimmed),
            other => {
                self.extras.insert(other.to_string(), Value::String(trimmed));
            }
        }
    }
}

fn infer_module(target: &str) -> String {
    let t = target.to_lowercase();
    for known in [
        "obs", "ffmpeg", "ai", "youtube", "storage", "watcher", "secrets", "http", "system",
    ] {
        if t.contains(known) {
            return known.to_string();
        }
    }
    "system".to_string()
}

fn map_level(level: &Level) -> LogLevel {
    match *level {
        Level::TRACE => LogLevel::Trace,
        Level::DEBUG => LogLevel::Debug,
        Level::INFO => LogLevel::Info,
        Level::WARN => LogLevel::Warn,
        Level::ERROR => LogLevel::Error,
    }
}

impl<S: Subscriber> Layer<S> for EventBusLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let meta = event.metadata();
        let mut visitor = EventVisitor::default();
        event.record(&mut visitor);

        if visitor.message.is_empty() {
            return;
        }

        let module = visitor
            .module
            .unwrap_or_else(|| infer_module(meta.target()));

        let fields_json = if visitor.extras.is_empty() {
            None
        } else {
            serde_json::to_string(&visitor.extras).ok()
        };

        let log_event = LogEvent {
            id: LIVE_EVENT_SEQ.fetch_add(1, Ordering::Relaxed),
            timestamp: Utc::now().to_rfc3339(),
            level: map_level(meta.level()),
            module,
            message: visitor.message,
            error_code: visitor.error_code,
            suggested_action: visitor.suggested_action,
            session_id: visitor.session_id,
            episode_id: visitor.episode_id,
            fields_json,
        };

        // Best-effort non-blocking fanout so logging never stalls recording loops.
        let _ = self.sse_tx.send(log_event.clone());
        let _ = self.db_tx.try_send(log_event);
    }
}
