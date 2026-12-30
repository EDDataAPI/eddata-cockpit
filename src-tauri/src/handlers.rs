use crate::api::{distance_3d, GalaxyClient};
use crate::data::StaticData;
use crate::eddn::EddnSender;
use crate::journal::JournalStore;
use crate::speech::{read_preferences, write_preferences, SpeechEngine};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

const UNKNOWN: &str = "Unknown";

pub struct AppState {
    pub port: u16,
    pub client_dir: PathBuf,
    pub journal: Arc<JournalStore>,
    pub data: Arc<StaticData>,
    pub galaxy: GalaxyClient,
    pub speech: SpeechEngine,
    pub eddn: EddnSender,
    pub last_known_ship: Mutex<Option<Value>>,
}

fn camel_space(input: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"([a-z])([A-Z])").unwrap());
    re.replace_all(&input.replace('_', " "), "$1 $2")
        .trim()
        .to_string()
}

pub fn decode_status_flags(status: &Value) -> Value {
    let f1 = status.get("Flags").and_then(|v| v.as_u64()).unwrap_or(0);
    let f2 = status.get("Flags2").and_then(|v| v.as_u64()).unwrap_or(0);
    let in_taxi = (f2 & 2) != 0;
    let in_main_ship = if in_taxi { false } else { (f1 & 16777216) != 0 };

    json!({
        "docked": (f1 & 1) != 0,
        "landed": (f1 & 2) != 0,
        "landingGearDown": (f1 & 4) != 0,
        "shieldsUp": (f1 & 8) != 0,
        "supercruise": (f1 & 16) != 0,
        "flightAssistOff": (f1 & 32) != 0,
        "hardpointsDeployed": (f1 & 64) != 0,
        "inWing": (f1 & 128) != 0,
        "lightsOn": (f1 & 256) != 0,
        "cargoScoopDeployed": (f1 & 512) != 0,
        "slientRunning": (f1 & 1024) != 0,
        "scoopingFuel": (f1 & 2048) != 0,
        "srvHandbrake": (f1 & 4096) != 0,
        "srvUsignTurrentView": (f1 & 8192) != 0,
        "srvTurretRetracted": (f1 & 16384) != 0,
        "srvDriveAssist": (f1 & 32768) != 0,
        "fsdMassLocked": (f1 & 65536) != 0,
        "fsdCharging": (f1 & 131072) != 0,
        "fsdCooldown": (f1 & 262144) != 0,
        "lowFuel": (f1 & 524288) != 0,
        "overHeating": (f1 & 1048576) != 0,
        "hasLatLon": (f1 & 2097152) != 0,
        "inDanger": (f1 & 4194304) != 0,
        "beingInterdicted": (f1 & 8388608) != 0,
        "inMainShip": in_main_ship,
        "inFighter": (f1 & 33554432) != 0,
        "inSrv": (f1 & 67108864) != 0,
        "hudInAnalysisMode": (f1 & 134217728) != 0,
        "nightVision": (f1 & 256 * 1048576) != 0,
        "altitudeFromAverageRadius": (f1 & 536870912) != 0,
        "fsdJump": (f1 & 1073741824) != 0,
        "srvHighBeam": (f1 & 2147483648) != 0,
        "onFoot": (f2 & 1) != 0,
        "inTaxi": in_taxi,
        "inMulticrew": (f2 & 4) != 0,
        "onFootInStation": (f2 & 8) != 0,
        "onFootInPlanet": (f2 & 16) != 0,
        "aimDownSight": (f2 & 32) != 0,
        "lowOxygen": (f2 & 64) != 0,
        "lowHealth": (f2 & 128) != 0,
        "cold": (f2 & 256) != 0,
        "hot": (f2 & 512) != 0,
        "veryCold": (f2 & 1024) != 0,
        "veryHot": (f2 & 2048) != 0,
        "glideMode": (f2 & 4096) != 0,
        "onFootInHanger": (f2 & 8192) != 0,
        "onFootSocialSpace": (f2 & 16384) != 0,
        "onFootExterior": (f2 & 32768) != 0,
        "breathableAtmosphere": (f2 & 65536) != 0,
    })
}

pub async fn dispatch_ws_request(state: &AppState, name: &str, payload: &Value) -> Value {
    match name {
        "hostInfo" => handle_host_info(state),
        "getLoadingStatus" => state.journal.get_loading_status(),
        "syncMessage" => {
            state.journal.broadcast("syncMessage", payload.clone());
            Value::Null
        }
        "getCmdr" => handle_get_cmdr(state),
        "getLogEntries" => handle_get_log_entries(state, payload),
        "getSystem" => handle_get_system(state, payload).await,
        "getCmdrStatus" => handle_get_cmdr_status(state).await,
        "getShipStatus" => handle_get_ship_status(state).await,
        "getMaterials" => handle_get_materials(state),
        "getInventory" => handle_get_inventory(state),
        "getEngineers" => handle_get_engineers(state),
        "getBlueprints" => handle_get_blueprints(state).await,
        "getNavRoute" => handle_get_nav_route(state).await,
        "getPreferences" => read_preferences(),
        "setPreferences" => {
            let saved = write_preferences(payload);
            state
                .journal
                .broadcast("syncMessage", json!({ "name": "preferences" }));
            saved
        }
        "getVoices" => json!(state.speech.get_voices()),
        "testVoice" => {
            let voice = payload
                .get("voice")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let clean: String = voice
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-')
                .collect();
            state.speech.speak(
                format!("Voice assistant will use {}", clean),
                if voice.is_empty() { None } else { Some(voice) },
                true,
            );
            Value::Null
        }
        "testMessage" => {
            if let Some(target_name) = payload.get("name").and_then(|v| v.as_str()) {
                if target_name != "testMessage" {
                    let msg = payload.get("message").cloned().unwrap_or(Value::Null);
                    state.journal.broadcast(target_name, msg);
                }
            }
            Value::Null
        }
        "toggleSwitch" => json!(false),
        "eddataTradeSell" => handle_eddata_trade_sell(state, payload).await,
        "eddataTradeBuy" => handle_eddata_trade_buy(state, payload).await,
        "eddataTradeLoops" => handle_eddata_trade_loops(state, payload).await,
        "eddataMiningHotspots" => handle_eddata_mining_hotspots(state, payload).await,
        "eddataNearestService" => handle_eddata_nearest_service(state, payload).await,
        "getSessionStats" => handle_get_session_stats(state),
        "getColonisation" => handle_get_colonisation(state),
        "getEddnStatus" => state.eddn.status(),
        "setEddnEnabled" => {
            let enabled = payload.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            state.eddn.set_enabled(enabled);
            let mut prefs = read_preferences();
            if let Some(m) = prefs.as_object_mut() {
                m.insert("eddnEnabled".into(), json!(enabled));
            }
            write_preferences(&prefs);
            state.eddn.status()
        }
        "checkUpdate" => state.galaxy.fetch_latest_release().await,
        _ => Value::Null,
    }
}

