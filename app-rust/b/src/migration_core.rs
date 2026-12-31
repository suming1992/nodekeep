// Pure settings migration rules shared by browser storage glue and host tests.
// Browser-only reads, writes, URL validation and DOM access stay in the caller.
use serde_json::{Value as V, json};
use std::{cell::Cell, collections::BTreeMap};

#[cfg_attr(test, allow(dead_code))]
pub const KEY: &str = "nodekeep-rust-b/settings-v2";
pub const C: &str = "nodekeep-rust-b/connections-v1";
pub const L: &str = crate::log_settings::KEY;
pub type Map = BTreeMap<String, String>;

thread_local! {
    static SKIPPED: Cell<usize> = const { Cell::new(0) };
    static UNSAFE: Cell<bool> = const { Cell::new(true) };
}

pub fn skipped() -> usize { SKIPPED.with(Cell::get) }
pub fn reset_skipped() { SKIPPED.with(|n| n.set(0)); }
fn skip() { SKIPPED.with(|n| n.set(n.get() + 1)); }
pub(crate) fn set_unsafe(value: bool) { UNSAFE.with(|v| v.set(value)); }
pub fn unsafe_storage() -> bool { UNSAFE.with(Cell::get) }

pub(crate) fn quarantine(m: &mut Map) {
    UNSAFE.with(|v| v.set(true));
    for k in ["automatic-disconnection", "disconnect-on-rule-disable"] {
        m.insert(slot(k), "false".into());
    }
}

pub fn clean_list(k: &str, v: &mut V, columns: &[&str]) {
    let Some(items) = v.as_array_mut() else { return };
    if k == "connection-card-lines" {
        items.retain_mut(|row| {
            if !row.is_array() { skip(); return false; }
            if row.as_array().is_some_and(Vec::is_empty) { return true; }
            clean_list("connection-table-columns", row, columns);
            row.as_array().is_some_and(|a| !a.is_empty())
        });
        return;
    }
    items.retain(|item| {
        let valid = match k {
            "source-ip-label-list" => item["key"].as_str().is_some_and(|v| !v.is_empty())
                && item["label"].as_str().is_some_and(|v| !v.is_empty())
                && (item["scope"].is_null() || item["scope"].as_array().is_some_and(|a| !a.is_empty() && a.iter().all(|id| id.as_str().is_some_and(|s| !s.is_empty())))),
            "connection-table-columns" | "table-grouping" => field(item, columns).is_some(),
            _ => true,
        };
        if !valid { skip(); }
        valid
    })
}

fn isolate(
    m: &mut Map,
    p_key: &str,
    valid_preferences: &dyn Fn(&str) -> bool,
    valid_connections: &dyn Fn(&str) -> bool,
) -> bool {
    let mut bad = false;
    for k in [p_key, L, C] {
        let Some(raw) = m.get(k) else { continue };
        let valid = match k {
            key if key == p_key => valid_preferences(raw),
            C => valid_connections(raw),
            _ => object(m, k).is_ok(),
        };
        if !valid {
            skip();
            m.remove(k);
            if k == p_key {
                m.insert(p_key.into(), json!({"backends_imported": true, "backends": []}).to_string());
            }
            bad = true;
        }
    }
    if bad { quarantine(m); }
    bad
}

pub struct Snapshot {
    pub map: Map,
    pub commit: bool,
}

pub fn snapshot_map(
    raw: Option<&str>,
    initial: bool,
    p_key: &str,
    valid_preferences: &dyn Fn(&str) -> bool,
    valid_connections: &dyn Fn(&str) -> bool,
) -> Result<Snapshot, ()> {
    let raw = raw.ok_or(())?;
    let mut map = serde_json::from_str::<Map>(raw).map_err(|_| ())?;
    if !map.contains_key(p_key) { return Err(()); }
    let damaged = isolate(&mut map, p_key, valid_preferences, valid_connections);
    let converted = crate::traffic_order::once(&mut map, C);
    Ok(Snapshot { map, commit: converted && initial && !damaged })
}

pub fn object(m: &Map, key: &str) -> Result<V, ()> {
    match m.get(key) {
        None => Ok(json!({})),
        Some(v) => serde_json::from_str::<V>(v).ok().filter(V::is_object).ok_or(()),
    }
}

pub fn slot(k: &str) -> String {
    let ns = if matches!(k, "is-sidebar-collapsed" | "split-overview-page") { "config" } else { "proxies-v1" };
    format!("nodekeep-rust-b/{ns}/{k}")
}

const FIELDS: &str = "auto-connection-check auto-disconnect-idle-udp auto-disconnect-idle-udp-time auto-import-settings auto-ip-check auto-theme auto-upgrade automatic-disconnection blur-intensity connection-card-group-key connection-card-lines connection-display-style connection-history-auto-cleanup-interval connection-show-closed-only connection-sort-direction connection-sort-type connection-table-columns connection-table-size custom-background-image custom-css custom-themes dark-theme dashboard-transparent default-theme disable-proxies-page-text-select disable-pull-to-refresh disconnect-on-rule-disable display-global-by-mode display-latency-in-rule display-now-node-in-rule earth-ip-info-api earth-projection earth-visual-mode emoji font geoip-asn-database-url geoip-country-database-url geoip-info-api group-test-urls hidden-group-map hidden-settings-items hide-unavailable-proxies icon-reflect-list import-settings-url independent-latency-test ip-check-primary-api ip-check-secondary-api ipv6-test is-sidebar-collapsed keyboard-shortcuts language log-display-style log-filter-enabled log-filter-regex log-level log-retention-limit logs-table-sorting low-latency manage-hidden-group-mode medium-latency min-proxy-card-width number-of-charts-in-sidebar overview-card-order proxy-card-size proxy-chain-direction proxy-folder-mode-setting proxy-folders proxy-group-icon-margin proxy-group-icon-size proxy-preview-type proxy-search-mode proxy-sort-type quick-filter-enabled quick-filter-regex resolve-client-hostname rule-display-style scroll-animation-effect search-hidden-columns settings-menu-order show-full-proxy-chain show-selected-for-now-node show-statistics-when-sidebar-collapsed source-ip-label-list speedtest-mode speedtest-timeout speedtest-url split-overview-page swipe-in-pages swipe-in-tabs table-column-pinning table-column-width table-expanded table-grouping table-sorting table-width-mode topology-apply-connection-filter truncate-proxy-name two-columns";
pub fn keys() -> impl Iterator<Item = &'static str> { FIELDS.split_whitespace() }

const IDS: [(&str, &str); 11] = [("dlSpeed", "dl"), ("ulSpeed", "ul"), ("dl", "download"), ("ul", "upload"), ("connectTime", "time"), ("sourceIP", "source"), ("sourcePort", "port"), ("sniffHost", "sniff"), ("destinationType", "addressType"), ("geoip", "geo"), ("remoteAddress", "remote")];
pub fn id(k: &str, back: bool) -> &str {
    IDS.into_iter().chain([("inboundUser", "user")]).find_map(|(a, b)| if back { (k == b).then_some(a) } else { (k == a).then_some(b) }).unwrap_or(k)
}
fn field(v: &V, columns: &[&str]) -> Option<V> {
    let key = id(v.as_str()?, false);
    columns.contains(&key).then(|| json!(key))
}
fn fields(v: &V, columns: &[&str]) -> Option<V> {
    Some(V::Array(v.as_array()?.iter().map(|item| field(item, columns)).collect::<Option<_>>()?))
}

pub const CN: &[(&str, &str)] = &[
    ("connection-display-style", "mode"), ("connection-show-closed-only", "closed_only"), ("quick-filter-enabled", "quick"),
    ("quick-filter-regex", "exclude"), ("search-hidden-columns", "hidden"), ("source-ip-label-list", "source_labels"),
    ("show-full-proxy-chain", "full"), ("proxy-chain-direction", "reverse"), ("connection-table-columns", "columns"),
    ("table-column-width", "widths"), ("table-column-pinning", "pinned"), ("table-width-mode", "manual"),
    ("connection-table-size", "small"), ("table-sorting", "sorts"), ("table-grouping", "groups"), ("table-expanded", "expanded"),
    ("connection-card-lines", "lines"), ("connection-card-group-key", "card_group"), ("connection-sort-type", "sort"), ("connection-sort-direction", "desc")];
pub const LOG: &[(&str, &str)] = &[("log-level", "level"), ("log-filter-regex", "hide"), ("log-filter-enabled", "enabled"), ("log-retention-limit", "limit"), ("log-display-style", "style"), ("logs-table-sorting", "sorting"), ("scroll-animation-effect", "animation")];

