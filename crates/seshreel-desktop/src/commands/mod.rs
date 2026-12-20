mod games;
mod queue;
mod settings;
mod system;
mod youtube;

pub use games::*;
pub use queue::*;
pub use settings::*;
pub use system::*;
pub use youtube::*;

use seshreel_core::{ErrorPayload, SecretStore};
use seshreel_db::Database;
use seshreel_pipeline::SessionCoordinator;
use std::path::PathBuf;
use std::sync::Arc;

pub struct DesktopState {
    pub db: Database,
    pub secrets: Arc<dyn SecretStore>,
    pub coordinator: Arc<SessionCoordinator>,
    pub data_dir: PathBuf,
    pub logs_dir: PathBuf,
}

pub(crate) fn err_payload(err: seshreel_core::AppError) -> ErrorPayload {
    err.to_payload()
}
