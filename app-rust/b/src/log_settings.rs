use crate::{settings::Import, sorting::Sort};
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
        Self::parse(storage.and_then(|s| crate::migration::read(s,KEY)))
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
        crate::migration::write(storage.ok_or(())?,KEY, &serde_json::to_string(self).map_err(|_| ())?).map_err(|_| ())
    }

    pub fn import(storage: &Storage) -> Result<Import, ()> {
        let read = |key: &str| storage.get_item(key).map_err(|_| ());
        let mut cfg = Self::parse(read(KEY)?);
        if cfg.imported { return Ok(Import::AlreadyImported); }
        let inherit = read("nodekeep-beta/reset")?.is_none();
        let get = |name: &str| -> Result<Option<String>, ()> {
            let v = read(&format!("nodekeep-beta/config/{name}"))?;
            if v.is_none() && inherit { read(&format!("config/{name}")) } else { Ok(v) }
        };
        let mut report = LegacyFields::default();
        // Existing Rust values, including false and empty arrays, have priority.
        if cfg.level.is_none() {
            cfg.level = report.field(get("log-level")?, |v| {
                matches!(v.to_ascii_lowercase().as_str(), "silent" | "panic" | "fatal" | "error" |
                    "warn" | "warning" | "info" | "debug" | "trace").then_some(v)
            });
        }
        if cfg.hide.is_none() { cfg.hide = report.field(get("log-filter-regex")?, Some); }
        if cfg.enabled.is_none() { cfg.enabled = report.json(get("log-filter-enabled")?); }
        if cfg.limit.is_none() { cfg.limit = report.json(get("log-retention-limit")?); }
        if cfg.style.is_none() {
            cfg.style = report.field(get("log-display-style")?, |v| matches!(v.as_str(), "card" | "table").then_some(v));
        }
        if cfg.sorting.is_none() { cfg.sorting = report.list(get("logs-table-sorting")?); }
        if cfg.labels.is_none() { cfg.labels = report.list(get("source-ip-label-list")?); }
        if cfg.density.is_none() {
            let size = match get("connection-table-size")? {
                Some(v) => Some(v),
                None => get("connecticon-table-size")?,
            };
            cfg.density = report.field(size, |v| matches!(v.as_str(), "small" | "large").then_some(v));
        }
        if cfg.animation.is_none() { cfg.animation = report.json(get("scroll-animation-effect")?); }
        if cfg.history.is_none() {
            cfg.history = report.list(match read("nodekeep-beta/cache/log-search-history")? {
                Some(v) => Some(v),
                None => get("log-search-history")?,
            });
        }
        let skipped = report.skipped;
        if !report.applied { return Ok(Import::NoSupportedValues { skipped }); }
        cfg.imported = true;
        cfg.save(Some(storage))?;
        Ok(Import::Applied { skipped })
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

#[derive(Default)]
struct LegacyFields {
    applied: bool,
    skipped: u32,
}

impl LegacyFields {
    fn field<T>(&mut self, raw: Option<String>, parse: impl FnOnce(String) -> Option<T>) -> Option<T> {
        let parsed = parse(raw?);
        self.applied |= parsed.is_some();
        self.skipped += u32::from(parsed.is_none());
        parsed
    }

    fn json<T: serde::de::DeserializeOwned>(&mut self, raw: Option<String>) -> Option<T> {
        self.field(raw, |v| serde_json::from_str(&v).ok())
    }

    fn list<T: serde::de::DeserializeOwned>(&mut self, raw: Option<String>) -> Option<Vec<T>> {
        let raw = raw?;
        let Ok(items) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) else {
            self.skipped += 1;
            return None;
        };
        let count = items.len();
        let valid: Vec<T> = items.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
        self.skipped += (count - valid.len()) as u32;
        // A real empty list is a value. An entirely malformed one can be repaired and retried.
        if count > 0 && valid.is_empty() { return None; }
        self.applied = true;
        Some(valid)
    }
}
