use crate::error::AppError;
use directories::{ProjectDirs, UserDirs};
use std::path::PathBuf;

/// Resolves the default user-facing output folder (`<Videos>/SeshReel`).
pub fn default_videos_output_dir() -> Option<PathBuf> {
    if let Some(user_dirs) = UserDirs::new() {
        if let Some(video_dir) = user_dirs.video_dir() {
            return Some(video_dir.join("SeshReel"));
        }
        return Some(user_dirs.home_dir().join("Videos").join("SeshReel"));
    }
    None
}

/// Native cross-platform directory layout for SeshReel (XDG on Linux, AppData on Windows).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub db_path: PathBuf,
    pub secrets_fallback_path: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Result<Self, AppError> {
        let dirs = ProjectDirs::from("io", "seshreel", "SeshReel").ok_or_else(|| {
            AppError::config(
                "paths_unavailable",
                "Não foi possível determinar os diretórios nativos do usuário",
                "Defina a variável de ambiente HOME (Linux) ou APPDATA (Windows).",
            )
        })?;

        let config_dir = dirs.config_dir().to_path_buf();
        let data_dir = dirs.data_dir().to_path_buf();
        let logs_dir = data_dir.join("logs");
        let db_path = data_dir.join("seshreel.db");
        let secrets_fallback_path = config_dir.join("secrets.local.json");

        Ok(Self {
            config_dir,
            data_dir,
            logs_dir,
            db_path,
            secrets_fallback_path,
        })
    }

    pub fn ensure_dirs(&self) -> Result<(), AppError> {
        for dir in [&self.config_dir, &self.data_dir, &self.logs_dir] {
            std::fs::create_dir_all(dir).map_err(|e| {
                AppError::storage(
                    "dir_create_failed",
                    format!("Falha ao criar diretório '{}': {e}", dir.display()),
                    "Verifique as permissões de escrita no diretório do usuário.",
                )
            })?;
        }
        Ok(())
    }
}
