use serde::{Deserialize, Serialize};

use std::net::{Ipv4Addr, Ipv6Addr};
use web_sys::{Storage, Url, Window};

pub const KEY: &str = "nodekeep-rust-b/preferences-v1";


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
    pub backends: Vec<Backend>,
    pub active_id: Option<String>,
    #[serde(rename = "endpoint", skip_serializing)]
    legacy_endpoint: Option<String>,
    pub imported: bool,
    backends_imported: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backend {
    pub id: String,
    pub endpoint: String,
    pub label: Option<String>,
    #[serde(default)]
    pub password: String,
}

pub fn endpoint(raw: &str) -> Option<String> {
    let (protocol, rest) = raw.trim_matches(' ').split_once("://")?;
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let (host, port) = if authority.starts_with('[') {
        let (host, suffix) = authority.split_at(authority.find(']')? + 1);
        (host, if suffix.is_empty() { None } else { Some(suffix.strip_prefix(':')?) })
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        if host.contains(':') { return None; }
        (host, Some(port))
    } else {
        (authority, None)
    };
    endpoint_parts(&protocol.to_ascii_lowercase(), host, port, path)
}

pub(crate) fn endpoint_parts(protocol: &str, host: &str, port: Option<&str>, path: &str) -> Option<String> {
    let origin = backend_origin(protocol, host, port)?;
    if (!path.is_empty() && !path.starts_with('/')) || path.contains(['\\', '?', '#'])
        || path.chars().any(char::is_control)
    { return None; }
    let url = Url::new(&format!("{}{path}", origin.origin())).ok()?;
    if url.origin() != origin.origin() || !url.username().is_empty() || !url.password().is_empty() {
        return None;
    }
    Some(url.href().trim_end_matches('/').to_owned())
}

fn backend_origin(protocol: &str, host: &str, port: Option<&str>) -> Option<Url> {
    let default_port = match protocol { "http" => 80, "https" => 443, _ => return None };
    let port = match port {
        Some(port) if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) => {
            let port = port.parse::<u16>().ok()?;
            if port == 0 { return None; }
            port
        }
        None => default_port,
        _ => return None,
    };
    // Check the authority before the browser can promote a path to a host or
    // normalize credentials, separators or escapes away.
    if host.is_empty() || host.contains(['@', '/', '\\', '?', '#', '%'])
        || host.chars().any(|ch| ch.is_control() || ch.is_whitespace())
    { return None; }
    let ipv6 = if host.contains(':') {
        let literal = host.strip_prefix('[').and_then(|host| host.strip_suffix(']')).unwrap_or(host);
        Some(literal.parse::<Ipv6Addr>().ok()?)
    } else { None };
    let authority_host = ipv6.map_or_else(|| host.to_owned(), |address| format!("[{address}]"));
    let origin = Url::new(&format!("{protocol}://{authority_host}:{port}/")).ok()?;
    let normalized = origin.hostname();
    let same_host = if let Some(ipv6) = ipv6 {
        normalized.trim_matches(['[', ']']).parse::<Ipv6Addr>().ok() == Some(ipv6)
    } else {
        let dns = normalized.strip_suffix('.').unwrap_or(&normalized);
        dns.len() <= 253 && dns.split('.').all(|label| !label.is_empty() && label.len() <= 63
            && !label.starts_with('-') && !label.ends_with('-')
            && label.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
            && if host.is_ascii() { normalized.eq_ignore_ascii_case(host) }
                else { normalized.parse::<Ipv4Addr>().is_err() }
    };
    if !same_host || origin.protocol() != format!("{protocol}:")
        || origin.port().parse::<u16>().unwrap_or(default_port) != port
        || !origin.username().is_empty() || !origin.password().is_empty()
    { return None; }
    Some(origin)
}

pub fn valid_password(password: &str) -> bool {
    !password.chars().any(char::is_control)
}

impl Preferences {
    pub fn load(window: &Window, storage: Option<&Storage>) -> Self {
        if let Some(mut preferences) = storage
            .and_then(|s| crate::migration::read(s,KEY))
            .and_then(|s| {
                let mut prefs=serde_json::from_str::<Self>(&s).ok()?;
                if serde_json::from_str::<serde_json::Value>(&s).ok()?.get("language").is_none()
                    &&window.navigator().language().is_some_and(|v|v.starts_with("zh")){prefs.language=Language::Chinese}
                Some(prefs)
            })
        {
            preferences.backends.retain_mut(|backend| {
                if let Some(address) = endpoint(&backend.endpoint) { backend.endpoint = address; }
                !backend.id.is_empty() && valid_password(&backend.password)
            });
            if preferences.backends.is_empty()
                && let Some(raw) = preferences.legacy_endpoint.take()
            {
                preferences.backends.push(Backend {
                    id: "b-legacy".into(), endpoint: endpoint(&raw).unwrap_or(raw), label: None, password: String::new(),
                });
                preferences.active_id = Some("b-legacy".into());
            }
            if preferences.active_id.as_deref().is_some_and(|id| preferences.backend(id).is_none()) {
                preferences.active_id = None;
            }
            return preferences;
        }
        let chinese = window.navigator().language().is_some_and(|code| code.starts_with("zh"));
        Self { language: if chinese { Language::Chinese } else { Language::English }, ..Self::default() }
    }

    pub fn save(&self, storage: Option<&Storage>) -> Result<(), ()> {
        crate::migration::write(storage.ok_or(())?,KEY, &serde_json::to_string(self).map_err(|_| ())?).map_err(|_| ())
    }

    pub fn backend(&self, id: &str) -> Option<&Backend> {
        self.backends.iter().find(|backend| backend.id == id)
    }

    pub fn active_backend(&self) -> Option<&Backend> {
        self.active_id.as_deref().and_then(|id| self.backend(id))
            .filter(|backend| endpoint(&backend.endpoint).is_some())
    }

    pub fn add_backend(&mut self, endpoint: String, password: String) -> String {
        // Deleted identities may still occur in the scope of source labels.
        let id = format!("b-{}-{}",js_sys::Date::now(),js_sys::Math::random());
        self.backends.push(Backend { id: id.clone(), endpoint, label: None, password });
        id
    }

    pub fn remove_backend(&mut self, id: &str) {
        self.backends.retain(|backend| backend.id != id);
        if self.active_id.as_deref() == Some(id) {
            self.active_id = self.backends.first().map(|backend| backend.id.clone());
        }
    }

}

pub(crate) fn import_backend(profile: &serde_json::Value) -> Option<Backend> {
    if profile["type"].as_str()? != "singbox" { return None; }
    let id = profile["uuid"].as_str().filter(|id| !id.is_empty())?.to_owned();
    let protocol = profile["protocol"].as_str()?;
    let host = profile["host"].as_str()?.trim();
    let port = match profile.get("port") {
        None => None,
        Some(value) => Some(value.as_str()?).filter(|port| !port.is_empty()),
    };
    let path = match profile.get("secondaryPath") {
        None => "",
        Some(value) => value.as_str()?,
    };
    let address = endpoint_parts(protocol, host, port, path)?;
    let password = match profile.get("password") {
        None => "",
        Some(value) => value.as_str().filter(|value| valid_password(value))?,
    };
    let label = profile["label"].as_str().filter(|label| !label.is_empty() && (password.is_empty() || !label.contains(password))).map(str::to_owned);
    Some(Backend { id, endpoint: address, label, password: password.to_owned() })
}
