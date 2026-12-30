use crate::display_math::{brightness,dimension};
use serde_json::Value;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture,spawn_local};
use web_sys::{CanvasRenderingContext2d as Context,HtmlCanvasElement,HtmlElement,HtmlImageElement,Url};
type Res<T = ()> = Result<T, JsValue>;
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_name = nkStorePicture)]
    async fn picture(key: &str, value: &JsValue) -> Res<JsValue>;
}
thread_local!{static CURRENT:RefCell<Option<String>>=const{RefCell::new(None)};}

fn doc() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

fn root() -> Res<HtmlElement> {
    Ok(doc().document_element().ok_or(JsValue::NULL)?.dyn_into()?)
}

fn canvas(size: u32) -> Res<Context> {
    let c: HtmlCanvasElement = doc().create_element("canvas")?.dyn_into()?;
    c.set_width(size);
    c.set_height(size);
    Ok(c.get_context("2d")?.ok_or(JsValue::NULL)?.dyn_into()?)
}
async fn decode(src: &str) -> Res<HtmlImageElement> {
    let img = HtmlImageElement::new()?;
    img.set_referrer_policy("no-referrer");
    img.set_src(src);
    JsFuture::from(img.decode()).await?;
    Ok(img)
}
pub(super) async fn store_picture(key: &str, url: &str) -> Res<JsValue> {
    let img = decode(url).await?;
    let ctx = canvas(48)?;
    ctx.draw_image_with_html_image_element_and_dw_and_dh(&img, 0., 0., 48., 48.)?;
    let tone = brightness(&ctx.get_image_data(0., 0., 48., 48.)?.data().0);
    picture(key, &url.into()).await?;
    Ok(tone.into())
}
async fn display(key: &str) -> Res {
    let src = if key.starts_with("local-image-") {
        let v = picture(key, &JsValue::UNDEFINED).await?;
        let Some(src) = v.as_string()else{return Ok(())};
        let Some((mime, _)) = src.split_once(',')else{return Ok(())};
        let mime = mime.to_ascii_lowercase();
        if !mime.strip_prefix("data:image/").and_then(|s|s.strip_suffix(";base64")).is_some_and(|s|!s.is_empty() && s.bytes().all(|c|c.is_ascii_alphanumeric()||b".+-".contains(&c))){return Ok(())}
        src
    } else {
        let url = Url::new_with_base(key, &doc().url()?)?;
        if !matches!(url.protocol().as_str(), "http:"|"https:")||!url.username().is_empty()||!url.password().is_empty(){return Ok(())}
        let d = js_sys::Date::new_0();
        url.search_params().append("v", &format!("{}-{:02}-{:02}", d.get_full_year(), d.get_month()+1, d.get_date()));
        url.href()
    };
    decode(&src).await?;
    if CURRENT.with_borrow(|v|v.as_deref()==Some(key)) {
        let root = root()?;
        root.style().set_property("background-image", &format!("url({})", serde_json::to_string(&src).unwrap()))?;
        root.set_attribute("data-wall", "")?
    }
    Ok(())
}

fn wall(root: &HtmlElement, key: &str) -> Res {
    if CURRENT.with_borrow(|v|v.as_deref()==Some(key)){return Ok(())}
    CURRENT.set(Some(key.into()));
    root.remove_attribute("data-wall")?;
    root.style().remove_property("background-image")?;
    if !key.is_empty() {
        let key = key.to_owned();
        spawn_local(async move {
            if display(&key).await.is_err() {
                CURRENT.with_borrow_mut(|v|if v.as_ref()==Some(&key){*v=None})
            }
        })
    }
    Ok(())
}

fn variables() -> impl Iterator<Item = String> {
    super::COLORS.split_whitespace().map(|k|format!("--color-{k}")).chain("--radius-box --radius-field --radius-selector --size-field --size-selector --border --depth --noise color-scheme".split_whitespace().map(str::to_owned))
}

fn prop(k: &str) -> &str {
    if k=="--border"{"--line-width"}else{k}
}

fn is_hex(v: &str) -> bool {
    v.len()==7 && v.starts_with('#') && v.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
}

