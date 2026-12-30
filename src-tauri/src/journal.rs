use chrono::{DateTime, Duration as ChronoDuration, Utc};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tokio::sync::broadcast;

#[derive(Clone, Debug)]
pub struct BroadcastMessage {
    pub name: String,
    pub message: Value,
}

pub struct JournalStore {
    pub log_dir: PathBuf,
    events: RwLock<Vec<Value>>,
    json_files: RwLock<HashMap<String, Value>>,
    file_offsets: RwLock<HashMap<PathBuf, u64>>,
    pub loading_complete: RwLock<bool>,
    pub loading_in_progress: RwLock<bool>,
    pub loading_started: RwLock<DateTime<Utc>>,
    pub loading_completed: RwLock<Option<DateTime<Utc>>>,
    pub files_loaded: RwLock<Vec<String>>,
    pub log_lines: RwLock<usize>,
    pub log_bytes: RwLock<u64>,
    pub last_activity: RwLock<Option<String>>,
    pub broadcaster: broadcast::Sender<BroadcastMessage>,
    _watcher: RwLock<Option<RecommendedWatcher>>,
}

const TRACKED_JSON_FILES: &[&str] = &[
    "Status",
    "Cargo",
    "NavRoute",
    "ShipLocker",
    "Market",
    "ModulesInfo",
    "Outfitting",
    "Shipyard",
    "Backpack",
    "FCMaterials",
];