pub fn decode(k: &str, v: &str, columns: &[&str]) -> Option<V> {
    let parse = || serde_json::from_str::<V>(v).ok();
    Some(match k {
        "connection-display-style" => matches!(v, "auto" | "card" | "table").then(|| json!(v))?,
        "connection-table-size" => json!(match v { "small" => true, "large" => false, _ => return None }),
        "table-width-mode" => json!(match v { "manual" => true, "auto" => false, _ => return None }),
        "proxy-chain-direction" => json!(match v { "reverse" => true, "normal" => false, _ => return None }),
        "connection-sort-direction" => json!(match v { "desc" => true, "asc" => false, _ => return None }),
        "connection-sort-type" => json!(match v { "geo" | "geoip" => "host", "download" => "download", "upload" => "upload", "downloadSpeed" => "dl", "uploadSpeed" => "ul", _ => id(v, false) }),
        "connection-card-group-key" => if v == "null" || v.is_empty() { json!("") } else { field(&json!(v.trim_matches('"')), columns)? },
        "connection-table-columns" | "table-grouping" => fields(&parse()?, columns)?,
        "connection-card-lines" => V::Array(parse()?.as_array()?.iter().map(|row| fields(row, columns)).collect::<Option<_>>()?),
        "table-column-width" => {
            let mut out = json!({});
            for (key, n) in parse()?.as_object()? {
                out[id(key, false)] = json!(n.as_f64()?.clamp(1., 10000.) as i32);
            }
            out
        }
        "table-column-pinning" => {
            let p = parse()?;
            let mut out = json!({});
            for side in ["left", "right"] {
                for key in p[side].as_array()? { out[id(key.as_str()?, false)] = json!(side) }
            }
            out
        }
        "table-expanded" => {
            let mut out = Vec::new();
            for (path, on) in parse()?.as_object()? {
                if on.as_bool()? {
                    let mut s = String::new();
                    let mut rest = path.as_str();
                    loop {
                        let (key, name) = rest.split_once(':')?;
                        let split = name.match_indices('>').find(|(i, _)| !name[..*i].ends_with('=')
                            && name[*i + 1..].split_once(':').is_some_and(|(k, _)| field(&json!(k), columns).is_some()));
                        let n = split.map_or(name.len(), |(i, _)| i);
                        s.push_str(&format!("/{}:{n}:{}", id(key, false), &name[..n]));
                        if split.is_none() { break }
                        rest = &name[n + 1..];
                    }
                    out.push(s)
                }
            }
            json!(out)
        }
        "table-sorting" | "logs-table-sorting" => {
            let mut list = serde_json::from_str::<Vec<crate::sorting::Sort>>(v).ok()?;
            if k == "table-sorting" { for sort in &mut list { sort.id = id(&sort.id, false).to_owned() } }
            json!(list)
        }
        "source-ip-label-list" => { serde_json::from_str::<Vec<crate::log_settings::Label>>(v).ok()?; parse()? },
        "custom-themes" | "group-test-urls" | "icon-reflect-list" | "overview-card-order" | "settings-menu-order" => parse()?.as_array().map(|a| json!(a))?,
        "keyboard-shortcuts" | "hidden-group-map" | "hidden-settings-items" | "proxy-folders" => parse()?.as_object().map(|a| json!(a))?,
        "auto-disconnect-idle-udp-time" | "speedtest-timeout" | "log-retention-limit" | "blur-intensity" | "low-latency" | "medium-latency" | "min-proxy-card-width" | "proxy-group-icon-margin" | "proxy-group-icon-size" | "number-of-charts-in-sidebar" | "dashboard-transparent" => {
            let n = v.parse::<f64>().ok()?;
            if !n.is_finite() || n < 0. { return None }
            json!(n)
        }
        "language" | "font" | "emoji" | "custom-background-image" | "custom-css" | "default-theme" | "dark-theme" | "quick-filter-regex" | "log-filter-regex" | "log-level" | "log-display-style" | "rule-display-style" | "geoip-info-api" | "ip-check-primary-api" | "ip-check-secondary-api" | "earth-ip-info-api" | "earth-visual-mode" | "earth-projection" | "proxy-card-size" | "proxy-folder-mode-setting" | "proxy-preview-type" | "proxy-search-mode" | "proxy-sort-type" | "speedtest-mode" | "connection-history-auto-cleanup-interval" | "speedtest-url" | "import-settings-url" | "geoip-country-database-url" | "geoip-asn-database-url" => json!(v),
        _ => json!(v.parse::<bool>().ok()?),
    })
}

pub fn project_core(
    m: &mut Map,
    changes: &Map,
    initial: bool,
    p_key: &str,
    columns: &[&str],
    valid_connection: &dyn Fn(&V) -> bool,
    migrate_labels: &dyn Fn(&V) -> Result<V, ()>,
) -> Result<(), ()> {
    let mut c = object(m, C)?;
    let mut l = object(m, L)?;
    let mut p = object(m, p_key)?;
    if initial {
        if c["source_labels"].as_array().is_some_and(Vec::is_empty) && l["labels"].as_array().is_some_and(|v| !v.is_empty()) {
            c["source_labels"] = l["labels"].clone();
        }
        if l["density"] == "small" { c["small"] = json!(true) }
        if c["source_labels"].is_null() {
            if c["labels"].as_object().is_some_and(|o| !o.is_empty()) {
                c["source_labels"] = migrate_labels(&c)?;
            } else if l["labels"].is_array() {
                c["source_labels"] = l["labels"].clone();
            }
        }
        if c["small"].is_null() && l["density"].is_string() { c["small"] = json!(l["density"] == "small") }
    }
    for (k, v) in changes {
        let Some(value) = decode(k, v, columns) else { if initial { skip(); continue } else { return Err(()) } };
        if let Some((_, field)) = CN.iter().find(|x| x.0 == k) {
            if !initial || c[*field].is_null() { c[*field] = value }
        } else if let Some((_, field)) = LOG.iter().find(|x| x.0 == k) {
            if !initial || l[*field].is_null() { l[*field] = value }
        }
        m.insert(slot(k), v.clone());
    }
    if c["source_labels"].is_array() { l["labels"] = c["source_labels"].clone() }
    if let Some(small) = c["small"].as_bool() { l["density"] = json!(if small { "small" } else { "large" }) }
    if (!initial || p["language"].is_null()) && let Some(lang) = changes.get("language") {
        p["language"] = json!(if lang.starts_with("zh") { "Chinese" } else { "English" });
    }
    if (!initial || p["theme"].is_null()) && (changes.contains_key("auto-theme") || changes.contains_key("default-theme")) {
        p["theme"] = json!(if m.get(&slot("auto-theme")).is_none_or(|v| v != "false") { "System" }
            else if m.get(&slot("default-theme")).is_some_and(|v| v.starts_with("dark")) { "Dark" } else { "Light" });
    }
    if !valid_connection(&c) { return Err(()) }
    m.insert(C.into(), c.to_string());
    m.insert(L.into(), l.to_string());
    m.insert(p_key.into(), p.to_string());
    Ok(())
}

// Old setting names shared by upgrade (legacy aliases) and import (renaming
// file keys). Each caller keeps its own error handling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameKind {
    Copy,
    BoolStyle,
    EarthSource,
    SecondaryApi,
}

#[derive(Clone, Copy, Debug)]
pub struct RenameRule {
    pub to: &'static str,
    pub from: &'static [&'static str],
    pub kind: RenameKind,
    // Import keeps geoip-info-api itself and may also copy it to the secondary
    // API slot; every other old name is consumed by the rename.
    pub keep_source: bool,
}

pub const RENAMES: &[RenameRule] = &[
    RenameRule { to: "connection-display-style", from: &["use-connection-card", "use-connecticon-card"], kind: RenameKind::BoolStyle, keep_source: false },
    RenameRule { to: "connection-table-size", from: &["connecticon-table-size"], kind: RenameKind::Copy, keep_source: false },
    RenameRule { to: "show-selected-for-now-node", from: &["show-seleted-for-now-node"], kind: RenameKind::Copy, keep_source: false },
    RenameRule { to: "earth-ip-info-api", from: &["earth-origin-source"], kind: RenameKind::EarthSource, keep_source: false },
    RenameRule { to: "ip-check-secondary-api", from: &["geoip-info-api"], kind: RenameKind::SecondaryApi, keep_source: true },
];

pub fn rename_value(rule: &RenameRule, value: &str) -> Option<String> {
    match rule.kind {
        RenameKind::Copy => Some(value.to_owned()),
        RenameKind::BoolStyle => match value {
            "true" => Some("card".into()),
            "false" => Some("table".into()),
            _ => None,
        },
        RenameKind::EarthSource => match value {
            "china" => Some("ipip.net".into()),
            "global" => Some("ip.sb".into()),
            _ => None,
        },
        RenameKind::SecondaryApi => matches!(value, "ip.sb" | "ipwho.is" | "ipapi.is").then(|| value.to_owned()),
    }
}

pub fn alias_value(target: &str, old: &dyn Fn(&str) -> Result<Option<String>, ()>) -> Result<Option<String>, ()> {
    let Some(rule) = RENAMES.iter().find(|rule| rule.to == target) else { return Ok(None) };
    let mut picked = None;
    for source in rule.from {
        let value = old(&format!("config/{source}"))?;
        if picked.is_none() { picked = value; }
    }
    Ok(picked.and_then(|value| rename_value(rule, &value)))
}

pub struct InheritHooks<'a> {
    pub read: &'a dyn Fn(&str) -> Result<Option<String>, ()>,
    pub valid_preferences: &'a dyn Fn(&str) -> bool,
    pub valid_connections: &'a dyn Fn(&str) -> bool,
    pub import_backend: &'a dyn Fn(&V) -> Option<V>,
    pub navigator_chinese: &'a dyn Fn() -> bool,
    pub valid_options: &'a dyn Fn(&V) -> bool,
    pub migrate_labels: &'a dyn Fn(&V) -> Result<V, ()>,
    pub p_key: &'a str,
    pub columns: &'a [&'a str],
}

