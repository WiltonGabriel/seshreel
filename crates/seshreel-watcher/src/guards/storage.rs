use seshreel_core::AppStorageStatus;
use std::path::{Path, PathBuf};

/// Calculates total disk usage across the app's managed folders,
/// deduplicating identical and nested overlapping directories so nothing is double-counted.
pub fn calculate_app_storage(paths: &[PathBuf], max_gb: u64) -> AppStorageStatus {
    let mut canonical: Vec<PathBuf> = Vec::new();
    for p in paths {
        if !p.exists() {
            continue;
        }
        let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        if !canonical.iter().any(|existing| existing == &canon) {
            canonical.push(canon);
        }
    }

    // Sort shortest-first so parent directories always precede nested subdirectories.
    canonical.sort_by_key(|p| p.components().count());

    let mut roots: Vec<PathBuf> = Vec::new();
    let mut total_bytes: u64 = 0;
    for dir in canonical {
        if roots.iter().any(|parent| dir.starts_with(parent)) {
            continue;
        }
        total_bytes = total_bytes.saturating_add(dir_size_bytes(&dir));
        roots.push(dir);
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
    let Ok(sym_meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if sym_meta.file_type().is_symlink() {
        return 0;
    }
    if sym_meta.is_file() {
        return sym_meta.len();
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut sum = 0u64;
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let p = entry.path();
        if ft.is_file() {
            if let Ok(meta) = entry.metadata() {
                sum = sum.saturating_add(meta.len());
            }
        } else if ft.is_dir() {
            sum = sum.saturating_add(dir_size_bytes(&p));
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_directory_sizes_and_deduplicates_nested_dirs() {
        let dir = std::env::temp_dir().join(format!("seshreel-storage-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.join("a.bin"), vec![0u8; 2048]).unwrap();
        std::fs::write(sub.join("b.bin"), vec![0u8; 1024]).unwrap();

        // Passing both parent and child must NOT double-count `sub`.
        let status = calculate_app_storage(&[sub.clone(), dir.clone(), dir.clone()], 1);
        assert_eq!(status.used_bytes, 3072);
        assert!(!status.exceeded);
        assert!(!status.warning);

        let unlimited = calculate_app_storage(std::slice::from_ref(&dir), 0);
        assert_eq!(unlimited.max_gb, 0);
        assert!(!unlimited.exceeded);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
