use obws::Client;
use obws::requests::inputs::InputId;
use seshreel_core::{AudioDeviceInfo, ObsConfig};

/// Parses `pactl -f json list sources`, excluding `.monitor` sources so only real microphones remain.
pub fn parse_pactl_sources_json(raw: &str) -> Vec<AudioDeviceInfo> {
    let Ok(serde_json::Value::Array(sources)) = serde_json::from_str::<serde_json::Value>(raw)
    else {
        return Vec::new();
    };
    sources
        .into_iter()
        .filter_map(|s| {
            let name = s.get("name")?.as_str()?.to_string();
            if name.is_empty() || name.ends_with(".monitor") {
                return None;
            }
            let desc = s
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let label = if desc.is_empty() {
                name.clone()
            } else {
                desc.to_string()
            };
            Some(AudioDeviceInfo {
                id: name,
                label,
                is_default: false,
                is_obs_current: false,
            })
        })
        .collect()
}

/// Lists available microphone input devices (always starting with `"default"`) and marks OBS's current `Mic/Aux` device.
pub async fn list_audio_input_devices(
    config: &ObsConfig,
    password: Option<&str>,
) -> Vec<AudioDeviceInfo> {
    let mut devices = vec![AudioDeviceInfo {
        id: "default".to_string(),
        label: "default".to_string(),
        is_default: true,
        is_obs_current: false,
    }];

    let mut obs_current_device: Option<String> = None;

    if let Ok(mut client) = Client::connect(&config.host, config.port, password).await {
        let specials = client.inputs().specials().await.ok();
        let mic1_name = specials.and_then(|s| s.mic1);
        if let Some(ref mic1) = mic1_name
            && let Ok(settings) = client
                .inputs()
                .settings::<serde_json::Value>(InputId::Name(mic1))
                .await
        {
            let dev = settings
                .settings
                .get("device_id")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("default");
            obs_current_device = Some(dev.to_string());
        }

        #[cfg(not(target_os = "linux"))]
        {
            let candidate = mic1_name.unwrap_or_else(|| super::DEFAULT_MIC_SOURCE_NAME.to_string());
            if let Ok(items) = client
                .inputs()
                .properties_list_property_items(InputId::Name(&candidate), "device_id")
                .await
            {
                for item in items {
                    let id = item.value.as_str().unwrap_or("").to_string();
                    if id.is_empty() || id == "default" {
                        continue;
                    }
                    devices.push(AudioDeviceInfo {
                        id,
                        label: item.name,
                        is_default: false,
                        is_obs_current: false,
                    });
                }
            }
        }
        let _ = client.disconnect().await;
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(Ok(out)) = tokio::task::spawn_blocking(|| {
            std::process::Command::new("pactl")
                .args(["-f", "json", "list", "sources"])
                .output()
        })
        .await
            && out.status.success()
        {
            let raw = String::from_utf8_lossy(&out.stdout);
            let parsed = parse_pactl_sources_json(&raw);
            if !parsed.is_empty() {
                devices.extend(parsed);
            }
        }
    }

    if let Some(current) = obs_current_device {
        for dev in &mut devices {
            if dev.id == current {
                dev.is_obs_current = true;
            }
        }
    }

    devices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pactl_sources_filters_out_monitors() {
        let sample = r#"[
            {"name": "alsa_output.foo.monitor", "description": "Monitor of Speaker"},
            {"name": "alsa_input.usb-mic-1", "description": "Headset Mic"},
            {"name": "alsa_input.usb-cam-1", "description": "Webcam Mic"}
        ]"#;
        let parsed = parse_pactl_sources_json(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].id, "alsa_input.usb-mic-1");
        assert_eq!(parsed[0].label, "Headset Mic");
        assert_eq!(parsed[1].id, "alsa_input.usb-cam-1");
    }
}
