use crate::domain::{Episode, Game};
use crate::error::AppError;
use async_trait::async_trait;

#[async_trait]
pub trait EpisodeDestination: Send + Sync {
    fn name(&self) -> &str;
    async fn publish(&self, game: &Game, episode: &Episode) -> Result<(), AppError>;
}
