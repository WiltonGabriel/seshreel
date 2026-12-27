use reqwest::Client;
use serde_json::{Value, json};
use seshreel_core::{AppError, ErrorModule, YoutubePrivacy};
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::fs::File;
use tokio::io::AsyncReadExt;

const CHUNK_SIZE: usize = 8 * 1024 * 1024; // 8 MiB (multiple of 256 KiB required by YouTube)
const YT_API_BASE: &str = "https://www.googleapis.com/youtube/v3";
const YT_UPLOAD_BASE: &str = "https://www.googleapis.com/upload/youtube/v3";

#[derive(Debug, Clone)]
pub struct YoutubeUploadMetadata {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub privacy: YoutubePrivacy,
    pub is_short: bool,
    pub short_auto_hashtag: bool,
}

impl YoutubeUploadMetadata {
    pub fn to_request_body(&self) -> Value {
        let mut title = self.title.trim().to_string();
        let mut desc = self.description.trim().to_string();
        let mut tags = self.tags.clone();

        if self.is_short && self.short_auto_hashtag {
            if !title.to_lowercase().contains("#shorts") && title.chars().count() <= 91 {
                title.push_str(" #Shorts");
            }
            if !desc.to_lowercase().contains("#shorts") {
                if !desc.is_empty() {
                    desc.push_str("\n\n");
                }
                desc.push_str("#Shorts");
            }
            if !tags.iter().any(|t| t.eq_ignore_ascii_case("shorts")) {
                tags.push("shorts".to_string());
            }
        }

        let safe_title: String = title.chars().take(100).collect();
        let safe_desc: String = desc.chars().take(4900).collect();
        let safe_tags: Vec<String> = tags.into_iter().take(20).collect();

        // Safety policy: never upload directly as Public; coerce Public -> Private.
        let safe_privacy = match self.privacy {
            YoutubePrivacy::Public => YoutubePrivacy::Private,
            other => other,
        };

        json!({
            "snippet": {
                "title": safe_title,
                "description": safe_desc,
                "tags": safe_tags,
                "categoryId": "22"
            },
            "status": {
                "privacyStatus": safe_privacy.as_str(),
                "selfDeclaredMadeForKids": false
            }
        })
    }
}

pub struct YoutubeClient {
    http: Client,
}

impl Default for YoutubeClient {
    fn default() -> Self {
        Self::new()
    }
}