pub fn inherit_core(h: &InheritHooks) -> Result<Map, ()> {
    let read = h.read;
    let stable = read("nodekeep-beta/reset")?.is_none();
    let old = |k: &str| crate::legacy::read(read, stable, k);
    let mut m = Map::new();
    let mut changes = Map::new();
    for k in [C, L, h.p_key] { if let Some(v) = read(k)? { m.insert(k.into(), v); } }
    isolate(&mut m, h.p_key, h.valid_preferences, h.valid_connections);
    // Compare native and legacy arrays separately before any lossy cleanup.
    crate::traffic_order::once(&mut m, C);
    for k in keys() {
        let mut val = read(&slot(k))?.or(old(&format!("config/{k}"))?);
        if val.is_none() { val = alias_value(k, &old)?; }
        if let Some(mut v) = val {
            if matches!(k, "automatic-disconnection" | "disconnect-on-rule-disable") && v.parse::<bool>().is_err() { skip() }
            if matches!(k, "automatic-disconnection" | "disconnect-on-rule-disable") && v != "true" { v = "false".into() }
            v = normalize(k, crate::traffic_order::imported(k, v), h.columns);
            changes.insert(k.into(), v);
        }
    }
    for (k, pack) in [("connection-history-aggregation-type", ""), ("connection-history-sorting", ""), ("connection-search-history", C), ("log-search-history", L), ("collapse-group-map", ""), ("proxy-group-filter-map", ""), ("ipv6-map", "")] {
        let key = format!("cache/{k}");
        let mut value = read(&slot(&key))?.or(old(&key)?);
        if value.is_none() && matches!(k, "collapse-group-map" | "ipv6-map" | "log-search-history") { value = old(&format!("config/{k}"))?; }
        if let Some(v) = value {
            if pack.is_empty() { m.insert(slot(&key), v); }
            else if let Ok(a) = serde_json::from_str::<Vec<String>>(&v) {
                let mut o = object(&m, pack)?;
                if o["history"].is_null() { o["history"] = json!(a); m.insert(pack.into(), o.to_string()); }
            }
        }
    }
    let mut p = object(&m, h.p_key)?;
    if p["backends"].as_array().is_none_or(Vec::is_empty) && let Some(raw) = p["endpoint"].as_str() {
        let b = json!({"id": "b-legacy", "endpoint": raw, "password": "", "label": null});
        p["backends"] = json!([b]);
        p["active_id"] = json!("b-legacy");
        p.as_object_mut().unwrap().remove("endpoint");
    }
    if p["backends_imported"] != true && let Some(raw) = old("setup/api-list")? {
        let list = serde_json::from_str::<Vec<V>>(&raw).unwrap_or_else(|_| { skip(); vec![] });
        let active = old("setup/active-uuid")?;
        // Nested channels are an older stable format, not beta profiles.
        let channels = if read("nodekeep-beta/setup/api-list")?.is_none() { crate::legacy::channels(&list) } else { Vec::new() };
        if p["backends"].is_null() { p["backends"] = json!([]); }
        for entry in list.iter().chain(&channels) {
            let Some(b) = (h.import_backend)(entry) else { skip(); continue };
            if list.iter().chain(&channels).filter(|v| v["uuid"] == b["id"]).count() != 1 { skip(); continue; }
            if p["active_id"].is_null() && b["id"].as_str().is_some_and(|id| active.as_deref() == Some(id)) && list.iter().any(|v| v["uuid"] == b["id"]) { p["active_id"] = b["id"].clone(); }
            if p["backends"].as_array().ok_or(())?.iter().any(|v| v["id"] == b["id"]) { continue; }
            p["backends"].as_array_mut().ok_or(())?.push(b);
        }
    }
    if p["language"].is_null() && !changes.contains_key("language") && (h.navigator_chinese)() { p["language"] = json!("Chinese"); }
    p["imported"] = json!(true);
    p["backends_imported"] = json!(true);
    m.insert(h.p_key.into(), p.to_string());
    project_core(&mut m, &changes, true, h.p_key, h.columns, h.valid_options, h.migrate_labels)?;
    Ok(m)
}

pub fn normalize(k: &str, mut v: String, columns: &[&str]) -> String {
    if matches!(k, "connection-table-columns" | "connection-card-lines" | "source-ip-label-list" | "table-grouping")
        && let Ok(mut items) = serde_json::from_str::<V>(&v) {
        clean_list(k, &mut items, columns);
        v = items.to_string();
    }
    if k == "geoip-info-api" && v == "ipip.net" { v = "ip.sb".into(); }
    if matches!(k, "default-theme" | "dark-theme") { v = match v.as_str() { "dark-apple" => "dark", "lofi" | "wireframe" => "light", "black" | "business" => "dark-neutral", _ => &v }.into(); }
    v
}

