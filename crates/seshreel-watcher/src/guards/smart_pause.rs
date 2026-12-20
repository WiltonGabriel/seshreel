use crate::matcher::process_matches_game;
use serde::{Deserialize, Serialize};
use seshreel_core::{Game, RecordingRulesConfig};
use sysinfo::{ProcessesToUpdate, System};

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct SmartPauseStatus {
    pub paused: bool,
    pub reason: Option<String>,
    pub cpu_percent: f32,
    pub active_game: Option<String>,
}

/// Pure decision function for smart pause (easy to unit test without spawning processes).
pub fn evaluate_smart_pause_inputs(
    recording_active: bool,
    running_game: Option<String>,
    cpu_percent: f32,
    rules: &RecordingRulesConfig,
) -> SmartPauseStatus {
    if recording_active {
        return SmartPauseStatus {
            paused: true,
            reason: Some("Gravação ativa".to_string()),
            cpu_percent,
            active_game: running_game,
        };
    }

    if rules.smart_pause_on_game
        && let Some(ref game_name) = running_game
    {
        return SmartPauseStatus {
            paused: true,
            reason: Some(format!("Jogo ativo: {game_name}")),
            cpu_percent,
            active_game: running_game,
        };
    }

    if rules.smart_pause_cpu_threshold > 0 && cpu_percent >= rules.smart_pause_cpu_threshold as f32 {
        return SmartPauseStatus {
            paused: true,
            reason: Some(format!("CPU elevada ({}%)", cpu_percent.round() as u32)),
            cpu_percent,
            active_game: running_game,
        };
    }

    SmartPauseStatus {
        paused: false,
        reason: None,
        cpu_percent,
        active_game: running_game,
    }
}

/// Samples current CPU usage and checks whether any enabled game is currently running.
pub fn check_smart_pause(
    rules: &RecordingRulesConfig,
    games: &[Game],
    recording_active: bool,
) -> SmartPauseStatus {
    let mut sys = System::new();
    sys.refresh_cpu_usage();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    std::thread::sleep(std::time::Duration::from_millis(180));
    sys.refresh_cpu_usage();

    let cpu_percent = sys.global_cpu_usage();
    let mut running_game: Option<String> = None;

    if rules.smart_pause_on_game {
        'outer: for process in sys.processes().values() {
            let proc_name = process.name().to_string_lossy().to_string();
            let cmdline = process
                .cmd()
                .iter()
                .map(|s| s.to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join(" ");
            let exe_path = process
                .exe()
                .and_then(|p| p.to_str());
            for game in games {
                if process_matches_game(game, &proc_name, exe_path, &cmdline) {
                    running_game = Some(game.name.clone());
                    break 'outer;
                }
            }
        }
    }

    evaluate_smart_pause_inputs(recording_active, running_game, cpu_percent, rules)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_all_smart_pause_branches() {
        let rules = RecordingRulesConfig::default();

        let rec = evaluate_smart_pause_inputs(true, None, 10.0, &rules);
        assert!(rec.paused);
        assert_eq!(rec.reason.as_deref(), Some("Gravação ativa"));

        let game = evaluate_smart_pause_inputs(false, Some("Sample Game".into()), 20.0, &rules);
        assert!(game.paused);
        assert!(game.reason.unwrap().contains("Sample Game"));

        let cpu = evaluate_smart_pause_inputs(false, None, 92.4, &rules);
        assert!(cpu.paused);
        assert!(cpu.reason.unwrap().contains("92%"));

        let clear = evaluate_smart_pause_inputs(false, None, 30.0, &rules);
        assert!(!clear.paused);
        assert!(clear.reason.is_none());
    }
}
