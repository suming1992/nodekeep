// Stored settings samples copied in shape from the released versions.
// Source commits and exact file lines are recorded in
// /Users/apple/nodekeep-verify/248/dev/commit1/sources/ and commit1/expectations.md.
use serde_json::json;
use std::collections::BTreeMap;

pub type Store = BTreeMap<String, String>;

// Copied from app-rust/b/src/connection_fields.rs:4-5 (KEYS). The module is
// compiled only for wasm32, so host tests pass the same value explicitly.
pub const COLUMNS: [&str; 20] = [
    "close", "host", "type", "rule", "chains", "dl", "ul", "download", "upload", "time",
    "outbound", "process", "source", "port", "sniff", "destination", "geo", "addressType",
    "remote", "user",
];

pub const P_KEY: &str = "nodekeep-rust-b/preferences-v1";
pub const C_KEY: &str = "nodekeep-rust-b/connections-v1";
pub const L_KEY: &str = "nodekeep-rust-b/logs-v1";
pub const SNAP_KEY: &str = "nodekeep-rust-b/settings-v2";
pub const MARK_KEY: &str = "nodekeep-rust-b/traffic-order-v1";

pub const OLD_COLUMNS: [&str; 10] = [
    "close", "host", "type", "rule", "chains", "dlSpeed", "ulSpeed", "dl", "ul", "connectTime",
];
pub const NEW_COLUMNS: [&str; 10] = [
    "close", "host", "type", "rule", "chains", "ulSpeed", "dlSpeed", "ul", "dl", "connectTime",
];
pub const OLD_LINES: [&[&str]; 3] = [
    &["host", "connectTime"],
    &["type", "dl", "ul"],
    &["chains", "dlSpeed", "close"],
];
pub const NEW_LINES: [&[&str]; 3] = [
    &["host", "connectTime"],
    &["type", "ul", "dl"],
    &["chains", "dlSpeed", "close"],
];
// Internal (Rust) defaults of v4.0.0-v4.0.2 and v4.0.3+ respectively.
pub const OLD_INTERNAL_COLUMNS: [&str; 10] = [
    "close", "host", "type", "rule", "chains", "dl", "ul", "download", "upload", "time",
];
pub const NEW_INTERNAL_COLUMNS: [&str; 10] = [
    "close", "host", "type", "rule", "chains", "ul", "dl", "upload", "download", "time",
];
pub const OLD_INTERNAL_LINES: [&[&str]; 3] = [
    &["host", "time"],
    &["type", "download", "upload"],
    &["chains", "dl", "close"],
];
pub const NEW_INTERNAL_LINES: [&[&str]; 3] = [
    &["host", "time"],
    &["type", "upload", "download"],
    &["chains", "dl", "close"],
];

fn put(store: &mut Store, key: &str, value: String) {
    store.insert(key.into(), value);
}

// v3.32.5 (Vue), commit 4dd80008: bare localStorage keys, written by
// src/composables/use-storage.ts (localStorage) and src/store/settings.ts.
pub fn vue_v3_32_5() -> Store {
    let mut s = Store::new();
    put(&mut s, "config/language", "zh-CN".into());
    put(&mut s, "config/default-theme", "dark".into());
    put(&mut s, "config/dark-theme", "dark".into());
    put(&mut s, "config/auto-theme", "false".into());
    put(&mut s, "config/connection-display-style", "card".into());
    put(&mut s, "config/connection-table-size", "small".into());
    put(&mut s, "config/proxy-chain-direction", "reverse".into());
    put(&mut s, "config/connection-table-columns", json!(OLD_COLUMNS).to_string());
    put(&mut s, "config/connection-card-lines", json!(OLD_LINES).to_string());
    put(&mut s, "config/table-column-width", json!({
        "close": 50, "host": 320, "chains": 320, "rule": 200, "dl": 80,
        "dlSpeed": 80, "ul": 80, "ulSpeed": 80, "outbound": 80, "type": 150,
        "process": 150, "sourceIP": 150, "sourcePort": 100, "sniffHost": 200,
        "destination": 150, "geoip": 200, "connectTime": 100
    }).to_string());
    put(&mut s, "config/table-column-pinning", json!({"left": ["host"], "right": ["close"]}).to_string());
    put(&mut s, "config/table-sorting", json!([{"id": "time", "desc": true}]).to_string());
    put(&mut s, "config/table-grouping", json!(["type"]).to_string());
    put(&mut s, "config/table-expanded", json!({"host:example.com": true}).to_string());
    put(&mut s, "config/source-ip-label-list", json!([
        {"key": "192.168.1.10", "label": "Home", "id": "l1", "scope": ["u-vue-1"]}
    ]).to_string());
    put(&mut s, "config/geoip-info-api", "ipwho.is".into());
    put(&mut s, "config/earth-ip-info-api", "ipip.net".into());
    put(&mut s, "config/log-retention-limit", "1000".into());
    put(&mut s, "config/log-filter-regex", "secret".into());
    put(&mut s, "config/logs-table-sorting", json!([{"id": "time", "desc": true}]).to_string());
    put(&mut s, "config/scroll-animation-effect", "true".into());
    put(&mut s, "config/auto-import-settings", "false".into());
    put(&mut s, "config/import-settings-url", "./zashboard-settings.json".into());
    put(&mut s, "cache/connection-search-history", json!(["example.com"]).to_string());
    put(&mut s, "cache/log-search-history", json!(["timeout"]).to_string());
    put(&mut s, "cache/ipv6-map", json!({"example.com": true}).to_string());
    put(&mut s, "setup/api-list", json!([
        {"type": "singbox", "protocol": "http", "host": "127.0.0.1", "port": "9090",
         "secondaryPath": "", "password": "test-pass", "uuid": "u-vue-1", "label": "Local"}
    ]).to_string());
    put(&mut s, "setup/active-uuid", "u-vue-1".into());
    s
}