fn handle_host_info(state: &AppState) -> Value {
    let mut urls = Vec::new();
    if let Ok(ip) = local_ip_address::local_ip() {
        urls.push(format!("http://{}:{}", ip, state.port));
    }
    if urls.is_empty() {
        urls.push(format!("http://127.0.0.1:{}", state.port));
    }
    json!({ "urls": urls })
}

fn handle_get_cmdr(state: &AppState) -> Value {
    let load_game = state.journal.latest_event("LoadGame");
    json!({
        "commander": load_game.as_ref().and_then(|e| e.get("Commander").cloned()).unwrap_or_else(|| json!(UNKNOWN)),
        "credits": load_game.as_ref().and_then(|e| e.get("Credits").cloned()).unwrap_or_else(|| json!(UNKNOWN)),
    })
}

fn handle_get_log_entries(state: &AppState, payload: &Value) -> Value {
    if let Some(ts) = payload.get("timestamp").and_then(|v| v.as_str()) {
        return json!(state.journal.events_after_timestamp(ts));
    }
    let count = payload.get("count").and_then(|v| v.as_u64()).unwrap_or(100) as usize;
    json!(state.journal.newest_events(count))
}

fn get_current_location(state: &AppState) -> Value {
    let mut loc = Map::new();
    loc.insert("name".into(), json!(UNKNOWN));
    loc.insert("mode".into(), json!("SHIP"));

    let location_ev = state.journal.latest_event("Location");
    let loc_ts = location_ev
        .as_ref()
        .and_then(|e| e.get("timestamp").and_then(|v| v.as_str()));
    let fsd_jump = state
        .journal
        .events_from_timestamp("FSDJump", loc_ts)
        .into_iter()
        .last();

    let ev = match (fsd_jump, location_ev) {
        (Some(f), _) => f,
        (None, Some(l)) => l,
        (None, None) => return Value::Object(loc),
    };

    if let Some(v) = ev.get("StarSystem") {
        loc.insert("name".into(), v.clone());
    }
    if let Some(v) = ev.get("StarPos") {
        loc.insert("position".into(), v.clone());
    }
    if let Some(v) = ev.get("SystemAddress") {
        loc.insert("address".into(), v.clone());
    }
    if ev.get("InSRV").and_then(|v| v.as_bool()).unwrap_or(false) {
        loc.insert("mode".into(), json!("SRV"));
    }
    if ev.get("OnFoot").and_then(|v| v.as_bool()).unwrap_or(false) {
        loc.insert("mode".into(), json!("FOOT"));
    }
    if ev.get("Taxi").and_then(|v| v.as_bool()).unwrap_or(false) {
        loc.insert("mode".into(), json!("TAXI"));
    }
    if ev.get("Multicrew").and_then(|v| v.as_bool()).unwrap_or(false) {
        loc.insert("mode".into(), json!("MULTICREW"));
    }
    if ev.get("Docked").and_then(|v| v.as_bool()).unwrap_or(false) {
        loc.insert("docked".into(), json!(true));
    }
    if let Some(v) = ev.get("StationName") {
        loc.insert("station".into(), v.clone());
    }
    if let Some(v) = ev.get("Body") {
        loc.insert("body".into(), v.clone());
    }
    if let Some(v) = ev.get("BodyType") {
        loc.insert("bodyType".into(), v.clone());
    }
    if let Some(v) = ev.get("SystemAllegiance") {
        loc.insert("allegiance".into(), v.clone());
    }
    if let Some(v) = ev.get("SystemGovernment_Localised").or_else(|| ev.get("SystemGovernment")) {
        loc.insert("government".into(), v.clone());
    }
    if let Some(v) = ev.get("SystemSecurity_Localised").or_else(|| ev.get("SystemSecurity")) {
        loc.insert("security".into(), v.clone());
    }
    if let Some(v) = ev.get("Population") {
        loc.insert("population".into(), v.clone());
    }
    if let Some(v) = ev.get("SystemFaction").and_then(|f| f.get("Name")) {
        loc.insert("faction".into(), v.clone());
    }
    if let Some(v) = ev.get("SystemFaction").and_then(|f| f.get("FactionState")) {
        loc.insert("state".into(), v.clone());
    }
    if let Some(primary) = ev.get("SystemEconomy_Localised").or_else(|| ev.get("SystemEconomy")) {
        let mut eco = Map::new();
        eco.insert("primary".into(), primary.clone());
        if let Some(sec) = ev
            .get("SystemSecondEconomy_Localised")
            .or_else(|| ev.get("SystemSecondEconomy"))
        {
            eco.insert("secondary".into(), sec.clone());
        }
        loc.insert("economy".into(), Value::Object(eco));
    }

    Value::Object(loc)
}

