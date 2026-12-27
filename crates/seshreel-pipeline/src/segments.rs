use seshreel_media::should_merge_tail;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const VIDEO_EXTS: &[&str] = &["mp4", "mkv", "mov", "ts", "flv"];

#[derive(Debug, Clone, PartialEq)]
pub enum SegmentPlan {
    Single(PathBuf),
    MergePair { first: PathBuf, second: PathBuf },
}

/// Lists video files currently present inside `dir` as full-path strings (used as pre-session snapshot).
pub fn snapshot_video_files(dir: Option<&Path>) -> HashSet<String> {
    let mut set = HashSet::new();
    let Some(dir) = dir else {
        return set;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return set;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_video_file(&path) {
            set.insert(path.display().to_string());
        }
    }
    set
}

/// Discovers all video files produced during the session, sorted oldest-first.
pub fn discover_session_files(
    record_dir: Option<&Path>,
    pre_existing: &HashSet<String>,
    primary_output: Option<&str>,
) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();

    if let Some(dir) = record_dir
        && let Ok(entries) = std::fs::read_dir(dir)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if !is_video_file(&path) {
                continue;
            }
            let key = path.display().to_string();
            if pre_existing.contains(&key) || !seen.insert(key) {
                continue;
            }
            let mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            found.push((mtime, path));
        }
    }

    if let Some(primary) = primary_output {
        let p = PathBuf::from(primary);
        let key = p.display().to_string();
        if p.exists() && seen.insert(key) {
            let mtime = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            found.push((mtime, p));
        }
    }

    found.sort_by_key(|(mtime, _)| *mtime);
    dedupe_remux_pairs(found.into_iter().map(|(_, p)| p).collect(), primary_output)
}

/// Deduplicates OBS auto-remux pairs (e.g. `2026-12-20.mkv` + `2026-12-20.mp4`),
/// preferring `primary_output` or `.mp4` over `.mkv`.
pub fn dedupe_remux_pairs(files: Vec<PathBuf>, primary_output: Option<&str>) -> Vec<PathBuf> {
    let mut best_by_stem: std::collections::HashMap<String, PathBuf> = std::collections::HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let primary_path = primary_output.map(Path::new);

    for path in files {
        let stem_key = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let parent_key = path
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let key = format!("{parent_key}::{stem_key}");

        if let Some(existing) = best_by_stem.get(&key) {
            let new_is_primary = primary_path.is_some_and(|p| p == path.as_path());
            let old_is_primary = primary_path.is_some_and(|p| p == existing.as_path());
            let new_is_mp4 = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("mp4"));
            let old_is_mp4 = existing.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("mp4"));
            if (new_is_primary && !old_is_primary) || (!old_is_primary && new_is_mp4 && !old_is_mp4) {
                best_by_stem.insert(key, path);
            }
        } else {
            order.push(key.clone());
            best_by_stem.insert(key, path);
        }
    }

    order
        .into_iter()
        .filter_map(|k| best_by_stem.remove(&k))
        .collect()
}

/// Returns true when a trailing segment is too short (or unreadable `0.0s`) to publish alone.
pub fn is_micro_tail_segment(duration_secs: f64) -> bool {
    duration_secs <= 5.0
}

/// Plans lossless short-tail merging when the trailing segment is shorter than `short_tail_merge_mins`.
pub fn plan_session_segments(
    segments: &[(PathBuf, f64)],
    short_tail_merge_mins: u32,
) -> Vec<SegmentPlan> {
    match segments.len() {
        0 => Vec::new(),
        1 => vec![SegmentPlan::Single(segments[0].0.clone())],
        len => {
            let last_dur = segments[len - 1].1;
            if should_merge_tail(last_dur, short_tail_merge_mins) {
                let mut out: Vec<SegmentPlan> = segments[..len - 2]
                    .iter()
                    .map(|(p, _)| SegmentPlan::Single(p.clone()))
                    .collect();
                out.push(SegmentPlan::MergePair {
                    first: segments[len - 2].0.clone(),
                    second: segments[len - 1].0.clone(),
                });
                out
            } else {
                segments
                    .iter()
                    .map(|(p, _)| SegmentPlan::Single(p.clone()))
                    .collect()
            }
        }
    }
}

fn is_video_file(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| VIDEO_EXTS.iter().any(|v| v.eq_ignore_ascii_case(ext)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deduplicates_obs_auto_remux_pairs_preferring_mp4() {
        let files = vec![
            PathBuf::from("/rec/2026-12-20 18-00-00.mkv"),
            PathBuf::from("/rec/2026-12-20 18-00-00.mp4"),
            PathBuf::from("/rec/2026-12-20 19-00-00.mkv"),
        ];
        let deduped = dedupe_remux_pairs(files, None);
        assert_eq!(
            deduped,
            vec![
                PathBuf::from("/rec/2026-12-20 18-00-00.mp4"),
                PathBuf::from("/rec/2026-12-20 19-00-00.mkv"),
            ]
        );
    }

    #[test]
    fn plans_single_and_merged_tail_segments() {
        let one = vec![(PathBuf::from("a.mp4"), 300.0)];
        assert_eq!(
            plan_session_segments(&one, 15),
            vec![SegmentPlan::Single(PathBuf::from("a.mp4"))]
        );

        let two_merge = vec![
            (PathBuf::from("a.mp4"), 3600.0),
            (PathBuf::from("b.mp4"), 600.0),
        ];
        assert_eq!(
            plan_session_segments(&two_merge, 15),
            vec![SegmentPlan::MergePair {
                first: PathBuf::from("a.mp4"),
                second: PathBuf::from("b.mp4"),
            }]
        );

        let three_merge = vec![
            (PathBuf::from("a.mp4"), 3600.0),
            (PathBuf::from("b.mp4"), 3600.0),
            (PathBuf::from("c.mp4"), 300.0),
        ];
        assert_eq!(
            plan_session_segments(&three_merge, 15),
            vec![
                SegmentPlan::Single(PathBuf::from("a.mp4")),
                SegmentPlan::MergePair {
                    first: PathBuf::from("b.mp4"),
                    second: PathBuf::from("c.mp4"),
                },
            ]
        );

        let two_keep = vec![
            (PathBuf::from("a.mp4"), 3600.0),
            (PathBuf::from("b.mp4"), 1200.0),
        ];
        assert_eq!(
            plan_session_segments(&two_keep, 15),
            vec![
                SegmentPlan::Single(PathBuf::from("a.mp4")),
                SegmentPlan::Single(PathBuf::from("b.mp4")),
            ]
        );
    }

    #[test]
    fn identifies_micro_tail_segments() {
        assert!(is_micro_tail_segment(0.0));
        assert!(is_micro_tail_segment(2.0));
        assert!(is_micro_tail_segment(5.0));
        assert!(!is_micro_tail_segment(5.1));
        assert!(!is_micro_tail_segment(60.0));
    }
}
