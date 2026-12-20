use seshreel_core::AppStorageStatus;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Calculates total disk usage across the app's managed folders (deduplicating overlapping paths).
pub fn calculate_app_storage(paths: &[PathBuf], max_gb: u64) -> AppStorageStatus {
    let mut seen_dirs = HashSet::new();
    let mut total_bytes: u64 = 0;

    for p in paths {
        if !p.exists() {
            continue;
        }
        let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        if !seen_dirs.insert(canon.clone()) {
            continue;
        }
        total_bytes = total_bytes.saturating_add(dir_size_bytes(&canon));
    }

    let used_gb = total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let (usage_pct, warning, exceeded) = if max_gb > 0 {
        let pct = (used_gb / max_gb as f64) * 100.0;
        (pct.min(999.0), pct >= 80.0, pct >= 100.0)
    } else {
        (0.0, false, false)
    };

    let primary = paths
        .first()
        .map(|p| p.display().to_string())
        .unwrap_or_default();

    AppStorageStatus {
        path: primary,
        used_bytes: total_bytes,
        used_gb,
        max_gb,
        usage_pct,
        warning,
        exceeded,
    }
}

fn dir_size_bytes(path: &Path) -> u64 {
    if path.is_file() {
        return std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut sum = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            sum = sum.saturating_add(meta.len());
        } else if meta.is_dir() && !meta.file_type().is_symlink() {
            sum = sum.saturating_add(dir_size_bytes(&p));
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_directory_sizes_and_computes_thresholds() {
        let dir = std::env::temp_dir().join(format!("seshreel-storage-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.bin"), vec![0u8; 2048]).unwrap();
        std::fs::write(dir.join("sub/b.bin"), vec![0u8; 1024]).unwrap();

        let status = calculate_app_storage(&[dir.clone(), dir.clone()], 1);
        assert_eq!(status.used_bytes, 3072);
        assert!(!status.exceeded);
        assert!(!status.warning);

        let unlimited = calculate_app_storage(&[dir.clone()], 0);
        assert_eq!(unlimited.max_gb, 0);
        assert!(!unlimited.exceeded);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