async fn handle_get_system(state: &AppState, payload: &Value) -> Value {
    let current = get_current_location(state);
    let requested_name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            current
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        });

    let Some(sys_name) = requested_name else {
        return json!({ "name": UNKNOWN, "unknownSystem": true });
    };
    if sys_name == UNKNOWN {
        return json!({ "name": UNKNOWN, "unknownSystem": true });
    }

    let use_cache = payload
        .get("useCache")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let mut sys = state.galaxy.fetch_system(&sys_name, use_cache).await;

    let is_current = current
        .get("name")
        .and_then(|v| v.as_str())
        .map(|c| c.eq_ignore_ascii_case(&sys_name))
        .unwrap_or(false);

    let bodies_count = sys
        .get("bodies")
        .and_then(|b| b.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let scan_percent = state
        .journal
        .latest_matching("FSSDiscoveryScan", "SystemName", &sys_name)
        .and_then(|e| e.get("BodyCount").and_then(|v| v.as_u64()))
        .filter(|&c| c > 0)
        .map(|c| ((bodies_count as f64 / c as f64) * 100.0).floor() as u64);

    let unknown_sys = sys
        .get("name")
        .and_then(|v| v.as_str())
        .map(|n| n == UNKNOWN)
        .unwrap_or(true);

    if unknown_sys {
        let mut resp = Map::new();
        resp.insert("name".into(), json!(sys_name));
        resp.insert("unknownSystem".into(), json!(true));
        resp.insert("isCurrentLocation".into(), json!(is_current));
        resp.insert("scanPercentComplete".into(), json!(scan_percent));
        resp.insert("_cacheTimestamp".into(), json!(chrono::Utc::now().to_rfc3339()));
        if is_current {
            if let Some(p) = current.get("position") {
                resp.insert("position".into(), p.clone());
            }
            if let Some(a) = current.get("address") {
                resp.insert("address".into(), a.clone());
            }
            resp.insert("distance".into(), json!(0));
        }
        return Value::Object(resp);
    }

    if let Some(obj) = sys.as_object_mut() {
        if is_current {
            if let Some(cur_map) = current.as_object() {
                for (k, v) in cur_map {
                    obj.insert(k.clone(), v.clone());
                }
            }
            obj.insert("distance".into(), json!(0));
            obj.insert("isCurrentLocation".into(), json!(true));
        } else {
            let d = distance_3d(obj.get("position"), current.get("position"));
            obj.insert("distance".into(), json!(d));
            obj.insert("isCurrentLocation".into(), json!(false));
        }
        obj.insert("scanPercentComplete".into(), json!(scan_percent));
        obj.insert("_cacheTimestamp".into(), json!(chrono::Utc::now().to_rfc3339()));
        if let Some(pos) = obj.get("position").and_then(|p| p.as_array()) {
            if pos.len() >= 3 {
                if let (Some(x), Some(y), Some(z)) = (pos[0].as_f64(), pos[1].as_f64(), pos[2].as_f64()) {
                    obj.insert("region".into(), json!(crate::regions::find_galactic_region(x, y, z)));
                }
            }
        }
    }

    sys
}

fn resolve_query_system(state: &AppState, payload: &Value) -> String {
    payload
        .get("system")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            get_current_location(state)
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .filter(|s| s != UNKNOWN)
        })
        .unwrap_or_else(|| "Sol".to_string())
}

async fn handle_eddata_trade_sell(state: &AppState, payload: &Value) -> Value {
    let sys = resolve_query_system(state, payload);
    let commodity = payload
        .get("commodity")
        .and_then(|v| v.as_str())
        .unwrap_or("platinum")
        .trim()
        .to_lowercase();
    let max_dist = payload.get("maxDistance").and_then(|v| v.as_u64()).unwrap_or(100);
    let pad = payload.get("minLandingPadSize").and_then(|v| v.as_u64()).unwrap_or(1);
    let carriers = payload.get("fleetCarriers").and_then(|v| v.as_bool()).unwrap_or(false);
    let path = format!(
        "/v2/system/name/{}/commodity/name/{}/nearby/imports?maxDistance={}&minLandingPadSize={}&fleetCarriers={}",
        urlencoding::encode(&sys),
        urlencoding::encode(&commodity),
        max_dist,
        pad,
        carriers
    );
    let results = state.galaxy.fetch_eddata_api(&path).await;
    json!({ "system": sys, "commodity": commodity, "results": results })
}

async fn handle_eddata_trade_loops(state: &AppState, payload: &Value) -> Value {
    let sys = resolve_query_system(state, payload);
    let max_dist = payload.get("maxDistance").and_then(|v| v.as_u64()).unwrap_or(150);
    let max_hop = payload.get("maxHopDistance").and_then(|v| v.as_u64()).unwrap_or(40);
    let pad = payload.get("minLandingPadSize").and_then(|v| v.as_u64()).unwrap_or(3);
    let carriers = payload.get("fleetCarriers").and_then(|v| v.as_bool()).unwrap_or(false);
    let path = format!(
        "/v2/trade/loops?systemName={}&maxDistance={}&maxHopDistance={}&minLandingPadSize={}&fleetCarriers={}&limit=15",
        urlencoding::encode(&sys),
        max_dist,
        max_hop,
        pad,
        carriers
    );
    let results = state.galaxy.fetch_eddata_api(&path).await;
    json!({ "system": sys, "results": results })
}

async fn handle_eddata_mining_hotspots(state: &AppState, payload: &Value) -> Value {
    let sys = resolve_query_system(state, payload);
    let commodity = payload
        .get("commodity")
        .and_then(|v| v.as_str())
        .unwrap_or("platinum")
        .trim()
        .to_lowercase();
    let max_dist = payload.get("maxDistance").and_then(|v| v.as_u64()).unwrap_or(100);
    let max_sell = payload.get("maxSellDistance").and_then(|v| v.as_u64()).unwrap_or(150);
    let ring_class = payload.get("ringClass").and_then(|v| v.as_str()).unwrap_or("").trim();
    let mut path = format!(
        "/v2/mining/hotspots?systemName={}&commodity={}&maxDistance={}&maxSellDistance={}&limit=20",
        urlencoding::encode(&sys),
        urlencoding::encode(&commodity),
        max_dist,
        max_sell
    );
    if !ring_class.is_empty() {
        path.push_str(&format!("&ringClass={}", urlencoding::encode(ring_class)));
    }
    let results = state.galaxy.fetch_eddata_api(&path).await;
    json!({ "system": sys, "commodity": commodity, "results": results })
}