// Older Vue storage that still has the misspelled names. Sources:
// e974d50f src/store/settings.ts:106 (show-seleted-for-now-node),
// 0e19b2dd src/store/settings.ts:50-51 (use-connecticon-card,
// connecticon-table-size), a27ec0bc src/store/config.ts:44,
// 4efd2746 src/store/settings.ts:239 (earth-origin-source), and
// 4dd80008 src/store/setup.ts:16-40 (singboxChannel inside a Clash entry).
pub fn vue_typos() -> Store {
    let mut s = Store::new();
    put(&mut s, "config/language", "zh-CN".into());
    put(&mut s, "config/show-seleted-for-now-node", "true".into());
    put(&mut s, "config/use-connecticon-card", "true".into());
    put(&mut s, "config/connecticon-table-size", "small".into());
    put(&mut s, "config/earth-origin-source", "global".into());
    put(&mut s, "config/geoip-info-api", "ipapi.is".into());
    put(&mut s, "config/connection-table-columns", json!(OLD_COLUMNS).to_string());
    put(&mut s, "config/connection-card-lines", json!(OLD_LINES).to_string());
    put(&mut s, "config/ipv6-map", json!({"legacy.example": true}).to_string());
    put(&mut s, "config/collapse-group-map", json!({"group-a": true}).to_string());
    put(&mut s, "config/log-search-history", json!(["old-search"]).to_string());
    put(&mut s, "setup/api-list", json!([
        {"type": "clash", "uuid": "parent-1", "protocol": "http", "host": "127.0.0.1",
         "port": "9090", "secondaryPath": "", "password": "parent-secret", "label": "Old",
         "singboxChannel": {"host": "127.0.0.1", "secret": "child-secret"}},
        {"type": "singbox", "uuid": "direct-1", "protocol": "http", "host": "localhost",
         "port": "9090", "secondaryPath": "/api", "password": "direct-secret", "label": "Direct"}
    ]).to_string());
    put(&mut s, "setup/active-uuid", "direct-1".into());
    s
}

// beta.14 (commit 79e63b68): nodekeep-beta/ prefix from
// src/helper/beta-storage.ts:1-24, with older stable bare values left behind.
pub fn beta_14() -> Store {
    let mut s = Store::new();
    put(&mut s, "nodekeep-beta/config/language", "en-US".into());
    put(&mut s, "nodekeep-beta/config/default-theme", "light".into());
    put(&mut s, "nodekeep-beta/config/auto-theme", "true".into());
    put(&mut s, "nodekeep-beta/config/connection-display-style", "table".into());
    put(&mut s, "nodekeep-beta/config/connection-table-size", "large".into());
    put(&mut s, "nodekeep-beta/config/connection-table-columns", json!(OLD_COLUMNS).to_string());
    put(&mut s, "nodekeep-beta/config/connection-card-lines", json!(OLD_LINES).to_string());
    put(&mut s, "nodekeep-beta/config/source-ip-label-list", json!([
        {"key": "10.0.0.0/8", "label": "LAN", "id": "l2"}
    ]).to_string());
    put(&mut s, "nodekeep-beta/config/geoip-info-api", "ipwho.is".into());
    put(&mut s, "nodekeep-beta/config/earth-ip-info-api", "ipip.net".into());
    put(&mut s, "nodekeep-beta/config/log-retention-limit", "500".into());
    put(&mut s, "nodekeep-beta/config/log-filter-regex", "beta-secret".into());
    put(&mut s, "nodekeep-beta/cache/connection-search-history", json!(["beta.example"]).to_string());
    put(&mut s, "nodekeep-beta/cache/log-search-history", json!(["warn"]).to_string());
    put(&mut s, "nodekeep-beta/cache/ipv6-map", json!({"beta.example": true}).to_string());
    put(&mut s, "nodekeep-beta/setup/api-list", json!([
        {"type": "singbox", "protocol": "https", "host": "localhost", "port": "9090",
         "secondaryPath": "/api", "password": "beta-secret", "uuid": "beta-b1", "label": "Home"}
    ]).to_string());
    put(&mut s, "nodekeep-beta/setup/active-uuid", "beta-b1".into());
    // Older stable v3.32.5 values still in the same origin.
    put(&mut s, "config/language", "zh-CN".into());
    put(&mut s, "config/connection-display-style", "card".into());
    put(&mut s, "setup/api-list", json!([
        {"type": "singbox", "protocol": "http", "host": "127.0.0.1", "port": "9090",
         "secondaryPath": "", "password": "test-pass", "uuid": "u-vue-1", "label": "Local"}
    ]).to_string());
    put(&mut s, "setup/active-uuid", "u-vue-1".into());
    s
}

