use crate::{icons, connection_fields::*, settings::Language, wire::{ConnectionRow as Row, Group}};
use serde_json::Value;
use wasm_bindgen::{JsValue, JsCast};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Storage, RequestInit, Response, Element};
use std::net::IpAddr;

pub fn content(r: &Row, closed: bool, display: &Display, groups: &[Group]) -> String {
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
    let mut h = format!(r#"<dialog aria-label="{}"><header><button data-op="overview">{}</button><button data-op="raw">{}</button><button data-op="dismiss" aria-label="{}">{}</button></header><div id="cn-overview">"#,
    t("Connection details", "连接详情"), t("Overview", "概览"), t("Raw data", "原始数据"), t("Close", "关闭"), icons::X_MARK);
    let source = address(&r.source).0;
    if !source.is_empty() {
        h += &format!(r#"<button data-op="labels" data-key="{}">{} {}</button>"#, escape(source), icons::PENCIL_SQUARE, t("Source IP labels", "源IP标签"));
    }
    for (label, keys) in [
    (t("Basic", "基本"), "id type time rule process user"),
    (t("Source and destination", "来源与目的"), "source port host sniff destination addressType remote"),
    (t("Traffic", "流量"), "download upload dl ul"),
    (t("Outbound", "出站"), "chains outbound"),
    ]{
        let mut rows = String::new();
        for k in keys.split_whitespace() {
            let value = if k == "id" {r.id.clone()} else {display.value(r, closed, k)};
            if value.is_empty() || value == "-" {continue}
            let name = if k == "id" {"ID"} else {title(k, display.lang)};
            let mut html = escape(&value);
            if k == "chains" {
                let mut tags = r.chain_list.iter().collect::<Vec<_>>();
                if tags.is_empty() {tags.push(&r.outbound)}
                if !display.cfg.reverse {tags.reverse()}
                html = tags.into_iter().map(|tag|{
                    let delay = groups.iter().flat_map(|g|&g.items).find(|item|item.tag == *tag).map_or(0, |item|item.delay);
                    let mut node = escape(tag);
                    if delay>0 {
                        let speed = if delay<400 {"fast"} else if delay<800 {"medium"} else {"slow"};
                        node += &format!(r#" <small class="{speed}">{delay} ms</small>"#);
                    }
                    node
                }).collect::<Vec<_>>().join(&format!(r#" <span class="cn-separator">→{}</span> "#, icons::CHEVRON_RIGHT));
                html = format!(r#"<div class="cn-chain">{html}</div>"#);
            }
            rows += &format!("<dt>{name}</dt><dd>{html}</dd>");
        }
        if !rows.is_empty() {h += &format!("<h3>{label}</h3><dl>{rows}</dl>")}
        if keys.starts_with("source") {h += "<div id=cn-geo hidden></div>"}
    }
    h += &format!(r#"</div><pre id="cn-raw" hidden>{}</pre></dialog>"#, escape(&serde_json::to_string_pretty(&raw).unwrap_or_default()));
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
            el.set_inner_html(&format!("{} · {text}", lang.text("Geo information", "地理信息")));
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
    let mut parts = vec![format!("{} {ip}", icons::ARROW_RIGHT_CIRCLE)];
    if !asn.is_empty() {parts.push(format!("AS{}", escape(&asn)))}
    if !country.is_empty() {
        parts.push(icons::MAP_PIN.to_string());
        if !city.is_empty() && city != country {parts.push(escape(&city))} else if !region.is_empty() && region != country {parts.push(escape(&region))}
        parts.push(escape(&country));
    }
    if !org.is_empty() {parts.push(format!("{} {}", icons::SERVER, escape(&org)))}
    Ok(parts.join(" · "))
}

fn copied(notice: Element, lang: Language) {
    if !notice.is_connected() {return}
    let Some(window) = web_sys::window() else {return};
    let Some(doc) = window.document() else {return};
    let Ok(button) = doc.create_element("button") else {return};
    let _ = button.set_attribute("data-op","dismiss-copy");
    let _ = button.set_attribute("aria-label",lang.text("Close","关闭"));
    button.set_inner_html(icons::X_MARK);
    notice.set_text_content(Some(lang.text("Copied successfully","复制成功")));
    let _ = notice.append_child(&button);
    let clear = wasm_bindgen::closure::Closure::once_into_js(move || {
        if notice.contains(Some(&button)) {notice.set_text_content(None)}
    });
    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(clear.unchecked_ref(),2000);
}

pub fn copy(value: String, notice: Element, lang: Language) {
    if value.is_empty() || value == "-" {return}
    wasm_bindgen_futures::spawn_local(async move {
        let Some(w) = web_sys::window()else {return};
        let cb = w.navigator().clipboard();
        if !cb.is_undefined() && JsFuture::from(cb.write_text(&value)).await.is_ok() {return copied(notice,lang)}
        let Some(doc) = w.document()else {return};
        let Some(body) = doc.body()else {return};
        let Ok(el) = doc.create_element("textarea")else {return};
        let area = el.unchecked_into::<web_sys::HtmlTextAreaElement>();
        area.set_value(&value);
        let _ = area.set_attribute("style", "position:fixed;left:-10000px");
        let prev = doc.active_element();
        let _ = body.append_child(&area);
        area.select();
        let ok = js_sys::Reflect::get(&doc, &"execCommand".into())
            .and_then(|v|v.dyn_into::<js_sys::Function>())
            .and_then(|f|f.call1(&doc, &"copy".into())).ok().and_then(|v|v.as_bool()) == Some(true);
        area.remove();
        if ok {copied(notice,lang)}
        if let Some(el) = prev.and_then(|v|v.dyn_into::<web_sys::HtmlElement>().ok()) {let _ = el.focus();}
    })
}