async fn handle_eddata_trade_buy(state: &AppState, payload: &Value) -> Value {
    let sys = resolve_query_system(state, payload);
    let commodity = payload
        .get("commodity")
        .and_then(|v| v.as_str())
        .unwrap_or("steel")
        .trim()
        .to_lowercase();
    let max_dist = payload.get("maxDistance").and_then(|v| v.as_u64()).unwrap_or(150);
    let pad = payload.get("minLandingPadSize").and_then(|v| v.as_u64()).unwrap_or(3);
    let carriers = payload.get("fleetCarriers").and_then(|v| v.as_bool()).unwrap_or(false);
    let path = format!(
        "/v2/system/name/{}/commodity/name/{}/nearby/exports?maxDistance={}&minLandingPadSize={}&fleetCarriers={}&minVolume=100",
        urlencoding::encode(&sys),
        urlencoding::encode(&commodity),
        max_dist,
        pad,
        carriers
    );
    let results = state.galaxy.fetch_eddata_api(&path).await;
    json!({ "system": sys, "commodity": commodity, "results": results })
}

fn handle_get_session_stats(state: &AppState) -> Value {
    let events = state.journal.all_events();
    let mut jumps: u64 = 0;
    let mut distance_ly: f64 = 0.0;
    let mut bodies_scanned: u64 = 0;
    let mut high_value_bodies: Vec<Value> = Vec::new();
    let mut exobiology_scans: u64 = 0;
    let mut trade_profit: i64 = 0;
    let mut bounties: i64 = 0;

    // Count events from the latest Fileheader (current game session)
    let start_idx = events
        .iter()
        .rposition(|e| e.get("event").and_then(|v| v.as_str()) == Some("Fileheader"))
        .unwrap_or(0);

    for ev in &events[start_idx..] {
        match ev.get("event").and_then(|v| v.as_str()).unwrap_or("") {
            "FSDJump" => {
                jumps += 1;
                distance_ly += ev.get("JumpDist").and_then(|v| v.as_f64()).unwrap_or(0.0);
            }
            "Scan" => {
                bodies_scanned += 1;
                let pc = ev.get("PlanetClass").and_then(|v| v.as_str()).unwrap_or("");
                let tf = ev.get("TerraformState").and_then(|v| v.as_str()).unwrap_or("");
                if matches!(pc, "Earthlike body" | "Water world" | "Ammonia world") || tf == "Terraformable" {
                    high_value_bodies.push(json!({
                        "bodyName": ev.get("BodyName").and_then(|v| v.as_str()).unwrap_or("Unknown"),
                        "planetClass": pc,
                        "terraformable": tf == "Terraformable"
                    }));
                }
            }
            "ScanOrganic" => {
                if ev.get("ScanType").and_then(|v| v.as_str()) == Some("Analyse") {
                    exobiology_scans += 1;
                }
            }
            "MarketSell" => {
                let total = ev.get("TotalSale").and_then(|v| v.as_i64()).unwrap_or(0);
                let avg = ev.get("AvgPricePaid").and_then(|v| v.as_i64()).unwrap_or(0);
                let count = ev.get("Count").and_then(|v| v.as_i64()).unwrap_or(0);
                trade_profit += total - (avg * count);
            }
            "RedeemVoucher" => {
                bounties += ev.get("Amount").and_then(|v| v.as_i64()).unwrap_or(0);
            }
            _ => {}
        }
    }

    json!({
        "jumps": jumps,
        "distanceLy": (distance_ly * 100.0).round() / 100.0,
        "bodiesScanned": bodies_scanned,
        "highValueBodies": high_value_bodies,
        "exobiologyScans": exobiology_scans,
        "tradeProfit": trade_profit,
        "bountiesClaimed": bounties
    })
}

fn handle_get_colonisation(state: &AppState) -> Value {
    let depot = state.journal.latest_event("ColonisationConstructionDepot");
    let resources: Vec<Value> = depot
        .as_ref()
        .and_then(|d| d.get("ResourcesRequired").and_then(|v| v.as_array()))
        .map(|arr| {
            arr.iter()
                .filter_map(|r| {
                    let req = r.get("RequiredAmount").and_then(|v| v.as_i64()).unwrap_or(0);
                    let prov = r.get("ProvidedAmount").and_then(|v| v.as_i64()).unwrap_or(0);
                    let remaining = (req - prov).max(0);
                    if remaining == 0 {
                        return None;
                    }
                    let raw = r.get("Name").and_then(|v| v.as_str()).unwrap_or("");
                    let slug = raw
                        .trim_start_matches('$')
                        .trim_end_matches("_name;")
                        .to_lowercase();
                    let label = r
                        .get("Name_Localised")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&slug)
                        .to_string();
                    Some(json!({
                        "slug": slug,
                        "name": label,
                        "required": req,
                        "provided": prov,
                        "remaining": remaining
                    }))
                })
                .collect()
        })
        .unwrap_or_default();

    json!({
        "active": depot.is_some(),
        "progress": depot.as_ref().and_then(|d| d.get("ConstructionProgress").and_then(|v| v.as_f64())),
        "complete": depot.as_ref().and_then(|d| d.get("ConstructionComplete").and_then(|v| v.as_bool())).unwrap_or(false),
        "resources": resources
    })
}