impl YoutubeClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(300))
            .build()
            .unwrap_or_default();
        Self { http }
    }

    pub async fn fetch_channel_title(&self, access_token: &str) -> Result<Option<String>, AppError> {
        let url = format!("{YT_API_BASE}/channels?part=snippet&mine=true");
        let res = self
            .http
            .get(&url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| AppError::new(ErrorModule::Youtube, "yt_channel_err", e.to_string(), "Verifique a internet."))?;

        if !res.status().is_success() {
            return Ok(None);
        }
        let val: Value = res.json().await.unwrap_or_default();
        Ok(val["items"][0]["snippet"]["title"]
            .as_str()
            .map(ToString::to_string))
    }

    pub async fn ensure_playlist(
        &self,
        access_token: &str,
        title: &str,
        privacy: YoutubePrivacy,
    ) -> Result<String, AppError> {
        let list_url = format!("{YT_API_BASE}/playlists?part=snippet&mine=true&maxResults=50");
        if let Ok(res) = self.http.get(&list_url).bearer_auth(access_token).send().await
            && res.status().is_success()
            && let Ok(val) = res.json::<Value>().await
            && let Some(items) = val["items"].as_array()
        {
            for item in items {
                if item["snippet"]["title"]
                    .as_str()
                    .is_some_and(|t| t.eq_ignore_ascii_case(title.trim()))
                    && let Some(id) = item["id"].as_str()
                {
                    return Ok(id.to_string());
                }
            }
        }

        let safe_privacy = match privacy {
            YoutubePrivacy::Unlisted => YoutubePrivacy::Unlisted,
            _ => YoutubePrivacy::Private,
        };
        let create_url = format!("{YT_API_BASE}/playlists?part=snippet,status");
        let body = json!({
            "snippet": { "title": title.trim() },
            "status": { "privacyStatus": safe_privacy.as_str() }
        });
        let res = self
            .http
            .post(&create_url)
            .bearer_auth(access_token)
            .json(&body)
            .send()
            .await
            .map_err(|e| {
                AppError::new(
                    ErrorModule::Youtube,
                    "yt_playlist_create_err",
                    format!("Falha ao criar playlist no YouTube: {e}"),
                    "Verifique as permissões da conta Google.",
                )
            })?;
        let status = res.status();
        let val: Value = res.json().await.unwrap_or_default();
        if !status.is_success() {
            return Err(AppError::new(
                ErrorModule::Youtube,
                "yt_playlist_http_err",
                format!("Erro HTTP {status} ao criar playlist no YouTube"),
                "Verifique a cota diária do YouTube Data API.",
            ));
        }
        val["id"]
            .as_str()
            .map(ToString::to_string)
            .ok_or_else(|| {
                AppError::new(
                    ErrorModule::Youtube,
                    "yt_playlist_id_missing",
                    "Resposta de criação de playlist sem ID",
                    "Tente novamente.",
                )
            })
    }

    pub async fn add_to_playlist(
        &self,
        access_token: &str,
        playlist_id: &str,
        video_id: &str,
    ) -> Result<Option<String>, AppError> {
        let url = format!("{YT_API_BASE}/playlistItems?part=snippet");
        let body = json!({
            "snippet": {
                "playlistId": playlist_id,
                "resourceId": {
                    "kind": "youtube#video",
                    "videoId": video_id
                }
            }
        });
        let res = self
            .http
            .post(&url)
            .bearer_auth(access_token)
            .json(&body)
            .send()
            .await
            .map_err(|e| {
                AppError::new(
                    ErrorModule::Youtube,
                    "yt_playlist_item_err",
                    format!("Falha ao adicionar vídeo à playlist: {e}"),
                    "O vídeo foi enviado; adicione-o manualmente se necessário.",
                )
            })?;
        if !res.status().is_success() {
            return Ok(None);
        }
        let val: Value = res.json().await.unwrap_or_default();
        Ok(val["id"].as_str().map(ToString::to_string))
    }

    pub async fn set_thumbnail(
        &self,
        access_token: &str,
        video_id: &str,
        thumbnail_path: &Path,
    ) -> Result<(), AppError> {
        let bytes = tokio::fs::read(thumbnail_path).await.map_err(|e| {
            AppError::storage(
                "yt_thumb_read_err",
                format!("Falha ao ler thumbnail para upload: {e}"),
                "Verifique o arquivo de thumbnail.",
            )
        })?;
        let url = format!("{YT_UPLOAD_BASE}/thumbnails/set?videoId={video_id}");
        let res = self
            .http
            .post(&url)
            .bearer_auth(access_token)
            .header("Content-Type", "image/png")
            .body(bytes)
            .send()
            .await
            .map_err(|e| {
                AppError::new(
                    ErrorModule::Youtube,
                    "yt_thumb_network_err",
                    format!("Falha ao enviar thumbnail ao YouTube: {e}"),
                    "Verifique sua conexão ou aplique a capa no YouTube Studio.",
                )
            })?;
        if !res.status().is_success() {
            let status = res.status();
            return Err(AppError::new(
                ErrorModule::Youtube,
                "yt_thumb_rejected",
                format!("YouTube rejeitou thumbnail personalizada (HTTP {status})"),
                "Canais novos precisam estar verificados por telefone para capas personalizadas.",
            ));
        }
        Ok(())
    }

    /// Performs a chunked resumable upload to YouTube Data API v3, reporting byte progress.
    pub async fn upload_video_resumable<F>(
        &self,
        access_token: &str,
        file_path: &Path,
        metadata: &YoutubeUploadMetadata,
        bandwidth_limit_mbps: u32,
        on_progress: F,
    ) -> Result<String, AppError>
    where
        F: FnMut(u64) + Send,
    {
        self.upload_video_resumable_with_pause(
            access_token,
            file_path,
            metadata,
            bandwidth_limit_mbps,
            None,
            on_progress,
        )
        .await
    }

    /// Performs a chunked resumable upload to YouTube Data API v3, optionally pausing between chunks.
    pub async fn upload_video_resumable_with_pause<F>(
        &self,
        access_token: &str,
        file_path: &Path,
        metadata: &YoutubeUploadMetadata,
        bandwidth_limit_mbps: u32,
        mut pause_rx: Option<tokio::sync::watch::Receiver<bool>>,
        mut on_progress: F,
    ) -> Result<String, AppError>
    where
        F: FnMut(u64) + Send,
    {
        let total_size = tokio::fs::metadata(file_path)
            .await
            .map_err(|e| {
                AppError::storage(
                    "yt_video_missing",
                    format!("Arquivo de vídeo não encontrado para upload: {e}"),
                    "Verifique se o vídeo não foi movido ou removido.",
                )
            })?
            .len();

        let init_url = format!("{YT_UPLOAD_BASE}/videos?uploadType=resumable&part=snippet,status");
        let init_res = self
            .http
            .post(&init_url)
            .bearer_auth(access_token)
            .header("X-Upload-Content-Length", total_size.to_string())
            .header("X-Upload-Content-Type", "video/*")
            .json(&metadata.to_request_body())
            .send()
            .await
            .map_err(|e| {
                AppError::new(
                    ErrorModule::Youtube,
                    "yt_init_network_err",
                    format!("Falha ao iniciar upload no YouTube: {e}"),
                    "Verifique sua conexão com a internet.",
                )
            })?;

        let init_status = init_res.status();
        if !init_status.is_success() {
            let text = init_res.text().await.unwrap_or_default();
            return Err(AppError::new(
                ErrorModule::Youtube,
                "yt_init_failed",
                format!(
                    "YouTube recusou início de upload ({init_status}): {}",
                    text.chars().take(180).collect::<String>()
                ),
                "Verifique a cota diária e se a conta Google está conectada corretamente.",
            ));
        }

        let upload_url = init_res
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string)
            .ok_or_else(|| {
                AppError::new(
                    ErrorModule::Youtube,
                    "yt_upload_location_missing",
                    "YouTube não retornou URL de sessão resumível",
                    "Tente novamente em instantes.",
                )
            })?;

        let mut file = File::open(file_path).await.map_err(|e| {
            AppError::storage(
                "yt_video_open_err",
                format!("Falha ao abrir vídeo para upload: {e}"),
                "Verifique permissões de leitura.",
            )
        })?;

        let mut buf = vec![0u8; CHUNK_SIZE];
        let mut offset: u64 = 0;

        loop {
            if let Some(rx) = pause_rx.as_mut() {
                while *rx.borrow() {
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            }
            // Fill up to CHUNK_SIZE bytes (multiple of 256 KiB as required by YouTube resumable uploads).
            let mut n = 0usize;
            while n < CHUNK_SIZE {
                let got = file.read(&mut buf[n..]).await.map_err(|e| {
                    AppError::storage(
                        "yt_video_read_err",
                        format!("Erro ao ler vídeo durante upload: {e}"),
                        "Verifique a integridade do arquivo.",
                    )
                })?;
                if got == 0 {
                    break;
                }
                n += got;
            }
            if n == 0 {
                break;
            }
            let chunk_start = Instant::now();
            let end = offset + n as u64 - 1;
            let content_range = format!("bytes {offset}-{end}/{total_size}");
            let chunk = buf[..n].to_vec();

            let res = self
                .http
                .put(&upload_url)
                .header("Content-Type", "video/*")
                .header("Content-Length", n.to_string())
                .header("Content-Range", &content_range)
                .body(chunk)
                .send()
                .await
                .map_err(|e| {
                    AppError::new(
                        ErrorModule::Youtube,
                        "yt_chunk_network_err",
                        format!("Falha de rede durante upload no YouTube: {e}"),
                        "Clique em Retentar quando a conexão estabilizar.",
                    )
                })?;

            offset += n as u64;
            on_progress(offset);

            let status = res.status();
            if status.as_u16() == 200 || status.as_u16() == 201 {
                let val: Value = res.json().await.unwrap_or_default();
                let video_id = val["id"]
                    .as_str()
                    .map(ToString::to_string)
                    .ok_or_else(|| {
                        AppError::new(
                            ErrorModule::Youtube,
                            "yt_video_id_missing",
                            "Upload concluído mas sem videoId na resposta",
                            "Verifique no YouTube Studio se o vídeo apareceu.",
                        )
                    })?;
                return Ok(video_id);
            } else if status.as_u16() != 308 {
                let text = res.text().await.unwrap_or_default();
                return Err(AppError::new(
                    ErrorModule::Youtube,
                    "yt_chunk_failed",
                    format!(
                        "Upload interrompido ({status}): {}",
                        text.chars().take(180).collect::<String>()
                    ),
                    "Clique em Retentar para enviar novamente.",
                ));
            }

            if bandwidth_limit_mbps > 0 {
                // Convert megabits/sec (Mbps) to bytes/sec.
                let target_bytes_per_sec = ((bandwidth_limit_mbps as f64) * 1_000_000.0) / 8.0;
                let expected = Duration::from_secs_f64(n as f64 / target_bytes_per_sec.max(1.0));
                let elapsed = chunk_start.elapsed();
                if expected > elapsed {
                    tokio::time::sleep(expected - elapsed).await;
                }
            }
        }

        Err(AppError::new(
            ErrorModule::Youtube,
            "yt_upload_incomplete",
            "Leitura do arquivo terminou sem confirmação final do YouTube",
            "Verifique o YouTube Studio e tente novamente se necessário.",
        ))
    }
}
