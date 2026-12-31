use crate::sorting::Sort;
use serde::{Deserialize, Serialize};
#[cfg(target_arch = "wasm32")]
use web_sys::Storage;

pub const KEY: &str = "nodekeep-rust-b/logs-v1";

#[derive(Clone, Deserialize, Serialize)]
pub struct Label {
    pub key: String,
    pub label: String,
    #[serde(skip_serializing_if="Option::is_none")]
    pub scope: Option<Vec<String>>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub id: Option<serde_json::Value>,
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
    #[cfg(target_arch = "wasm32")]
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

    #[cfg(target_arch = "wasm32")]
    pub fn save(&self, storage: Option<&Storage>) -> Result<(), ()> {
        crate::migration::write(storage.ok_or(())?,KEY, &serde_json::to_string(self).map_err(|_| ())?).map_err(|_| ())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_zero_limit_is_read_back_as_zero() {
        assert_eq!(KEY, "nodekeep-rust-b/logs-v1");
        let old = Options::parse(Some(r#"{"limit":0}"#.into()));
        assert_eq!(old.limit, Some(0.));
        assert_eq!(crate::log_limit::display(old.limit), "0");
        let raw = serde_json::to_string(&old).unwrap();
        let again = Options::parse(Some(raw));
        assert_eq!(again.limit, Some(0.));
    }
}

