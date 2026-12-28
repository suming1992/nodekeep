// User SVG is parsed in a detached document and only rendered as an image.
use crate::{connection_fields::escape,proxies::setting};
use std::{cell::RefCell,collections::HashMap};
use web_sys::{DomParser,SupportedType,XmlSerializer};
use serde::Deserialize;

#[derive(Deserialize)]
struct Entry { name:String, icon:String }
#[derive(Default)]
struct Cache {
    icons:HashMap<String,String>,
    rendered:HashMap<(String,u8,bool),Option<String>>,
    failed:std::collections::HashSet<String>,
    dark:bool,
}
thread_local! {static CACHE:RefCell<Cache>=RefCell::default();}
pub fn load(){
    let mut cache=Cache::default();
    if let Some(entries)=setting("icon-reflect-list").and_then(|v|serde_json::from_str::<Vec<Entry>>(&v).ok()){
        for item in entries {cache.icons.entry(item.name).or_insert(item.icon);}
    }
    let w=web_sys::window().unwrap();
    let theme=w.document().and_then(|d|d.document_element()).and_then(|e|e.get_attribute("data-theme")).unwrap_or_default();
    cache.dark=theme=="dark" || (theme=="system" && w.match_media("(prefers-color-scheme: dark)").ok().flatten().is_some_and(|m|m.matches()));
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
pub fn icon(name:&str,size:u32,margin:u32,mode:u8)->String{
    CACHE.with(|c|{
        let mut c=c.borrow_mut();
        let dark=c.dark;
        let Cache{icons,rendered,failed,..}=&mut *c;
        let Some(src)=icons.get(name) else{return String::new()};
        let url=rendered.entry((name.into(),mode,dark)).or_insert_with(||{
            let text=if dark{"#f5f5f7"}else{"#1d1d1f"};
            let active=if dark{"#1d1d1f"}else{"#ffffff"};
            let fill=match mode{2=>active,1=>text,_ if dark=>text,_=>"#454a51"};
            rewrite(src,fill,if mode==2{active}else{text})
        });
        // Keep the hidden slot to avoid shifting sibling images during a patch.
        if url.as_ref().is_some_and(|u|failed.contains(u)){
            return r#"<img alt="" class="ui-color-icon" data-broken>"#.into()
        }
        url.as_ref().map(|u|format!(r#"<img alt="" class="ui-color-icon" width="{size}" height="{size}" style="margin-right:{margin}px" src="{}">"#,escape(u))).unwrap_or_default()
    })
}
