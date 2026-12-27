use crate::process::is_obs_process_running;
use seshreel_core::ObsConfig;

/// Parses an OBS `basic.ini` file (read-only) and returns a calm amber tip if recording uses CPU `x264`.
pub fn parse_obs_encoder_hint_from_ini(content: &str) -> Option<String> {
    let mut section = "";
    let mut mode: Option<&str> = None;
    let mut simple_rec_quality: Option<&str> = None;
    let mut simple_stream_encoder: Option<&str> = None;
    let mut adv_rec_encoder: Option<&str> = None;

    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = &line[1..line.len() - 1];
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            match (section, key) {
                ("Output", "Mode") => mode = Some(val),
                ("SimpleOutput", "RecQuality") => simple_rec_quality = Some(val),
                ("SimpleOutput", "StreamEncoder") => simple_stream_encoder = Some(val),
                ("AdvOut", "RecEncoder") => adv_rec_encoder = Some(val),
                _ => {}
            }
        }
    }

    let is_advanced = mode.is_some_and(|m| m.eq_ignore_ascii_case("Advanced"));
    let uses_x264 = if is_advanced {
        adv_rec_encoder.is_some_and(|e| e.to_ascii_lowercase().contains("x264"))
    } else {
        let quality = simple_rec_quality.unwrap_or("Stream");
        if quality.eq_ignore_ascii_case("Stream") {
            simple_stream_encoder
                .unwrap_or("x264")
                .to_ascii_lowercase()
                .contains("x264")
        } else {
            false
        }
    };

    if uses_x264 {
        Some(
            "O OBS está gravando via CPU (x264), o que pode causar travamentos em jogos. Recomendado: em OBS > Configurações > Saída > Modo de saída: Avançado > Gravação, escolha o encoder da sua GPU (VAAPI / NVENC / AMF)."
                .to_string(),
        )
    } else {
        None
    }
}

fn obs_config_root() -> Option<std::path::PathBuf> {
    if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("obs-studio"))
    } else {
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| home.map(|h| h.join(".config")))
            .map(|c| c.join("obs-studio"))
    }
}

fn obs_sentinel_dir() -> Option<std::path::PathBuf> {
    obs_config_root().map(|c| c.join(".sentinel"))
}

fn clear_stale_obs_sentinels_in(dir: &std::path::Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let is_run_file = path.is_file()
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("run_"));
        if is_run_file && std::fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Removes stale OBS `.sentinel/run_*` files when no OBS process is running, preventing
/// automated launches from blocking indefinitely on the Safe Mode modal dialog.
pub fn clear_stale_obs_sentinels() -> usize {
    if is_obs_process_running() {
        return 0;
    }
    let Some(dir) = obs_sentinel_dir() else {
        return 0;
    };
    let removed = clear_stale_obs_sentinels_in(&dir);
    if removed > 0 {
        tracing::info!(
            module = "obs",
            "Removido(s) {removed} arquivo(s) .sentinel antigo(s) do OBS para evitar bloqueio no diálogo de Modo de Segurança."
        );
    }
    removed
}

pub fn obs_scenes_dir() -> Option<std::path::PathBuf> {
    Some(obs_config_root()?.join("basic/scenes"))
}

/// Checks if a saved OBS scene collection JSON matching `name` exists on disk.
pub fn obs_collection_exists(name: &str) -> bool {
    let Some(dir) = obs_scenes_dir() else {
        return false;
    };
    let target = name.trim().to_ascii_lowercase().replace(' ', "_");
    let exact = dir.join(format!("{}.json", name.trim()));
    if exact.is_file() {
        return true;
    }
    let sanitized = dir.join(format!("{target}.json"));
    if sanitized.is_file() {
        return true;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&text)
            && val
                .get("name")
                .and_then(|v| v.as_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(name.trim()))
        {
            return true;
        }
    }
    false
}

/// Detects PipeWire screen/window/desktop capture sources in an OBS scene collection JSON.
/// Returns `(source_name, scene_name)` pairs.
pub fn detect_pipewire_sources_in_scene_json(json_str: &str) -> Vec<(String, String)> {
    const PW_IDS: &[&str] = &[
        "pipewire-screen-capture-source",
        "pipewire-window-capture-source",
        "pipewire-desktop-capture-source",
    ];
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) else {
        return Vec::new();
    };
    let Some(sources) = val.get("sources").and_then(|v| v.as_array()) else {
        return Vec::new();
    };

    let mut pw_names = Vec::new();
    for src in sources {
        let id = src.get("id").and_then(|v| v.as_str()).unwrap_or("");
        if PW_IDS.contains(&id)
            && let Some(name) = src.get("name").and_then(|v| v.as_str())
        {
            pw_names.push(name.to_string());
        }
    }
    if pw_names.is_empty() {
        return Vec::new();
    }

    let mut found = Vec::new();
    for pw_name in pw_names {
        let mut scene_label = None;
        for src in sources {
            if src.get("id").and_then(|v| v.as_str()) == Some("scene")
                && let Some(items) = src
                    .get("settings")
                    .and_then(|s| s.get("items"))
                    .and_then(|i| i.as_array())
                && items
                    .iter()
                    .any(|it| it.get("name").and_then(|n| n.as_str()) == Some(pw_name.as_str()))
            {
                scene_label = src.get("name").and_then(|n| n.as_str()).map(ToString::to_string);
                break;
            }
        }
        found.push((pw_name, scene_label.unwrap_or_else(|| "desconhecida".to_string())));
    }
    found
}