pub fn import_value(k: &str, v: String, columns: &[&str]) -> (String, usize) {
    let before = skipped();
    let v = normalize(k, v, columns);
    let n = SKIPPED.with(|count| count.replace(before)) - before;
    (v, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_fixtures::*;
    use serde_json::json;

    fn map(pairs: &[(&str, &str)]) -> Map {
        pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()
    }

    fn obj(m: &Map, key: &str) -> V {
        serde_json::from_str(&m[key]).unwrap()
    }

    fn valid_prefs(raw: &str) -> bool {
        let Ok(v) = serde_json::from_str::<V>(raw) else { return false };
        let Some(o) = v.as_object() else { return false };
        o.get("language").is_none_or(|v| matches!(v.as_str(), Some("English" | "Chinese")))
            && o.get("theme").is_none_or(|v| matches!(v.as_str(), Some("System" | "Light" | "Dark")))
            && o.get("backends").is_none_or(V::is_array)
            && o.get("active_id").is_none_or(|v| v.is_null() || v.is_string())
            && o.get("imported").is_none_or(V::is_boolean)
            && o.get("backends_imported").is_none_or(V::is_boolean)
    }

    fn valid_conns(raw: &str) -> bool {
        let Ok(v) = serde_json::from_str::<V>(raw) else { return false };
        let Some(o) = v.as_object() else { return false };
        let strings = |v: &V| v.as_array().is_some_and(|a| a.iter().all(V::is_string));
        o.get("mode").is_none_or(V::is_string)
            && o.get("columns").is_none_or(|v| v.is_null() || strings(v))
            && o.get("lines").is_none_or(|v| v.is_null() || v.as_array().is_some_and(|a| a.iter().all(|r| r.is_null() || strings(r))))
            && o.get("source_labels").is_none_or(|v| v.is_null() || v.is_array())
    }

    fn valid_options(c: &V) -> bool {
        valid_conns(&c.to_string())
    }

    // Mirrors Options::migrate_labels() for the fixture maps (settings.rs).
    fn migrate_labels(c: &V) -> Result<V, ()> {
        let Some(labels) = c["labels"].as_object() else { return Err(()) };
        let mut out = Vec::new();
        for (backend, lines) in labels {
            let Some(lines) = lines.as_str() else { return Err(()) };
            for line in lines.lines() {
                if let Some((key, name)) = line.split_once('=') {
                    if !key.is_empty() {
                        out.push(json!({"key": key, "label": name, "scope": [backend]}));
                    }
                }
            }
        }
        Ok(V::Array(out))
    }

    // Mirrors settings::import_backend (settings.rs:178-198) for the fixture
    // entries; the URL normalisation is represented by the plain origin form.
    fn import_backend(entry: &V) -> Option<V> {
        if entry["type"].as_str()? != "singbox" { return None; }
        let id = entry["uuid"].as_str().filter(|v| !v.is_empty())?.to_owned();
        let protocol = entry["protocol"].as_str()?;
        if !matches!(protocol, "http" | "https") { return None; }
        let host = entry["host"].as_str()?.trim();
        if host.is_empty() || host.contains(['/', '@', '?', '#', ' ']) { return None; }
        let port = match entry.get("port") {
            None => None,
            Some(v) => Some(v.as_str()?).filter(|p| !p.is_empty()),
        };
        if let Some(p) = port {
            if !p.bytes().all(|b| b.is_ascii_digit()) || p.parse::<u16>().ok().filter(|n| *n > 0).is_none() {
                return None;
            }
        }
        let path = match entry.get("secondaryPath") { None => "", Some(v) => v.as_str()? };
        if !path.is_empty() && (!path.starts_with('/') || path.contains(['\\', '?', '#'])) { return None; }
        let password = match entry.get("password") {
            None => "",
            Some(v) => v.as_str().filter(|p| !p.chars().any(char::is_control))?,
        };
        let port = port.unwrap_or(if protocol == "https" { "443" } else { "80" });
        let label = entry["label"].as_str()
            .filter(|l| !l.is_empty() && (password.is_empty() || !l.contains(password)))
            .map(str::to_owned);
        Some(json!({"id": id, "endpoint": format!("{protocol}://{host}:{port}{path}"), "label": label, "password": password}))
    }

    fn run_inherit(store: &Store, zh: bool) -> (Result<Map, ()>, usize, bool) {
        reset_skipped();
        set_unsafe(false);
        let read = |k: &str| Ok(store.get(k).cloned());
        let vp = |raw: &str| valid_prefs(raw);
        let vc = |raw: &str| valid_conns(raw);
        let ib = |entry: &V| import_backend(entry);
        let nav = || zh;
        let vo = |c: &V| valid_options(c);
        let ml = |c: &V| migrate_labels(c);
        let hooks = InheritHooks {
            read: &read,
            valid_preferences: &vp,
            valid_connections: &vc,
            import_backend: &ib,
            navigator_chinese: &nav,
            valid_options: &vo,
            migrate_labels: &ml,
            p_key: P_KEY,
            columns: &COLUMNS,
        };
        let result = inherit_core(&hooks);
        (result, skipped(), unsafe_storage())
    }

    fn run_snapshot(store: &Store, initial: bool) -> Result<(Snapshot, usize, bool), ()> {
        reset_skipped();
        set_unsafe(false);
        let vp = |raw: &str| valid_prefs(raw);
        let vc = |raw: &str| valid_conns(raw);
        let raw = store.get(SNAP_KEY).map(String::as_str);
        let snap = snapshot_map(raw, initial, P_KEY, &vp, &vc)?;
        Ok((snap, skipped(), unsafe_storage()))
    }

    fn run_project(m: &mut Map, changes: &Map, initial: bool, options_ok: bool) -> Result<(), ()> {
        let vc = |c: &V| options_ok && valid_options(c);
        let ml = |c: &V| migrate_labels(c);
        project_core(m, changes, initial, P_KEY, &COLUMNS, &vc, &ml)
    }

    #[test]
    fn inherit_v3_32_5_records_current_migration() {
        let (out, skip, unsafe_) = run_inherit(&vue_v3_32_5(), false);
        let m = out.unwrap();
        assert_eq!(skip, 0);
        assert!(!unsafe_);
        assert_eq!(m[MARK_KEY], "1");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/language"], "zh-CN");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-display-style"], "card");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-table-size"], "small");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/proxy-chain-direction"], "reverse");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-table-columns"], json!(NEW_COLUMNS).to_string());
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-card-lines"], json!(NEW_LINES).to_string());
        assert_eq!(m["nodekeep-rust-b/proxies-v1/table-expanded"], r#"{"host:example.com":true}"#);

        let c = obj(&m, C_KEY);
        assert_eq!(c["mode"], json!("card"));
        // Vue writes only changed values (useStorage writeDefaults: false), so
        // connection-show-closed-only is absent and stays null.
        assert!(c["closed_only"].is_null());
        assert_eq!(c["small"], json!(true));
        assert_eq!(c["reverse"], json!(true));
        assert_eq!(c["columns"], json!(NEW_INTERNAL_COLUMNS));
        assert_eq!(c["lines"], json!(NEW_INTERNAL_LINES));
        assert_eq!(c["widths"], json!({
            "close": 50, "host": 320, "chains": 320, "rule": 200, "download": 80,
            "dl": 80, "upload": 80, "ul": 80, "outbound": 80, "type": 150,
            "process": 150, "source": 150, "port": 100, "sniff": 200,
            "destination": 150, "geo": 200, "time": 100
        }));
        assert_eq!(c["pinned"], json!({"host": "left", "close": "right"}));
        assert_eq!(c["sorts"], json!([{"id": "time", "desc": true}]));
        assert_eq!(c["groups"], json!(["type"]));
        assert_eq!(c["expanded"], json!(["/host:11:example.com"]));
        assert_eq!(c["source_labels"], json!([
            {"key": "192.168.1.10", "label": "Home", "id": "l1", "scope": ["u-vue-1"]}
        ]));
        // Stable bare cache/* keys from v3.32.5 are not inherited (legacy::read
        // skips stable fallback for keys starting with cache/).
        assert!(c["history"].is_null());

        let l = obj(&m, L_KEY);
        assert_eq!(l["hide"], json!("secret"));
        assert_eq!(l["limit"].as_f64(), Some(1000.0));
        assert_eq!(l["sorting"], json!([{"id": "time", "desc": true}]));
        assert_eq!(l["animation"], json!(true));
        assert_eq!(l["density"], json!("small"));
        assert_eq!(l["labels"], c["source_labels"]);
        assert!(l["history"].is_null());

        let p = obj(&m, P_KEY);
        assert_eq!(p["language"], json!("Chinese"));
        assert_eq!(p["theme"], json!("Dark"));
        assert_eq!(p["imported"], json!(true));
        assert_eq!(p["backends_imported"], json!(true));
        assert_eq!(p["active_id"], json!("u-vue-1"));
        assert_eq!(p["backends"], json!([
            {"id": "u-vue-1", "endpoint": "http://127.0.0.1:9090", "label": "Local", "password": "test-pass"}
        ]));
    }

    #[test]
    fn inherit_typos_map_aliases_and_split_channels() {
        let (out, skip, unsafe_) = run_inherit(&vue_typos(), false);
        let m = out.unwrap();
        assert_eq!(skip, 1); // the old Clash parent has no sing-box backend
        assert!(!unsafe_);
        assert_eq!(m["nodekeep-rust-b/proxies-v1/show-selected-for-now-node"], "true");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-table-size"], "small");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-display-style"], "card");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/earth-ip-info-api"], "ip.sb");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/geoip-info-api"], "ipapi.is");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/ip-check-secondary-api"], "ipapi.is");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-table-columns"], json!(NEW_COLUMNS).to_string());
        assert_eq!(m["nodekeep-rust-b/proxies-v1/cache/ipv6-map"], r#"{"legacy.example":true}"#);
        assert_eq!(m["nodekeep-rust-b/proxies-v1/cache/collapse-group-map"], r#"{"group-a":true}"#);

        let c = obj(&m, C_KEY);
        assert_eq!(c["columns"], json!(NEW_INTERNAL_COLUMNS));
        assert_eq!(c["lines"], json!(NEW_INTERNAL_LINES));

        let l = obj(&m, L_KEY);
        assert_eq!(l["history"], json!(["old-search"]));

        let p = obj(&m, P_KEY);
        assert_eq!(p["active_id"], json!("direct-1"));
        assert_eq!(p["backends"], json!([
            {"id": "direct-1", "endpoint": "http://localhost:9090/api", "label": "Direct", "password": "direct-secret"},
            {"id": "legacy-channel-0", "endpoint": "http://127.0.0.1:9090", "label": "Old (sing-box)", "password": "child-secret"}
        ]));
    }

    #[test]
    fn inherit_beta_14_prefers_prefixed_values_and_keeps_own_backend_list() {
        let (out, skip, unsafe_) = run_inherit(&beta_14(), false);
        let m = out.unwrap();
        assert_eq!(skip, 0);
        assert!(!unsafe_);
        assert_eq!(m["nodekeep-rust-b/proxies-v1/language"], "en-US");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-display-style"], "table");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-table-size"], "large");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-table-columns"], json!(NEW_COLUMNS).to_string());

        let c = obj(&m, C_KEY);
        assert_eq!(c["mode"], json!("table"));
        assert_eq!(c["small"], json!(false));
        assert_eq!(c["history"], json!(["beta.example"]));
        assert_eq!(c["columns"], json!(NEW_INTERNAL_COLUMNS));
        assert_eq!(c["source_labels"], json!([{"key": "10.0.0.0/8", "label": "LAN", "id": "l2"}]));

        let l = obj(&m, L_KEY);
        assert_eq!(l["limit"].as_f64(), Some(500.0));
        assert_eq!(l["history"], json!(["warn"]));
        assert_eq!(l["labels"], c["source_labels"]);

        let p = obj(&m, P_KEY);
        assert_eq!(p["language"], json!("English"));
        assert_eq!(p["theme"], json!("System"));
        assert_eq!(p["active_id"], json!("beta-b1"));
        assert_eq!(p["backends"], json!([
            {"id": "beta-b1", "endpoint": "https://localhost:9090/api", "label": "Home", "password": "beta-secret"}
        ]));
    }

    #[test]
    fn inherit_direct_new_keys_win_over_old_names() {
        let mut store = Store::new();
        store.insert("config/show-selected-for-now-node".into(), "false".into());
        store.insert("config/show-seleted-for-now-node".into(), "true".into());
        store.insert("config/connection-display-style".into(), "auto".into());
        store.insert("config/use-connection-card".into(), "true".into());
        store.insert("config/use-connecticon-card".into(), "false".into());
        store.insert("config/connecticon-table-size".into(), "large".into());
        store.insert("config/connection-table-size".into(), "small".into());
        store.insert("config/ip-check-secondary-api".into(), "ipapi.is".into());
        store.insert("config/geoip-info-api".into(), "ip.sb".into());
        store.insert(crate::migration_core::slot("connection-show-closed-only").into(), "false".into());
        store.insert("config/connection-show-closed-only".into(), "true".into());
        let (out, skip, _) = run_inherit(&store, false);
        let m = out.unwrap();
        assert_eq!(skip, 0);
        assert_eq!(m["nodekeep-rust-b/proxies-v1/show-selected-for-now-node"], "false");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-display-style"], "auto");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-table-size"], "small");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/ip-check-secondary-api"], "ipapi.is");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-show-closed-only"], "false");
        let c = obj(&m, C_KEY);
        assert_eq!(c["mode"], json!("auto"));
        assert_eq!(c["small"], json!(true));
        assert_eq!(c["closed_only"], json!(false));
    }

    #[test]
    fn inherit_old_display_fallback_and_invalid_bool() {
        let mut first = Store::new();
        first.insert("config/use-connecticon-card".into(), "false".into());
        let (out, skip, _) = run_inherit(&first, false);
        let m = out.unwrap();
        assert_eq!(skip, 0);
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-display-style"], "table");

        let mut both = Store::new();
        both.insert("config/use-connection-card".into(), "false".into());
        both.insert("config/use-connecticon-card".into(), "true".into());
        let m = run_inherit(&both, false).0.unwrap();
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-display-style"], "table");

        let mut invalid = Store::new();
        invalid.insert("config/use-connection-card".into(), "maybe".into());
        invalid.insert("config/use-connecticon-card".into(), "true".into());
        let (out, skip, _) = run_inherit(&invalid, false);
        let m = out.unwrap();
        assert_eq!(skip, 0);
        // The first legacy name is present, so the second is not used; the
        // failed boolean conversion drops the value without counting a skip.
        assert!(!m.contains_key("nodekeep-rust-b/proxies-v1/connection-display-style"));
        let c = obj(&m, C_KEY);
        assert!(c["mode"].is_null());
    }

    #[test]
    fn inherit_earth_and_secondary_value_filters() {
        for (source, expected) in [("china", Some("ipip.net")), ("global", Some("ip.sb")), ("moon", None)] {
            let mut store = Store::new();
            store.insert("config/earth-origin-source".into(), source.into());
            let m = run_inherit(&store, false).0.unwrap();
            assert_eq!(m.get("nodekeep-rust-b/proxies-v1/earth-ip-info-api").map(String::as_str), expected);
        }
        for value in ["ip.sb", "ipwho.is", "ipapi.is", "ipip.net", "bogus"] {
            let mut store = Store::new();
            store.insert("config/geoip-info-api".into(), value.into());
            let m = run_inherit(&store, false).0.unwrap();
            let expected_secondary = matches!(value, "ip.sb" | "ipwho.is" | "ipapi.is");
            assert_eq!(
                m.contains_key("nodekeep-rust-b/proxies-v1/ip-check-secondary-api"),
                expected_secondary,
                "value {value}"
            );
            let expected_geoip = if value == "ipip.net" { "ip.sb" } else { value };
            assert_eq!(m["nodekeep-rust-b/proxies-v1/geoip-info-api"], expected_geoip);
        }
    }

    #[test]
    fn inherit_automatic_disconnect_invalid_values_become_false_and_count_skips() {
        let mut store = Store::new();
        store.insert("config/automatic-disconnection".into(), "maybe".into());
        store.insert("config/disconnect-on-rule-disable".into(), "TRUE".into());
        store.insert("config/auto-disconnect-idle-udp".into(), "true".into());
        let (out, skip, _) = run_inherit(&store, false);
        let m = out.unwrap();
        assert_eq!(skip, 2);
        assert_eq!(m["nodekeep-rust-b/proxies-v1/automatic-disconnection"], "false");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/disconnect-on-rule-disable"], "false");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/auto-disconnect-idle-udp"], "true");
    }

    #[test]
    fn inherit_navigator_language_and_reset_marker() {
        let empty = Store::new();
        let m = run_inherit(&empty, true).0.unwrap();
        assert_eq!(obj(&m, P_KEY)["language"], json!("Chinese"));

        let mut explicit = Store::new();
        explicit.insert("config/language".into(), "en-US".into());
        let m = run_inherit(&explicit, true).0.unwrap();
        assert_eq!(obj(&m, P_KEY)["language"], json!("English"));

        let mut reset = Store::new();
        reset.insert("nodekeep-beta/reset".into(), "1".into());
        reset.insert("config/language".into(), "zh-CN".into());
        reset.insert("config/show-selected-for-now-node".into(), "true".into());
        reset.insert("setup/api-list".into(), json!([{"type": "singbox", "uuid": "u1"}]).to_string());
        reset.insert("nodekeep-beta/config/auto-theme".into(), "false".into());
        let (out, skip, unsafe_) = run_inherit(&reset, false);
        let m = out.unwrap();
        assert_eq!(skip, 0);
        assert!(!unsafe_);
        assert!(!m.contains_key("nodekeep-rust-b/proxies-v1/language"));
        assert!(!m.contains_key("nodekeep-rust-b/proxies-v1/show-selected-for-now-node"));
        assert_eq!(m["nodekeep-rust-b/proxies-v1/auto-theme"], "false");
        let p = obj(&m, P_KEY);
        assert!(p["language"].is_null());
        assert_eq!(p["theme"], json!("Light"));
        // With the stable fallback blocked, the backend block is skipped and
        // the absent pack field stays null.
        assert!(p["backends"].is_null());
    }

    #[test]
    fn inherit_invalid_packs_are_isolated_and_quarantined() {
        let mut store = Store::new();
        store.insert(C_KEY.into(), "not json".into());
        store.insert(L_KEY.into(), "[]".into());
        store.insert(P_KEY.into(), "not json".into());
        let (out, skip, unsafe_) = run_inherit(&store, false);
        let m = out.unwrap();
        assert_eq!(skip, 3);
        assert!(unsafe_);
        assert_eq!(m["nodekeep-rust-b/proxies-v1/automatic-disconnection"], "false");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/disconnect-on-rule-disable"], "false");
        assert_eq!(obj(&m, C_KEY), json!({}));
        assert_eq!(obj(&m, L_KEY), json!({}));
        let p = obj(&m, P_KEY);
        assert_eq!(p["backends"], json!([]));
        assert_eq!(p["backends_imported"], json!(true));
        assert_eq!(p["imported"], json!(true));
    }

    #[test]
    fn inherit_keeps_existing_histories_and_ignores_bad_history_json() {
        let mut store = Store::new();
        store.insert(C_KEY.into(), json!({"history": ["kept"]}).to_string());
        store.insert(L_KEY.into(), json!({"history": []}).to_string());
        store.insert("nodekeep-rust-b/proxies-v1/cache/connection-search-history".into(), json!(["dropped"]).to_string());
        store.insert("nodekeep-beta/cache/log-search-history".into(), json!(["new-log"]).to_string());
        let (out, skip, _) = run_inherit(&store, false);
        let m = out.unwrap();
        assert_eq!(skip, 0);
        assert_eq!(obj(&m, C_KEY)["history"], json!(["kept"]));
        assert_eq!(obj(&m, L_KEY)["history"], json!([]));

        let mut bad = Store::new();
        bad.insert("nodekeep-beta/cache/connection-search-history".into(), "not-json".into());
        let m = run_inherit(&bad, false).0.unwrap();
        assert!(obj(&m, C_KEY)["history"].is_null());
    }

    #[test]
    fn inherit_label_migration_and_fallback_from_logs() {
        let mut store = Store::new();
        store.insert(C_KEY.into(), json!({"labels": {"b1": "192.168.1.10=Phone\nbad\n=Empty"}}).to_string());
        let (out, skip, _) = run_inherit(&store, false);
        let m = out.unwrap();
        assert_eq!(skip, 0);
        let labels = json!([{"key": "192.168.1.10", "label": "Phone", "scope": ["b1"]}]);
        assert_eq!(obj(&m, C_KEY)["source_labels"], labels);
        assert_eq!(obj(&m, L_KEY)["labels"], labels);

        let mut from_logs = Store::new();
        from_logs.insert(C_KEY.into(), "{}".into());
        from_logs.insert(L_KEY.into(), json!({"labels": [{"key": "x", "label": "X"}]}).to_string());
        let m = run_inherit(&from_logs, false).0.unwrap();
        assert_eq!(obj(&m, C_KEY)["source_labels"], json!([{"key": "x", "label": "X"}]));
    }

    #[test]
    fn inherit_backend_import_respects_flags_duplicates_and_invalid_rows() {
        let mut imported = Store::new();
        imported.insert(P_KEY.into(), json!({"backends_imported": true, "backends": []}).to_string());
        imported.insert("setup/api-list".into(), json!([
            {"type": "singbox", "uuid": "b1", "protocol": "http", "host": "localhost", "port": "9090"}
        ]).to_string());
        let (out, skip, _) = run_inherit(&imported, false);
        let m = out.unwrap();
        assert_eq!(skip, 0);
        assert_eq!(obj(&m, P_KEY)["backends"], json!([]));

        let mut duplicates = Store::new();
        duplicates.insert("setup/api-list".into(), json!([
            {"type": "singbox", "uuid": "dup", "protocol": "http", "host": "a", "port": "9090"},
            {"type": "singbox", "uuid": "dup", "protocol": "http", "host": "b", "port": "9090"},
            {"type": "singbox", "uuid": "ok", "protocol": "http", "host": "c", "port": "9090"},
            {"type": "singbox", "uuid": "bad", "protocol": "http", "host": "d", "port": "abc"}
        ]).to_string());
        duplicates.insert("setup/active-uuid".into(), "ok".into());
        let (out, skip, _) = run_inherit(&duplicates, false);
        let m = out.unwrap();
        assert_eq!(skip, 3); // both duplicate entries, then the bad port
        let p = obj(&m, P_KEY);
        assert_eq!(p["active_id"], json!("ok"));
        assert_eq!(p["backends"].as_array().unwrap().len(), 1);
        assert_eq!(p["backends"][0]["id"], json!("ok"));

        let mut endpoint = Store::new();
        endpoint.insert(P_KEY.into(), json!({"endpoint": "http://127.0.0.1:9090", "language": "English"}).to_string());
        let m = run_inherit(&endpoint, false).0.unwrap();
        let p = obj(&m, P_KEY);
        assert_eq!(p["backends"], json!([{"id": "b-legacy", "endpoint": "http://127.0.0.1:9090", "label": null, "password": ""}]));
        assert_eq!(p["active_id"], json!("b-legacy"));
        assert!(p.get("endpoint").is_none());
    }

    #[test]
    fn snapshot_pre_v403_converts_defaults_once_and_commits_only_when_asked() {
        let store = rust_storage("4.0.0");
        let (snap, skip, unsafe_) = run_snapshot(&store, true).unwrap();
        assert!(snap.commit);
        assert_eq!(skip, 0);
        assert!(!unsafe_);
        assert_eq!(snap.map[MARK_KEY], "1");
        let c = obj(&snap.map, C_KEY);
        assert_eq!(c["columns"], json!(NEW_INTERNAL_COLUMNS));
        assert_eq!(c["lines"], json!(NEW_INTERNAL_LINES));
        assert_eq!(obj(&snap.map, P_KEY)["language"], json!("English"));

        let (load, skip, _) = run_snapshot(&store, false).unwrap();
        assert!(!load.commit);
        assert_eq!(skip, 0);
        assert_eq!(load.map[MARK_KEY], "1");
        assert_eq!(obj(&load.map, C_KEY)["columns"], json!(NEW_INTERNAL_COLUMNS));

        for version in ["4.0.0", "4.0.1", "4.0.2"] {
            let (s, _, _) = run_snapshot(&rust_storage(version), true).unwrap();
            assert!(s.commit, "{version}");
            assert_eq!(obj(&s.map, C_KEY)["columns"], json!(NEW_INTERNAL_COLUMNS), "{version}");
        }
    }

    #[test]
    fn snapshot_v403_to_v405_keeps_marker_and_custom_layout() {
        for version in ["4.0.3", "4.0.4", "4.0.5"] {
            let store = rust_storage(version);
            let before = store[SNAP_KEY].clone();
            let (snap, skip, unsafe_) = run_snapshot(&store, true).unwrap();
            assert!(!snap.commit, "{version}");
            assert_eq!(skip, 0);
            assert!(!unsafe_);
            assert_eq!(snap.map[MARK_KEY], "1");
            assert_eq!(snap.map[C_KEY], rust_map(version)[C_KEY], "{version}");
            // The raw stored snapshot was not rewritten by a read.
            assert_eq!(store[SNAP_KEY], before);
        }
        let mut marked = rust_map("4.0.0");
        marked.insert(MARK_KEY.into(), "1".into());
        let store = Store::from([(SNAP_KEY.to_owned(), serde_json::to_string(&marked).unwrap())]);
        let (snap, _, _) = run_snapshot(&store, true).unwrap();
        assert!(!snap.commit);
        assert_eq!(obj(&snap.map, C_KEY)["columns"], json!(OLD_INTERNAL_COLUMNS));
    }

    #[test]
    fn snapshot_rejects_missing_or_broken_snapshot_and_isolates_bad_packs() {
        let empty = Store::new();
        assert!(run_snapshot(&empty, true).is_err());

        let mut missing_p = rust_map("4.0.0");
        missing_p.remove(P_KEY);
        let store = Store::from([(SNAP_KEY.to_owned(), serde_json::to_string(&missing_p).unwrap())]);
        assert!(run_snapshot(&store, true).is_err());

        let bad_json = Store::from([(SNAP_KEY.to_owned(), "not-json".into())]);
        assert!(run_snapshot(&bad_json, true).is_err());

        let mut damaged = rust_map("4.0.0");
        damaged.insert(C_KEY.into(), "{broken".into());
        let store = Store::from([(SNAP_KEY.to_owned(), serde_json::to_string(&damaged).unwrap())]);
        let (snap, skip, unsafe_) = run_snapshot(&store, true).unwrap();
        assert!(!snap.commit);
        assert_eq!(skip, 1);
        assert!(unsafe_);
        assert!(!snap.map.contains_key(C_KEY));
        assert_eq!(snap.map[MARK_KEY], "1");
        assert_eq!(snap.map["nodekeep-rust-b/proxies-v1/automatic-disconnection"], "false");
        assert_eq!(snap.map["nodekeep-rust-b/proxies-v1/disconnect-on-rule-disable"], "false");

        let mut bad_prefs = rust_map("4.0.0");
        bad_prefs.insert(P_KEY.into(), r#"{"language":"Klingon"}"#.into());
        let store = Store::from([(SNAP_KEY.to_owned(), serde_json::to_string(&bad_prefs).unwrap())]);
        let (snap, skip, unsafe_) = run_snapshot(&store, true).unwrap();
        assert!(!snap.commit);
        assert_eq!(skip, 1);
        assert!(unsafe_);
        assert_eq!(obj(&snap.map, P_KEY), json!({"backends_imported": true, "backends": []}));
        assert_eq!(obj(&snap.map, C_KEY)["columns"], json!(NEW_INTERNAL_COLUMNS));
    }

    #[test]
    fn decode_scalar_rules_and_invalid_values() {
        let cols = &COLUMNS;
        assert_eq!(decode("connection-display-style", "auto", cols), Some(json!("auto")));
        assert_eq!(decode("connection-display-style", "card", cols), Some(json!("card")));
        assert_eq!(decode("connection-display-style", "table", cols), Some(json!("table")));
        assert_eq!(decode("connection-display-style", "CARD", cols), None);
        assert_eq!(decode("connection-display-style", "", cols), None);
        assert_eq!(decode("connection-table-size", "small", cols), Some(json!(true)));
        assert_eq!(decode("connection-table-size", "large", cols), Some(json!(false)));
        assert_eq!(decode("connection-table-size", "medium", cols), None);
        assert_eq!(decode("table-width-mode", "manual", cols), Some(json!(true)));
        assert_eq!(decode("table-width-mode", "auto", cols), Some(json!(false)));
        assert_eq!(decode("table-width-mode", "Manual", cols), None);
        assert_eq!(decode("proxy-chain-direction", "reverse", cols), Some(json!(true)));
        assert_eq!(decode("proxy-chain-direction", "normal", cols), Some(json!(false)));
        assert_eq!(decode("connection-sort-direction", "desc", cols), Some(json!(true)));
        assert_eq!(decode("connection-sort-direction", "asc", cols), Some(json!(false)));
        assert_eq!(decode("connection-sort-direction", "down", cols), None);
        assert_eq!(decode("connection-sort-type", "geo", cols), Some(json!("host")));
        assert_eq!(decode("connection-sort-type", "geoip", cols), Some(json!("host")));
        assert_eq!(decode("connection-sort-type", "downloadSpeed", cols), Some(json!("dl")));
        assert_eq!(decode("connection-sort-type", "uploadSpeed", cols), Some(json!("ul")));
        assert_eq!(decode("connection-sort-type", "connectTime", cols), Some(json!("time")));
        assert_eq!(decode("connection-sort-type", "unchanged", cols), Some(json!("unchanged")));

        assert_eq!(decode("log-retention-limit", "0", cols), Some(json!(0.0)));
        assert_eq!(decode("log-retention-limit", "1000.5", cols), Some(json!(1000.5)));
        assert_eq!(decode("log-retention-limit", "-1", cols), None);
        assert_eq!(decode("log-retention-limit", "NaN", cols), None);
        assert_eq!(decode("log-retention-limit", "inf", cols), None);
        assert_eq!(decode("log-retention-limit", "abc", cols), None);
        assert_eq!(decode("blur-intensity", "", cols), None);

        assert_eq!(decode("language", "", cols), Some(json!("")));
        assert_eq!(decode("language", "zh-CN", cols), Some(json!("zh-CN")));
        assert_eq!(decode("custom-themes", "[]", cols), Some(json!([])));
        assert_eq!(decode("custom-themes", "{}", cols), None);
        assert_eq!(decode("keyboard-shortcuts", "{}", cols), Some(json!({})));
        assert_eq!(decode("keyboard-shortcuts", "[]", cols), None);
        assert_eq!(decode("auto-theme", "true", cols), Some(json!(true)));
        assert_eq!(decode("auto-theme", "false", cols), Some(json!(false)));
        assert_eq!(decode("auto-theme", "1", cols), None);
        assert_eq!(decode("auto-theme", "TRUE", cols), None);
        assert_eq!(decode("source-ip-label-list", r#"[{"key":"a","label":"b"}]"#, cols),
                   Some(json!([{"key": "a", "label": "b"}])));
        assert_eq!(decode("source-ip-label-list", "[]", cols), Some(json!([])));
        assert_eq!(decode("source-ip-label-list", r#"[{"key":"a"}]"#, cols), None);
        assert_eq!(decode("source-ip-label-list", "bad", cols), None);
    }

    #[test]
    fn decode_table_rules_accept_legacy_names_and_reject_bad_shapes() {
        let cols = &COLUMNS;
        assert_eq!(decode("connection-card-group-key", "null", cols), Some(json!("")));
        assert_eq!(decode("connection-card-group-key", "", cols), Some(json!("")));
        assert_eq!(decode("connection-card-group-key", "host", cols), Some(json!("host")));
        assert_eq!(decode("connection-card-group-key", "\"dlSpeed\"", cols), Some(json!("dl")));
        assert_eq!(decode("connection-card-group-key", "bogus", cols), None);

        assert_eq!(
            decode("connection-table-columns", r#"["close","dlSpeed","ulSpeed","dl","ul","connectTime"]"#, cols),
            Some(json!(["close", "dl", "ul", "download", "upload", "time"]))
        );
        assert_eq!(decode("connection-table-columns", r#"["close","bogus"]"#, cols), None);
        assert_eq!(decode("connection-table-columns", r#"{"close":true}"#, cols), None);
        assert_eq!(decode("table-grouping", r#"["host","dlSpeed"]"#, cols), Some(json!(["host", "dl"])));
        assert_eq!(
            decode("connection-card-lines", r#"[["host","connectTime"],["type","dl","ul"],[]]"#, cols),
            Some(json!([["host", "time"], ["type", "download", "upload"], []]))
        );
        assert_eq!(decode("connection-card-lines", r#"[["host"],"bad"]"#, cols), None);

        assert_eq!(
            decode("table-column-width", r#"{"dlSpeed":80,"host":0,"close":20000.9}"#, cols),
            Some(json!({"dl": 80, "host": 1, "close": 10000}))
        );
        assert_eq!(decode("table-column-width", r#"{"host":"80"}"#, cols), None);
        assert_eq!(decode("table-column-width", r#"["host"]"#, cols), None);
        assert_eq!(
            decode("table-column-pinning", r#"{"left":["dlSpeed"],"right":["host"]}"#, cols),
            Some(json!({"dl": "left", "host": "right"}))
        );
        assert_eq!(decode("table-column-pinning", r#"{"left":["bogus"],"right":[]}"#, cols),
                   Some(json!({"bogus": "left"})));
        assert_eq!(decode("table-column-pinning", r#"{"left":["host"]}"#, cols), None);

        assert_eq!(
            decode("table-expanded", r#"{"host:example.com":true,"type:direct":false}"#, cols),
            Some(json!(["/host:11:example.com"]))
        );
        assert_eq!(
            decode("table-expanded", r#"{"host:example.com>type:direct":true}"#, cols),
            Some(json!(["/host:11:example.com/type:6:direct"]))
        );
        assert_eq!(decode("table-expanded", r#"{"bad":true}"#, cols), None);
        assert_eq!(decode("table-expanded", r#"{"host:x":"yes"}"#, cols), None);

        assert_eq!(
            decode("table-sorting", r#"[{"id":"dlSpeed","desc":true}]"#, cols),
            Some(json!([{"id": "dl", "desc": true}]))
        );
        assert_eq!(
            decode("logs-table-sorting", r#"[{"id":"dlSpeed","desc":true}]"#, cols),
            Some(json!([{"id": "dlSpeed", "desc": true}]))
        );
        assert_eq!(decode("table-sorting", r#"{"id":"time"}"#, cols), None);
        assert_eq!(decode("table-sorting", r#"[{"id":"time"}]"#, cols), None);
    }

    #[test]
    fn normalize_filters_lists_and_rewrites_legacy_values() {
        reset_skipped();
        assert_eq!(normalize("geoip-info-api", "ipip.net".into(), &COLUMNS), "ip.sb");
        assert_eq!(normalize("geoip-info-api", "ipwho.is".into(), &COLUMNS), "ipwho.is");
        for (before, after) in [
            ("dark-apple", "dark"),
            ("lofi", "light"),
            ("wireframe", "light"),
            ("black", "dark-neutral"),
            ("business", "dark-neutral"),
            ("Dark", "Dark"),
        ] {
            assert_eq!(normalize("default-theme", before.into(), &COLUMNS), after);
            assert_eq!(normalize("dark-theme", before.into(), &COLUMNS), after);
        }
        assert_eq!(normalize("language", "dark-apple".into(), &COLUMNS), "dark-apple");

        let (v, n) = import_value("connection-table-columns", r#"["close","bogus","dlSpeed"]"#.into(), &COLUMNS);
        assert_eq!(v, r#"["close","dlSpeed"]"#);
        assert_eq!(n, 1);
        assert_eq!(skipped(), 0);

        assert_eq!(normalize("connection-table-columns", "not json".into(), &COLUMNS), "not json");
        assert_eq!(normalize("connection-table-columns", r#"{"x": 1}"#.into(), &COLUMNS), r#"{"x":1}"#);
        assert_eq!(normalize("table-grouping", r#"["host","bogus"]"#.into(), &COLUMNS), r#"["host"]"#);
        assert_eq!(
            normalize("connection-card-lines", r#"[["host","bogus"],[],["type","dl"]]"#.into(), &COLUMNS),
            r#"[["host"],[],["type","dl"]]"#
        );
        assert_eq!(
            normalize("connection-card-lines", r#"[["host"],"oops",[]]"#.into(), &COLUMNS),
            r#"[["host"],[]]"#
        );

        reset_skipped();
        let labels = r#"[
            {"key":"a","label":"A"},
            {"key":"b","label":"B","scope":null},
            {"key":"c","label":"C","scope":[]},
            {"key":"d","label":"D","scope":[""]},
            {"key":"","label":"E"},
            {"key":"f","label":""},
            {"label":"G"},
            "bad"
        ]"#;
        let (v, n) = import_value("source-ip-label-list", labels.into(), &COLUMNS);
        assert_eq!(serde_json::from_str::<V>(&v).unwrap(), json!([
            {"key": "a", "label": "A"},
            {"key": "b", "label": "B", "scope": null}
        ]));
        assert_eq!(n, 6);
        assert_eq!(skipped(), 0);
    }

    #[test]
    fn project_initial_keeps_existing_pack_fields_and_derives_values() {
        reset_skipped();
        set_unsafe(false);
        let mut m = Map::new();
        m.insert(C_KEY.into(), json!({
            "mode": "card", "small": false,
            "source_labels": [{"key": "a", "label": "A"}], "labels": {}
        }).to_string());
        m.insert(L_KEY.into(), json!({"labels": []}).to_string());
        m.insert(P_KEY.into(), json!({"language": "English"}).to_string());
        let changes = map(&[
            ("connection-display-style", "table"),
            ("connection-table-size", "small"),
            ("source-ip-label-list", r#"[{"key":"b","label":"B"}]"#),
            ("log-level", "debug"),
            ("language", "zh-CN"),
            ("auto-theme", "false"),
            ("default-theme", "dark"),
        ]);
        run_project(&mut m, &changes, true, true).unwrap();
        assert_eq!(skipped(), 0);
        let c = obj(&m, C_KEY);
        assert_eq!(c["mode"], json!("card"));
        assert_eq!(c["small"], json!(false));
        assert_eq!(c["source_labels"], json!([{"key": "a", "label": "A"}]));
        let l = obj(&m, L_KEY);
        assert_eq!(l["level"], json!("debug"));
        assert_eq!(l["labels"], json!([{"key": "a", "label": "A"}]));
        assert_eq!(l["density"], json!("large"));
        let p = obj(&m, P_KEY);
        assert_eq!(p["language"], json!("English"));
        assert_eq!(p["theme"], json!("Dark"));
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-display-style"], "table");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-table-size"], "small");
        assert_eq!(m["nodekeep-rust-b/proxies-v1/language"], "zh-CN");
    }

    #[test]
    fn project_initial_skips_unknown_values_but_still_writes_packs() {
        reset_skipped();
        let mut m = Map::new();
        let changes = map(&[
            ("connection-display-style", "bogus"),
            ("log-retention-limit", "-1"),
            ("auto-theme", "maybe"),
        ]);
        run_project(&mut m, &changes, true, true).unwrap();
        assert_eq!(skipped(), 3);
        assert_eq!(m.get(C_KEY).map(String::as_str), Some("{}"));
        assert_eq!(m.get(L_KEY).map(String::as_str), Some("{}"));
        assert_eq!(m.get(P_KEY).map(String::as_str), Some(r#"{"theme":"System"}"#));
        assert!(!m.contains_key("nodekeep-rust-b/proxies-v1/connection-display-style"));
    }

    #[test]
    fn project_non_initial_overwrites_and_rejects_errors() {
        reset_skipped();
        let mut m = Map::new();
        let changes = map(&[
            ("connection-display-style", "table"),
            ("quick-filter-enabled", "true"),
            ("source-ip-label-list", "[]"),
        ]);
        run_project(&mut m, &changes, false, true).unwrap();
        let c = obj(&m, C_KEY);
        assert_eq!(c["mode"], json!("table"));
        assert_eq!(c["quick"], json!(true));
        assert_eq!(c["source_labels"], json!([]));
        assert_eq!(obj(&m, L_KEY)["labels"], json!([]));
        assert_eq!(m["nodekeep-rust-b/proxies-v1/connection-display-style"], "table");

        let mut untouched = map(&[(C_KEY, "{}")]);
        assert!(run_project(&mut untouched, &map(&[("connection-display-style", "bad")]), false, true).is_err());
        assert_eq!(untouched.len(), 1);
        assert_eq!(untouched[C_KEY], "{}");

        let mut invalid_options = Map::new();
        let err = run_project(&mut invalid_options, &map(&[("connection-display-style", "card")]), true, false);
        assert!(err.is_err());
        assert!(!invalid_options.contains_key(C_KEY));
        assert!(!invalid_options.contains_key(P_KEY));
    }

    #[test]
    fn project_initial_keeps_existing_log_fields() {
        reset_skipped();
        let mut m = Map::new();
        m.insert(L_KEY.into(), json!({"level":"warn","enabled":true,"hide":"old","style":"card"}).to_string());
        let changes = map(&[
            ("log-level", "debug"),
            ("log-filter-enabled", "false"),
            ("log-filter-regex", "fresh"),
            ("log-display-style", "table"),
            ("log-retention-limit", "500"),
        ]);
        run_project(&mut m, &changes, true, true).unwrap();
        assert_eq!(skipped(), 0);
        let l = obj(&m, L_KEY);
        assert_eq!(l["level"], json!("warn"));
        assert_eq!(l["enabled"], json!(true));
        assert_eq!(l["hide"], json!("old"));
        assert_eq!(l["style"], json!("card"));
        assert_eq!(l["limit"].as_f64(), Some(500.0));
        for (k, v) in [("log-level", "debug"), ("log-filter-enabled", "false"),
                       ("log-filter-regex", "fresh"), ("log-display-style", "table"),
                       ("log-retention-limit", "500")] {
            assert_eq!(m[&slot(k)], v);
        }
    }

    #[test]
    fn inherit_beta_own_backend_list_does_not_split_legacy_channels() {
        let mut store = Store::new();
        store.insert("nodekeep-beta/setup/api-list".into(), json!([
            {"type": "clash", "uuid": "beta-parent", "protocol": "http", "host": "127.0.0.1",
             "port": "9090", "secondaryPath": "", "password": "parent-secret", "label": "Old",
             "singboxChannel": {"host": "127.0.0.1", "secret": "child-secret"}},
            {"type": "singbox", "uuid": "beta-direct", "protocol": "https", "host": "localhost",
             "port": "9090", "secondaryPath": "/api", "password": "beta-secret", "label": "Home"}
        ]).to_string());
        store.insert("nodekeep-beta/setup/active-uuid".into(), "beta-direct".into());
        let (out, skip, unsafe_) = run_inherit(&store, false);
        let m = out.unwrap();
        assert_eq!(skip, 1);
        assert!(!unsafe_);
        let p = obj(&m, P_KEY);
        assert_eq!(p["active_id"], json!("beta-direct"));
        assert_eq!(p["backends"], json!([
            {"id": "beta-direct", "endpoint": "https://localhost:9090/api", "label": "Home", "password": "beta-secret"}
        ]));
    }

    #[test]
    fn all_98_settings_migrate_and_import_with_expected_values() {
        const ALL_SETTINGS: [(&str, &str); 98] = [
            ("auto-connection-check", "true"),
            ("auto-disconnect-idle-udp", "true"),
            ("auto-disconnect-idle-udp-time", "300"),
            ("auto-import-settings", "false"),
            ("auto-ip-check", "true"),
            ("auto-theme", "false"),
            ("auto-upgrade", "false"),
            ("automatic-disconnection", "true"),
            ("blur-intensity", "10"),
            ("connection-card-group-key", "host"),
            ("connection-card-lines", r#"[["host"]]"#),
            ("connection-display-style", "card"),
            ("connection-history-auto-cleanup-interval", "1h"),
            ("connection-show-closed-only", "false"),
            ("connection-sort-direction", "asc"),
            ("connection-sort-type", "host"),
            ("connection-table-columns", r#"["host"]"#),
            ("connection-table-size", "small"),
            ("custom-background-image", "image.png"),
            ("custom-css", "body{}"),
            ("custom-themes", r#"[{"name":"custom"}]"#),
            ("dark-theme", "dark"),
            ("dashboard-transparent", "90"),
            ("default-theme", "light"),
            ("disable-proxies-page-text-select", "false"),
            ("disable-pull-to-refresh", "false"),
            ("disconnect-on-rule-disable", "false"),
            ("display-global-by-mode", "false"),
            ("display-latency-in-rule", "false"),
            ("display-now-node-in-rule", "false"),
            ("earth-ip-info-api", "ip.sb"),
            ("earth-projection", "3d"),
            ("earth-visual-mode", "flat"),
            ("emoji", "twemoji"),
            ("font", "MiSans"),
            ("geoip-asn-database-url", "https://example.com/asn.mmdb"),
            ("geoip-country-database-url", "https://example.com/country.mmdb"),
            ("geoip-info-api", "ipwho.is"),
            ("group-test-urls", r#"[{"name":"test","url":"https://example.com/204","uuid":"u1"}]"#),
            ("hidden-group-map", r#"{"group-a":true}"#),
            ("hidden-settings-items", r#"{"generalSettings":true}"#),
            ("hide-unavailable-proxies", "false"),
            ("icon-reflect-list", r#"[{"icon":"star","name":"icon","uuid":"i1"}]"#),
            ("import-settings-url", "https://example.com/settings.json"),
            ("independent-latency-test", "false"),
            ("ip-check-primary-api", "ip.sb"),
            ("ip-check-secondary-api", "ipapi.is"),
            ("ipv6-test", "false"),
            ("is-sidebar-collapsed", "false"),
            ("keyboard-shortcuts", r#"{"search":"Ctrl+K"}"#),
            ("language", "en-US"),
            ("log-display-style", "card"),
            ("log-filter-enabled", "true"),
            ("log-filter-regex", "secret"),
            ("log-level", "warn"),
            ("log-retention-limit", "1000"),
            ("logs-table-sorting", r#"[{"desc":true,"id":"time"}]"#),
            ("low-latency", "400"),
            ("manage-hidden-group-mode", "false"),
            ("medium-latency", "800"),
            ("min-proxy-card-width", "145"),
            ("number-of-charts-in-sidebar", "2"),
            ("overview-card-order", r#"[{"card":"ChartsCard","visible":true}]"#),
            ("proxy-card-size", "large"),
            ("proxy-chain-direction", "normal"),
            ("proxy-folder-mode-setting", "auto"),
            ("proxy-folders", r#"{"folder-a":["node-a"]}"#),
            ("proxy-group-icon-margin", "6"),
            ("proxy-group-icon-size", "24"),
            ("proxy-preview-type", "auto"),
            ("proxy-search-mode", "global"),
            ("proxy-sort-type", "defaultsort"),
            ("quick-filter-enabled", "true"),
            ("quick-filter-regex", "direct|dns-out"),
            ("resolve-client-hostname", "false"),
            ("rule-display-style", "card"),
            ("scroll-animation-effect", "true"),
            ("search-hidden-columns", "false"),
            ("settings-menu-order", r#"["generalSettings"]"#),
            ("show-full-proxy-chain", "true"),
            ("show-selected-for-now-node", "true"),
            ("show-statistics-when-sidebar-collapsed", "true"),
            ("source-ip-label-list", r#"[{"key":"10.0.0.1","label":"Office"}]"#),
            ("speedtest-mode", "dashboard"),
            ("speedtest-timeout", "5000"),
            ("speedtest-url", "https://example.com/speed"),
            ("split-overview-page", "false"),
            ("swipe-in-pages", "false"),
            ("swipe-in-tabs", "false"),
            ("table-column-pinning", r#"{"left":["host"],"right":[]}"#),
            ("table-column-width", r#"{"host":100}"#),
            ("table-expanded", r#"{"host:example.com":true}"#),
            ("table-grouping", r#"["type"]"#),
            ("table-sorting", r#"[{"desc":true,"id":"connectTime"}]"#),
            ("table-width-mode", "auto"),
            ("topology-apply-connection-filter", "true"),
            ("truncate-proxy-name", "true"),
            ("two-columns", "true"),
        ];
        assert_eq!(ALL_SETTINGS.len(), 98);
        let mut names = ALL_SETTINGS.iter().map(|(k, _)| *k).collect::<Vec<_>>();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 98);

        let mut store = Store::new();
        for (name, value) in ALL_SETTINGS {
            store.insert(format!("config/{name}"), value.to_owned());
        }
        let (out, skip, unsafe_) = run_inherit(&store, false);
        let upgraded = out.unwrap();
        assert_eq!(skip, 0);
        assert!(!unsafe_);
        assert_eq!(obj(&upgraded, C_KEY)["hidden"], json!(false), "search-hidden-columns maps to hidden");
        assert_eq!(obj(&upgraded, C_KEY)["full"], json!(true), "show-full-proxy-chain maps to full");
        assert_eq!(upgraded.get("nodekeep-rust-b/config/split-overview-page").map(String::as_str), Some("false"), "split-overview-page stays in config");
        for (name, value) in ALL_SETTINGS {
            assert_eq!(upgraded.get(&slot(name)).map(String::as_str), Some(value), "slot {name}");
        }
        let slot_count = upgraded.keys().filter(|k| {
            k.starts_with("nodekeep-rust-b/proxies-v1/")
                || k.as_str() == "nodekeep-rust-b/config/is-sidebar-collapsed"
                || k.as_str() == "nodekeep-rust-b/config/split-overview-page"
        }).count();
        assert_eq!(slot_count, 98);

        let doc: Map = ALL_SETTINGS.into_iter().map(|(name, value)| (format!("config/{name}"), value.to_owned())).collect();
        let text = serde_json::to_string(&doc).unwrap();
        let url_ok = |u: &str| u.starts_with("http://") || u.starts_with("https://");
        let p = crate::transfer_core::prepare_import(&Map::new(), &text, "import-file", &url_ok, &COLUMNS, P_KEY)
            .unwrap().unwrap();
        assert_eq!(p.skipped, 0);
        assert_eq!(p.delta.len(), 98);
        for (name, value) in ALL_SETTINGS {
            assert_eq!(p.delta.get(name).map(String::as_str), Some(value), "delta {name}");
        }
        reset_skipped();
        let mut imported = Map::new();
        run_project(&mut imported, &p.delta, false, true).unwrap();
        for (name, value) in ALL_SETTINGS {
            assert_eq!(imported.get(&slot(name)).map(String::as_str), Some(value), "imported slot {name}");
        }
        assert_eq!(obj(&imported, C_KEY), obj(&upgraded, C_KEY));
        assert_eq!(obj(&imported, L_KEY), obj(&upgraded, L_KEY));

        for (name, value) in [
            ("log-retention-limit", "not-a-number"),
            ("connection-table-columns", r#"{"host":true}"#),
            ("proxy-folders", "[]"),
        ] {
            let mut bad = Store::new();
            bad.insert(format!("config/{name}"), value.to_owned());
            let (out, skip, unsafe_) = run_inherit(&bad, false);
            let m = out.unwrap();
            assert_eq!(skip, 1, "upgrade {name}");
            assert!(!unsafe_);
            assert!(!m.contains_key(&slot(name)), "upgrade slot {name}");
            let bad_doc: Map = [(format!("config/{name}"), value.to_owned())].into_iter().collect();
            let bad_text = serde_json::to_string(&bad_doc).unwrap();
            let err = crate::transfer_core::prepare_import(&Map::new(), &bad_text, "import-file", &url_ok, &COLUMNS, P_KEY)
                .unwrap_err();
            assert_eq!(err, crate::transfer_core::ImportError::Key(name.into()), "import {name}");
        }
    }
}