async fn handle_eddata_nearest_service(state: &AppState, payload: &Value) -> Value {
    let sys = resolve_query_system(state, payload);
    let service = payload
        .get("service")
        .and_then(|v| v.as_str())
        .unwrap_or("material-trader")
        .trim();
    let pad = payload.get("minLandingPadSize").and_then(|v| v.as_u64()).unwrap_or(1);
    let path = format!(
        "/v2/system/name/{}/nearest/{}?minLandingPadSize={}",
        urlencoding::encode(&sys),
        urlencoding::encode(service),
        pad
    );
    let results = state.galaxy.fetch_eddata_api(&path).await;
    json!({ "system": sys, "service": service, "results": results })
}

async fn handle_get_cmdr_status(state: &AppState) -> Value {
    let status_json = state.journal.get_json("Status").unwrap_or_else(|| json!({}));
    let current_system = get_current_location(state);

    let mut out = Map::new();
    if let Some(map) = status_json.as_object() {
        for (k, v) in map {
            if matches!(k.as_str(), "event" | "timestamp" | "Flags" | "Flags2") {
                continue;
            }
            out.insert(k.to_lowercase(), v.clone());
        }
    }

    let flags = decode_status_flags(&status_json);
    out.insert("flags".into(), flags.clone());

    let mut location: Vec<String> = Vec::new();
    if let Some(b) = out.get("bodyname").and_then(|v| v.as_str()) {
        if !b.is_empty() && !b.starts_with('$') {
            location.push(b.to_string());
        }
    }

    let docked = flags.get("docked").and_then(|v| v.as_bool()).unwrap_or(false);
    let docked_ev = state.journal.latest_event("Docked");
    if docked {
        if let Some(st) = docked_ev.as_ref().and_then(|e| e.get("StationName").and_then(|v| v.as_str())) {
            let is_fc = docked_ev
                .as_ref()
                .and_then(|e| e.get("StationType").and_then(|v| v.as_str()))
                == Some("FleetCarrier");
            location.push(if is_fc {
                format!("Carrier {}", st)
            } else {
                st.to_string()
            });
            location.push("Docked".to_string());
        }
    }

    if location.is_empty() {
        if let Some(sn) = current_system.get("name").and_then(|v| v.as_str()) {
            if sn != UNKNOWN {
                location.push(sn.to_string());
            }
        }
    }
    while location.len() > 2 {
        location.remove(0);
    }

    out.insert("_location".into(), json!(location));
    Value::Object(out)
}

