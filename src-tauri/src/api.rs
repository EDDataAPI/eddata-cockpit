use moka::future::Cache;
use reqwest::Client;
use serde_json::{json, Value};
use std::time::Duration;

const EDDATA_API_BASE: &str = "https://api.eddata.app";
const EDSM_BASE: &str = "https://www.edsm.net";

const SPACE_STATIONS: &[&str] = &[
    "Coriolis Starport",
    "Ocellus Starport",
    "Orbis Starport",
    "Outpost",
    "Asteroid base",
    "Coriolis",
    "Ocellus",
    "Orbis",
    "AsteroidBase",
    "Dodec",
];
const SURFACE_PORTS: &[&str] = &["Planetary Port", "CraterPort", "SurfaceStation"];
const PLANETARY_OUTPOSTS: &[&str] = &["Planetary Outpost", "CraterOutpost"];
const SETTLEMENTS: &[&str] = &["Odyssey Settlement", "OnFootSettlement"];
const MEGASHIPS: &[&str] = &["Mega ship", "MegaShip", "StrongholdCarrier"];

#[derive(Clone)]
pub struct GalaxyClient {
    http: Client,
    pub systems_cache: Cache<String, Value>,
    pub api_cache: Cache<String, Value>,
}

impl GalaxyClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(concat!("EDData-Cockpit/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_else(|_| Client::new());

        let systems_cache = Cache::builder()
            .max_capacity(500)
            .time_to_live(Duration::from_secs(30 * 60))
            .build();

        let api_cache = Cache::builder()
            .max_capacity(200)
            .time_to_live(Duration::from_secs(60))
            .build();

        Self {
            http,
            systems_cache,
            api_cache,
        }
    }

    pub async fn fetch_eddata_api(&self, path_and_query: &str) -> Value {
        let key = path_and_query.to_string();
        if let Some(cached) = self.api_cache.get(&key).await {
            return cached;
        }
        let url = format!("{}{}", EDDATA_API_BASE, path_and_query);
        match self.fetch_json(&url).await {
            Some(v) => {
                self.api_cache.insert(key, v.clone()).await;
                v
            }
            None => Value::Null,
        }
    }

    pub async fn fetch_latest_release(&self) -> Value {
        let key = "github:latest_release".to_string();
        if let Some(cached) = self.api_cache.get(&key).await {
            return cached;
        }
        let url = "https://api.github.com/repos/EDDataAPI/eddata-cockpit/releases/latest";
        let current = env!("CARGO_PKG_VERSION");
        let resp = match self.fetch_json(url).await {
            Some(rel) => {
                let tag = rel
                    .get("tag_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim_start_matches('v')
                    .to_string();
                let html_url = rel
                    .get("html_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("https://github.com/EDDataAPI/eddata-cockpit/releases")
                    .to_string();
                let update_available = !tag.is_empty() && tag != current;
                json!({
                    "currentVersion": current,
                    "latestVersion": if tag.is_empty() { current.to_string() } else { tag },
                    "updateAvailable": update_available,
                    "releaseUrl": html_url
                })
            }
            None => json!({
                "currentVersion": current,
                "latestVersion": current,
                "updateAvailable": false,
                "releaseUrl": "https://github.com/EDDataAPI/eddata-cockpit/releases"
            }),
        };
        self.api_cache.insert(key, resp.clone()).await;
        resp
    }

    async fn fetch_json(&self, url: &str) -> Option<Value> {
        let res = self.http.get(url).send().await.ok()?;
        if !res.status().is_success() {
            return None;
        }
        res.json::<Value>().await.ok()
    }

    pub async fn fetch_system(&self, system_name: &str, use_cache: bool) -> Value {
        let key = system_name.trim().to_lowercase();
        if use_cache {
            if let Some(cached) = self.systems_cache.get(&key).await {
                return cached;
            }
        }

        let encoded = urlencoding::encode(system_name.trim());
        let eddata_sys_url = format!("{}/v2/system/name/{}", EDDATA_API_BASE, encoded);
        let eddata_st_url = format!("{}/v2/system/name/{}/stations", EDDATA_API_BASE, encoded);
        let edsm_sys_url = format!(
            "{}/api-v1/system?systemName={}&showInformation=1&showCoordinates=1",
            EDSM_BASE, encoded
        );
        let edsm_bodies_url = format!(
            "{}/api-system-v1/bodies?systemName={}",
            EDSM_BASE, encoded
        );
        let edsm_st_url = format!(
            "{}/api-system-v1/stations?systemName={}",
            EDSM_BASE, encoded
        );

        let (eddata_sys, eddata_st, edsm_sys, edsm_bodies, edsm_st) = tokio::join!(
            self.fetch_json(&eddata_sys_url),
            self.fetch_json(&eddata_st_url),
            self.fetch_json(&edsm_sys_url),
            self.fetch_json(&edsm_bodies_url),
            self.fetch_json(&edsm_st_url),
        );

        let position = eddata_sys
            .as_ref()
            .and_then(|s| {
                let x = s.get("systemX")?.as_f64()?;
                let y = s.get("systemY")?.as_f64()?;
                let z = s.get("systemZ")?.as_f64()?;
                Some(json!([x, y, z]))
            })
            .or_else(|| {
                edsm_sys.as_ref().and_then(|s| {
                    let c = s.get("coords")?;
                    Some(json!([c.get("x")?.as_f64()?, c.get("y")?.as_f64()?, c.get("z")?.as_f64()?]))
                })
            })
            .unwrap_or(Value::Null);

        let name = eddata_sys
            .as_ref()
            .and_then(|s| s.get("systemName").and_then(|v| v.as_str()))
            .or_else(|| edsm_sys.as_ref().and_then(|s| s.get("name").and_then(|v| v.as_str())))
            .unwrap_or("Unknown")
            .to_string();

        let address = eddata_sys
            .as_ref()
            .and_then(|s| s.get("systemAddress").cloned())
            .or_else(|| edsm_sys.as_ref().and_then(|s| s.get("id64").cloned()))
            .unwrap_or_else(|| json!("Unknown"));

        let edsm_stations = edsm_st
            .as_ref()
            .and_then(|s| s.get("stations").and_then(|v| v.as_array()))
            .cloned()
            .unwrap_or_default();

        let eddata_stations: Vec<Value> = eddata_st
            .as_ref()
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .map(|s| {
                        json!({
                            "name": s.get("stationName").cloned().unwrap_or(Value::Null),
                            "type": s.get("stationType").cloned().unwrap_or(Value::Null),
                            "distanceToArrival": s.get("distanceToArrival").cloned().unwrap_or(Value::Null),
                            "economy": s.get("primaryEconomy").cloned().unwrap_or(Value::Null),
                            "secondEconomy": s.get("secondaryEconomy").cloned().unwrap_or(Value::Null),
                            "marketId": s.get("marketId").cloned().unwrap_or(Value::Null),
                            "maxLandingPadSize": s.get("maxLandingPadSize").cloned().unwrap_or(Value::Null),
                            "carrierDockingAccess": s.get("carrierDockingAccess").cloned().unwrap_or(Value::Null),
                            "otherServices": []
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let stations: Vec<Value> = if !edsm_stations.is_empty() {
            edsm_stations
        } else {
            eddata_stations
        }
        .into_iter()
        .filter(|s| {
            !s.get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase()
                .starts_with("rescue ship - ")
        })
        .collect();

        let bodies: Vec<Value> = edsm_bodies
            .as_ref()
            .and_then(|b| b.get("bodies").and_then(|v| v.as_array()))
            .cloned()
            .unwrap_or_default();

        let info = edsm_sys.as_ref().and_then(|s| s.get("information"));
        let security = info
            .and_then(|i| i.get("security").and_then(|v| v.as_str()))
            .map(|s| format!("{} Security", s))
            .unwrap_or_else(|| "Unknown".to_string());

        let (stars, planets, space_st, ports, outposts, settlements, megaships, all_objs) =
            build_system_map(&name, &bodies, &stations);

        let merged = json!({
            "name": name,
            "address": address,
            "position": position,
            "allegiance": info.and_then(|i| i.get("allegiance").cloned()).unwrap_or_else(|| json!("Unknown")),
            "government": info.and_then(|i| i.get("government").cloned()).unwrap_or_else(|| json!("Unknown")),
            "security": security,
            "state": info.and_then(|i| i.get("factionState").cloned()).unwrap_or_else(|| json!("Unknown")),
            "powerplayState": eddata_sys.as_ref().and_then(|s| s.get("powerplayState").cloned()).unwrap_or(Value::Null),
            "controllingPower": eddata_sys.as_ref().and_then(|s| s.get("controllingPower").cloned()).unwrap_or(Value::Null),
            "powers": eddata_sys.as_ref().and_then(|s| s.get("powers").cloned()).unwrap_or(Value::Null),
            "powerplayUpdatedAt": eddata_sys.as_ref().and_then(|s| s.get("powerplayUpdatedAt").cloned()).unwrap_or(Value::Null),
            "economy": {
                "primary": info.and_then(|i| i.get("economy").cloned()).unwrap_or_else(|| json!("Unknown")),
                "secondary": info.and_then(|i| i.get("secondEconomy").cloned()).unwrap_or_else(|| json!("Unknown")),
            },
            "population": info.and_then(|i| i.get("population").cloned()).unwrap_or_else(|| json!("Unknown")),
            "faction": info.and_then(|i| i.get("faction").cloned()).unwrap_or_else(|| json!("Unknown")),
            "bodies": bodies,
            "stations": stations,
            "stars": stars,
            "planets": planets,
            "spaceStations": space_st,
            "planetaryPorts": ports,
            "planetaryOutposts": outposts,
            "settlements": settlements,
            "megaships": megaships,
            "objectsInSystem": all_objs,
        });

        self.systems_cache.insert(key, merged.clone()).await;
        merged
    }
}

fn body_label(system_name: &str, body_name: &str) -> String {
    let prefix = format!("{} ", system_name);
    if body_name.len() > prefix.len()
        && body_name[..prefix.len()].eq_ignore_ascii_case(&prefix)
    {
        body_name[prefix.len()..].trim().to_string()
    } else {
        body_name.to_string()
    }
}

fn build_system_map(
    system_name: &str,
    bodies: &[Value],
    stations: &[Value],
) -> (
    Vec<Value>,
    Vec<Value>,
    Vec<Value>,
    Vec<Value>,
    Vec<Value>,
    Vec<Value>,
    Vec<Value>,
    Vec<Value>,
) {
    let mut stars: Vec<Value> = Vec::new();
    let mut planets: Vec<Value> = Vec::new();

    for b in bodies {
        let mut obj = b.clone();
        let btype = obj.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let bname = obj
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown")
            .to_string();
        let label = body_label(system_name, &bname);
        if let Some(m) = obj.as_object_mut() {
            m.insert("label".to_string(), json!(label));
            m.insert("_type".to_string(), json!(btype));
            m.insert("_children".to_string(), json!([]));
            let r = m
                .get("radius")
                .and_then(|v| v.as_f64())
                .map(|rad| (rad / 10.0).clamp(800.0, 2000.0))
                .unwrap_or(1000.0);
            m.insert("_r".to_string(), json!(r));
        }
        if btype == "Star" {
            stars.push(obj);
        } else {
            planets.push(obj);
        }
    }

    // Attach planets to the primary star (or Additional Objects) with clean horizontal spacing
    let mut x_cursor = 2000.0;
    let mut plotted_planets = Vec::with_capacity(planets.len());
    for mut p in planets {
        if let Some(m) = p.as_object_mut() {
            let r = m.get("_r").and_then(|v| v.as_f64()).unwrap_or(1000.0);
            m.insert("_x".to_string(), json!(x_cursor + r));
            m.insert("_y".to_string(), json!(0.0));
            m.insert("orbitsStar".to_string(), json!(true));
            x_cursor += r * 2.0 + 1800.0;
        }
        plotted_planets.push(p);
    }

    let view_width = (x_cursor + 2000.0).max(20000.0);
    if let Some(first_star) = stars.first_mut().and_then(|s| s.as_object_mut()) {
        first_star.insert("_children".to_string(), json!(plotted_planets));
        first_star.insert("_viewBox".to_string(), json!([0, -4000, view_width, 8000]));
    }
    for star in stars.iter_mut().skip(1) {
        if let Some(m) = star.as_object_mut() {
            m.insert("_viewBox".to_string(), json!([0, -4000, view_width, 8000]));
        }
    }

    // Always append Null placeholder star for consistency with UI
    stars.push(json!({
        "bodyId": 0,
        "name": "Additional Objects",
        "label": "Additional Objects",
        "description": "Objects not directly orbiting a star",
        "type": "Null",
        "_type": "Null",
        "_children": [],
        "_viewBox": [0, -4000, view_width, 8000]
    }));

    let filter_type = |types: &[&str]| -> Vec<Value> {
        stations
            .iter()
            .filter(|s| {
                s.get("type")
                    .and_then(|v| v.as_str())
                    .map(|t| types.contains(&t))
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    };

    let space_st = filter_type(SPACE_STATIONS);
    let ports = filter_type(SURFACE_PORTS);
    let outposts = filter_type(PLANETARY_OUTPOSTS);
    let settlements = filter_type(SETTLEMENTS);
    let megaships = filter_type(MEGASHIPS);

    let mut all_objs = bodies.to_vec();
    all_objs.extend(stations.iter().cloned());

    (stars, plotted_planets, space_st, ports, outposts, settlements, megaships, all_objs)
}

pub fn distance_3d(a: Option<&Value>, b: Option<&Value>) -> Option<f64> {
    let a_arr = a?.as_array()?;
    let b_arr = b?.as_array()?;
    if a_arr.len() < 3 || b_arr.len() < 3 {
        return None;
    }
    let dx = a_arr[0].as_f64()? - b_arr[0].as_f64()?;
    let dy = a_arr[1].as_f64()? - b_arr[1].as_f64()?;
    let dz = a_arr[2].as_f64()? - b_arr[2].as_f64()?;
    Some(((dx * dx + dy * dy + dz * dz).sqrt() * 100.0).round() / 100.0)
}
