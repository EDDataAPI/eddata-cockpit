use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tts::Tts;

enum SpeechCommand {
    Speak { text: String, voice: Option<String> },
    ListVoices { reply: mpsc::Sender<Vec<String>> },
}

#[derive(Clone)]
pub struct SpeechEngine {
    tx: Sender<SpeechCommand>,
    last_flag_alert: Arc<Mutex<Option<Instant>>>,
    last_flags: Arc<Mutex<Option<Value>>>,
}

pub fn preferences_file_path() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("EDData Cockpit").join("Preferences.json")
}

pub fn read_preferences() -> Value {
    let path = preferences_file_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

pub fn write_preferences(prefs: &Value) -> Value {
    let path = preferences_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&path, serde_json::to_string_pretty(prefs).unwrap_or_default());
    prefs.clone()
}

impl SpeechEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<SpeechCommand>();
        thread::spawn(move || {
            let mut engine = Tts::default().ok();
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    SpeechCommand::Speak { text, voice } => {
                        if let Some(ref mut tts) = engine {
                            if let Some(v_name) = voice {
                                if let Ok(voices) = tts.voices() {
                                    if let Some(found) = voices.into_iter().find(|v| v.name() == v_name) {
                                        let _ = tts.set_voice(&found);
                                    }
                                }
                            }
                            let _ = tts.speak(text, false);
                        }
                    }
                    SpeechCommand::ListVoices { reply } => {
                        let list = engine
                            .as_ref()
                            .and_then(|tts| tts.voices().ok())
                            .map(|vs| vs.into_iter().map(|v| v.name()).collect())
                            .unwrap_or_default();
                        let _ = reply.send(list);
                    }
                }
            }
        });

        Self {
            tx,
            last_flag_alert: Arc::new(Mutex::new(None)),
            last_flags: Arc::new(Mutex::new(None)),
        }
    }

    pub fn get_voices(&self) -> Vec<String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        if self.tx.send(SpeechCommand::ListVoices { reply: reply_tx }).is_ok() {
            reply_rx.recv_timeout(Duration::from_secs(2)).unwrap_or_default()
        } else {
            Vec::new()
        }
    }

    pub fn speak(&self, text: impl Into<String>, voice: Option<String>, force: bool) {
        let prefs = read_preferences();
        let pref_voice = prefs
            .get("voice")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string());

        if !force && pref_voice.is_none() {
            return;
        }

        let target_voice = voice.or(pref_voice);
        let _ = self.tx.send(SpeechCommand::Speak {
            text: text.into(),
            voice: target_voice,
        });
    }

    pub fn handle_log_event(&self, event: &Value) {
        let ev = event.get("event").and_then(|v| v.as_str()).unwrap_or("");
        match ev {
            "StartJump" => {
                if let Some(sys) = event.get("StarSystem").and_then(|v| v.as_str()) {
                    self.speak(format!("Jumping to {}", sys), None, false);
                }
            }
            "FSDJump" => {
                if let Some(sys) = event.get("StarSystem").and_then(|v| v.as_str()) {
                    self.speak(format!("Jump complete. Arrived in {}", sys), None, false);
                }
            }
            "ApproachBody" => {
                if let Some(body) = event.get("Body").and_then(|v| v.as_str()) {
                    self.speak(format!("Approaching {}", body), None, false);
                }
            }
            "LeaveBody" => {
                if let Some(body) = event.get("Body").and_then(|v| v.as_str()) {
                    self.speak(format!("Leaving {}", body), None, false);
                }
            }
            "NavRoute" => self.speak("New route plotted", None, false),
            "DockingGranted" => {
                if let Some(st) = event.get("StationName").and_then(|v| v.as_str()) {
                    self.speak(format!("Docking at {}", st), None, false);
                }
            }
            "Docked" => {
                if let Some(st) = event.get("StationName").and_then(|v| v.as_str()) {
                    self.speak(format!("Docked at {}", st), None, false);
                }
            }
            "Undocked" => {
                if let Some(st) = event.get("StationName").and_then(|v| v.as_str()) {
                    self.speak(format!("Now leaving {}", st), None, false);
                }
            }
            "ApproachSettlement" => {
                if let Some(name) = event.get("Name").and_then(|v| v.as_str()) {
                    self.speak(format!("Approaching {}", name), None, false);
                }
            }
            "MarketBuy" => {
                let count = event.get("Count").and_then(|v| v.as_u64()).unwrap_or(0);
                let item = event
                    .get("Type_Localised")
                    .or_else(|| event.get("Type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("cargo");
                let unit = if count == 1 { "tonne" } else { "tonnes" };
                self.speak(format!("Purchased {} {} of {}", count, unit, item), None, false);
            }
            "MarketSell" => {
                let count = event.get("Count").and_then(|v| v.as_u64()).unwrap_or(0);
                let item = event
                    .get("Type_Localised")
                    .or_else(|| event.get("Type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("cargo");
                let unit = if count == 1 { "tonne" } else { "tonnes" };
                self.speak(format!("Sold {} {} of {}", count, unit, item), None, false);
            }
            "BuyDrones" => {
                let count = event.get("Count").and_then(|v| v.as_u64()).unwrap_or(0);
                let unit = if count == 1 { "Drone" } else { "Drones" };
                self.speak(format!("Purchased {} Limpet {}", count, unit), None, false);
            }
            "SellDrones" => {
                let count = event.get("Count").and_then(|v| v.as_u64()).unwrap_or(0);
                let unit = if count == 1 { "Drone" } else { "Drones" };
                self.speak(format!("Sold {} Limpet {}", count, unit), None, false);
            }
            "Scanned" => self.speak("Scan detected", None, false),
            "FSSDiscoveryScan" => {
                let count = event.get("BodyCount").and_then(|v| v.as_u64()).unwrap_or(0);
                let unit = if count == 1 { "Body" } else { "Bodies" };
                self.speak(
                    format!("Discovery Scan Complete. {} {} found in system.", count, unit),
                    None,
                    false,
                );
            }
            _ => {}
        }
    }

    pub fn handle_flag_changes(&self, new_flags: &Value, on_board: bool) {
        let prev = {
            let mut guard = self.last_flags.lock().unwrap();
            let old = guard.clone();
            *guard = Some(new_flags.clone());
            old
        };

        if !on_board {
            return;
        }
        let Some(prev_flags) = prev else {
            return;
        };

        {
            let mut deb = self.last_flag_alert.lock().unwrap();
            if let Some(last) = *deb {
                if last.elapsed() < Duration::from_secs(1) {
                    return;
                }
            }
            *deb = Some(Instant::now());
        }

        let flag_bool = |v: &Value, key: &str| v.get(key).and_then(|b| b.as_bool()).unwrap_or(false);

        if flag_bool(new_flags, "lightsOn") != flag_bool(&prev_flags, "lightsOn") {
            self.speak(if flag_bool(new_flags, "lightsOn") { "Lights On" } else { "Lights Off" }, None, false);
        }
        if flag_bool(new_flags, "nightVision") != flag_bool(&prev_flags, "nightVision") {
            self.speak(if flag_bool(new_flags, "nightVision") { "Night Vision On" } else { "Night Vision Off" }, None, false);
        }
        if flag_bool(new_flags, "cargoScoopDeployed") != flag_bool(&prev_flags, "cargoScoopDeployed") {
            self.speak(if flag_bool(new_flags, "cargoScoopDeployed") { "Cargo Hatch Open" } else { "Cargo Hatch Closed" }, None, false);
        }
        if flag_bool(new_flags, "landingGearDown") != flag_bool(&prev_flags, "landingGearDown") {
            self.speak(if flag_bool(new_flags, "landingGearDown") { "Landing Gear Down" } else { "Landing Gear Up" }, None, false);
        }
        if !flag_bool(new_flags, "supercruise")
            && flag_bool(new_flags, "hardpointsDeployed") != flag_bool(&prev_flags, "hardpointsDeployed")
        {
            self.speak(if flag_bool(new_flags, "hardpointsDeployed") { "Hardpoints Deployed" } else { "Hardpoints Retracted" }, None, false);
        }
        if flag_bool(new_flags, "hudInAnalysisMode") != flag_bool(&prev_flags, "hudInAnalysisMode") {
            self.speak(if flag_bool(new_flags, "hudInAnalysisMode") { "Analysis mode activated" } else { "Combat mode activated" }, None, false);
        }
    }
}