async fn handle_get_ship_status(state: &AppState) -> Value {
    let loadout = state.journal.latest_event("Loadout");
    let json_files = state.journal.all_json();
    let status_json = json_files.get("Status");
    let cargo_json = json_files.get("Cargo");

    let flags = status_json.map(decode_status_flags).unwrap_or_else(|| json!({}));
    let on_board = flags.get("inMainShip").and_then(|v| v.as_bool()).unwrap_or(false);

    if !on_board {
        if let Some(mut last) = state.last_known_ship.lock().unwrap().clone() {
            if let Some(m) = last.as_object_mut() {
                m.insert("onBoard".into(), json!(false));
            }
            return last;
        }
    }

    let mut modules = Map::new();
    let mut armour = UNKNOWN.to_string();
    let mut total_mass = loadout
        .as_ref()
        .and_then(|l| l.get("UnladenMass").and_then(|v| v.as_f64()))
        .unwrap_or(0.0);
    let mut total_power = 0.0f64;
    let mut total_fuel_cap = 0i64;

    if let Some(arr) = loadout.as_ref().and_then(|l| l.get("Modules").and_then(|v| v.as_array())) {
        for m in arr {
            let Some(slot) = m.get("Slot").and_then(|v| v.as_str()) else {
                continue;
            };
            let symbol = m
                .get("Item")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();

            let mut mod_obj = Map::new();
            mod_obj.insert("slot".into(), json!(slot));
            mod_obj.insert("symbol".into(), json!(symbol));
            mod_obj.insert("on".into(), m.get("On").cloned().unwrap_or(json!(true)));
            mod_obj.insert("health".into(), m.get("Health").cloned().unwrap_or(json!(1.0)));
            mod_obj.insert("value".into(), m.get("Value").cloned().unwrap_or(json!(0)));
            if let Some(p) = m.get("Power").and_then(|v| v.as_f64()) {
                mod_obj.insert("power".into(), json!(p));
                total_power += p;
            }

            let mut display_name = camel_space(&symbol.replace("int_", ""));
            if let Some(edcd) = state.data.outfitting.get(&symbol) {
                if let Some(n) = edcd.get("name").and_then(|v| v.as_str()) {
                    display_name = n.to_string();
                }
                for field in ["class", "rating", "mount", "guidance"] {
                    if let Some(v) = edcd.get(field) {
                        mod_obj.insert(field.into(), v.clone());
                    }
                }
            }
            if symbol.contains("_armour_") {
                armour = display_name.clone();
            }
            mod_obj.insert("name".into(), json!(display_name));
            mod_obj.insert("internal".into(), json!(symbol.starts_with("int_")));
            mod_obj.insert("hardpoint".into(), json!(slot.contains("Hardpoint")));
            mod_obj.insert("utility".into(), json!(slot.contains("TinyHardpoint")));
            mod_obj.insert(
                "core".into(),
                json!(matches!(
                    slot,
                    "PowerDistributor"
                        | "Radar"
                        | "PowerPlant"
                        | "MainEngines"
                        | "FrameShiftDrive"
                        | "LifeSupport"
                        | "FuelTank"
                        | "Armour"
                )),
            );
            mod_obj.insert("slotName".into(), json!(camel_space(slot)));

            if let Some(cor) = state.data.coriolis_modules.get(&symbol) {
                if let Some(fuel) = cor.get("fuel").and_then(|v| v.as_i64()) {
                    mod_obj.insert("fuelCapacity".into(), json!(fuel));
                    total_fuel_cap += fuel;
                }
                if let Some(mass) = cor.get("mass") {
                    mod_obj.insert("mass".into(), mass.clone());
                }
            }

            if let Some(eng) = m.get("Engineering") {
                mod_obj.insert(
                    "engineering".into(),
                    json!({
                        "symbol": eng.get("BlueprintName").cloned().unwrap_or(Value::Null),
                        "name": eng.get("BlueprintName").and_then(|v| v.as_str()).map(camel_space).unwrap_or_default(),
                        "level": eng.get("Level").cloned().unwrap_or(json!(0)),
                        "quality": eng.get("Quality").cloned().unwrap_or(json!(0.0)),
                        "engineer": eng.get("Engineer").cloned().unwrap_or(Value::Null),
                        "experimentalEffect": eng.get("ExperimentalEffect_Localised").cloned().unwrap_or(json!(false)),
                        "modifiers": eng.get("Modifiers").cloned().unwrap_or_else(|| json!([])),
                    }),
                );
            } else {
                mod_obj.insert("engineering".into(), json!(false));
            }

            modules.insert(slot.to_string(), Value::Object(mod_obj));
        }
    }

    let mut inventory = Vec::new();
    if let Some(inv_arr) = cargo_json.and_then(|c| c.get("Inventory").and_then(|v| v.as_array())) {
        for item in inv_arr {
            let sym = item.get("Name").and_then(|v| v.as_str()).unwrap_or(UNKNOWN);
            let count = item.get("Count").and_then(|v| v.as_f64()).unwrap_or(0.0);
            total_mass += count;
            let desc = if sym == "drones" {
                "Limpet drones".to_string()
            } else {
                state
                    .data
                    .commodity
                    .get(&sym.to_lowercase())
                    .and_then(|c| c.get("category").and_then(|v| v.as_str()))
                    .map(camel_space)
                    .unwrap_or_default()
            };
            inventory.push(json!({
                "symbol": sym,
                "name": item.get("Name_Localised").or_else(|| item.get("Name")).cloned().unwrap_or_else(|| json!(UNKNOWN)),
                "count": item.get("Count").cloned().unwrap_or(json!(0)),
                "stolen": item.get("Stolen").and_then(|v| v.as_u64()).unwrap_or(0) > 0,
                "mission": item.get("MissionID").cloned().unwrap_or(json!(false)),
                "description": desc,
            }));
        }
    }

    let fuel_main = status_json
        .and_then(|s| s.get("Fuel"))
        .and_then(|f| f.get("FuelMain"))
        .and_then(|v| v.as_f64());
    let fuel_res = status_json
        .and_then(|s| s.get("Fuel"))
        .and_then(|f| f.get("FuelReservoir"))
        .and_then(|v| v.as_f64());
    if let Some(fm) = fuel_main {
        total_mass += fm;
    }

    let ship_sym = loadout
        .as_ref()
        .and_then(|l| l.get("Ship").and_then(|v| v.as_str()))
        .unwrap_or(UNKNOWN);
    let ship_type = state
        .data
        .shipyard
        .get(&ship_sym.to_lowercase())
        .and_then(|s| s.get("name").and_then(|v| v.as_str()))
        .unwrap_or(ship_sym);

    let pips = status_json.and_then(|s| s.get("Pips").and_then(|v| v.as_array()));
    let ship_state = json!({
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "type": ship_type,
        "name": loadout.as_ref().and_then(|l| l.get("ShipName").cloned()).unwrap_or_else(|| json!(UNKNOWN)),
        "ident": loadout.as_ref().and_then(|l| l.get("ShipIdent").cloned()).unwrap_or_else(|| json!(UNKNOWN)),
        "pips": {
            "systems": if on_board { pips.and_then(|p| p.first()).cloned().unwrap_or_else(|| json!(UNKNOWN)) } else { json!(UNKNOWN) },
            "engines": if on_board { pips.and_then(|p| p.get(1)).cloned().unwrap_or_else(|| json!(UNKNOWN)) } else { json!(UNKNOWN) },
            "weapons": if on_board { pips.and_then(|p| p.get(2)).cloned().unwrap_or_else(|| json!(UNKNOWN)) } else { json!(UNKNOWN) },
        },
        "maxJumpRange": loadout.as_ref().and_then(|l| l.get("MaxJumpRange").and_then(|v| v.as_f64())).map(|n| (n * 100.0).round() / 100.0),
        "fuelLevel": fuel_main.map(|n| (n * 100.0).round() / 100.0),
        "fuelReservoir": fuel_res.map(|n| (n * 100.0).round() / 100.0),
        "fuelCapacity": total_fuel_cap,
        "modulePowerDraw": format!("{:.2}", total_power).trim_end_matches(".00").to_string(),
        "mass": format!("{:.2}", total_mass).trim_end_matches(".00").to_string(),
        "rebuy": loadout.as_ref().and_then(|l| l.get("Rebuy").cloned()).unwrap_or_else(|| json!(UNKNOWN)),
        "armour": armour,
        "cargo": {
            "capacity": loadout.as_ref().and_then(|l| l.get("CargoCapacity").cloned()).unwrap_or(Value::Null),
            "count": cargo_json.and_then(|c| c.get("Count").cloned()).unwrap_or(Value::Null),
            "inventory": inventory,
        },
        "onBoard": on_board,
        "modules": Value::Object(modules),
    });

    if ship_type != UNKNOWN {
        *state.last_known_ship.lock().unwrap() = Some(ship_state.clone());
    }
    ship_state
}

