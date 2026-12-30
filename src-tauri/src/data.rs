use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct StaticData {
    pub outfitting: HashMap<String, Value>,
    pub shipyard: HashMap<String, Value>,
    pub commodity: HashMap<String, Value>,
    pub materials: Vec<Value>,
    pub material_uses: HashMap<String, Value>,
    pub engineers: Vec<Value>,
    pub blueprints: Vec<Value>,
    pub blueprints_by_symbol: HashMap<String, Value>,
    pub coriolis_modules: HashMap<String, Value>,
}

fn load_json_array(base: &Path, rel: &str) -> Vec<Value> {
    let path = base.join(rel);
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

fn index_by_symbol(items: &[Value]) -> HashMap<String, Value> {
    let mut map = HashMap::with_capacity(items.len());
    for item in items {
        if let Some(sym) = item.get("symbol").and_then(|v| v.as_str()) {
            map.insert(sym.to_lowercase(), item.clone());
        }
    }
    map
}

impl StaticData {
    pub fn load(data_dir: &Path) -> Self {
        let outfitting_arr = load_json_array(data_dir, "edcd/fdevids/outfitting.json");
        let shipyard_arr = load_json_array(data_dir, "edcd/fdevids/shipyard.json");
        let commodity_arr = load_json_array(data_dir, "edcd/fdevids/commodity.json");
        let materials = load_json_array(data_dir, "edcd/fdevids/material.json");
        let material_uses_arr = load_json_array(data_dir, "material-uses.json");
        let engineers = load_json_array(data_dir, "engineers.json");
        let blueprints = load_json_array(data_dir, "edcd/coriolis/blueprints.json");
        let coriolis_modules_arr = load_json_array(data_dir, "edcd/coriolis/modules.json");

        Self {
            outfitting: index_by_symbol(&outfitting_arr),
            shipyard: index_by_symbol(&shipyard_arr),
            commodity: index_by_symbol(&commodity_arr),
            materials,
            material_uses: index_by_symbol(&material_uses_arr),
            engineers,
            blueprints_by_symbol: index_by_symbol(&blueprints),
            blueprints,
            coriolis_modules: index_by_symbol(&coriolis_modules_arr),
        }
    }
}

pub fn resolve_data_dir(resource_dir: Option<PathBuf>) -> PathBuf {
    if let Some(res) = resource_dir {
        let candidate = res.join("data");
        if candidate.exists() {
            return candidate;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let candidate = parent.join("data");
            if candidate.exists() {
                return candidate;
            }
        }
    }
    let dev_candidates = [
        PathBuf::from("src-tauri/data"),
        PathBuf::from("data"),
        PathBuf::from("../src-tauri/data"),
    ];
    for c in dev_candidates {
        if c.exists() {
            return c;
        }
    }
    PathBuf::from("data")
}

pub fn resolve_client_dir(resource_dir: Option<PathBuf>) -> PathBuf {
    if let Some(res) = resource_dir {
        let candidate = res.join("client");
        if candidate.exists() {
            return candidate;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let candidate = parent.join("client");
            if candidate.exists() {
                return candidate;
            }
        }
    }
    let dev_candidates = [
        PathBuf::from("build/client"),
        PathBuf::from("../build/client"),
        PathBuf::from("client"),
    ];
    for c in dev_candidates {
        if c.exists() {
            return c;
        }
    }
    PathBuf::from("client")
}
