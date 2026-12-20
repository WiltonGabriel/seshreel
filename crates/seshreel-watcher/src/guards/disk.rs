use seshreel_core::DiskStatus;
use std::path::Path;
use sysinfo::Disks;

/// Checks free disk space on the mount point containing `path` without touching files.
pub fn check_disk_space(path: &Path, min_guard_gb: u64) -> DiskStatus {
    let disks = Disks::new_with_refreshed_list();
    let best = disks
        .list()
        .iter()
        .filter(|d| path.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .or_else(|| disks.list().first());

    let (free_bytes, total_bytes) = best
        .map(|d| (d.available_space(), d.total_space()))
        .unwrap_or((0, 0));

    let free_gb = free_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let is_low = total_bytes > 0 && free_gb < min_guard_gb as f64;

    DiskStatus {
        path: path.display().to_string(),
        free_bytes,
        total_bytes,
        free_gb,
        min_guard_gb,
        is_low,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_guard_returns_valid_status() {
        let status = check_disk_space(Path::new("."), 10);
        assert!(status.free_gb >= 0.0);
        assert_eq!(status.min_guard_gb, 10);
    }
}
