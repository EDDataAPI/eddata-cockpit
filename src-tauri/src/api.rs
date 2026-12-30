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
                let parse_semver = |v: &str| -> (u64, u64, u64) {
                    let mut parts = v.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
                    (
                        parts.next().unwrap_or(0),
                        parts.next().unwrap_or(0),
                        parts.next().unwrap_or(0),
                    )
                };
                let update_available = !tag.is_empty() && parse_semver(&tag) > parse_semver(current);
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
    let mut raw_planets: Vec<Value> = Vec::new();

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
            m.insert("_planetaryBases".to_string(), json!([]));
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
            raw_planets.push(obj);
        }
    }

    // Group planetary surface bases by parent bodyId
    let mut bases_by_body: std::collections::HashMap<i64, Vec<Value>> = std::collections::HashMap::new();
    let mut orbital_by_body: std::collections::HashMap<i64, Vec<Value>> = std::collections::HashMap::new();
    for st in stations {
        let st_type = st.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let body_id = st.get("body").and_then(|b| b.get("id")).and_then(|v| v.as_i64());
        if let Some(bid) = body_id {
            if SURFACE_PORTS.contains(&st_type) || PLANETARY_OUTPOSTS.contains(&st_type) || SETTLEMENTS.contains(&st_type) {
                bases_by_body.entry(bid).or_default().push(st.clone());
            } else if SPACE_STATIONS.contains(&st_type) {
                let mut st_obj = st.clone();
                if let Some(m) = st_obj.as_object_mut() {
                    m.insert("_type".to_string(), json!("Station"));
                    m.insert("label".to_string(), json!(st.get("name").and_then(|v| v.as_str()).unwrap_or("Station")));
                    m.insert("_r".to_string(), json!(750.0));
                }
                orbital_by_body.entry(bid).or_default().push(st_obj);
            }
        }
    }

    // Separate top-level planets (orbiting a Star or Null) from moons (parent is a Planet)
    let mut top_planets: Vec<Value> = Vec::new();
    let mut moons_by_planet: std::collections::HashMap<i64, Vec<Value>> = std::collections::HashMap::new();

    for mut p in raw_planets {
        let body_id = p.get("bodyId").and_then(|v| v.as_i64()).unwrap_or(-1);
        if let Some(bases) = bases_by_body.remove(&body_id) {
            if let Some(m) = p.as_object_mut() {
                m.insert("_planetaryBases".to_string(), json!(bases));
            }
        }
        let parent_planet_id = p
            .get("parents")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|first| first.get("Planet"))
            .and_then(|v| v.as_i64());

        if let Some(pid) = parent_planet_id {
            moons_by_planet.entry(pid).or_default().push(p);
        } else {
            top_planets.push(p);
        }
    }

    // Lay out top-level planets horizontally and their moons/orbital stations vertically beneath them
    let mut x_cursor = 2200.0;
    let mut max_y = 0.0_f64;
    let mut max_in_orbit: usize = 0;
    let mut all_plotted_planets: Vec<Value> = Vec::new();
    let mut plotted_top_planets: Vec<Value> = Vec::with_capacity(top_planets.len());

    for mut p in top_planets {
        let body_id = p.get("bodyId").and_then(|v| v.as_i64()).unwrap_or(-1);
        let r = p.get("_r").and_then(|v| v.as_f64()).unwrap_or(1000.0);
        let has_rings = p.get("rings").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
        let half_w = if has_rings { r * 1.9 } else { r };
        let px = x_cursor + half_w;

        let mut children: Vec<Value> = Vec::new();
        let mut y_cursor = r + 2400.0;

        if let Some(orbs) = orbital_by_body.remove(&body_id) {
            for mut orb in orbs {
                if let Some(m) = orb.as_object_mut() {
                    m.insert("_x".to_string(), json!(px));
                    m.insert("_y".to_string(), json!(y_cursor));
                    m.insert("orbitsStar".to_string(), json!(false));
                }
                y_cursor += 2000.0;
                children.push(orb);
            }
        }

        if let Some(moons) = moons_by_planet.remove(&body_id) {
            for mut moon in moons {
                let mr = moon.get("_r").and_then(|v| v.as_f64()).unwrap_or(800.0).min(1100.0);
                if let Some(m) = moon.as_object_mut() {
                    m.insert("_r".to_string(), json!(mr));
                    m.insert("_x".to_string(), json!(px));
                    m.insert("_y".to_string(), json!(y_cursor));
                    m.insert("orbitsStar".to_string(), json!(false));
                }
                y_cursor += mr * 2.0 + 1400.0;
                all_plotted_planets.push(moon.clone());
                children.push(moon);
            }
        }

        if y_cursor > max_y {
            max_y = y_cursor;
        }
        if children.len() > max_in_orbit {
            max_in_orbit = children.len();
        }

        if let Some(m) = p.as_object_mut() {
            m.insert("_x".to_string(), json!(px));
            m.insert("_y".to_string(), json!(0.0));
            m.insert("orbitsStar".to_string(), json!(true));
            m.insert("_children".to_string(), json!(children));
        }

        // Extra horizontal clearance if planet has moons with right-side labels
        let extra_gap = if max_in_orbit > 0 { 3200.0 } else { 2200.0 };
        x_cursor = px + half_w + extra_gap;
        all_plotted_planets.push(p.clone());
        plotted_top_planets.push(p);
    }

    let view_width = (x_cursor + 2000.0).max(24000.0);
    let view_height = (max_y + 5000.0).max(8000.0);
    let planet_count = plotted_top_planets.len();

    if let Some(first_star) = stars.first_mut().and_then(|s| s.as_object_mut()) {
        first_star.insert("_children".to_string(), json!(plotted_top_planets));
        first_star.insert("numberOfPlanets".to_string(), json!(planet_count));
        first_star.insert("_maxObjectsInOrbit".to_string(), json!(max_in_orbit));
        first_star.insert("_viewBox".to_string(), json!([0, -4000, view_width, view_height]));
    }
    for star in stars.iter_mut().skip(1) {
        if let Some(m) = star.as_object_mut() {
            m.insert("numberOfPlanets".to_string(), json!(0));
            m.insert("_maxObjectsInOrbit".to_string(), json!(0));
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
        "_maxObjectsInOrbit": 0,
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

    (stars, all_plotted_planets, space_st, ports, outposts, settlements, megaships, all_objs)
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