fn handle_get_materials(state: &AppState) -> Value {
    let mat_ev = state.journal.latest_event("Materials");
    let mut counts: std::collections::HashMap<String, i64> = std::collections::HashMap::new();

    if let Some(ev) = &mat_ev {
        for key in ["Raw", "Manufactured", "Encoded"] {
            if let Some(arr) = ev.get(key).and_then(|v| v.as_array()) {
                for item in arr {
                    if let (Some(n), Some(c)) = (
                        item.get("Name").and_then(|v| v.as_str()),
                        item.get("Count").and_then(|v| v.as_i64()),
                    ) {
                        counts.insert(n.to_lowercase(), c);
                    }
                }
            }
        }
    }

    let since = mat_ev
        .as_ref()
        .and_then(|e| e.get("timestamp").and_then(|v| v.as_str()));
    for ev in state.journal.events_from_timestamp("MaterialCollected", since) {
        if let (Some(n), Some(c)) = (
            ev.get("Name").and_then(|v| v.as_str()),
            ev.get("Count").and_then(|v| v.as_i64()),
        ) {
            *counts.entry(n.to_lowercase()).or_insert(0) += c;
        }
    }
    for ev in state.journal.events_from_timestamp("MaterialDiscarded", since) {
        if let (Some(n), Some(c)) = (
            ev.get("Name").and_then(|v| v.as_str()),
            ev.get("Count").and_then(|v| v.as_i64()),
        ) {
            *counts.entry(n.to_lowercase()).or_insert(0) -= c;
        }
    }

    let mut out: Vec<Value> = state
        .data
        .materials
        .iter()
        .map(|m| {
            let sym = m.get("symbol").and_then(|v| v.as_str()).unwrap_or("");
            let rarity = m.get("rarity").and_then(|v| v.as_u64()).unwrap_or(1);
            let (rarity_name, max_count) = match rarity {
                1 => ("Very Common", 300),
                2 => ("Common", 250),
                3 => ("Standard", 200),
                4 => ("Rare", 150),
                5 => ("Very Rare", 100),
                _ => ("", 100),
            };
            let raw_type = m.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let raw_cat = m.get("category").and_then(|v| v.as_str()).unwrap_or("");
            let mtype = if raw_cat == "None" { "Xeno" } else { raw_type };
            let category = if raw_cat == "None" {
                raw_type.to_string()
            } else if raw_type == "Raw" {
                format!("Category {}", raw_cat)
            } else {
                raw_cat.to_string()
            };
            let blueprints = state
                .data
                .material_uses
                .get(&sym.to_lowercase())
                .and_then(|u| u.get("blueprints").cloned())
                .unwrap_or_else(|| json!([]));

            json!({
                "symbol": sym,
                "name": m.get("name").cloned().unwrap_or_else(|| json!(sym)),
                "type": mtype,
                "category": category,
                "grade": rarity,
                "rarity": rarity_name,
                "count": counts.get(&sym.to_lowercase()).copied().unwrap_or(0).max(0),
                "maxCount": max_count,
                "blueprints": blueprints,
            })
        })
        .collect();

    out.sort_by(|a, b| {
        a.get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .cmp(b.get("name").and_then(|v| v.as_str()).unwrap_or(""))
    });
    json!(out)
}

