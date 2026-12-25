use crate::sorting::Sort;
use serde::{Deserialize, Serialize};
use web_sys::Storage;

pub const KEY: &str = "nodekeep-rust-b/logs-v1";

#[derive(Clone, Deserialize, Serialize)]
pub struct Label {
    pub key: String,
    pub label: String,
    pub scope: Option<Vec<String>>,
}

#[derive(Default, Clone, Serialize)]
pub struct Options {
    pub level: Option<String>,
    pub hide: Option<String>,
    pub enabled: Option<bool>,
    pub limit: Option<f64>,
    pub style: Option<String>,
    pub sorting: Option<Vec<Sort>>,
    pub labels: Option<Vec<Label>>,
    pub density: Option<String>,
    pub animation: Option<bool>,
    pub history: Option<Vec<String>>,
    pub imported: bool,
}

fn array<T: serde::de::DeserializeOwned>(value: &serde_json::Value) -> Option<Vec<T>> {
    Some(value.as_array()?.iter().filter_map(|v| serde_json::from_value(v.clone()).ok()).collect())
}

impl Options {
    pub fn load(storage: Option<&Storage>) -> Self {
        Self::parse(storage.and_then(|s| s.get_item(KEY).ok().flatten()))
    }

    fn parse(raw: Option<String>) -> Self {
        let Some(raw) = raw else { return Self::default(); };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else { return Self::default(); };
        Self {
            level: v["level"].as_str().map(str::to_owned),
            hide: v["hide"].as_str().map(str::to_owned),
            enabled: v["enabled"].as_bool(),
            limit: v["limit"].as_f64(),
            style: v["style"].as_str().map(str::to_owned),
            sorting: array(&v["sorting"]),
            labels: array(&v["labels"]),
            density: v["density"].as_str().map(str::to_owned),
            animation: v["animation"].as_bool(),
            history: array(&v["history"]),
            imported: v["imported"].as_bool().unwrap_or_default(),
        }
    }

    pub fn save(&self, storage: Option<&Storage>) -> Result<(), ()> {
        storage.ok_or(())?.set_item(KEY, &serde_json::to_string(self).map_err(|_| ())?).map_err(|_| ())
    }

    pub fn import(storage: &Storage) -> Result<bool, ()> {
        let read = |key: &str| storage.get_item(key).map_err(|_| ());
        let mut cfg = Self::parse(read(KEY)?);
        if cfg.imported { return Ok(false); }
        let inherit = read("nodekeep-beta/reset")?.is_none();
        let get = |name: &str| -> Result<Option<String>, ()> {
            let v = read(&format!("nodekeep-beta/config/{name}"))?;
            if v.is_none() && inherit { read(&format!("config/{name}")) } else { Ok(v) }
        };
        let json = |s: Option<String>| s.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or(serde_json::Value::Null);
        if cfg.level.is_none() { cfg.level = get("log-level")?; }
        if cfg.hide.is_none() { cfg.hide = get("log-filter-regex")?; }
        if cfg.enabled.is_none() { cfg.enabled = json(get("log-filter-enabled")?).as_bool(); }
        if cfg.limit.is_none() { cfg.limit = json(get("log-retention-limit")?).as_f64(); }
        if cfg.style.is_none() { cfg.style = get("log-display-style")?.filter(|v| matches!(v.as_str(), "card" | "table")); }
        if cfg.sorting.is_none() { cfg.sorting = array(&json(get("logs-table-sorting")?)); }
        if cfg.labels.is_none() { cfg.labels = array(&json(get("source-ip-label-list")?)); }
        if cfg.density.is_none() {
            cfg.density = match get("connection-table-size")? {
                Some(v) => Some(v),
                None => get("connecticon-table-size")?,
            }.filter(|v| matches!(v.as_str(), "small" | "large"));
        }
        if cfg.animation.is_none() { cfg.animation = json(get("scroll-animation-effect")?).as_bool(); }
        if cfg.history.is_none() {
            cfg.history = array(&json(match read("nodekeep-beta/cache/log-search-history")? {
                Some(v) => Some(v),
                None => get("log-search-history")?,
            }));
        }
        cfg.imported = true;
        cfg.save(Some(storage))?;
        Ok(true)
    }

    pub fn level(&self) -> &str { self.level.as_deref().unwrap_or("info") }
    pub fn table(&self) -> bool { self.style.as_deref() == Some("table") }
    pub fn threshold(&self) -> Option<i32> {
        match self.level().to_ascii_lowercase().as_str() {
            "silent" => None, "panic" => Some(0), "fatal" => Some(1), "error" => Some(2),
            "warn" | "warning" => Some(3), "debug" => Some(5), "trace" => Some(6), _ => Some(4),
        }
    }
}