// Rust v4.0.0-v4.0.5 snapshots. The schema is taken from each release commit:
// v4.0.0 9a8c6585, v4.0.1 5960c108, v4.0.2 81d7d24c,
// v4.0.3 be099545, v4.0.4 fb05a5c2, v4.0.5 632e400d.
// v4.0.0-v4.0.2 have no traffic marker and their default column order was
// dl/ul; v4.0.3+ write the marker and upload-first defaults.
pub fn rust_map(version: &str) -> Store {
    let old = matches!(version, "4.0.0" | "4.0.1" | "4.0.2");
    let (columns, lines, marker) = if old {
        (json!(OLD_INTERNAL_COLUMNS), json!(OLD_INTERNAL_LINES), None)
    } else {
        (json!(NEW_INTERNAL_COLUMNS), json!(NEW_INTERNAL_LINES), Some("1"))
    };
    let (lang, theme, slot_lang, slot_theme, limit) = match version {
        "4.0.0" => ("English", "System", "en-US", "light", 1000.0),
        "4.0.1" => ("Chinese", "Light", "zh-CN", "light", 800.0),
        "4.0.2" => ("Chinese", "Dark", "zh-CN", "dark", 1000.0),
        "4.0.3" => ("Chinese", "Dark", "zh-CN", "dark", 1200.0),
        "4.0.4" => ("English", "System", "en-US", "light", 0.0),
        "4.0.5" => ("Chinese", "Light", "zh-CN", "light", 500.0),
        _ => panic!("unknown release"),
    };
    let prefs = json!({
        "language": lang,
        "theme": theme,
        "backends": [{"id": format!("b-{version}"), "endpoint": "http://127.0.0.1:9090",
                      "label": "Local", "password": "test-pass"}],
        "active_id": format!("b-{version}"),
        "imported": true,
        "backends_imported": true
    });
    let conns = json!({
        "mode": "card", "closed_only": false, "quick": false,
        "exclude": "direct|dns-out", "hidden": false,
        "source_labels": [{"key": "192.168.1.10", "label": "Home"}],
        "labels": {}, "history": ["example.com"], "full": true, "reverse": true,
        "columns": columns, "widths": {"close": 50}, "pinned": {"host": "left"},
        "manual": false, "small": true, "sorts": [{"id": "time", "desc": true}],
        "groups": ["type"], "expanded": ["/type:6:direct"], "lines": lines,
        "card_group": "", "sort": "host", "desc": false
    });
    let logs = json!({
        "level": "warn", "hide": "secret", "enabled": true, "limit": limit,
        "style": "table", "sorting": [{"id": "time", "desc": true}],
        "labels": [{"key": "192.168.1.10", "label": "Home"}],
        "density": "small", "animation": true, "history": ["timeout"], "imported": true
    });
    let mut m = Store::new();
    put(&mut m, P_KEY, prefs.to_string());
    put(&mut m, C_KEY, conns.to_string());
    put(&mut m, L_KEY, logs.to_string());
    if let Some(mark) = marker {
        put(&mut m, MARK_KEY, mark.into());
    }
    put(&mut m, "nodekeep-rust-b/proxies-v1/language", slot_lang.into());
    put(&mut m, "nodekeep-rust-b/proxies-v1/auto-theme", (theme == "System").to_string());
    put(&mut m, "nodekeep-rust-b/proxies-v1/default-theme", slot_theme.into());
    put(&mut m, "nodekeep-rust-b/proxies-v1/connection-display-style", "card".into());
    put(&mut m, "nodekeep-rust-b/proxies-v1/connection-table-size", "small".into());
    put(&mut m, "nodekeep-rust-b/proxies-v1/proxy-chain-direction", "reverse".into());
    put(&mut m, "nodekeep-rust-b/proxies-v1/geoip-info-api", "ipwho.is".into());
    put(&mut m, "nodekeep-rust-b/proxies-v1/ip-check-secondary-api", "ipwho.is".into());
    put(&mut m, "nodekeep-rust-b/proxies-v1/earth-ip-info-api", "ipip.net".into());
    put(&mut m, "nodekeep-rust-b/proxies-v1/source-ip-label-list", json!([
        {"key": "192.168.1.10", "label": "Home"}
    ]).to_string());
    put(&mut m, "nodekeep-rust-b/proxies-v1/table-column-pinning", json!({"left": ["host"], "right": []}).to_string());
    put(&mut m, "nodekeep-rust-b/proxies-v1/logs-table-sorting", json!([{"id": "time", "desc": true}]).to_string());
    put(&mut m, "nodekeep-rust-b/config/is-sidebar-collapsed", "true".into());
    m
}

pub fn rust_storage(version: &str) -> Store {
    let mut s = Store::new();
    put(&mut s, SNAP_KEY, serde_json::to_string(&rust_map(version)).unwrap());
    s
}