fn rgb(v: &str) -> Res<String> {
    let c = canvas(1)?;
    c.set_fill_style_str(v);
    c.fill_rect(0., 0., 1., 1.);
    let p = c.get_image_data(0., 0., 1., 1.)?.data().0;
    Ok(format!("#{:02x}{:02x}{:02x}", p[0], p[1], p[2]))
}
pub(super) fn hex_color(v: &str) -> String {
    if is_hex(v){return v.into()}
    if v.to_ascii_lowercase().strip_prefix("oklch(").and_then(|x|x.strip_suffix(')')).is_some_and(|s|!s.is_empty() && s.bytes().all(|c|c.is_ascii_digit()||b".% +e-".contains(&c))) && web_sys::css::supports_with_value("color", v).unwrap_or(false){return rgb(v).unwrap_or_default()}
    String::new()
}

fn sheet(file: &str) -> Res {
    let d = doc();
    let id = format!("sheet-{file}");
    if d.get_element_by_id(&id).is_some(){return Ok(())}
    let boot = d.get_element_by_id("boot").and_then(|e|e.get_attribute("src")).ok_or(JsValue::NULL)?;
    let link = d.create_element("link")?;
    link.set_id(&id);
    link.set_attribute("rel", "stylesheet")?;
    link.set_attribute("href", &format!("{}/fonts/{file}", boot.rsplit_once('/').ok_or(JsValue::NULL)?.0))?;
    d.query_selector("head")?.ok_or(JsValue::NULL)?.append_child(&link)?;
    Ok(())
}
pub(super) fn paint(name: &str, custom: &str, font: &str, emoji: &str, background: &str, opacity: u32, blur: u32) -> Res {
    let root = root()?;
    let style = root.style();
    let values: Value = serde_json::from_str(custom).unwrap_or_default();
    for k in variables() {
        if name=="custom" && let Some(v) = values[&k].as_str() && match k.as_str() {
            "color-scheme" => matches!(v, "dark"|"light"), "--depth"|"--noise" => matches!(v, "1"|"0"),
            _ if k.starts_with("--color-") => !hex_color(v).is_empty(), _ => dimension(v)
        }{style.set_property(prop(&k),v)?}else {
            style.remove_property(prop(&k))?;
        }
    }
    root.set_attribute("data-theme", name)?;
    let family = match font {
        "SarasaUi" =>  {
            sheet("SarasaUiSC-Regular-BpZRJMzz.css")?;
            "SarasaUiSC-Regular"
        },
        "PingFang" => r#""PingFang SC""#, "SystemUI" => "system-ui",
        "FiraSans" =>  {
            sheet("fira-sans-CYjKTHss.css")?;
            r#""Fira Sans""#
        },
        _ =>  {
            sheet("MiSans-VF-CLK-r3pe.css")?;
            "MiSans-VF"
        }
    };
    sheet("flags.css")?;
    let emoji = if emoji=="twemoji"{"Twemoji"}else{"NotoEmoji"};
    style.set_property("font-family", &format!("{emoji},{family},system-ui,sans-serif"))?;
    style.set_property("--wall-opacity", &format!("{opacity}%"))?;
    style.set_property("--wall-blur", &format!("{blur}px"))?;
    if let Some(meta) = doc().query_selector("meta[name=theme-color]")? && let Some(cs) = web_sys::window().unwrap().get_computed_style(&root)? {
        meta.set_attribute("content", cs.get_property_value("--background")?.trim())?
    }
    wall(&root, background)
}
pub(super) fn preset(name: &str) -> String {
    let Ok(sample) = doc().create_element("div")else{return String::new()};
    let read = || -> Res<String> {
        sample.set_attribute("data-swatch", name)?;
        doc().body().ok_or(JsValue::NULL)?.append_child(&sample)?;
        let cs = web_sys::window().unwrap().get_computed_style(&sample)?.ok_or(JsValue::NULL)?;
        let mut values = serde_json::Map::new();
        for k in variables() {
            let mut v = cs.get_property_value(prop(&k))?.trim().to_owned();
            if k.starts_with("--color-") && !is_hex(&v) {
                sample.unchecked_ref::<HtmlElement>().style().set_property("color", &v)?;
                v = rgb(&cs.get_property_value("color")?)?
            }
            values.insert(k, Value::String(if v.is_empty(){".25rem".into()}else{v}));
        }
        Ok(Value::Object(values).to_string())
    };
    let result = read();
    sample.remove();
    result.unwrap_or_default()
}
