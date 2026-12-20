use seshreel_core::{AppError, AppPaths, ErrorModule};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(target_os = "windows")]
const WINDOWS_FFMPEG_URL: &str =
    "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";

/// Resolves `ffmpeg`/`ffprobe` preferring `<data_dir>/bin/<name>[.exe]` before falling back to `PATH`.
pub fn resolve_media_binary(name: &str, data_dir: Option<&Path>) -> PathBuf {
    let exe_name = if cfg!(target_os = "windows") && !name.ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    };

    if let Some(dir) = data_dir {
        let local = dir.join("bin").join(&exe_name);
        if local.is_file() {
            return local;
        }
    }

    if let Ok(paths) = AppPaths::resolve() {
        let local = paths.data_dir.join("bin").join(&exe_name);
        if local.is_file() {
            return local;
        }
    }

    PathBuf::from(name)
}

pub fn detect_media_tools_in(data_dir: Option<&Path>) -> (bool, bool) {
    (
        binary_available(&resolve_media_binary("ffmpeg", data_dir)),
        binary_available(&resolve_media_binary("ffprobe", data_dir)),
    )
}

fn binary_available(path: &Path) -> bool {
    Command::new(path)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Downloads and extracts portable `ffmpeg` + `ffprobe` on Windows into `<data_dir>/bin/`.
pub async fn install_portable_ffmpeg(data_dir: &Path) -> Result<PathBuf, AppError> {
    let bin_dir = data_dir.join("bin");

    #[cfg(not(target_os = "windows"))]
    {
        let (has_ff, has_fp) = detect_media_tools_in(Some(data_dir));
        if has_ff && has_fp {
            return Ok(bin_dir);
        }
        Err(AppError::new(
            ErrorModule::Ffmpeg,
            "ffmpeg_install_use_pkgmgr",
            "Download portátil automático disponível apenas no Windows",
            "No Linux, instale pelo gerenciador de pacotes (ex.: `sudo pacman -S ffmpeg` ou `sudo apt install ffmpeg`).",
        ))
    }

    #[cfg(target_os = "windows")]
    {
        std::fs::create_dir_all(&bin_dir).map_err(|e| {
            AppError::storage(
                "ffmpeg_bin_dir_failed",
                format!("Falha ao criar pasta '{}': {e}", bin_dir.display()),
                "Verifique permissões de escrita no diretório de dados.",
            )
        })?;
        let tmp_dir = data_dir.join("tmp");
        std::fs::create_dir_all(&tmp_dir).map_err(|e| {
            AppError::storage(
                "ffmpeg_tmp_dir_failed",
                format!("Falha ao criar pasta temporária '{}': {e}", tmp_dir.display()),
                "Verifique espaço em disco e permissões.",
            )
        })?;
        let zip_path = tmp_dir.join("ffmpeg-portable.zip");

        let resp = reqwest::get(WINDOWS_FFMPEG_URL).await.map_err(|e| {
            AppError::new(
                ErrorModule::Ffmpeg,
                "ffmpeg_download_failed",
                format!("Falha ao baixar FFmpeg portátil: {e}"),
                "Verifique sua conexão com a internet ou instale o FFmpeg manualmente no PATH.",
            )
        })?;
        if !resp.status().is_success() {
            return Err(AppError::new(
                ErrorModule::Ffmpeg,
                "ffmpeg_download_status",
                format!("Servidor retornou HTTP {} ao baixar FFmpeg", resp.status()),
                "Tente novamente mais tarde ou instale o FFmpeg pelo winget.",
            ));
        }

        let bytes = resp.bytes().await.map_err(|e| {
            AppError::new(
                ErrorModule::Ffmpeg,
                "ffmpeg_download_body_failed",
                format!("Erro ao ler pacote do FFmpeg: {e}"),
                "Tente novamente com conexão estável.",
            )
        })?;
        std::fs::write(&zip_path, &bytes).map_err(|e| {
            AppError::storage(
                "ffmpeg_zip_write_failed",
                format!("Falha ao salvar pacote temporário: {e}"),
                "Verifique espaço livre em disco.",
            )
        })?;

        let extract_bin_dir = bin_dir.clone();
        let extract_zip_path = zip_path.clone();
        tokio::task::spawn_blocking(move || extract_ffmpeg_zip(&extract_zip_path, &extract_bin_dir))
            .await
            .map_err(|e| {
                AppError::new(
                    ErrorModule::Ffmpeg,
                    "ffmpeg_extract_join_failed",
                    format!("Erro ao aguardar extração do FFmpeg: {e}"),
                    "Tente novamente.",
                )
            })??;

        let _ = std::fs::remove_file(&zip_path);

        let (has_ff, has_fp) = detect_media_tools_in(Some(data_dir));
        if !(has_ff && has_fp) {
            return Err(AppError::new(
                ErrorModule::Ffmpeg,
                "ffmpeg_verify_failed",
                "Binários extraídos mas não responderam a -version",
                "Instale o FFmpeg manualmente (ex.: `winget install Gyan.FFmpeg`).",
            ));
        }

        Ok(bin_dir)
    }
}

#[cfg(target_os = "windows")]
fn extract_ffmpeg_zip(zip_path: &Path, bin_dir: &Path) -> Result<(), AppError> {
    let file = std::fs::File::open(zip_path).map_err(|e| {
        AppError::storage(
            "ffmpeg_zip_open_failed",
            format!("Falha ao abrir zip do FFmpeg: {e}"),
            "Tente baixar novamente.",
        )
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        AppError::new(
            ErrorModule::Ffmpeg,
            "ffmpeg_zip_invalid",
            format!("Pacote FFmpeg corrompido ou inválido: {e}"),
            "Tente baixar novamente.",
        )
    })?;

    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx).map_err(|e| {
            AppError::new(
                ErrorModule::Ffmpeg,
                "ffmpeg_zip_entry_failed",
                format!("Falha ao ler entrada do zip: {e}"),
                "Tente baixar novamente.",
            )
        })?;
        let name = entry
            .name()
            .map_err(|e| {
                AppError::new(
                    ErrorModule::Ffmpeg,
                    "ffmpeg_zip_entry_failed",
                    format!("Nome de entrada inválido no zip: {e}"),
                    "Tente baixar novamente.",
                )
            })?
            .to_ascii_lowercase();
        let target_file = if name.ends_with("/bin/ffmpeg.exe") || name == "ffmpeg.exe" {
            Some("ffmpeg.exe")
        } else if name.ends_with("/bin/ffprobe.exe") || name == "ffprobe.exe" {
            Some("ffprobe.exe")
        } else {
            None
        };
        if let Some(out_name) = target_file {
            let dest = bin_dir.join(out_name);
            let mut out = std::fs::File::create(&dest).map_err(|e| {
                AppError::storage(
                    "ffmpeg_write_failed",
                    format!("Falha ao extrair '{out_name}': {e}"),
                    "Verifique permissões de escrita.",
                )
            })?;
            std::io::copy(&mut entry, &mut out).map_err(|e| {
                AppError::storage(
                    "ffmpeg_copy_failed",
                    format!("Falha ao copiar '{out_name}': {e}"),
                    "Verifique espaço em disco.",
                )
            })?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_media_binary_prefers_local_bin_when_present() {
        let base = std::env::temp_dir().join(format!("seshreel_media_test_{}", std::process::id()));
        let bin_dir = base.join("bin");
        let _ = std::fs::create_dir_all(&bin_dir);
        let exe_name = if cfg!(target_os = "windows") {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        };
        let fake = bin_dir.join(exe_name);
        std::fs::write(&fake, b"stub").unwrap();

        let resolved = resolve_media_binary("ffmpeg", Some(&base));
        assert_eq!(resolved, fake);

        let _ = std::fs::remove_dir_all(&base);
    }
}
