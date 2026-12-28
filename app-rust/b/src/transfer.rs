use crate::migration::*;
use web_sys::{Window,Storage,Url,HtmlElement,HtmlInputElement};
use wasm_bindgen::{JsCast,JsValue};
use wasm_bindgen_futures::JsFuture;
use serde_json::{json,Value as V};
const URL:&str="import-settings-url";
const AUTO:&str="auto-import-settings";
const DEFAULT:&str="./zashboard-settings.json";
const SKIP:&str="skip-confirm";
const LIMIT:usize=8*1024*1024;
fn encode(field:&str,v:&V)->String{
    let key=|v:&V|id(v.as_str().unwrap_or(""),true).to_string();
    let convert=|a:&V|a.as_array().into_iter().flatten().map(key).collect::<Vec<_>>();
    match field{
        "desc"|"manual"|"small"|"reverse"=>{
            let (a,b)=match field{"desc"=>("desc","asc"),"manual"=>("manual","auto"),"small"=>("small","large"),_=>("reverse","normal")};
            (if v==true{a}else{b}).into()
        },
        "columns"|"groups"=>json!(convert(v)).to_string(),
        "lines"=>json!(v.as_array().into_iter().flatten().map(convert).collect::<Vec<_>>()).to_string(),
        "card_group"=>if v==""{"null".into()}else{key(v)},
        "sort"=>match v.as_str(){Some("dl")=>"downloadSpeed".into(),Some("ul")=>"uploadSpeed".into(),Some("download"|"upload")=>v.as_str().unwrap().into(),_=>key(v)},
        "sorts"=>{let mut a=v.clone();for item in a.as_array_mut().into_iter().flatten(){item["id"]=json!(key(&item["id"]))}a.to_string()},
        "pinned"|"widths"=>{
            let mut o=if field=="pinned"{json!({"left":[],"right":[]})}else{json!({})};
            for (k,n) in v.as_object().into_iter().flatten(){
                if field=="widths"{o[id(k,true)]=n.clone()}
                else if let Some(side @ ("left"|"right"))=n.as_str(){o[side].as_array_mut().unwrap().push(json!(id(k,true)))}
            }o.to_string()
        },
        "expanded"=>{let mut out=json!({});for path in v.as_array().into_iter().flatten().filter_map(V::as_str){
            let mut parts=Vec::new();let mut rest=path;
            while let Some(tmp)=rest.strip_prefix('/')&&let Some((k,tmp))=tmp.split_once(':')&&let Some((n,tmp))=tmp.split_once(':')&&let Ok(n)=n.parse::<usize>()&&let Some((name,tail))=tmp.split_at_checked(n){
                parts.push(format!("{}:{name}",id(k,true)));rest=tail
            }
            if rest.is_empty()&&!parts.is_empty(){out[parts.join(">")]=json!(true)}
        }out.to_string()},
        _=>v.as_str().map(str::to_owned).unwrap_or_else(||v.to_string())
    }
}
fn export(m:&Map)->Result<Map,()>{
    let mut data=Map::new();
    for k in keys(){if let Some(v)=m.get(&slot(k)){data.insert(k.into(),v.clone());}}
    for (pack,fields) in [(C,CN),(L,LOG)]{
        let obj=object(m,pack)?;
        for &(k,f) in fields{if !obj[f].is_null(){data.insert(k.into(),encode(f,&obj[f]));}}
    }
    let p=object(m,P)?;
    if let Some(lang)=p["language"].as_str(){data.insert("language".into(),if lang=="Chinese"{"zh-CN"}else{"en-US"}.into());}
    if let Some(theme)=p["theme"].as_str(){
        data.insert("auto-theme".into(),(theme=="System").to_string());
        if theme!="System"&&!data.contains_key("default-theme"){data.insert("default-theme".into(),theme.to_lowercase());}
    }
    Ok(data)
}
fn valid_url(w:&Window,s:&str)->Result<Url,JsValue>{
    let url=Url::new_with_base(s,&w.location().href()?)?;
    if !matches!(url.protocol().as_str(),"http:"|"https:")||!url.username().is_empty()||!url.password().is_empty(){return Err(JsValue::NULL)}
    Ok(url)
}
fn input(w:&Window,k:&str)->Result<HtmlInputElement,JsValue>{
    Ok(w.document().and_then(|d|d.get_element_by_id(k)).ok_or(JsValue::NULL)?.dyn_into()?)
}
pub fn mount(w:&Window,s:&Storage){
    if let Ok(el)=input(w,URL){el.set_value(&read(s,&slot(URL)).unwrap_or(DEFAULT.into()))}
    for k in [AUTO,SKIP,"css-enabled"]{if let Ok(el)=input(w,k){el.set_checked(read(s,&slot(k)).as_deref()==Some("true"))}}
}
pub fn apply(w:&Window,s:&Storage)->Result<(),JsValue>{
    let doc=w.document().ok_or(JsValue::NULL)?;
    if let Some(style)=doc.get_element_by_id("user-css"){style.remove()}
    if read(s,&slot("css-enabled")).as_deref()==Some("true")&&let Some(css)=read(s,&slot("custom-css")){
        let style=doc.create_element("style")?;style.set_id("user-css");style.set_text_content(Some(&css));
        doc.document_element().ok_or(JsValue::NULL)?.append_child(&style)?;
    }
    Ok(())
}
pub fn action(w:&Window,s:&Storage,name:&str)->Result<(),JsValue>{
    let mut m=load(s).map_err(|_|JsValue::NULL)?;
    match name{
        "export-settings"=>{
            if !w.confirm_with_message("自定义网址中的令牌也会导出。继续？ Tokens in custom URLs will be included. Continue?")?{return Ok(())}
            let data:Map=export(&m).map_err(|_|JsValue::NULL)?.into_iter().map(|(k,v)|(format!("config/{k}"),v)).collect();
            let parts=js_sys::Array::of1(&serde_json::to_string_pretty(&data).unwrap().into());
            let opt=web_sys::BlobPropertyBag::new();opt.set_type("application/json");
            let url=Url::create_object_url_with_blob(&web_sys::Blob::new_with_str_sequence_and_options(&parts,&opt)?)?;
            let a=w.document().unwrap().create_element("a")?.dyn_into::<HtmlElement>()?;
            a.set_attribute("href",&url)?;a.set_attribute("download","zashboard-settings.json")?;a.click();Url::revoke_object_url(&url)
        },
        "reset-settings"=>{
            if !w.confirm_with_message("重置设置并保留后端？ Reset settings and keep backends?")?{return Ok(())}
            let mut p=object(&m,P).map_err(|_|JsValue::NULL)?;
            p.as_object_mut().unwrap().retain(|k,_|!matches!(k.as_str(),"language"|"theme"));
            m.retain(|k,_|k.contains("/cache/"));
            m.insert(P.into(),p.to_string());
            for pack in [C,L]{let old=object(&load(s).map_err(|_|JsValue::NULL)?,pack).map_err(|_|JsValue::NULL)?;
                if old["history"].is_array(){m.insert(pack.into(),json!({"history":old["history"]}).to_string());}}
            commit(s,m).map_err(|_|JsValue::NULL)?;w.location().reload()
        },
        "save-import"=>{
            let url=input(w,URL)?.value();valid_url(w,&url)?;
            m.insert(slot(URL),url);
            for k in [AUTO,SKIP,"css-enabled"]{m.insert(slot(k),input(w,k)?.checked().to_string());}
            commit(s,m).map_err(|_|JsValue::NULL)?;apply(w,s)
        },
        "import-url"|"auto-url"|"import-file"=>{
            if name=="auto-url"&&m.get(&slot(AUTO)).map(String::as_str)!=Some("true"){return Ok(())}
            let w=w.clone();let s=s.clone();let name=name.to_owned();
            wasm_bindgen_futures::spawn_local(async move{
                if receive(&w,&s,&name,m).await.is_err()&&let Some(el)=w.document().and_then(|d|d.get_element_by_id("feedback")){
                    el.set_text_content(Some("导入失败，设置未更改 / Import failed, settings unchanged"))
                }
            });Ok(())
        },
        _=>Ok(())
    }
}
async fn receive(w:&Window,s:&Storage,name:&str,mut m:Map)->Result<(),JsValue>{
    let original=m.clone();
    let remote=name!="import-file";
    let text=if !remote{
        let el=input(w,"settings-file")?;
        let Some(file)=el.files().and_then(|f|f.item(0))else{return Ok(())};
        el.set_value("");
        if file.size()>LIMIT as f64{return Err(JsValue::NULL)}
        JsFuture::from(file.text()).await?
    }else{
        let src=if name=="auto-url"{m.get(&slot(URL)).cloned().unwrap_or(DEFAULT.into())}else{input(w,URL)?.value()};
        let init=web_sys::RequestInit::new();init.set_credentials(web_sys::RequestCredentials::Omit);
        init.set_redirect(web_sys::RequestRedirect::Error);
        let r=JsFuture::from(w.fetch_with_str_and_init(&valid_url(w,&src)?.href(),&init)).await?.dyn_into::<web_sys::Response>()?;
        if !r.ok(){return Err(JsValue::NULL)}
        JsFuture::from(r.text()?).await?
    }.as_string().ok_or(JsValue::NULL)?;
    if text.len()>LIMIT{return Err(JsValue::NULL)}
    let data:Map=serde_json::from_str(&text).map_err(|_|JsValue::NULL)?;
    let current=export(&m).map_err(|_|JsValue::NULL)?;
    let mut delta=Map::new();
    for (key,v) in data{
        let k=key.strip_prefix("config/").filter(|k|keys().any(|a|a==*k)).ok_or(JsValue::NULL)?;
        if remote&&k==URL&&v.is_empty(){continue}
        if matches!(k,URL|"geoip-country-database-url"|"geoip-asn-database-url")&&!v.is_empty(){valid_url(w,&v)?;}
        if current.get(k)!=Some(&v){delta.insert(k.into(),v);}
    }
    if delta.is_empty(){return Ok(())}
    project(&mut m,&delta,false).map_err(|_|JsValue::NULL)?;
    let sensitive=delta.keys().any(|k|matches!(k.as_str(),"automatic-disconnection"|"auto-disconnect-idle-udp"|"auto-disconnect-idle-udp-time"|"custom-css"|URL|"disconnect-on-rule-disable"));
    if (!remote||sensitive||m.get(&slot(SKIP)).map(String::as_str)!=Some("true"))&&!w.confirm_with_message(&format!("确认覆盖设置？ Apply settings?\n{}",delta.keys().cloned().collect::<Vec<_>>().join("\n")))?{return Ok(())}
    if delta.contains_key("custom-css"){m.insert(slot("css-enabled"),"false".into());}
    if load(s).ok().as_ref()!=Some(&original){return Err(JsValue::NULL)}
    commit(s,m).map_err(|_|JsValue::NULL)?;
    w.location().reload()
}
