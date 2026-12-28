// User SVG is parsed in a detached document and only rendered as an image.
use crate::{connection_fields::escape,proxies::setting};
use std::{cell::RefCell,collections::HashMap};
use web_sys::{DomParser,SupportedType,XmlSerializer};
use serde::Deserialize;
use wasm_bindgen::JsCast;

#[derive(Deserialize)]
struct Entry { name:String, icon:String }
#[derive(Default)]
struct Cache {
    icons:HashMap<String,String>,
    rendered:HashMap<(String,u8,bool),Option<String>>,
    failed:std::collections::HashSet<String>,
    dark:bool,
    colors:[String;4],
}
thread_local! {static CACHE:RefCell<Cache>=RefCell::default();}
pub fn load(){
    let mut cache=Cache::default();
    if let Some(entries)=setting("icon-reflect-list").and_then(|v|serde_json::from_str::<Vec<Entry>>(&v).ok()){
        for item in entries {cache.icons.entry(item.name).or_insert(item.icon);}
    }
    palette(&mut cache);
    CACHE.with(|c|c.replace(cache));
}
fn px(value:Option<String>)->Option<f64>{
    let s=value?.trim().to_ascii_lowercase();
    let n=s.strip_suffix("px").unwrap_or(&s).trim_start_matches('+');
    if !n.chars().all(|c|c.is_ascii_digit()||c=='.'){return None}
    n.parse::<f64>().ok().filter(|v|v.is_finite() && *v>0.)
}
fn rewrite(icon:&str,fill:&str,color:&str)->Option<String>{
    const PREFIX:&str="data:image/svg+xml,";
    let Some(raw)=icon.strip_prefix(PREFIX) else{return (!icon.is_empty()).then(||icon.to_owned())};
    let raw=raw.trim();
    let text=if raw.get(..3).is_some_and(|s|s.eq_ignore_ascii_case("%3c")){
        String::from(js_sys::decode_uri_component(raw).ok()?)
    }else{raw.to_owned()};
    let doc=DomParser::new().ok()?.parse_from_string(&text,SupportedType::TextHtml).ok()?;
    let svg=doc.query_selector("svg").ok()??;
    if !svg.has_attribute("viewBox") && let (Some(w),Some(h))=(px(svg.get_attribute("width")),px(svg.get_attribute("height"))){
        svg.set_attribute("viewBox",&format!("0 0 {w} {h}")).ok()?;
    }
    for (key,val) in [("width","100%"),("height","100%"),("fill",fill),("color",color)] {
        if key=="width"||key=="height"||!svg.has_attribute(key){svg.set_attribute(key,val).ok()?;}
    }
    let xml=XmlSerializer::new().ok()?.serialize_to_string(&svg).ok()?;
    Some(format!("{PREFIX}{}",String::from(js_sys::encode_uri_component(&xml))))
}
pub fn failed(url:String){
    CACHE.with(|c|{c.borrow_mut().failed.insert(url);});
}
fn url<'a>(cache:&'a mut Cache,name:&str,mode:u8)->Option<&'a str>{
    let dark=cache.dark;
    let src=cache.icons.get(name)?;
    cache.rendered.entry((name.into(),mode,dark)).or_insert_with(||{
        let [text,primary,active,neutral]=&cache.colors;
        let fill=match mode{3=>neutral,2=>active,1=>text,_ if dark=>text,_=>primary};
        rewrite(src,fill,if matches!(mode,2|3){fill}else{text})
    }).as_deref()
}

fn palette(c:&mut Cache){
    let Some(w)=web_sys::window() else{return};
    let Some(el)=w.document().and_then(|d|d.document_element()) else{return};
    let Some(css)=w.get_computed_style(&el).ok().flatten() else{return};
    c.dark=css.get_property_value("color-scheme").as_deref()==Ok("dark");
    let color=|k:&str,fallback:&str|{
        let v=css.get_property_value(k).unwrap_or_default();
        if v.trim().is_empty() {fallback.into()}else{v.trim().to_owned()}
    };
    c.colors=[color("--text","#1d1d1f"),color("--theme-selected-ink","#454a51"),
        color("--color-primary-content",if c.dark{"#1d1d1f"}else{"#ffffff"}),color("--color-neutral-content","#f5f5f7")];
}
pub fn system_theme(_:bool){refresh()}
pub fn refresh(){
    let Some(doc)=web_sys::window().and_then(|w|w.document()) else{return};
    CACHE.with(|cell|{
        let mut c=cell.borrow_mut();
        let old=(c.dark,c.colors.clone());
        palette(&mut c);
        if old.0==c.dark&&old.1==c.colors{return}
        c.rendered.clear();
        // Detail panels and unchanged connection rows may not repaint on a
        // media change. Update the existing isolated images in place.
        let Ok(images)=doc.query_selector_all("img[data-icon-mode]:not([data-broken])") else{return};
        for i in 0..images.length(){
            let img=images.item(i).unwrap().unchecked_into::<web_sys::Element>();
            let Some(name)=img.get_attribute("data-icon-name") else{continue};
            let mode=img.get_attribute("data-icon-mode").and_then(|v|v.parse().ok()).unwrap_or(0);
            if let Some(src)=url(&mut c,&name,mode) && img.get_attribute("src").as_deref()!=Some(src){
                let _=img.set_attribute("src",src);
            }
        }
    });
}

pub fn icon(name:&str,size:u32,margin:u32,mode:u8)->String{
    CACHE.with(|cell|{
        let mut c=cell.borrow_mut();
        if !c.icons.contains_key(name){return String::new()}
        if !c.failed.is_empty(){
            let Some(src)=url(&mut c,name,mode).map(str::to_owned) else{return String::new()};
            if c.failed.contains(&src){
                return r#"<img alt="" class="ui-color-icon" data-broken>"#.into()
            }
        }
        let Some(src)=url(&mut c,name,mode) else{return String::new()};
        let attrs=if src.starts_with("data:image/svg+xml,"){
            format!(r#"data-icon-name="{}" data-icon-mode="{mode}""#,escape(name))
        }else{String::new()};
        format!(r#"<img alt="" class="ui-color-icon" width="{size}" height="{size}" style="margin-right:{margin}px" {attrs} src="{}">"#,escape(src))
    })
}
