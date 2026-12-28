use crate::{icons, connection_fields::*, settings::Language, wire::ConnectionRow as Row};
use serde_json::Value;
use wasm_bindgen::{JsValue, JsCast};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Storage, RequestInit, Response, Element};
use std::net::IpAddr;

pub fn content(r: &Row, closed: bool, display: &Display) -> String {
    let t = |a, b|display.lang.text(a, b);
    let mut raw = serde_json::to_value(r).unwrap_or_default();
    if let Some(map) = raw.as_object_mut() {
        map.retain(|_, v|!v.is_null());
        for v in map.values_mut() {
            if v.as_i64().is_some_and(|n|n.unsigned_abs()>9_007_199_254_740_991) {*v = Value::String(v.to_string())}
        }
        map.insert("$typeName".into(), "daemon.Connection".into());
        map.insert("downloadSpeed".into(), r.speed(true, closed).into());
        map.insert("uploadSpeed".into(), r.speed(false, closed).into());
        if let Some(info) = map.get_mut("processInfo") {info["$typeName"] = "daemon.ProcessInfo".into()}
    }
    let mut h = format!(r#"<dialog class="ui-dialog" aria-labelledby="cn-detail-title"><div class="dialog-head"><strong id="cn-detail-title">{}</strong>"#,
        t("Connection details", "连接详情"));
    let source = address(&r.source).0;
    if !source.is_empty() {
        h += &format!(r#"<button data-op="labels" data-key="{}">{} {}</button>"#, escape(source), icons::PENCIL_SQUARE, t("Source IP labels", "源IP标签"));
    }
    let proxies=if r.chain_list.is_empty(){String::new()}else{
        format!(r#"<button role="tab" data-op="proxies" aria-selected="false">{}</button>"#,t("Proxies","代理"))
    };
    h+=&format!(r#"<button data-close-dialog data-op="dismiss" aria-label="{}">{}</button></div>
      <div class="cn-details"><div role="tablist" class="cn-tabs">
      <button role="tab" data-op="overview" aria-selected="true">{}</button><button role="tab" data-op="raw" aria-selected="false">{}</button>{proxies}</div>
      <div id="cn-overview" class="cn-panel">"#,t("Close","关闭"),icons::X_MARK,t("Overview","概览"),t("Raw data","原始数据"));
    for (label, keys) in [
    (t("Basic", "基本"), "id type time rule process user"),
    (t("Source and destination", "来源与目的"), "source port host sniff destination addressType remote"),
    (t("Traffic", "流量"), "download upload dl ul"),
    (t("Outbound", "出站节点"), "chains outbound"),
    ]{
        let mut rows = String::new();
        for k in keys.split_whitespace() {
            let value = if k == "id" {r.id.clone()} else {display.value(r, closed, k)};
            if value.is_empty() || value == "-" {continue}
            let name = if k == "id" {"ID"} else {title(k, display.lang)};
            let value=if k=="chains" {
                let mut tags = r.chain_list.iter().map(String::as_str).collect::<Vec<_>>();
                if tags.is_empty() {tags.push(&r.outbound)}
                if !display.cfg.reverse {tags.reverse()}
                tags.join(" → ")
            } else {value};
            rows += &format!(r#"<dt>{name}</dt><dd data-detail="{k}">{}</dd>"#,escape(&value));
        }
        if !rows.is_empty() {h += &format!("<section><h3>{label}</h3><dl>{rows}</dl></section>")}
        if keys.starts_with("source") {h += "<div id=cn-geo hidden></div>"}
    }
    h += r#"</div><pre id="cn-raw" class="cn-panel" hidden>"#;
    // Preserve the JSON verbatim for selection and copy, including escaped names.
    let mut chain=false;
    for line in serde_json::to_string_pretty(&raw).unwrap_or_default().split_inclusive('\n'){
        if chain {
            let token=line.trim().trim_end_matches(',');
            if let Ok(name)=serde_json::from_str::<String>(token){
                h+=&line[..line.len()-line.trim_start().len()];
                h+=&crate::color_icon::icon(&name,16,0,0);
                h+=&escape(line.trim_start());
                continue
            }
        }
        chain=line.trim()==r#""chainList": ["#;
        h+=&escape(line);
    }
    h+=r#"</pre><div id="cn-proxies" class="cn-panel" hidden></div></div></dialog>"#;
    h
}

fn public(ip: &str) -> Option<IpAddr> {
    let addr = ip.parse::<IpAddr>().ok()?.to_canonical();
    if addr.is_loopback() || addr.is_unspecified() || addr.is_multicast() {return None}
    match addr {
        IpAddr::V4(v) if v.is_private() || v.is_link_local() || v.is_broadcast() => None,
        IpAddr::V6(v) if v.is_unique_local() || v.is_unicast_link_local() => None,
        _ => Some(addr),
    }
}

pub fn lookup(el: Element, storage: Option<&Storage>, ip: &str, lang: Language) {
    let Some(ip) = public(ip) else {return};
    let get = |k: &str|storage?.get_item(k).ok().flatten();
    let api = get("nodekeep-beta/config/geoip-info-api").or_else( || {
        if get("nodekeep-beta/reset").is_none() {get("config/geoip-info-api")} else {None}
    }).unwrap_or_default();
    let url = match api.as_str() {
        "ipip.net" => return,
        "ipapi.is" => format!("https://api.ipapi.is/?q={ip}"),
        "ipwho.is" => format!("https://ipwho.is/{ip}"),
        _ => format!("https://api.ip.sb/geoip/{ip}"),
    };
    // Each selection owns a different element. A late response may never
    // re-query the document and write into a newer selection.
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(text) = fetch(&url, &api, ip).await && el.is_connected() {
            el.set_inner_html(&format!("<h3>{}</h3>{text}", lang.text("GeoIP", "归属信息")));
            let _ = el.remove_attribute("hidden");
        }
    });
}

async fn fetch(url: &str, api: &str, ip: IpAddr) -> Result<String, JsValue> {
    let init = RequestInit::new();
    js_sys::Reflect::set(&init, &"cache".into(), &"no-store".into())?;
    init.set_redirect(web_sys::RequestRedirect::Error);
    let response: Response = JsFuture::from(web_sys::window().unwrap().fetch_with_str_and_init(url, &init)).await?.dyn_into()?;
    if !response.ok() {return Err(JsValue::NULL)}
    let body = JsFuture::from(response.text()?).await?.as_string().ok_or(JsValue::NULL)?;
    let v: Value = serde_json::from_str(&body).map_err(|_|JsValue::NULL)?;
    if v.get("error").is_some() || api == "ipwho.is" && v["success"] != true || v["ip"].as_str().and_then(public) != Some(ip) {return Err(JsValue::NULL)}
    let text = |key: &str|v.pointer(key).and_then(|v|match v {Value::String(s) => Some(s.clone()), Value::Number(n) => Some(n.to_string()), _ => None}).unwrap_or_default();
    let (country, asn, org) = match api {
        "ipapi.is" => (text("/cc"), text("/asn_num"), if v["asn_org"].is_null() {text("/company_name")} else {text("/asn_org")}),
        "ipwho.is" => (text("/country"), text("/connection/asn"), text("/connection/org")),
        _ => (text("/country"), text("/asn"), if v["organization"].is_null() {text("/asn_organization")} else {text("/organization")}),
    };
    let city = text("/city");
    let region = text("/region");
    let mut html=format!("<div>{} {ip}",icons::ARROW_RIGHT_CIRCLE);
    if !asn.is_empty() {html+=&format!(" ( AS{} )",escape(&asn))}
    html+="</div><div>";
    if !country.is_empty() {
        html+=icons::MAP_PIN;
        if !city.is_empty() && city!=country {html+=&format!("{}, ",escape(&city))}
        else if !region.is_empty() && region!=country {html+=&format!("{}, ",escape(&region))}
        html+=&escape(&country);
    }
    if !org.is_empty() {html+=&format!(" {} {}",icons::SERVER,escape(&org))}
    Ok(html+"</div>")
}