/// On Linux, inspects OBS scene collection JSONs and warns when a PipeWire capture source
/// can trigger the Wayland screen-sharing popup on startup.
pub fn detect_obs_pipewire_warning(config: &ObsConfig) -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let col_name = config
        .scene_collection_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("SeshReel");
    let isolated_ready = config.use_isolated_collection && obs_collection_exists(col_name);
    let dir = obs_scenes_dir()?;
    let entries = std::fs::read_dir(dir).ok()?;

    let mut hits = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let parsed_name = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v.get("name").and_then(|n| n.as_str()).map(ToString::to_string));
        let is_target_col = parsed_name
            .as_deref()
            .is_some_and(|n| n.eq_ignore_ascii_case(col_name));

        // If isolated collection is active and exists, only warn if the isolated collection itself has PipeWire.
        if isolated_ready && !is_target_col {
            continue;
        }
        for (src, scene) in detect_pipewire_sources_in_scene_json(&text) {
            hits.push(format!("'{src}' (cena '{scene}')"));
        }
    }

    if hits.is_empty() {
        return None;
    }

    let list = hits.join(", ");
    if isolated_ready {
        Some(format!(
            "A coleção exclusiva '{col_name}' contém fonte(s) PipeWire ({list}), o que pode abrir o popup de compartilhamento de tela no Wayland. Remova essa fonte no OBS para manter a captura 100% automática."
        ))
    } else {
        Some(format!(
            "Detectada(s) fonte(s) PipeWire no OBS: {list}. Isso costuma abrir o popup de compartilhamento de tela no Wayland toda vez que o OBS inicia. Ative 'Coleção exclusiva SeshReel' e clique em 'Configurar cena' (ou remova essa fonte da cena antiga no OBS)."
        ))
    }
}

/// Inspects local OBS Studio profiles (read-only) and warns if recording is configured for CPU `x264`.
pub fn detect_obs_software_encoder_hint() -> Option<String> {
    let profiles_root = obs_config_root().map(|c| c.join("basic/profiles"))?;

    let entries = std::fs::read_dir(profiles_root).ok()?;
    for entry in entries.flatten() {
        let ini_path = entry.path().join("basic.ini");
        if let Ok(text) = std::fs::read_to_string(ini_path)
            && let Some(hint) = parse_obs_encoder_hint_from_ini(&text)
        {
            return Some(hint);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clears_only_run_sentinel_files() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "seshreel-sentinel-test-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let run1 = dir.join("run_1");
        let run2 = dir.join("run_2");
        let keep = dir.join("keep.txt");
        std::fs::write(&run1, b"").unwrap();
        std::fs::write(&run2, b"").unwrap();
        std::fs::write(&keep, b"stay").unwrap();

        let removed = clear_stale_obs_sentinels_in(&dir);
        assert_eq!(removed, 2);
        assert!(!run1.exists());
        assert!(!run2.exists());
        assert!(keep.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_x264_and_allows_hardware_encoders() {
        let adv_x264 = "[Output]\nMode=Advanced\n[AdvOut]\nRecEncoder=obs_x264\n";
        assert!(parse_obs_encoder_hint_from_ini(adv_x264).is_some());

        let adv_vaapi = "[Output]\nMode=Advanced\n[AdvOut]\nRecEncoder=ffmpeg_vaapi_tex\n";
        assert!(parse_obs_encoder_hint_from_ini(adv_vaapi).is_none());

        let simple_stream_x264 =
            "[Output]\nMode=Simple\n[SimpleOutput]\nRecQuality=Stream\nStreamEncoder=x264\n";
        assert!(parse_obs_encoder_hint_from_ini(simple_stream_x264).is_some());

        let simple_stream_nvenc =
            "[Output]\nMode=Simple\n[SimpleOutput]\nRecQuality=Stream\nStreamEncoder=nvenc\n";
        assert!(parse_obs_encoder_hint_from_ini(simple_stream_nvenc).is_none());
    }

    #[test]
    fn detects_pipewire_sources_in_scene_collection_json() {
        let json = r#"{
            "name": "Sem nome",
            "sources": [
                {"id": "pipewire-screen-capture-source", "name": "Captura de monitor (PipeWire)"},
                {"id": "vkcapture-source", "name": "SeshReel Game"},
                {"id": "scene", "name": "Cena", "settings": {"items": [{"name": "Captura de monitor (PipeWire)"}]}}
            ]
        }"#;
        let found = detect_pipewire_sources_in_scene_json(json);
        assert_eq!(
            found,
            vec![("Captura de monitor (PipeWire)".to_string(), "Cena".to_string())]
        );
    }
}
