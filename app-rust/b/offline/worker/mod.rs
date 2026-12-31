use crate::{idb::*,rules};
use js_sys::{Array,Function,Object,Promise,Reflect,Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{future_to_promise,JsFuture};
use std::{cell::OnceCell,rc::Rc};
mod installation;
mod activation;
mod requests;

struct Site {
    id:String, scope:String, origin:String, assets:String, index:String, marker:String,
    prefix:String, name:String, lazy:String, legacy:[String;2], files:Array, optional:Array,
}
thread_local! { static PANIC: OnceCell<Function> = const { OnceCell::new() }; }
thread_local! { static SITE: OnceCell<Rc<Site>> = const { OnceCell::new() }; }
fn site()->R<Rc<Site>> { SITE.with(|s| s.get().cloned().ok_or(J::NULL)) }
fn text(o:&J,key:&str)->R<String> { get(o,key)?.as_string().ok_or(J::NULL) }
fn make(class:&str,args:&[J])->R {
    Reflect::construct(&get(&global(),class)?.dyn_into::<Function>()?,&args.iter().collect::<Array>())
}
fn parse(path:&str,scope:&str)->R { make("URL",&[path.into(),scope.into()]) }
fn url(path:&str,scope:&str)->R<String> { text(&parse(path,scope)?,"href") }
fn active(signal:&J)->R<()> {
    if get(signal,"aborted")?.is_truthy() { Err(J::NULL) } else { Ok(()) }
}
fn storage()->R { get(&global(),"caches") }
async fn keys()->R<Array> { run(&storage()?,"keys",&[]).await?.dyn_into() }
async fn hit(name:&str,key:&str)->R {
    run(&storage()?,"match",&[key.into(),object(&[("cacheName",name.into())])?]).await
}
async fn remove(signal:&J,name:&str)->R<()> {
    active(signal)?;
    run(&storage()?,"delete",&[name.into()]).await.map(drop)
}
fn mime(response:&J)->R<String> {
    let value=call(&get(response,"headers")?,"get",&["content-type".into()])?.as_string().unwrap_or_default();
    Ok(value.split(';').next().unwrap_or_default().trim().to_ascii_lowercase())
}
async fn digest(bytes:J)->R<String> {
    let subtle=get(&get(&global(),"crypto")?,"subtle")?;
    let hash=Uint8Array::new(&run(&subtle,"digest",&["SHA-256".into(),bytes]).await?);
    if hash.length()!=32 { return Err(J::NULL) }
    let mut result=String::with_capacity(64);
    for byte in hash.to_vec() {
        for n in [byte>>4,byte&15] {
            result.push(b"0123456789abcdef"[n as usize] as char);
        }
    }
    Ok(result)
}
fn options(signal:&J)->R {
    object(&[("cache","no-store".into()),("redirect","error".into()),
        ("referrerPolicy","no-referrer".into()),("signal",signal.clone())])
}

#[wasm_bindgen]
pub fn setup(id:String, optional:J, files:J, on_panic:Function)->R<()> {
    PANIC.with(|slot| { let _=slot.set(on_panic); });
    std::panic::set_hook(Box::new(|_| PANIC.with(|slot| {
        if let Some(notify)=slot.get() { send(notify,J::NULL); }
    })));
    let files=Object::entries(files.unchecked_ref());
    let optional=Object::entries(optional.unchecked_ref());
    if !rules::version(&id) || files.length()!=22 || optional.length()!=8 { return Err(J::NULL) }
    let scope=text(&get(&global(),"registration")?,"scope")?;
    let encoded=String::from(js_sys::encode_uri_component(&scope));
    let prefix=rules::prefix(&encoded);
    let assets=parse("./assets/",&scope)?;
    let site=Site {
        origin:text(&assets,"origin")?, assets:text(&assets,"pathname")?,
        index:url("./index.html",&scope)?, marker:url("./.offline-rollover",&scope)?,
        name:prefix.clone()+"verified:"+&id, lazy:"nodekeep-lazy:".to_owned()+&encoded+":",
        legacy:["nodekeep-beta","workbox"].map(|k|k.to_owned()+"-precache-v2-"+&scope),
        prefix,id,scope,files,optional,
    };
    SITE.with(|s|s.set(Rc::new(site)).map_err(|_|J::NULL))
}
