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
const HASH:&str="auto-import-settings-hash";
const MARK:&str="nk-import:";
thread_local! {static STARTED:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}

// Consume before route canonicalization. A reload after importing must never
// initiate a second fetch, even if storage rejects the next read or write.
pub fn resumed(w:&Window)->Option<usize>{
    let h=w.history().ok()?;
    let state=h.state().ok()?.as_string()?;
    let n=state.strip_prefix(MARK)?.parse().ok()?;
    let _=h.replace_state(&JsValue::NULL,"");
    Some(n)
}
fn digest(data:&Map)->String{
    let mut hash=0i32;
    for (i,(k,v)) in data.iter().enumerate(){
        for c in [if i==0{""}else{"|"},k,":",v].into_iter().flat_map(str::encode_utf16){
            hash=hash.wrapping_mul(31).wrapping_add(c as i32)
        }
    }
    format!("{:08x}",hash.unsigned_abs())
}
fn comparable(k:&str,v:&str)->Option<V>{
    match k{
        "language"=>Some(json!(v.starts_with("zh"))),
        "source-ip-label-list"=>Some(json!(serde_json::from_str::<Vec<crate::log_settings::Label>>(v).ok()?)),
        _=>decode(k,v)
    }
}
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
        "sort"=>match v.as_str(){Some("geo"|"geoip")=>"host".into(),Some("dl")=>"downloadSpeed".into(),Some("ul")=>"uploadSpeed".into(),Some("download"|"upload")=>v.as_str().unwrap().into(),_=>key(v)},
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
pub fn export(m:&Map)->Result<Map,()>{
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
pub fn valid_url(w:&Window,s:&str)->Result<Url,JsValue>{
    let url=Url::new_with_base(s,&w.location().href()?)?;
    if !matches!(url.protocol().as_str(),"http:"|"https:")||!url.username().is_empty()||!url.password().is_empty(){return Err(JsValue::NULL)}
    Ok(url)
}
fn input(w:&Window,k:&str)->Result<HtmlInputElement,JsValue>{
    Ok(w.document().and_then(|d|d.get_element_by_id(k)).ok_or(JsValue::NULL)?.dyn_into()?)
}
fn zh(w:&Window)->bool{w.document().and_then(|d|d.document_element()).and_then(|e|e.get_attribute("lang")).is_some_and(|v|v.starts_with("zh"))}
pub fn url_hint(w:&Window){
    if let Ok(el)=input(w,URL)&&let Some(d)=w.document(){
        for (id,hide) in [("st-url-reset",el.value()==DEFAULT),("st-url-help",el.value()!=DEFAULT)]{
            if let Some(v)=d.get_element_by_id(id){let _=v.toggle_attribute_with_force("hidden",hide);}
        }
    }
}
pub fn mount(w:&Window,s:&Storage){
    if let Ok(el)=input(w,URL){el.set_value(&read(s,&slot(URL)).unwrap_or(DEFAULT.into()))}
    url_hint(w);
    for k in [AUTO,SKIP]{if let Ok(el)=input(w,k){el.set_checked((k==SKIP)^(read(s,&slot(k)).as_deref()==Some("true")))}}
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
    if matches!(name,"export-settings"|"reset-settings"){
        let (w,s,reset)=(w.clone(),s.clone(),name=="reset-settings");
        wasm_bindgen_futures::spawn_local(async move{
            let msg=if reset{if zh(&w){"重置设置并保留后端？"}else{"Reset settings and keep backends?"}}
                else{if zh(&w){"自定义网址中的令牌也会导出。继续？"}else{"Tokens in custom URLs will be included. Continue?"}};
            if crate::ui::confirm_settings(msg,if reset{"reset"}else{"export"},None).await.0&&action(&w,&s,if reset{"reset-approved"}else{"export-approved"}).is_err(){
                crate::ui::notice("settings",if zh(&w){"设置操作失败"}else{"Settings operation failed"},"failure")
            }
        });
        return Ok(())
    }
    let mut m=load(s).map_err(|_|JsValue::NULL)?;
    match name{
        "export-approved"=>{
            let data:Map=export(&m).map_err(|_|JsValue::NULL)?.into_iter().map(|(k,v)|(format!("config/{k}"),v)).collect();
            let parts=js_sys::Array::of1(&serde_json::to_string_pretty(&data).unwrap().into());
            let opt=web_sys::BlobPropertyBag::new();opt.set_type("application/json");
            let url=Url::create_object_url_with_blob(&web_sys::Blob::new_with_str_sequence_and_options(&parts,&opt)?)?;
            let a=w.document().unwrap().create_element("a")?.dyn_into::<HtmlElement>()?;
            a.set_attribute("href",&url)?;a.set_attribute("download","zashboard-settings.json")?;a.click();Url::revoke_object_url(&url)
        },
        "reset-approved"=>{
            let picture=m.get(&slot("custom-background-image")).cloned();
            let mut p=object(&m,P).map_err(|_|JsValue::NULL)?;
            p.as_object_mut().unwrap().retain(|k,_|!matches!(k.as_str(),"language"|"theme"));
            m.retain(|k,_|k.contains("/cache/"));
            m.insert(P.into(),p.to_string());
            for pack in [C,L]{let old=object(&load(s).map_err(|_|JsValue::NULL)?,pack).map_err(|_|JsValue::NULL)?;
                if old["history"].is_array(){m.insert(pack.into(),json!({"history":old["history"]}).to_string());}}
            commit(s,m).map_err(|_|JsValue::NULL)?;
            if let Some(key)=picture{
                let w=w.clone();
                wasm_bindgen_futures::spawn_local(async move{
                    #[wasm_bindgen::prelude::wasm_bindgen]
                    extern "C"{#[wasm_bindgen::prelude::wasm_bindgen(js_name=nkDropPicture,catch)] async fn drop_wall(key:&str)->Result<JsValue,JsValue>;}
                    let _=drop_wall(&key).await;let _=w.location().reload();
                });
                Ok(())
            }else{w.location().reload()}
        },
        "save-import"=>{
            let url=input(w,URL)?.value();valid_url(w,&url)?;
            m.insert(slot(URL),url);
            for k in [AUTO,SKIP]{m.insert(slot(k),((k==SKIP)^input(w,k)?.checked()).to_string());}
            commit(s,m).map_err(|_|JsValue::NULL)?;apply(w,s)
        },
        "import-url"|"auto-url"|"import-file"=>{
            if name=="auto-url"&&(STARTED.with(|v|v.replace(true))||unsafe_storage()||m.get(&slot(AUTO)).map(String::as_str)!=Some("true")){return Ok(())}
            let w=w.clone();let s=s.clone();let name=name.to_owned();
            wasm_bindgen_futures::spawn_local(async move{
                if let Err(error)=receive(&w,&s,&name,m).await&&let Some(el)=w.document().and_then(|d|d.get_element_by_id("feedback")){
                    let key=error.as_string().filter(|k|keys().any(|known|k==known)).unwrap_or_default();
                    let message=format!("{} {key}",if zh(&w){"导入失败，设置未更改"}else{"Import failed, settings unchanged"});
                    el.set_text_content(Some(&message));
                    crate::ui::notice("settings",&message,"failure")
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
    let raw=serde_json::from_str::<V>(&text).map_err(|_|JsValue::NULL)?;
    let V::Object(entries)=raw else{return Err(JsValue::NULL)};
    let mut data=Map::new();
    for (key,value) in entries{
        let V::String(value)=value else{return Err(key.strip_prefix("config/").unwrap_or("").into())};
        data.insert(key,value);
    }
    let hash=digest(&data);
    if name=="auto-url"&&m.get(HASH)==Some(&hash){return Ok(())}
    let current=export(&m).map_err(|_|JsValue::NULL)?;
    let mut delta=Map::new();
    let mut skipped=0;
    for (old,new) in [
        ("use-connection-card","connection-display-style"),("use-connecticon-card","connection-display-style"),
        ("connecticon-table-size","connection-table-size"),("show-seleted-for-now-node","show-selected-for-now-node"),
        ("earth-origin-source","earth-ip-info-api")
    ]{
        if let Some(v)=data.remove(&format!("config/{old}")){
            let key=format!("config/{new}");
            if data.contains_key(&key){continue}
            let value=match new{
                "connection-display-style"=>match v.as_str(){"true"=>"card","false"=>"table",_=>return Err(new.into())},
                "earth-ip-info-api"=>match v.as_str(){"china"=>"ipip.net","global"=>"ip.sb",_=>{skipped+=1;continue}},
                _=>&v
            };
            data.insert(key,value.into());
        }
    }
    if !current.contains_key("ip-check-secondary-api")&&let Some(v)=data.get("config/geoip-info-api").cloned().filter(|v|matches!(v.as_str(),"ip.sb"|"ipwho.is"|"ipapi.is")){
        data.entry("config/ip-check-secondary-api".into()).or_insert(v);
    }
    for (key,v) in data{
        let raw=key.strip_prefix("config/").ok_or(JsValue::NULL)?;
        if matches!(raw,"css-enabled"|SKIP|HASH|"__proto__"|"constructor"|"")||raw.contains('/'){return Err(JsValue::NULL)}
        let Some(k)=keys().find(|a|*a==raw)else{skipped+=1;continue};
        if remote&&k==URL&&v.is_empty(){continue}
        let (v,count)=import_value(k,v);
        skipped+=count;
        if k=="table-expanded"&&matches!(v.as_str(),"true"|"false"){skipped+=1;continue}
        let Some(value)=comparable(k,&v)else{
            if k=="table-expanded"{skipped+=1;continue}
            return Err(k.into())
        };
        if matches!(k,URL|"geoip-country-database-url"|"geoip-asn-database-url"|"speedtest-url")&&!v.is_empty(){
            valid_url(w,&v).map_err(|_|JsValue::from_str(k))?;
        }
        if k=="group-test-urls"{
            for row in value.as_array().into_iter().flatten(){
                valid_url(w,row["url"].as_str().ok_or(k)?).map_err(|_|JsValue::from_str(k))?;
            }
        }
        if current.get(k).and_then(|old|comparable(k,old)).as_ref()!=Some(&value){delta.insert(k.into(),v);}
    }
    if skipped>0{notice(w,skipped)}
    let sensitive=delta.keys().any(|k|matches!(k.as_str(),"automatic-disconnection"|"auto-disconnect-idle-udp"|"auto-disconnect-idle-udp-time"|"custom-css"|URL|"disconnect-on-rule-disable"|"auto-import-settings"|"auto-ip-check"|"auto-connection-check"|"custom-background-image"|"icon-reflect-list"|"geoip-country-database-url"|"geoip-asn-database-url"|"geoip-info-api"|"earth-ip-info-api"|"ip-check-primary-api"|"ip-check-secondary-api"|"speedtest-url"|"group-test-urls"|"custom-themes"));
    let ask=!remote||sensitive||m.get(&slot(SKIP)).map(String::as_str)!=Some("true");
    if !delta.is_empty(){project(&mut m,&delta,false).map_err(|_|JsValue::NULL)?}
    let apply=if delta.is_empty(){false}else if !ask{true}else{
        let names=delta.keys().cloned().collect::<Vec<_>>().join("\n");
        let msg=if zh(w){format!("导入的设置将覆盖以下本地设置：\n{names}\n是否应用？")}else{format!("These local settings will be overwritten:\n{names}\nApply settings?")};
        let (ok,on)=crate::ui::confirm_settings(&msg,"import",(remote&&!sensitive).then(||m.get(&slot(SKIP)).is_some_and(|v|v=="true"))).await;
        if ok&&remote&&!sensitive{m.insert(slot(SKIP),on.to_string());}
        ok
    };
    if !apply{m=original.clone()}
    if remote&&(apply||name=="auto-url"){m.insert(HASH.into(),hash);}
    if apply&&delta.contains_key("custom-css"){m.insert(slot("css-enabled"),"false".into());}
    if load(s).ok().as_ref()!=Some(&original){return Err(JsValue::NULL)}
    if m!=original{commit(s,m).map_err(|_|JsValue::NULL)?}
    if apply{
        // If the browser refuses a history marker, do not risk a reload loop.
        if w.history().and_then(|h|h.replace_state(&format!("{MARK}{skipped}").into(),"")).is_ok(){
            w.location().reload()?
        }else if let Some(el)=w.document().and_then(|d|d.get_element_by_id("feedback")){
            el.set_text_content(Some(if zh(w){"已保存，请刷新"}else{"Saved. Reload to apply"}))
        }
    }
    Ok(())
}
pub fn notice(w:&Window,n:usize){
    if let Some(doc)=w.document()&&let Some(el)=doc.get_element_by_id("skip-notice"){
        if let Some(msg)=doc.get_element_by_id("skip-count"){msg.set_text_content(Some(&format!("{} {n}",if zh(w){"已跳过无效设置"}else{"Invalid settings skipped:"})))}
        let _=el.remove_attribute("hidden");
    }
}
