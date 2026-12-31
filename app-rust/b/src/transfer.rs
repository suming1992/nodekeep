use crate::migration::*;
use crate::transfer_core as core;
use crate::transfer_core::{URL,AUTO,DEFAULT,SKIP,HASH};
use web_sys::{Window,Storage,Url,HtmlElement,HtmlInputElement};
use wasm_bindgen::{JsCast,JsValue};
use wasm_bindgen_futures::JsFuture;
use serde_json::{json,Value as V};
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
pub fn export(m:&Map)->Result<Map,()>{core::export(m,P)}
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
            let data:Map=core::export_document(&m,P).map_err(|_|JsValue::NULL)?;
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
            m.retain(|k,_|k.contains("/cache/")||k==crate::traffic_order::MARK);
            m.insert(P.into(),p.to_string());
            for pack in [C,L]{let old=object(&load(s).map_err(|_|JsValue::NULL)?,pack).map_err(|_|JsValue::NULL)?;
                if old["history"].is_array(){m.insert(pack.into(),json!({"history":old["history"]}).to_string());}}
            commit(s,m).map_err(|_|JsValue::NULL)?;
            if let Some(key)=picture{
                let w=w.clone();
                wasm_bindgen_futures::spawn_local(async move{
                    crate::pictures::remove(&key).await;let _=w.location().reload();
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
        if file.size()>core::LIMIT as f64{return Err(JsValue::NULL)}
        JsFuture::from(file.text()).await?
    }else{
        let src=if name=="auto-url"{m.get(&slot(URL)).cloned().unwrap_or(DEFAULT.into())}else{input(w,URL)?.value()};
        let init=web_sys::RequestInit::new();init.set_credentials(web_sys::RequestCredentials::Omit);
        init.set_redirect(web_sys::RequestRedirect::Error);
        let r=JsFuture::from(w.fetch_with_str_and_init(&valid_url(w,&src)?.href(),&init)).await?.dyn_into::<web_sys::Response>()?;
        if !r.ok(){return Err(JsValue::NULL)}
        JsFuture::from(r.text()?).await?
    }.as_string().ok_or(JsValue::NULL)?;
    let prepared=core::prepare_import(&m,&text,name,&|value|valid_url(w,value).is_ok(),&crate::connection_fields::KEYS,P).map_err(|error|match error{
        core::ImportError::Silent=>JsValue::NULL,
        core::ImportError::Key(key)=>JsValue::from_str(&key),
    })?;
    let Some(prep)=prepared else{return Ok(())};
    if prep.skipped>0{notice(w,prep.skipped)}
    if !prep.delta.is_empty(){project(&mut m,&prep.delta,false).map_err(|_|JsValue::NULL)?}
    let apply=if prep.delta.is_empty(){false}else if !prep.ask{true}else{
        let names=prep.delta.keys().cloned().collect::<Vec<_>>().join("\n");
        let msg=if zh(w){format!("导入的设置将覆盖以下本地设置：\n{names}\n是否应用？")}else{format!("These local settings will be overwritten:\n{names}\nApply settings?")};
        let (ok,on)=crate::ui::confirm_settings(&msg,"import",(remote&&!prep.sensitive).then(||m.get(&slot(SKIP)).is_some_and(|v|v=="true"))).await;
        if ok&&remote&&!prep.sensitive{m.insert(slot(SKIP),on.to_string());}
        ok
    };
    if !apply{m=original.clone()}
    if remote&&(apply||name=="auto-url"){m.insert(HASH.into(),prep.hash);}
    if apply&&prep.delta.contains_key("custom-css"){m.insert(slot("css-enabled"),"false".into());}
    if load(s).ok().as_ref()!=Some(&original){return Err(JsValue::NULL)}
    if m!=original{commit(s,m).map_err(|_|JsValue::NULL)?}
    if apply{
        // If the browser refuses a history marker, do not risk a reload loop.
        if w.history().and_then(|h|h.replace_state(&format!("{MARK}{}",prep.skipped).into(),"")).is_ok(){
            w.location().reload()?
        }else if let Some(el)=w.document().and_then(|d|d.get_element_by_id("feedback")){
            el.set_text_content(Some(if zh(w){"已保存，请刷新"}else{"Saved. Reload to apply"}))
        }
    }
    Ok(())
}
pub fn notice(w:&Window,n:usize){
    if let Some(doc)=w.document()&&let Some(el)=doc.get_element_by_id("skip-notice"){
        if let Some(msg)=doc.get_element_by_id("skip-count"){msg.set_text_content(Some(&n.to_string()))}
        let _=el.remove_attribute("hidden");
    }
}