pub fn resolve_elite_log_dir() -> PathBuf {
    if let Ok(env_dir) = std::env::var("LOG_DIR") {
        let p = PathBuf::from(env_dir);
        if p.exists() {
            return p;
        }
    }
    if let Some(home) = dirs::home_dir() {
        let saved = home
            .join("Saved Games")
            .join("Frontier Developments")
            .join("Elite Dangerous");
        if saved.exists() {
            return saved;
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Saved Games")
        .join("Frontier Developments")
        .join("Elite Dangerous")
}

impl JournalStore {
    pub fn new(log_dir: PathBuf, broadcaster: broadcast::Sender<BroadcastMessage>) -> Arc<Self> {
        Arc::new(Self {
            log_dir,
            events: RwLock::new(Vec::new()),
            json_files: RwLock::new(HashMap::new()),
            file_offsets: RwLock::new(HashMap::new()),
            loading_complete: RwLock::new(false),
            loading_in_progress: RwLock::new(false),
            loading_started: RwLock::new(Utc::now()),
            loading_completed: RwLock::new(None),
            files_loaded: RwLock::new(Vec::new()),
            log_lines: RwLock::new(0),
            log_bytes: RwLock::new(0),
            last_activity: RwLock::new(None),
            broadcaster,
            _watcher: RwLock::new(None),
        })
    }

    pub fn all_events(&self) -> Vec<Value> {
        self.events.read().unwrap().clone()
    }

    pub fn broadcast(&self, name: &str, message: Value) {
        let _ = self.broadcaster.send(BroadcastMessage {
            name: name.to_string(),
            message,
        });
    }

    pub fn get_loading_status(&self) -> Value {
        let complete = *self.loading_complete.read().unwrap();
        let in_progress = *self.loading_in_progress.read().unwrap();
        let started = *self.loading_started.read().unwrap();
        let completed = *self.loading_completed.read().unwrap();
        let elapsed_ms = completed
            .unwrap_or_else(Utc::now)
            .signed_duration_since(started)
            .num_milliseconds()
            .max(0);
        let events_len = self.events.read().unwrap().len();
        let files_len = self.files_loaded.read().unwrap().len();
        let lines = *self.log_lines.read().unwrap();
        let bytes = *self.log_bytes.read().unwrap();
        let last_activity = self.last_activity.read().unwrap().clone();

        json!({
            "loadingComplete": complete,
            "loadingInProgress": in_progress,
            "loadingCompleted": completed.map(|t| t.to_rfc3339()),
            "loadingTime": elapsed_ms,
            "numberOfFiles": files_len,
            "numberOfEventsImported": events_len,
            "numberOfLogLines": lines,
            "logSizeInBytes": bytes,
            "lastActivity": last_activity,
        })
    }

    pub fn load_json_file(&self, stem: &str) -> bool {
        let path = self.log_dir.join(format!("{}.json", stem));
        if !path.exists() {
            return false;
        }
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(val) = serde_json::from_str::<Value>(&content) {
                self.json_files
                    .write()
                    .unwrap()
                    .insert(stem.to_string(), val);
                let fname = format!("{}.json", stem);
                let mut loaded = self.files_loaded.write().unwrap();
                if !loaded.contains(&fname) {
                    loaded.push(fname);
                    if let Ok(meta) = fs::metadata(&path) {
                        *self.log_bytes.write().unwrap() += meta.len();
                    }
                }
                return true;
            }
        }
        false
    }

    pub fn all_json(&self) -> HashMap<String, Value> {
        self.json_files.read().unwrap().clone()
    }

    pub fn get_json(&self, stem: &str) -> Option<Value> {
        self.json_files.read().unwrap().get(stem).cloned()
    }

    fn ingest_journal_file(&self, path: &Path, emit_live: bool) -> Vec<Value> {
        let mut new_events = Vec::new();
        let Ok(mut file) = File::open(path) else {
            return new_events;
        };
        let file_len = file.metadata().map(|m| m.len()).unwrap_or(0);
        let prev_offset = self
            .file_offsets
            .read()
            .unwrap()
            .get(path)
            .copied()
            .unwrap_or(0);

        if prev_offset > file_len {
            let _ = file.seek(SeekFrom::Start(0));
        } else {
            let _ = file.seek(SeekFrom::Start(prev_offset));
        }

        let mut reader = BufReader::new(file);
        let mut line = String::new();
        let mut lines_read = 0usize;

        while let Ok(n) = reader.read_line(&mut line) {
            if n == 0 {
                break;
            }
            lines_read += 1;
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                    if let Some(ts) = val.get("timestamp").and_then(|v| v.as_str()) {
                        *self.last_activity.write().unwrap() = Some(ts.to_string());
                    }
                    new_events.push(val);
                }
            }
            line.clear();
        }

        let new_offset = reader.stream_position().unwrap_or(file_len);
        self.file_offsets
            .write()
            .unwrap()
            .insert(path.to_path_buf(), new_offset);

        if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
            let mut loaded = self.files_loaded.write().unwrap();
            if !loaded.contains(&fname.to_string()) {
                loaded.push(fname.to_string());
                *self.log_bytes.write().unwrap() += file_len;
            }
        }
        *self.log_lines.write().unwrap() += lines_read;

        if !new_events.is_empty() {
            let mut events = self.events.write().unwrap();
            events.extend(new_events.iter().cloned());
            // Cap in-memory event ring buffer to 25,000 most recent entries to keep RAM minimal
            if events.len() > 25_000 {
                let drain = events.len() - 25_000;
                events.drain(0..drain);
            }
        }

        if emit_live {
            for ev in &new_events {
                self.broadcast("newLogEntry", ev.clone());
            }
        }

        new_events
    }

    pub fn initial_load(&self, days: i64) {
        *self.loading_in_progress.write().unwrap() = true;
        *self.loading_started.write().unwrap() = Utc::now();
        self.broadcast("loadingProgress", self.get_loading_status());

        for stem in TRACKED_JSON_FILES {
            self.load_json_file(stem);
        }

        if self.log_dir.exists() {
            let cutoff = Utc::now() - ChronoDuration::days(days);
            let mut journal_files: Vec<(PathBuf, std::time::SystemTime)> = fs::read_dir(&self.log_dir)
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|entry| {
                    let path = entry.path();
                    let name = path.file_name()?.to_str()?;
                    if name.starts_with("Journal.") && name.ends_with(".log") {
                        let mtime = entry.metadata().ok()?.modified().ok()?;
                        Some((path, mtime))
                    } else {
                        None
                    }
                })
                .collect();

            journal_files.sort_by_key(|(_, mtime)| *mtime);

            // Load recent files within `days`, always keeping at least the 5 newest journals
            let total = journal_files.len();
            for (idx, (path, mtime)) in journal_files.into_iter().enumerate() {
                let dt: DateTime<Utc> = mtime.into();
                if dt >= cutoff || idx + 5 >= total {
                    self.ingest_journal_file(&path, false);
                }
            }
        }

        *self.loading_in_progress.write().unwrap() = false;
        *self.loading_complete.write().unwrap() = true;
        *self.loading_completed.write().unwrap() = Some(Utc::now());
        self.broadcast("loadingProgress", self.get_loading_status());
    }

    pub fn start_watcher(
        self: &Arc<Self>,
        on_log: Arc<dyn Fn(&Value) + Send + Sync>,
        on_json: Arc<dyn Fn(&str) + Send + Sync>,
    ) {
        if !self.log_dir.exists() {
            return;
        }
        let store = Arc::clone(self);
        let watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            let Ok(event) = res else {
                return;
            };
            for path in event.paths {
                let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if name.starts_with("Journal.") && name.ends_with(".log") {
                    let new_evs = store.ingest_journal_file(&path, true);
                    for ev in &new_evs {
                        on_log(ev);
                    }
                } else if name.ends_with(".json") {
                    let stem = name.trim_end_matches(".json");
                    if TRACKED_JSON_FILES.contains(&stem) && store.load_json_file(stem) {
                        store.broadcast("gameStateChange", Value::Null);
                        on_json(stem);
                    }
                }
            }
        });

        if let Ok(mut w) = watcher {
            if w.watch(&self.log_dir, RecursiveMode::NonRecursive).is_ok() {
                *self._watcher.write().unwrap() = Some(w);
            }
        }
    }

    pub fn latest_event(&self, event_name: &str) -> Option<Value> {
        let events = self.events.read().unwrap();
        events
            .iter()
            .rev()
            .find(|e| e.get("event").and_then(|v| v.as_str()) == Some(event_name))
            .cloned()
    }

    pub fn latest_matching(&self, event_name: &str, field: &str, value: &str) -> Option<Value> {
        let events = self.events.read().unwrap();
        let target = value.to_lowercase();
        events
            .iter()
            .rev()
            .find(|e| {
                e.get("event").and_then(|v| v.as_str()) == Some(event_name)
                    && e.get(field)
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_lowercase() == target)
                        .unwrap_or(false)
            })
            .cloned()
    }

    pub fn events_from_timestamp(&self, event_name: &str, since_ts: Option<&str>) -> Vec<Value> {
        let events = self.events.read().unwrap();
        events
            .iter()
            .filter(|e| {
                if e.get("event").and_then(|v| v.as_str()) != Some(event_name) {
                    return false;
                }
                match (since_ts, e.get("timestamp").and_then(|v| v.as_str())) {
                    (Some(since), Some(ts)) => ts > since,
                    (None, _) => true,
                    _ => false,
                }
            })
            .cloned()
            .collect()
    }

    pub fn newest_events(&self, count: usize) -> Vec<Value> {
        let events = self.events.read().unwrap();
        events.iter().rev().take(count).cloned().collect()
    }

    pub fn events_after_timestamp(&self, since_ts: &str) -> Vec<Value> {
        let events = self.events.read().unwrap();
        events
            .iter()
            .rev()
            .filter(|e| {
                e.get("timestamp")
                    .and_then(|v| v.as_str())
                    .map(|ts| ts > since_ts)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }
}
