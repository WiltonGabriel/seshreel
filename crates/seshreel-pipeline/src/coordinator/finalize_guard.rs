use crate::segments::{SegmentPlan, is_micro_tail_segment};
use seshreel_core::FinalizingStatus;
use seshreel_media::{FfmpegProgressUpdate, FfmpegRunHooks, concat_segments_with_hooks};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub(super) struct FinalizingCleanupGuard {
    finalizing: Arc<Mutex<Option<FinalizingStatus>>>,
    busy_files: Arc<Mutex<HashSet<String>>>,
    tracked_paths: Vec<String>,
}

impl FinalizingCleanupGuard {
    pub(super) fn new(
        finalizing: Arc<Mutex<Option<FinalizingStatus>>>,
        busy_files: Arc<Mutex<HashSet<String>>>,
        initial: FinalizingStatus,
    ) -> Self {
        if let Ok(mut f) = finalizing.lock() {
            *f = Some(initial);
        }
        Self {
            finalizing,
            busy_files,
            tracked_paths: Vec::new(),
        }
    }

    pub(super) fn set_stage(
        &self,
        stage: &str,
        detail: impl Into<String>,
        segment_count: usize,
        percent: Option<f32>,
        total_source_bytes: u64,
    ) {
        if let Ok(mut f) = self.finalizing.lock()
            && let Some(ref mut st) = *f
        {
            st.stage = stage.to_string();
            st.detail = detail.into();
            st.segment_count = segment_count;
            st.percent = percent;
            st.speed = None;
            st.output_size_bytes = 0;
            st.total_source_bytes = total_source_bytes;
        }
    }

    pub(super) fn track_busy(&mut self, paths: &[PathBuf]) {
        if let Ok(mut set) = self.busy_files.lock() {
            for p in paths {
                let s = p.display().to_string();
                if set.insert(s.clone()) {
                    self.tracked_paths.push(s);
                }
            }
        }
    }
}

impl Drop for FinalizingCleanupGuard {
    fn drop(&mut self) {
        if let Ok(mut f) = self.finalizing.lock() {
            *f = None;
        }
        if let Ok(mut set) = self.busy_files.lock() {
            for p in &self.tracked_paths {
                set.remove(p);
            }
        }
    }
}

pub(super) fn format_short_duration(secs: f64) -> String {
    let total = secs.round().max(0.0) as u64;
    let m = total / 60;
    let s = total % 60;
    if m > 0 {
        format!("{m}m{s:02}s")
    } else {
        format!("{s}s")
    }
}

pub(super) async fn execute_segment_plans(
    session_id: &str,
    plans: Vec<SegmentPlan>,
    probed: &[(PathBuf, f64)],
    min_tail_keep_secs: f64,
    finalizing_state: &Arc<Mutex<Option<FinalizingStatus>>>,
    finalizing_guard: &mut FinalizingCleanupGuard,
) -> Vec<(PathBuf, Option<u32>)> {
    let mut final_paths: Vec<(PathBuf, Option<u32>)> = Vec::new();
    for plan in plans {
        match plan {
            SegmentPlan::Single(p) => final_paths.push((p, None)),
            SegmentPlan::MergePair { first, second } => {
                let first_dur = probed
                    .iter()
                    .find(|(p, _)| p == &first)
                    .map(|(_, d)| *d)
                    .unwrap_or(0.0);
                let second_dur = probed
                    .iter()
                    .find(|(p, _)| p == &second)
                    .map(|(_, d)| *d)
                    .unwrap_or(0.0);
                let total_dur = (first_dur + second_dur).max(0.0);
                let total_source_bytes = std::fs::metadata(&first)
                    .map(|m| m.len())
                    .unwrap_or(0)
                    .saturating_add(std::fs::metadata(&second).map(|m| m.len()).unwrap_or(0));

                let ext = first.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
                let stem = first
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("merged");
                let merged = first.with_file_name(format!("{stem}_merged.{ext}"));
                finalizing_guard.track_busy(std::slice::from_ref(&merged));
                finalizing_guard.set_stage(
                    "merging",
                    format!(
                        "Unindo final curto ({}) ao segmento anterior...",
                        format_short_duration(second_dur)
                    ),
                    2,
                    Some(0.0),
                    total_source_bytes,
                );

                let fin_ref = finalizing_state.clone();
                let hooks = FfmpegRunHooks {
                    on_progress: Some(Arc::new(move |u: FfmpegProgressUpdate| {
                        if let Ok(mut f) = fin_ref.lock()
                            && let Some(ref mut st) = *f
                        {
                            st.percent = Some(u.percent);
                            st.speed = u.speed;
                            if u.output_size_bytes > 0 {
                                st.output_size_bytes = u.output_size_bytes;
                            }
                        }
                    })),
                    ..FfmpegRunHooks::default()
                };

                match concat_segments_with_hooks(
                    &[first.clone(), second.clone()],
                    &merged,
                    total_dur,
                    Some(&hooks),
                )
                .await
                {
                    Ok(()) => {
                        tracing::info!(
                            module = "ffmpeg",
                            session_id = %session_id,
                            "Final curto unido sem re-encodar: {}",
                            merged.display()
                        );
                        let _ = std::fs::remove_file(&first);
                        let _ = std::fs::remove_file(&second);
                        final_paths.push((merged, Some(2)));
                    }
                    Err(e) => {
                        let _ = std::fs::remove_file(&merged);
                        final_paths.push((first, None));
                        if is_micro_tail_segment(second_dur) || second_dur < min_tail_keep_secs {
                            let _ = std::fs::remove_file(&second);
                            tracing::warn!(
                                module = "obs",
                                session_id = %session_id,
                                "Segmento final curto ({second_dur:.1}s) descartado após falha na junção ({}).",
                                e.root_cause
                            );
                        } else {
                            tracing::warn!(
                                module = "ffmpeg",
                                session_id = %session_id,
                                "Junção de final curto falhou ({}); mantendo segmentos separados.",
                                e.root_cause
                            );
                            final_paths.push((second, None));
                        }
                    }
                }
            }
        }
    }
    final_paths
}
