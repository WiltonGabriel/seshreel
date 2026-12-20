use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

/// Subsystems used to classify typed errors and structured logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorModule {
    Obs,
    Ffmpeg,
    Ai,
    Youtube,
    Storage,
    Watcher,
    Config,
    Secrets,
    System,
}

impl ErrorModule {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Obs => "obs",
            Self::Ffmpeg => "ffmpeg",
            Self::Ai => "ai",
            Self::Youtube => "youtube",
            Self::Storage => "storage",
            Self::Watcher => "watcher",
            Self::Config => "config",
            Self::Secrets => "secrets",
            Self::System => "system",
        }
    }
}

impl fmt::Display for ErrorModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Serializable error payload returned by the HTTP API and stored in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorPayload {
    pub module: ErrorModule,
    pub code: String,
    pub root_cause: String,
    pub suggested_action: String,
}

/// Strongly typed application error carrying root cause and actionable guidance.
#[derive(Debug, Clone, Error)]
#[error("[{module}:{code}] {root_cause} (ação: {suggested_action})")]
pub struct AppError {
    pub module: ErrorModule,
    pub code: String,
    pub root_cause: String,
    pub suggested_action: String,
}

impl AppError {
    pub fn new(
        module: ErrorModule,
        code: impl Into<String>,
        root_cause: impl Into<String>,
        suggested_action: impl Into<String>,
    ) -> Self {
        Self {
            module,
            code: code.into(),
            root_cause: root_cause.into(),
            suggested_action: suggested_action.into(),
        }
    }

    pub fn obs(
        code: impl Into<String>,
        root_cause: impl Into<String>,
        suggested_action: impl Into<String>,
    ) -> Self {
        Self::new(ErrorModule::Obs, code, root_cause, suggested_action)
    }

    pub fn storage(
        code: impl Into<String>,
        root_cause: impl Into<String>,
        suggested_action: impl Into<String>,
    ) -> Self {
        Self::new(ErrorModule::Storage, code, root_cause, suggested_action)
    }

    pub fn secrets(
        code: impl Into<String>,
        root_cause: impl Into<String>,
        suggested_action: impl Into<String>,
    ) -> Self {
        Self::new(ErrorModule::Secrets, code, root_cause, suggested_action)
    }

    pub fn watcher(
        code: impl Into<String>,
        root_cause: impl Into<String>,
        suggested_action: impl Into<String>,
    ) -> Self {
        Self::new(ErrorModule::Watcher, code, root_cause, suggested_action)
    }

    pub fn config(
        code: impl Into<String>,
        root_cause: impl Into<String>,
        suggested_action: impl Into<String>,
    ) -> Self {
        Self::new(ErrorModule::Config, code, root_cause, suggested_action)
    }

    pub fn system(
        code: impl Into<String>,
        root_cause: impl Into<String>,
        suggested_action: impl Into<String>,
    ) -> Self {
        Self::new(ErrorModule::System, code, root_cause, suggested_action)
    }

    pub fn to_payload(&self) -> ErrorPayload {
        ErrorPayload {
            module: self.module,
            code: self.code.clone(),
            root_cause: self.root_cause.clone(),
            suggested_action: self.suggested_action.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_payload_serializes_cleanly() {
        let err = AppError::obs(
            "ws_unreachable",
            "Não foi possível conectar ao OBS WebSocket",
            "Ative o servidor WebSocket no OBS em Ferramentas > Configurações do Servidor WebSocket.",
        );
        let payload = err.to_payload();
        let json = serde_json::to_string(&payload).expect("serialize");
        assert!(json.contains("\"module\":\"obs\""));
        assert!(json.contains("ws_unreachable"));
    }
}
