use serde::{Deserialize, Serialize};
use web_sys::{Storage, Url, Window};

pub const KEY: &str = "nodekeep-rust-b/preferences-v1";
const BETA: &str = "nodekeep-beta/";

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Chinese,
}

impl Language {
    pub fn text(self, english: &'static str, chinese: &'static str) -> &'static str {
        match self { Self::English => english, Self::Chinese => chinese }
    }

    pub fn code(self) -> &'static str { self.text("en-US", "zh-CN") }

    fn parse(code: &str) -> Option<Self> {
        match code {
            "en-US" | "en" => Some(Self::English),
            "zh-CN" | "zh-TW" | "zh-Hans" | "zh-Hant" | "zh" => Some(Self::Chinese),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            "system" => Some(Self::System),
            _ => None,
        }
    }

    pub fn value(self) -> &'static str {
        match self { Self::System => "system", Self::Light => "light", Self::Dark => "dark" }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: Language,
    pub theme: Theme,
    pub endpoint: Option<String>,
    pub imported: bool,
}

pub enum Import {
    Applied { skipped: u32 },
    NoSupportedValues { skipped: u32 },
    AlreadyImported,
}

pub fn endpoint(raw: &str) -> Option<String> {
    let url = Url::new(raw.trim()).ok()?;
    if !matches!(url.protocol().as_str(), "http:" | "https:") || url.hostname().is_empty()
        || !url.username().is_empty() || !url.password().is_empty()
        || !url.search().is_empty() || !url.hash().is_empty()
    {
        return None;
    }
    Some(url.href().trim_end_matches('/').to_owned())
}

impl Preferences {
    pub fn load(window: &Window, storage: Option<&Storage>) -> Self {
        if let Some(mut preferences) = storage
            .and_then(|s| s.get_item(KEY).ok().flatten())
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
        {
            preferences.endpoint = preferences.endpoint.as_deref().and_then(endpoint);
            return preferences;
        }
        let chinese = window.navigator().language().is_some_and(|code| code.starts_with("zh"));
        Self { language: if chinese { Language::Chinese } else { Language::English }, ..Self::default() }
    }

    pub fn save(&self, storage: Option<&Storage>) -> Result<(), ()> {
        storage.ok_or(())?.set_item(KEY, &serde_json::to_string(self).map_err(|_| ())?).map_err(|_| ())
    }

    pub fn import(&mut self, storage: &Storage) -> Result<Import, ()> {
        if self.imported { return Ok(Import::AlreadyImported); }
        let read = |key: &str| storage.get_item(key).map_err(|_| ());
        let inherit = read("nodekeep-beta/reset")?.is_none();
        let legacy = |key: &str| -> Result<Option<String>, ()> {
            let own = read(&format!("{BETA}{key}"))?;
            if own.is_none() && inherit { read(key) } else { Ok(own) }
        };
        let mut next = self.clone();
        let mut skipped = 0;
        let mut applied = false;
        if let Some(language) = legacy("config/language")? {
            if let Some(language) = Language::parse(&language) {
                next.language = language;
                applied = true;
            } else { skipped += 1; }
        }
        match legacy("config/auto-theme")?.as_deref() {
            Some("true") => { next.theme = Theme::System; applied = true; }
            None | Some("false") => {
                if let Some(theme) = legacy("config/default-theme")? {
                    if let Some(theme) = Theme::parse(&theme) {
                        next.theme = theme;
                        applied = true;
                    } else { skipped += 1; }
                }
            }
            _ => skipped += 1,
        }
        if next.endpoint.is_none() && let Some(raw) = legacy("setup/api-list")? {
            match serde_json::from_str::<Vec<serde_json::Value>>(&raw) {
                Ok(profiles) => {
                    let active = legacy("setup/active-uuid")?;
                    if let Some(active) = active.as_deref() {
                        next.endpoint = profiles.iter().find(|p| p["uuid"].as_str() == Some(active)).and_then(import_endpoint);
                        if next.endpoint.is_some() { applied = true; } else { skipped += 1; }
                    }
                }
                Err(_) => skipped += 1,
            }
        }
        if !applied { return Ok(Import::NoSupportedValues { skipped }); }
        next.imported = true;
        next.save(Some(storage))?;
        *self = next;
        Ok(Import::Applied { skipped })
    }
}

fn import_endpoint(profile: &serde_json::Value) -> Option<String> {
    if profile["type"].as_str()? != "singbox" { return None; }
    let protocol = profile["protocol"].as_str()?;
    let host = profile["host"].as_str()?;
    let raw = match profile["port"].as_str().filter(|port| !port.is_empty()) {
        Some(port) => format!("{protocol}://{host}:{port}"),
        None => format!("{protocol}://{host}"),
    };
    endpoint(&raw)
}
