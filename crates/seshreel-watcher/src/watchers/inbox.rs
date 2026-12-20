use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::mpsc;

const INBOX_VIDEO_EXTS: &[&str] = &["mp4", "mkv", "mov", "webm", "m4v", "ts", "flv"];

#[derive(Debug, Clone)]
pub struct InboxVideoEvent {
    pub file_path: PathBuf,
}

fn is_supported_video(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| INBOX_VIDEO_EXTS.iter().any(|v| v.eq_ignore_ascii_case(ext)))
}

/// Polls an optional user-configured inbox directory and emits newly landed video files
/// only after their size stabilizes across two consecutive polls (avoids mid-copy ingestion).
pub fn spawn_inbox_watcher<F>(
    get_inbox_dir: F,
    poll_interval: Duration,
    tx: mpsc::Sender<InboxVideoEvent>,
) -> tokio::task::JoinHandle<()>
where
    F: Fn() -> Option<PathBuf> + Send + Sync + 'static,
{
    tokio::spawn(async move {
        let mut last_sizes: HashMap<PathBuf, u64> = HashMap::new();
        let mut emitted: HashSet<PathBuf> = HashSet::new();
        let mut ticker = tokio::time::interval(poll_interval);

        loop {
            ticker.tick().await;
            let Some(dir) = get_inbox_dir() else {
                continue;
            };
            if !dir.is_dir() {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };

            let mut current_files = HashSet::new();
            for entry in entries.flatten() {
                let path = entry.path();
                if !is_supported_video(&path) {
                    continue;
                }
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                let size = meta.len();
                if size == 0 {
                    continue;
                }
                current_files.insert(path.clone());
                if emitted.contains(&path) {
                    continue;
                }
                match last_sizes.get(&path) {
                    Some(&prev) if prev == size => {
                        emitted.insert(path.clone());
                        let _ = tx.send(InboxVideoEvent { file_path: path }).await;
                    }
                    _ => {
                        last_sizes.insert(path, size);
                    }
                }
            }

            // Drop deleted files from tracking maps
            last_sizes.retain(|p, _| current_files.contains(p));
            emitted.retain(|p| current_files.contains(p));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_video_extensions_case_insensitively() {
        let dir = std::env::temp_dir().join(format!("seshreel-inbox-ext-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mp4 = dir.join("clip.MP4");
        let txt = dir.join("note.txt");
        std::fs::write(&mp4, b"x").unwrap();
        std::fs::write(&txt, b"x").unwrap();

        assert!(is_supported_video(&mp4));
        assert!(!is_supported_video(&txt));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
