// Pure settings export/import rules shared by the browser glue and host tests.
use crate::migration_core::{self as migration, Map};
use serde_json::{Value as V, json};

pub const URL:&str="import-settings-url";
#[cfg_attr(test, allow(dead_code))]
pub const AUTO:&str="auto-import-settings";
#[cfg_attr(test, allow(dead_code))]
pub const DEFAULT:&str="./zashboard-settings.json";
pub const SKIP:&str="skip-confirm";
pub const LIMIT:usize=8*1024*1024;
pub const HASH:&str="auto-import-settings-hash";

pub fn within_limit(bytes:usize)->bool{bytes<=LIMIT}

fn digest(data:&Map)->String{
    let mut hash=0i32;
    for (i,(k,v)) in data.iter().enumerate(){
        for c in [if i==0{""}else{"|"},k,":",v].into_iter().flat_map(str::encode_utf16){
            hash=hash.wrapping_mul(31).wrapping_add(c as i32)
        }
    }
    format!("{:08x}",hash.unsigned_abs())
}
fn comparable(k:&str,v:&str,columns:&[&str])->Option<V>{
    match k{
        "language"=>Some(json!(v.starts_with("zh"))),
        "source-ip-label-list"=>Some(json!(serde_json::from_str::<Vec<crate::log_settings::Label>>(v).ok()?)),
        _=>migration::decode(k,v,columns)
    }
}
fn encode(field:&str,v:&V)->String{
    let key=|v:&V|migration::id(v.as_str().unwrap_or(""),true).to_string();
    let convert=|a:&V|a.as_array().into_iter().flatten().map(key).collect::<Vec<_>>();
    match field{
        "desc"|"manual"|"small"|"reverse"=>{
            let (a,b)=match field{"desc"=>("desc","asc"),"manual"=>("manual","auto"),"small"=>("small","large"),_=>("reverse","normal")};
            (if v==true{a}else{b}).into()
        },
        "columns"|"groups"=>json!(convert(v)).to_string(),
        "lines"=>json!(v.as_array().into_iter().flatten().map(convert).collect::<Vec<_>>()).to_string(),
        "card_group"=>if v==""{"null".into()}else{key(v)},
        "sort"=>match v.as_str(){Some("geo"|"geoip")=>"host".into(),Some("dl")=>"downloadSpeed".into(),Some("ul")=>"uploadSpeed".into(),Some("download"|"upload")=>v.as_str().unwrap().into(),_=>key(v)},
        "sorts"=>{let mut a=v.clone();for item in a.as_array_mut().into_iter().flatten(){item["id"]=json!(key(&item["id"]))}a.to_string()},
        "pinned"|"widths"=>{
            let mut o=if field=="pinned"{json!({"left":[],"right":[]})}else{json!({})};
            for (k,n) in v.as_object().into_iter().flatten(){
                if field=="widths"{o[migration::id(k,true)]=n.clone()}
                else if let Some(side @ ("left"|"right"))=n.as_str(){o[side].as_array_mut().unwrap().push(json!(migration::id(k,true)))}
            }o.to_string()
        },
        "expanded"=>{let mut out=json!({});for path in v.as_array().into_iter().flatten().filter_map(V::as_str){
            let mut parts=Vec::new();
            let mut rest=path;
            while let Some(tmp)=rest.strip_prefix('/')&&let Some((k,tmp))=tmp.split_once(':')&&let Some((n,tmp))=tmp.split_once(':')&&let Ok(n)=n.parse::<usize>()&&let Some((name,tail))=tmp.split_at_checked(n){
                parts.push(format!("{}:{name}",migration::id(k,true)));rest=tail
            }
            if rest.is_empty()&&!parts.is_empty(){out[parts.join(">")]=json!(true)}
        }out.to_string()},
        _=>v.as_str().map(str::to_owned).unwrap_or_else(||v.to_string())
    }
}
pub fn export(m:&Map,p_key:&str)->Result<Map,()>{
    let mut data=Map::new();
    for k in migration::keys(){if let Some(v)=m.get(&migration::slot(k)){data.insert(k.into(),v.clone());}}
    for (pack,fields) in [(migration::C,migration::CN),(migration::L,migration::LOG)]{
        let obj=migration::object(m,pack)?;
        for &(k,f) in fields{if !obj[f].is_null(){data.insert(k.into(),encode(f,&obj[f]));}}
    }
    let p=migration::object(m,p_key)?;
    if let Some(lang)=p["language"].as_str(){data.insert("language".into(),if lang=="Chinese"{"zh-CN"}else{"en-US"}.into());}
    if let Some(theme)=p["theme"].as_str(){
        data.insert("auto-theme".into(),(theme=="System").to_string());
        if theme!="System"&&!data.contains_key("default-theme"){data.insert("default-theme".into(),theme.to_lowercase());}
    }
    Ok(data)
}
pub fn export_document(m:&Map,p_key:&str)->Result<Map,()>{
    Ok(export(m,p_key)?.into_iter().map(|(k,v)|(format!("config/{k}"),v)).collect())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    Silent,
    Key(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared {
    pub hash: String,
    pub delta: Map,
    pub skipped: usize,
    pub sensitive: bool,
    pub ask: bool,
}

pub fn prepare_import(
    m:&Map,
    text:&str,
    name:&str,
    url_ok:&dyn Fn(&str)->bool,
    columns:&[&str],
    p_key:&str,
)->Result<Option<Prepared>,ImportError>{
    let remote=name!="import-file";
    if !within_limit(text.len()){return Err(ImportError::Silent)}
    let raw=serde_json::from_str::<V>(text).map_err(|_|ImportError::Silent)?;
    let V::Object(entries)=raw else{return Err(ImportError::Silent)};
    let mut data=Map::new();
    for (key,value) in entries{
        let V::String(value)=value else{return Err(ImportError::Key(key.strip_prefix("config/").unwrap_or("").into()))};
        data.insert(key,value);
    }
    let hash=digest(&data);
    if name=="auto-url"&&m.get(HASH)==Some(&hash){return Ok(None)}
    let current=export(m,p_key).map_err(|_|ImportError::Silent)?;
    let mut delta=Map::new();
    let mut skipped=0usize;
    for rule in migration::RENAMES.iter().filter(|rule| !rule.keep_source) {
        for old in rule.from {
            let Some(v)=data.remove(&format!("config/{old}")) else{continue};
            let key=format!("config/{}",rule.to);
            if data.contains_key(&key){continue}
            let Some(value)=migration::rename_value(rule,&v) else{
                match rule.kind{
                    migration::RenameKind::EarthSource=>{skipped+=1;continue}
                    _=>return Err(ImportError::Key(rule.to.into())),
                }
            };
            data.insert(key,value);
        }
    }
    for rule in migration::RENAMES.iter().filter(|rule| rule.keep_source) {
        if current.contains_key(rule.to){continue}
        for old in rule.from {
            let Some(v)=data.get(&format!("config/{old}")).cloned() else{continue};
            if migration::rename_value(rule,&v).is_some(){
                data.entry(format!("config/{}",rule.to)).or_insert(v);
            }
        }
    }
    for (key,v) in data{
        let raw=key.strip_prefix("config/").ok_or(ImportError::Silent)?;
        if matches!(raw,"css-enabled"|SKIP|HASH|"__proto__"|"constructor"|"")||raw.contains('/'){return Err(ImportError::Silent)}
        let Some(k)=migration::keys().find(|a|*a==raw)else{skipped+=1;continue};
        if remote&&k==URL&&v.is_empty(){continue}
        let (v,count)=migration::import_value(k,crate::traffic_order::imported(k,v),columns);
        skipped+=count;
        if k=="table-expanded"&&matches!(v.as_str(),"true"|"false"){skipped+=1;continue}
        let Some(value)=comparable(k,&v,columns)else{
            if k=="table-expanded"{skipped+=1;continue}
            return Err(ImportError::Key(k.into()))
        };
        if matches!(k,URL|"geoip-country-database-url"|"geoip-asn-database-url"|"speedtest-url")&&!v.is_empty(){
            if !url_ok(&v){return Err(ImportError::Key(k.into()))}
        }
        if k=="group-test-urls"{
            for row in value.as_array().into_iter().flatten(){
                let Some(url)=row["url"].as_str() else{return Err(ImportError::Key(k.into()))};
                if !url_ok(url){return Err(ImportError::Key(k.into()))}
            }
        }
        if current.get(k).and_then(|old|comparable(k,old,columns)).as_ref()!=Some(&value){delta.insert(k.into(),v);}
    }
    let sensitive=delta.keys().any(|k|matches!(k.as_str(),"automatic-disconnection"|"custom-css"|URL|"disconnect-on-rule-disable"|"auto-import-settings"|"auto-ip-check"|"auto-connection-check"|"custom-background-image"|"icon-reflect-list"|"geoip-country-database-url"|"geoip-asn-database-url"|"geoip-info-api"|"earth-ip-info-api"|"ip-check-primary-api"|"ip-check-secondary-api"|"speedtest-url"|"group-test-urls"|"custom-themes"));
    let ask=!remote||sensitive||m.get(&migration::slot(SKIP)).map(String::as_str)!=Some("true");
    Ok(Some(Prepared{hash,delta,skipped,sensitive,ask}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_fixtures::*;
    use serde_json::json;

    fn map(pairs: &[(&str, &str)]) -> Map {
        pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()
    }

    fn parse(text: &str) -> V {
        serde_json::from_str(text).unwrap()
    }

    fn prep(m: &Map, text: &str, name: &str) -> Result<Option<Prepared>, ImportError> {
        let url_ok = |u: &str| u.starts_with("http://") || u.starts_with("https://");
        prepare_import(m, text, name, &url_ok, &COLUMNS, P_KEY)
    }

    fn file_text(pairs: &[(&str, &str)]) -> String {
        serde_json::to_string(&map(pairs)).unwrap()
    }

    fn export_text(m: &Map) -> String {
        serde_json::to_string(&export_document(m, P_KEY).unwrap()).unwrap()
    }

    fn apply_delta(m: &mut Map, delta: &Map) -> Result<(), ()> {
        let valid = |c: &V| c.is_object();
        let labels = |_: &V| Ok(json!(null));
        migration::project_core(m, delta, false, P_KEY, &COLUMNS, &valid, &labels)
    }

    #[test]
    fn export_encodes_setting_fields_and_derived_language_theme() {
        let m = rust_map("4.0.3");
        let doc = export(&m, P_KEY).unwrap();
        assert_eq!(doc["language"], "zh-CN");
        assert_eq!(doc["auto-theme"], "false");
        assert_eq!(doc["default-theme"], "dark");
        assert_eq!(doc["connection-display-style"], "card");
        assert_eq!(doc["connection-table-size"], "small");
        assert_eq!(doc["proxy-chain-direction"], "reverse");
        assert_eq!(parse(&doc["connection-table-columns"]), json!(NEW_COLUMNS));
        assert_eq!(parse(&doc["connection-card-lines"]), json!(NEW_LINES));
        assert_eq!(parse(&doc["table-sorting"]), json!([{"id": "connectTime", "desc": true}]));
        assert_eq!(parse(&doc["table-grouping"]), json!(["type"]));
        assert_eq!(parse(&doc["table-expanded"]), json!({"type:direct": true}));
        assert_eq!(parse(&doc["table-column-width"]), json!({"close": 50}));
        assert_eq!(parse(&doc["table-column-pinning"]), json!({"left": ["host"], "right": []}));
        assert_eq!(parse(&doc["source-ip-label-list"]), json!([{"key": "192.168.1.10", "label": "Home"}]));
        assert_eq!(doc["connection-card-group-key"], "null");
        assert_eq!(doc["connection-sort-direction"], "asc");
        assert_eq!(doc["connection-sort-type"], "host");
        assert_eq!(doc["connection-show-closed-only"], "false");
        assert_eq!(doc["quick-filter-enabled"], "false");
        assert_eq!(doc["log-level"], "warn");
        assert_eq!(doc["log-filter-regex"], "secret");
        assert_eq!(doc["log-filter-enabled"], "true");
        assert_eq!(doc["log-retention-limit"], "1200.0");
        assert_eq!(doc["log-display-style"], "table");
        assert_eq!(parse(&doc["logs-table-sorting"]), json!([{"id": "time", "desc": true}]));
        assert_eq!(doc["scroll-animation-effect"], "true");
        assert_eq!(doc["is-sidebar-collapsed"], "true");
        assert_eq!(doc["geoip-info-api"], "ipwho.is");
        assert_eq!(doc["ip-check-secondary-api"], "ipwho.is");
        assert_eq!(doc["earth-ip-info-api"], "ipip.net");
        assert!(!doc.contains_key("history"));
        assert!(!doc.contains_key("labels"));
        assert!(!doc.contains_key("density"));

        let document = export_document(&m, P_KEY).unwrap();
        assert_eq!(document.len(), doc.len());
        assert!(document.keys().all(|k| k.starts_with("config/")));
        assert_eq!(document["config/language"], "zh-CN");
    }

    #[test]
    fn export_old_v4_defaults_use_legacy_column_names() {
        for version in ["4.0.0", "4.0.1", "4.0.2"] {
            let m = rust_map(version);
            let doc = export(&m, P_KEY).unwrap();
            assert_eq!(parse(&doc["connection-table-columns"]), json!(OLD_COLUMNS), "{version}");
            assert_eq!(parse(&doc["connection-card-lines"]), json!(OLD_LINES), "{version}");
        }
    }

    #[test]
    fn export_handles_bool_mappings_nested_paths_and_bad_packs() {
        let c = json!({
            "desc": true, "manual": true, "small": false, "reverse": false,
            "card_group": "dl", "sort": "geoip",
            "sorts": [{"id": "dl", "desc": false}],
            "expanded": ["/host:5:linux/type:6:direct"],
            "lines": [["host", "time"]]
        });
        let m = map(&[(P_KEY, "{}"), (C_KEY, &c.to_string())]);
        let doc = export(&m, P_KEY).unwrap();
        assert_eq!(doc["connection-sort-direction"], "desc");
        assert_eq!(doc["table-width-mode"], "manual");
        assert_eq!(doc["connection-table-size"], "large");
        assert_eq!(doc["proxy-chain-direction"], "normal");
        assert_eq!(doc["connection-card-group-key"], "dlSpeed");
        assert_eq!(doc["connection-sort-type"], "host");
        assert_eq!(parse(&doc["table-sorting"]), json!([{"id": "dlSpeed", "desc": false}]));
        assert_eq!(parse(&doc["table-expanded"]), json!({"host:linux>type:direct": true}));
        assert_eq!(parse(&doc["connection-card-lines"]), json!([["host", "connectTime"]]));

        assert_eq!(export(&Map::new(), P_KEY).unwrap(), Map::new());
        let mut bad_c = map(&[(P_KEY, "{}")]);
        bad_c.insert(C_KEY.into(), "bad".into());
        assert!(export(&bad_c, P_KEY).is_err());
        let mut bad_l = map(&[(P_KEY, "{}"), (C_KEY, "{}")]);
        bad_l.insert(L_KEY.into(), "[]".into());
        assert!(export(&bad_l, P_KEY).is_err());
        let bad_p = map(&[(P_KEY, "not json")]);
        assert!(export(&bad_p, P_KEY).is_err());
    }

    #[test]
    fn export_then_import_round_trips_current_format_and_reorders_old_defaults_once() {
        for version in ["4.0.3", "4.0.4", "4.0.5"] {
            let m = rust_map(version);
            let text = export_text(&m);
            let before = m.clone();
            let p = prep(&m, &text, "import-file").unwrap().unwrap();
            assert_eq!(m, before);
            assert!(p.delta.is_empty(), "{version}: {:?}", p.delta);
            assert_eq!(p.skipped, 0);
            assert!(!p.sensitive);
            assert!(p.ask);
            let mut fresh = Map::new();
            let fresh_prep = prep(&fresh, &text, "import-file").unwrap().unwrap();
            assert_eq!(fresh_prep.skipped, 0);
            apply_delta(&mut fresh, &fresh_prep.delta).unwrap();
            assert_eq!(export(&fresh, P_KEY).unwrap(), export(&m, P_KEY).unwrap(), "{version}");
        }
        for version in ["4.0.0", "4.0.1", "4.0.2"] {
            let m = rust_map(version);
            let text = export_text(&m);
            let p = prep(&m, &text, "import-file").unwrap().unwrap();
            assert_eq!(p.delta.keys().map(String::as_str).collect::<Vec<_>>(),
                       vec!["connection-card-lines", "connection-table-columns"], "{version}");
            assert_eq!(parse(&p.delta["connection-table-columns"]), json!(NEW_COLUMNS));
            assert_eq!(parse(&p.delta["connection-card-lines"]), json!(NEW_LINES));
            assert_eq!(p.skipped, 0);
            let mut next = m.clone();
            apply_delta(&mut next, &p.delta).unwrap();
            let mut expected = export(&m, P_KEY).unwrap();
            expected.insert("connection-table-columns".into(), json!(NEW_COLUMNS).to_string());
            expected.insert("connection-card-lines".into(), json!(NEW_LINES).to_string());
            assert_eq!(export(&next, P_KEY).unwrap(), expected, "{version}");
        }
        // Fresh import of the current-format document reproduces the export.
        let m = rust_map("4.0.4");
        let text = export_text(&m);
        let p = prep(&Map::new(), &text, "import-file").unwrap().unwrap();
        let mut fresh = Map::new();
        apply_delta(&mut fresh, &p.delta).unwrap();
        assert_eq!(export(&fresh, P_KEY).unwrap(), export(&m, P_KEY).unwrap());
    }

    #[test]
    fn import_old_names_convert_and_drop_themselves() {
        for (old, value, new, expected) in [
            ("config/use-connection-card", "true", "connection-display-style", "card"),
            ("config/use-connection-card", "false", "connection-display-style", "table"),
            ("config/use-connecticon-card", "true", "connection-display-style", "card"),
            ("config/connecticon-table-size", "small", "connection-table-size", "small"),
            ("config/show-seleted-for-now-node", "true", "show-selected-for-now-node", "true"),
            ("config/earth-origin-source", "china", "earth-ip-info-api", "ipip.net"),
            ("config/earth-origin-source", "global", "earth-ip-info-api", "ip.sb"),
        ] {
            let text = file_text(&[(old, value)]);
            let p = prep(&Map::new(), &text, "import-file").unwrap().unwrap();
            assert_eq!(p.delta.len(), 1, "{old}={value}");
            assert_eq!(p.delta[new], expected, "{old}={value}");
            assert_eq!(p.skipped, 0, "{old}={value}");
        }
        let bad = file_text(&[("config/use-connection-card", "yes")]);
        assert_eq!(prep(&Map::new(), &bad, "import-file").unwrap_err(),
                   ImportError::Key("connection-display-style".into()));
        let bad_size = file_text(&[("config/connecticon-table-size", "huge")]);
        assert_eq!(prep(&Map::new(), &bad_size, "import-file").unwrap_err(),
                   ImportError::Key("connection-table-size".into()));

        let both_old = file_text(&[
            ("config/use-connection-card", "false"),
            ("config/use-connecticon-card", "bogus"),
        ]);
        let p = prep(&Map::new(), &both_old, "import-file").unwrap().unwrap();
        assert_eq!(p.delta.get("connection-display-style").map(String::as_str), Some("table"));
        assert_eq!(p.skipped, 0);

        let with_new = file_text(&[
            ("config/connection-display-style", "auto"),
            ("config/use-connection-card", "true"),
        ]);
        let p = prep(&Map::new(), &with_new, "import-file").unwrap().unwrap();
        assert_eq!(p.delta.get("connection-display-style").map(String::as_str), Some("auto"));
        assert_eq!(p.delta.len(), 1);

        let invalid_earth = file_text(&[("config/earth-origin-source", "mars")]);
        let p = prep(&Map::new(), &invalid_earth, "import-file").unwrap().unwrap();
        assert!(p.delta.is_empty());
        assert_eq!(p.skipped, 1);
        let invalid_earth_with_new = file_text(&[
            ("config/earth-origin-source", "mars"),
            ("config/earth-ip-info-api", "ipip.net"),
        ]);
        let p = prep(&Map::new(), &invalid_earth_with_new, "import-file").unwrap().unwrap();
        assert_eq!(p.delta.get("earth-ip-info-api").map(String::as_str), Some("ipip.net"));
        assert_eq!(p.skipped, 0);
    }

    #[test]
    fn import_secondary_api_fallback_only_when_current_lacks_it() {
        let text = file_text(&[("config/geoip-info-api", "ipwho.is")]);
        let p = prep(&Map::new(), &text, "import-file").unwrap().unwrap();
        assert_eq!(p.delta.get("geoip-info-api").map(String::as_str), Some("ipwho.is"));
        assert_eq!(p.delta.get("ip-check-secondary-api").map(String::as_str), Some("ipwho.is"));
        assert_eq!(p.skipped, 0);

        let current = map(&[("nodekeep-rust-b/proxies-v1/ip-check-secondary-api", "ipapi.is")]);
        let p = prep(&current, &text, "import-file").unwrap().unwrap();
        assert_eq!(p.delta.get("geoip-info-api").map(String::as_str), Some("ipwho.is"));
        assert!(!p.delta.contains_key("ip-check-secondary-api"));

        let ipip = file_text(&[("config/geoip-info-api", "ipip.net")]);
        let p = prep(&Map::new(), &ipip, "import-file").unwrap().unwrap();
        assert_eq!(p.delta.get("geoip-info-api").map(String::as_str), Some("ip.sb"));
        assert!(!p.delta.contains_key("ip-check-secondary-api"));

        let both = file_text(&[
            ("config/geoip-info-api", "ipwho.is"),
            ("config/ip-check-secondary-api", "ipapi.is"),
        ]);
        let p = prep(&Map::new(), &both, "import-file").unwrap().unwrap();
        assert_eq!(p.delta.get("ip-check-secondary-api").map(String::as_str), Some("ipapi.is"));
        assert_eq!(p.delta.get("geoip-info-api").map(String::as_str), Some("ipwho.is"));
    }

    #[test]
    fn import_limit_boundary_and_hash_dedupe() {
        assert!(within_limit(LIMIT));
        assert!(within_limit(0));
        assert!(!within_limit(LIMIT + 1));
        let base = r#"{"config/language":"en-US"}"#;
        let mut exact = base.to_owned();
        exact.push_str(&" ".repeat(LIMIT - exact.len()));
        assert_eq!(exact.len(), LIMIT);
        let p = prep(&Map::new(), &exact, "import-file").unwrap().unwrap();
        assert_eq!(p.delta.get("language").map(String::as_str), Some("en-US"));
        exact.push(' ');
        assert_eq!(exact.len(), LIMIT + 1);
        assert_eq!(prep(&Map::new(), &exact, "import-file").unwrap_err(), ImportError::Silent);

        let empty = prep(&Map::new(), "{}", "import-file").unwrap().unwrap();
        assert_eq!(empty.hash, "00000000");
        assert!(empty.delta.is_empty());
        let mut with_hash = Map::new();
        with_hash.insert(HASH.into(), "00000000".into());
        assert!(prep(&with_hash, "{}", "auto-url").unwrap().is_none());
        assert!(prep(&with_hash, "{}", "import-url").unwrap().is_some());
        assert!(prep(&with_hash, "{}", "import-file").unwrap().is_some());

        let one = file_text(&[("config/language", "en-US")]);
        let p = prep(&Map::new(), &one, "auto-url").unwrap().unwrap();
        assert_eq!(p.hash, "1c85920d");
        assert_eq!(p.hash.len(), 8);
        assert!(p.hash.bytes().all(|b| b.is_ascii_hexdigit()));
        let both = file_text(&[("config/language", "en-US"), ("config/log-level", "warn")]);
        let swapped = r#"{"config/log-level":"warn","config/language":"en-US"}"#;
        let a = prep(&Map::new(), &both, "auto-url").unwrap().unwrap();
        let b = prep(&Map::new(), &swapped, "auto-url").unwrap().unwrap();
        assert_eq!(a.hash, "4b22c4a3");
        assert_eq!(a.hash, b.hash);
        let changed = file_text(&[("config/language", "zh-CN"), ("config/log-level", "warn")]);
        let c = prep(&Map::new(), &changed, "auto-url").unwrap().unwrap();
        assert_ne!(a.hash, c.hash);
        let zh = file_text(&[("config/custom-css", "中文")]);
        assert_eq!(prep(&Map::new(), &zh, "auto-url").unwrap().unwrap().hash, "540f4ba0");

        let mut seen = Map::new();
        seen.insert(HASH.into(), a.hash.clone());
        assert!(prep(&seen, &both, "auto-url").unwrap().is_none());
        assert!(prep(&seen, &both, "import-url").unwrap().is_some());
        assert!(prep(&seen, &changed, "auto-url").unwrap().is_some());
    }

    #[test]
    fn import_rejects_bad_roots_keys_and_types() {
        for bad in ["not json", "[]", "null", "\"x\"", "1"] {
            assert_eq!(prep(&Map::new(), bad, "import-file").unwrap_err(), ImportError::Silent, "{bad}");
        }
        for key in [
            "config/css-enabled", "config/skip-confirm", "config/auto-import-settings-hash",
            "config/__proto__", "config/constructor", "config/", "config/a/b", "plain",
        ] {
            let text = file_text(&[(key, "x")]);
            assert_eq!(prep(&Map::new(), &text, "import-file").unwrap_err(), ImportError::Silent, "{key}");
        }
        let non_string = serde_json::to_string(&json!({"config/language": true})).unwrap();
        assert_eq!(prep(&Map::new(), &non_string, "import-file").unwrap_err(),
                   ImportError::Key("language".into()));
        let non_string_no_prefix = serde_json::to_string(&json!({"language": 1})).unwrap();
        assert_eq!(prep(&Map::new(), &non_string_no_prefix, "import-file").unwrap_err(),
                   ImportError::Key(String::new()));
        let unknown = file_text(&[("config/not-a-setting", "x")]);
        let p = prep(&Map::new(), &unknown, "import-file").unwrap().unwrap();
        assert!(p.delta.is_empty());
        assert_eq!(p.skipped, 1);
    }

    #[test]
    fn import_url_checks_and_empty_url_handling() {
        let good = file_text(&[("config/import-settings-url", "https://example.com/s.json")]);
        let p = prep(&Map::new(), &good, "import-url").unwrap().unwrap();
        assert_eq!(p.delta["import-settings-url"], "https://example.com/s.json");
        assert!(p.sensitive);
        assert!(p.ask);

        let bad = file_text(&[("config/import-settings-url", "ftp://example.com/s.json")]);
        assert_eq!(prep(&Map::new(), &bad, "import-url").unwrap_err(),
                   ImportError::Key("import-settings-url".into()));
        assert_eq!(prep(&Map::new(), &bad, "import-file").unwrap_err(),
                   ImportError::Key("import-settings-url".into()));

        let empty = file_text(&[("config/import-settings-url", "")]);
        let p = prep(&Map::new(), &empty, "import-url").unwrap().unwrap();
        assert!(p.delta.is_empty());
        assert_eq!(p.skipped, 0);
        let p = prep(&Map::new(), &empty, "auto-url").unwrap().unwrap();
        assert!(p.delta.is_empty());
        let p = prep(&Map::new(), &empty, "import-file").unwrap().unwrap();
        assert_eq!(p.delta.get("import-settings-url").map(String::as_str), Some(""));
        assert_eq!(p.skipped, 0);

        for key in ["geoip-country-database-url", "geoip-asn-database-url", "speedtest-url"] {
            let full = format!("config/{key}");
            let bad = file_text(&[(&full, "bad-url")]);
            assert_eq!(prep(&Map::new(), &bad, "import-file").unwrap_err(),
                       ImportError::Key(key.into()), "{key}");
            let empty = file_text(&[(&full, "")]);
            let p = prep(&Map::new(), &empty, "import-file").unwrap().unwrap();
            assert_eq!(p.delta.get(key).map(String::as_str), Some(""), "{key}");
        }
        let good_rows = json!([{"name": "x", "url": "https://example.com/204", "uuid": "u1"}]).to_string();
        let text = file_text(&[("config/group-test-urls", &good_rows)]);
        let p = prep(&Map::new(), &text, "import-file").unwrap().unwrap();
        assert_eq!(parse(&p.delta["group-test-urls"]), parse(&good_rows));
        let empty_rows = file_text(&[("config/group-test-urls", "[]")]);
        let p = prep(&Map::new(), &empty_rows, "import-file").unwrap().unwrap();
        assert_eq!(p.delta["group-test-urls"], "[]");
        for bad_rows in [
            json!([{"url": "ftp://example.com/204"}]).to_string(),
            json!([{}]).to_string(),
            json!([{"url": ""}]).to_string(),
            "not-json".into(),
        ] {
            let text = file_text(&[("config/group-test-urls", &bad_rows)]);
            assert_eq!(prep(&Map::new(), &text, "import-file").unwrap_err(),
                       ImportError::Key("group-test-urls".into()), "{bad_rows}");
        }
    }

    #[test]
    fn import_counts_skips_for_unknown_invalid_and_table_expanded() {
        let labels = json!([
            {"key": "a", "label": "A"},
            {"key": "", "label": "B"},
            {"key": "c", "label": "C", "scope": []}
        ]).to_string();
        let columns = json!(["close", "bogus"]).to_string();
        let text = file_text(&[
            ("config/unknown", "x"),
            ("config/earth-origin-source", "mars"),
            ("config/source-ip-label-list", &labels),
            ("config/table-expanded", "true"),
            ("config/connection-table-columns", &columns),
            ("config/connection-show-closed-only", "true"),
        ]);
        let p = prep(&Map::new(), &text, "import-file").unwrap().unwrap();
        assert_eq!(p.skipped, 6);
        assert_eq!(parse(&p.delta["source-ip-label-list"]), json!([{"key": "a", "label": "A"}]));
        assert_eq!(parse(&p.delta["connection-table-columns"]), json!(["close"]));
        assert_eq!(p.delta.get("connection-show-closed-only").map(String::as_str), Some("true"));
        assert!(!p.delta.contains_key("table-expanded"));
        assert!(!p.delta.contains_key("unknown"));
        assert!(!p.delta.contains_key("earth-origin-source"));

        for value in ["true", "false", r#"{"bad":true}"#] {
            let text = file_text(&[("config/table-expanded", value)]);
            let p = prep(&Map::new(), &text, "import-file").unwrap().unwrap();
            assert!(p.delta.is_empty(), "{value}");
            assert_eq!(p.skipped, 1, "{value}");
        }
        let bad_lines = file_text(&[("config/connection-card-lines", r#"[["host"],"bad"]"#)]);
        let p = prep(&Map::new(), &bad_lines, "import-file").unwrap().unwrap();
        assert_eq!(parse(&p.delta["connection-card-lines"]), json!([["host"]]));
        assert_eq!(p.skipped, 1);
    }

    #[test]
    fn import_rejects_unrecognized_values_and_wrong_shapes() {
        for (key, value) in [
            ("connection-display-style", "bogus"),
            ("connection-table-size", "medium"),
            ("connection-sort-direction", "sideways"),
            ("connection-table-columns", "not array"),
            ("custom-themes", "{}"),
            ("log-retention-limit", "-1"),
            ("auto-theme", "maybe"),
            ("automatic-disconnection", "maybe"),
            ("source-ip-label-list", "bad"),
            ("connection-card-lines", "{}"),
            ("table-column-width", r#"{"host":"80"}"#),
            ("table-column-pinning", r#"{"left":["host"]}"#),
            ("table-grouping", r#"{"a":1}"#),
            ("connection-card-group-key", "bogus"),
            ("keyboard-shortcuts", "[]"),
            ("auto-upgrade", "maybe"),
        ] {
            let text = file_text(&[(&format!("config/{key}"), value)]);
            assert_eq!(prep(&Map::new(), &text, "import-file").unwrap_err(),
                       ImportError::Key(key.into()), "{key}={value}");
        }
        let text = file_text(&[("config/connection-table-columns", r#"["bogus"]"#)]);
        let p = prep(&Map::new(), &text, "import-file").unwrap().unwrap();
        assert_eq!(p.delta.get("connection-table-columns").map(String::as_str), Some("[]"));
        assert_eq!(p.skipped, 1);
        let empty_language = file_text(&[("config/language", "")]);
        let p = prep(&Map::new(), &empty_language, "import-file").unwrap().unwrap();
        assert_eq!(p.delta.get("language").map(String::as_str), Some(""));
    }

    #[test]
    fn import_delta_compares_against_current_export() {
        let current_lang = map(&[(P_KEY, r#"{"language":"Chinese"}"#)]);
        for (input, changed) in [("zh-CN", false), ("zh-TW", false), ("en-US", true)] {
            let text = file_text(&[("config/language", input)]);
            let p = prep(&current_lang, &text, "import-file").unwrap().unwrap();
            assert_eq!(p.delta.contains_key("language"), changed, "{input}");
            if changed {
                assert_eq!(p.delta["language"], input);
            }
        }
        let current_style = map(&[("nodekeep-rust-b/proxies-v1/connection-display-style", "card")]);
        for (input, changed) in [("card", false), ("auto", true), ("table", true)] {
            let text = file_text(&[("config/connection-display-style", input)]);
            let p = prep(&current_style, &text, "import-file").unwrap().unwrap();
            assert_eq!(p.delta.contains_key("connection-display-style"), changed, "{input}");
        }
    }

    #[test]
    fn import_marks_sensitive_keys_and_ask_flag() {
        let sensitive_keys = [
            ("automatic-disconnection", "true"),
            ("custom-css", "body{}"),
            ("import-settings-url", "https://example.com/s.json"),
            ("disconnect-on-rule-disable", "false"),
            ("auto-import-settings", "true"),
            ("auto-ip-check", "true"),
            ("auto-connection-check", "true"),
            ("custom-background-image", "img"),
            ("icon-reflect-list", "[]"),
            ("geoip-country-database-url", "https://example.com/c.mmdb"),
            ("geoip-asn-database-url", "https://example.com/a.mmdb"),
            ("geoip-info-api", "ip.sb"),
            ("earth-ip-info-api", "ipip.net"),
            ("ip-check-primary-api", "ip.sb"),
            ("ip-check-secondary-api", "ipapi.is"),
            ("speedtest-url", "https://example.com/t"),
            ("group-test-urls", r#"[{"name":"x","url":"https://example.com/t","uuid":"u"}]"#),
            ("custom-themes", "[]"),
        ];
        let skip_true = map(&[("nodekeep-rust-b/proxies-v1/skip-confirm", "true")]);
        for (key, value) in sensitive_keys {
            let text = file_text(&[(&format!("config/{key}"), value)]);
            let p = prep(&skip_true, &text, "import-url").unwrap().unwrap();
            assert!(p.delta.contains_key(key), "{key}");
            assert!(p.sensitive, "{key}");
            assert!(p.ask, "{key}");
            let file = prep(&skip_true, &text, "import-file").unwrap().unwrap();
            assert!(file.ask, "{key} file");
        }
        let plain = file_text(&[("config/language", "en-US")]);
        let p = prep(&skip_true, &plain, "import-url").unwrap().unwrap();
        assert!(!p.sensitive);
        assert!(!p.ask);
        let p = prep(&skip_true, &plain, "auto-url").unwrap().unwrap();
        assert!(!p.ask);
        let p = prep(&skip_true, &plain, "import-file").unwrap().unwrap();
        assert!(p.ask);
        let skip_false = map(&[("nodekeep-rust-b/proxies-v1/skip-confirm", "false")]);
        assert!(prep(&skip_false, &plain, "import-url").unwrap().unwrap().ask);
        assert!(prep(&Map::new(), &plain, "import-url").unwrap().unwrap().ask);
    }

    #[test]
    fn legacy_column_names_map_in_both_directions() {
        let names = [
            ("dlSpeed", "dl"),
            ("ulSpeed", "ul"),
            ("dl", "download"),
            ("ul", "upload"),
            ("connectTime", "time"),
            ("sourceIP", "source"),
            ("sourcePort", "port"),
            ("sniffHost", "sniff"),
            ("destinationType", "addressType"),
            ("geoip", "geo"),
            ("remoteAddress", "remote"),
            ("inboundUser", "user"),
        ];
        for (old, internal) in names {
            let old_list = json!([old]).to_string();
            assert_eq!(
                migration::decode("connection-table-columns", &old_list, &COLUMNS),
                Some(json!([internal])),
                "decode {old}"
            );

            let options = json!({"columns": [internal]}).to_string();
            let m = map(&[(C_KEY, &options)]);
            let doc = export(&m, P_KEY).unwrap();
            assert_eq!(
                parse(&doc["connection-table-columns"]),
                json!([old]),
                "export {internal}"
            );

            let text = file_text(&[("config/connection-table-columns", &old_list)]);
            let p = prep(&Map::new(), &text, "import-file").unwrap().unwrap();
            assert_eq!(
                parse(&p.delta["connection-table-columns"]),
                json!([old]),
                "import delta {old}"
            );
            let mut fresh = Map::new();
            apply_delta(&mut fresh, &p.delta).unwrap();
            assert_eq!(
                parse(&fresh[C_KEY])["columns"],
                json!([internal]),
                "import pack {old}"
            );
        }
    }

    #[test]
    fn export_fills_default_theme_when_only_theme_is_stored() {
        let dark = map(&[(P_KEY, r#"{"theme":"Dark"}"#)]);
        let doc = export(&dark, P_KEY).unwrap();
        assert_eq!(doc.len(), 2);
        assert_eq!(doc["auto-theme"], "false");
        assert_eq!(doc["default-theme"], "dark");

        let light = map(&[(P_KEY, r#"{"theme":"Light"}"#)]);
        let doc = export(&light, P_KEY).unwrap();
        assert_eq!(doc["auto-theme"], "false");
        assert_eq!(doc["default-theme"], "light");

        let system = map(&[(P_KEY, r#"{"theme":"System"}"#)]);
        let doc = export(&system, P_KEY).unwrap();
        assert_eq!(doc["auto-theme"], "true");
        assert!(!doc.contains_key("default-theme"));
    }
}