fn handle_get_inventory(state: &AppState) -> Value {
    let Some(locker) = state.journal.get_json("ShipLocker") else {
        return json!([]);
    };

    let mut items_map: std::collections::BTreeMap<String, (String, i64, i64, i64)> =
        std::collections::BTreeMap::new();

    for (key, label) in [
        ("Consumables", "Consumable"),
        ("Items", "Goods"),
        ("Components", "Component"),
        ("Data", "Data"),
    ] {
        if let Some(arr) = locker.get(key).and_then(|v| v.as_array()) {
            for item in arr {
                let name = item
                    .get("Name_Localised")
                    .or_else(|| item.get("Name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let c = item.get("Count").and_then(|v| v.as_i64()).unwrap_or(0);
                let is_mission = item.get("MissionID").is_some();
                let is_stolen = item.get("OwnerID").and_then(|v| v.as_i64()).unwrap_or(0) > 0;
                let entry = items_map
                    .entry(name)
                    .or_insert_with(|| (label.to_string(), 0, 0, 0));
                entry.1 += c;
                if is_mission {
                    entry.2 += c;
                }
                if is_stolen {
                    entry.3 += c;
                }
            }
        }
    }

    let mut goods = 0i64;
    let mut components = 0i64;
    let mut data = 0i64;
    let items: Vec<Value> = items_map
        .into_iter()
        .map(|(name, (itype, count, mission, stolen))| {
            match itype.as_str() {
                "Goods" => goods += count,
                "Component" => components += count,
                "Data" => data += count,
                _ => {}
            }
            json!({
                "name": name,
                "type": itype,
                "mission": mission,
                "stolen": stolen,
                "count": count,
            })
        })
        .collect();

    json!({
        "counts": { "goods": goods, "components": components, "data": data },
        "items": items,
    })
}

fn handle_get_engineers(state: &AppState) -> Value {
    let progress_ev = state.journal.latest_event("EngineerProgress");
    let Some(progress_arr) = progress_ev
        .as_ref()
        .and_then(|e| e.get("Engineers").and_then(|v| v.as_array()))
    else {
        return Value::Null;
    };

    let mut progress_by_id: std::collections::HashMap<i64, &Value> = std::collections::HashMap::new();
    for p in progress_arr {
        if let Some(id) = p.get("EngineerID").and_then(|v| v.as_i64()) {
            progress_by_id.insert(id, p);
        }
    }

    let mut out: Vec<Value> = state
        .data
        .engineers
        .iter()
        .map(|e| {
            let id = e.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
            let prog = progress_by_id.get(&id).copied();
            json!({
                "id": id,
                "name": e.get("name").cloned().unwrap_or_else(|| json!(UNKNOWN)),
                "description": e.get("description").cloned().unwrap_or_else(|| json!("")),
                "system": {
                    "address": e.get("systemAddress").cloned().unwrap_or_else(|| json!(UNKNOWN)),
                    "name": e.get("systemName").cloned().unwrap_or_else(|| json!(UNKNOWN)),
                    "position": e.get("systemPosition").cloned().unwrap_or_else(|| json!(UNKNOWN)),
                },
                "marketId": e.get("marketId").cloned().unwrap_or_else(|| json!(UNKNOWN)),
                "progress": {
                    "status": prog.and_then(|p| p.get("Progress").cloned()).unwrap_or_else(|| json!(UNKNOWN)),
                    "rank": prog.and_then(|p| p.get("Rank").cloned()).unwrap_or_else(|| json!(0)),
                    "rankProgress": prog.and_then(|p| p.get("RankProgress").cloned()).unwrap_or_else(|| json!(0)),
                }
            })
        })
        .collect();

    out.sort_by(|a, b| {
        a.get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .cmp(b.get("name").and_then(|v| v.as_str()).unwrap_or(""))
    });
    json!(out)
}

async fn handle_get_blueprints(state: &AppState) -> Value {
    let materials_val = handle_get_materials(state);
    let materials = materials_val.as_array().cloned().unwrap_or_default();
    let ship = handle_get_ship_status(state).await;
    let ship_modules: Vec<Value> = ship
        .get("modules")
        .and_then(|m| m.as_object())
        .map(|o| o.values().cloned().collect())
        .unwrap_or_default();

    let mut out: Vec<Value> = state
        .data
        .blueprints
        .iter()
        .map(|bp| {
            let sym = bp.get("symbol").and_then(|v| v.as_str()).unwrap_or("");
            let parts: Vec<&str> = sym.split('_').collect();
            let name = if parts.len() >= 2 {
                camel_space(&format!("{} {}", parts[1], parts[0])).replace("Misc", "Utility")
            } else {
                camel_space(sym)
            };

            let grades: Vec<Value> = bp
                .get("grades")
                .and_then(|g| g.as_object())
                .map(|gmap| {
                    let mut gvec: Vec<(i64, Value)> = gmap
                        .iter()
                        .map(|(k, gval)| {
                            let grade_num = k.parse::<i64>().unwrap_or(1);
                            let comps: Vec<Value> = gval
                                .get("components")
                                .and_then(|c| c.as_object())
                                .map(|cmap| {
                                    cmap.iter()
                                        .map(|(comp_name, cost)| {
                                            let mut base = materials
                                                .iter()
                                                .find(|m| {
                                                    m.get("name")
                                                        .and_then(|v| v.as_str())
                                                        .map(|n| n.eq_ignore_ascii_case(comp_name))
                                                        .unwrap_or(false)
                                                })
                                                .cloned()
                                                .unwrap_or_else(|| json!({ "name": comp_name }));
                                            if let Some(m) = base.as_object_mut() {
                                                m.insert("cost".into(), cost.clone());
                                            }
                                            base
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();
                            (
                                grade_num,
                                json!({
                                    "grade": grade_num,
                                    "components": comps,
                                    "features": gval.get("features").cloned().unwrap_or(Value::Null),
                                }),
                            )
                        })
                        .collect();
                    gvec.sort_by_key(|(g, _)| *g);
                    gvec.into_iter().map(|(_, v)| v).collect()
                })
                .unwrap_or_default();

            let applied: Vec<Value> = ship_modules
                .iter()
                .filter(|m| {
                    m.get("engineering")
                        .and_then(|e| e.get("symbol"))
                        .and_then(|v| v.as_str())
                        == Some(sym)
                })
                .cloned()
                .collect();

            json!({
                "symbol": sym,
                "name": name,
                "originalName": bp.get("name").cloned().unwrap_or(Value::Null),
                "grades": grades,
                "modules": bp.get("modulename").cloned().unwrap_or_else(|| json!([])),
                "appliedToModules": applied,
                "engineers": bp.get("engineers").cloned().unwrap_or_else(|| json!({})),
            })
        })
        .collect();

    out.sort_by(|a, b| {
        a.get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .cmp(b.get("name").and_then(|v| v.as_str()).unwrap_or(""))
    });
    json!(out)
}

async fn handle_get_nav_route(state: &AppState) -> Value {
    let current_system = handle_get_system(state, &json!({})).await;
    let nav_json = state.journal.get_json("NavRoute");
    let raw_route = nav_json
        .as_ref()
        .and_then(|n| n.get("Route").and_then(|v| v.as_array()))
        .cloned()
        .unwrap_or_default();

    let mut in_system_on_route = false;
    let mut jumps_to_dest: Option<i64> = None;
    let cur_name = current_system
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_lowercase();

    let mut route = Vec::with_capacity(raw_route.len());
    for hop in raw_route {
        let star_sys = hop
            .get("StarSystem")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let is_cur = star_sys.to_lowercase() == cur_name && !cur_name.is_empty();
        if is_cur {
            in_system_on_route = true;
            jumps_to_dest = Some(0);
        } else {
            jumps_to_dest = Some(jumps_to_dest.unwrap_or(0) + 1);
        }

        let dist = distance_3d(current_system.get("position"), hop.get("StarPos"));
        let cached = state.galaxy.fetch_system(&star_sys, true).await;
        let stars_len = cached
            .get("stars")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(1);
        let bodies_len = cached
            .get("bodies")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);

        route.push(json!({
            "system": star_sys,
            "address": hop.get("SystemAddress").cloned().unwrap_or(Value::Null),
            "position": hop.get("StarPos").cloned().unwrap_or(Value::Null),
            "starClass": hop.get("StarClass").cloned().unwrap_or(Value::Null),
            "distance": dist,
            "isCurrentSystem": is_cur,
            "numberOfStars": stars_len.saturating_sub(1),
            "numberOfPlanets": bodies_len.saturating_sub(stars_len.saturating_sub(1)),
            "isExplored": stars_len > 1,
        }));
    }

    let destination = route.last().cloned().unwrap_or_else(|| json!([]));
    json!({
        "currentSystem": current_system,
        "destination": destination,
        "jumpsToDestination": jumps_to_dest,
        "route": route,
        "inSystemOnRoute": in_system_on_route,
    })
}
