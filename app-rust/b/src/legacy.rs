// Read-only compatibility for the two released localStorage layouts.
use serde_json::{Value, json};

pub fn read(
    get: impl Fn(&str) -> Result<Option<String>, ()>,
    stable: bool,
    key: &str,
) -> Result<Option<String>, ()> {
    match get(&format!("nodekeep-beta/{key}"))? {
        None if stable && !key.starts_with("cache/") => get(key),
        own => Ok(own),
    }
}

// v3.32.5 also splits legacy singboxChannel records on startup. Only take
// credentials from that channel, never the parent Clash/DAE credential.
// Its generated identity must not activate the parent's selected UUID.
pub fn channels(list: &[Value]) -> Vec<Value> {
    let mut extra = Vec::new();
    for (i, parent) in list.iter().enumerate() {
        let channel = &parent["singboxChannel"];
        let Some(host) = channel["host"].as_str().filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        let default = |field: &str, fallback: &str| match &channel[field] {
            Value::Null => json!(fallback),
            Value::String(s) if s.is_empty() => json!(fallback),
            v => v.clone(),
        };
        let id = format!("legacy-channel-{i}");
        if list.iter().any(|item| item["uuid"] == id) {
            continue;
        }
        let label = parent["label"].as_str().filter(|v| {
            !v.is_empty() && !["password", "secret"].iter().any(|key| {
                parent[key].as_str().is_some_and(|secret| !secret.is_empty() && v.contains(secret))
            })
        });
        extra.push(json!({
            "type":"singbox", "uuid":id, "host":host,
            "protocol":default("protocol","http"), "port":default("port","9090"),
            "secondaryPath":"", "password":default("secret",""),
            "label":label.map(|v|format!("{v} (sing-box)"))
        }));
    }
    extra
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beta_precedence_reset_and_direct_stable_read() {
        for key in ["config/language", "setup/api-list", "setup/active-uuid"] {
            let stable = |k: &str| Ok((k == key).then(|| " legacy ".to_owned()));
            assert!(read(stable, true, key).unwrap().as_deref() == Some(" legacy "));
            assert!(read(stable, false, key).unwrap().is_none());
            let both = |k: &str| Ok(Some(if k == key { "old" } else { "" }.to_owned()));
            assert!(read(both, true, key).unwrap().as_deref() == Some(""));
        }
        assert!(read(|k| Ok((k == "cache/x").then(String::new)), true, "cache/x").unwrap().is_none());
    }

    #[test]
    fn channel_is_separate_and_old_bytes_are_untouched() {
        let old = json!([{"type":"clash","uuid":"parent","password":"test-parent","label":"test-parent",
            "singboxChannel":{"host":"localhost","secret":" test-channel "}},
            {"type":"singbox","uuid":"direct","password":"test-direct"}]);
        let before = old.to_string();
        let rows = channels(old.as_array().unwrap());
        assert_eq!(rows.len(), 1);
        assert!(rows[0]["label"].is_null());
        assert!(rows[0]["password"] == " test-channel ");
        assert!(rows[0]["uuid"] != "parent" && rows[0]["port"] == "9090");
        assert!(old.to_string() == before);
        assert!(channels(&[json!({"type":"dae","password":"test-only"})]).is_empty());
    }
}
