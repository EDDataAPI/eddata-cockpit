use reqwest::Client;
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const EDDN_UPLOAD_URL: &str = "https://eddn.edcd.io:4430/upload/";

#[derive(Clone)]
pub struct EddnSender {
    http: Client,
    state: Arc<Mutex<EddnStats>>,
}

#[derive(Default, Clone)]
struct EddnStats {
    enabled: bool,
    sent_count: u64,
    error_count: u64,
    last_sent_at: Option<String>,
    last_event: Option<String>,
    last_error: Option<String>,
    uploader_id: String,
    game_version: String,
    game_build: String,
}

impl EddnSender {
    pub fn new(enabled: bool) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(concat!("EDData-Cockpit/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            http,
            state: Arc::new(Mutex::new(EddnStats {
                enabled,
                uploader_id: "EDData-Cockpit-CMDR".to_string(),
                game_version: "4.0.0.0".to_string(),
                ..Default::default()
            })),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        if let Ok(mut s) = self.state.lock() {
            s.enabled = enabled;
        }
    }

    pub fn update_header_context(&self, cmdr: Option<&str>, game_version: Option<&str>, game_build: Option<&str>) {
        if let Ok(mut s) = self.state.lock() {
            if let Some(c) = cmdr {
                if !c.is_empty() {
                    s.uploader_id = c.to_string();
                }
            }
            if let Some(v) = game_version {
                if !v.is_empty() {
                    s.game_version = v.to_string();
                }
            }
            if let Some(b) = game_build {
                if !b.is_empty() {
                    s.game_build = b.to_string();
                }
            }
        }
    }

    pub fn status(&self) -> Value {
        let s = self.state.lock().unwrap();
        json!({
            "enabled": s.enabled,
            "sentCount": s.sent_count,
            "errorCount": s.error_count,
            "lastSentAt": s.last_sent_at,
            "lastEvent": s.last_event,
            "lastError": s.last_error,
        })
    }

    pub fn submit_journal_event(&self, ev: &Value) {
        let (enabled, uploader_id, game_version, game_build) = {
            let s = self.state.lock().unwrap();
            if !s.enabled {
                return;
            }
            (
                s.enabled,
                s.uploader_id.clone(),
                s.game_version.clone(),
                s.game_build.clone(),
            )
        };
        if !enabled {
            return;
        }

        let ev_name = match ev.get("event").and_then(|v| v.as_str()) {
            Some(n) if matches!(n, "FSDJump" | "Location" | "Docked" | "SAASignalsFound") => n.to_string(),
            _ => return,
        };

        let sanitized = sanitize_journal_message(ev);
        let envelope = json!({
            "$schemaRef": "https://eddn.edcd.io/schemas/journal/1",
            "header": {
                "uploaderID": uploader_id,
                "softwareName": "EDData Cockpit",
                "softwareVersion": env!("CARGO_PKG_VERSION"),
                "gameversion": game_version,
                "gamebuild": game_build,
            },
            "message": sanitized,
        });

        let http = self.http.clone();
        let state = Arc::clone(&self.state);
        tauri::async_runtime::spawn(async move {
            send_envelope(http, state, envelope, ev_name).await;
        });
    }
}

fn sanitize_journal_message(ev: &Value) -> Value {
    const STRIP_KEYS: &[&str] = &[
        "ActiveFine",
        "CockpitBreach",
        "BoostUsed",
        "FuelLevel",
        "FuelUsed",
        "JumpDist",
        "Latitude",
        "Longitude",
        "MyReputation",
        "SquadronFaction",
        "HappiestSystem",
        "HomeSystem",
        "Wanted",
        "Multicrew",
        "Taxi",
    ];
    let mut clean = Map::new();
    if let Some(obj) = ev.as_object() {
        for (k, v) in obj {
            if k.ends_with("_Localised") || STRIP_KEYS.contains(&k.as_str()) {
                continue;
            }
            clean.insert(k.clone(), v.clone());
        }
    }
    Value::Object(clean)
}

async fn send_envelope(http: Client, state: Arc<Mutex<EddnStats>>, envelope: Value, label: String) {
    match http.post(EDDN_UPLOAD_URL).json(&envelope).send().await {
        Ok(res) if res.status().is_success() => {
            if let Ok(mut s) = state.lock() {
                s.sent_count += 1;
                s.last_sent_at = Some(chrono::Utc::now().to_rfc3339());
                s.last_event = Some(label);
                s.last_error = None;
            }
        }
        Ok(res) => {
            let status = res.status().as_u16();
            let body = res.text().await.unwrap_or_default();
            if let Ok(mut s) = state.lock() {
                s.error_count += 1;
                s.last_error = Some(format!("HTTP {}: {}", status, body.chars().take(120).collect::<String>()));
            }
        }
        Err(err) => {
            if let Ok(mut s) = state.lock() {
                s.error_count += 1;
                s.last_error = Some(err.to_string());
            }
        }
    }
}
