// The boot module owns the release manifest and acquires its shared lease
// before WASM starts. Each document owns one set of pending downloads.
use crate::idb::*;
use js_sys::{Array,ArrayBuffer,Function,Promise,Reflect,Uint8Array};
use std::{cell::RefCell,collections::HashMap};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture,future_to_promise};

pub const SKY:[&str;4]=["earth-surface.webp","earth-day.webp","earth-night.webp","background.jpg"];
struct Task{controller:J,promise:Promise}
thread_local!{static TASKS:RefCell<HashMap<String,Task>>=RefCell::new(HashMap::new());}

pub fn install()->R<()>{
    let load=Closure::<dyn FnMut(String)->Promise>::new(|name:String|request(&name));
    let stop=Closure::<dyn FnMut(bool)>::new(|all|cancel(|name|all||!matches!(name,"globe.js"|"earth.wasm")));
    set(&global(),"nkAsset",&load.into_js_value())?;
    set(&global(),"nkAbortAssets",&stop.into_js_value())
}
fn cancel(filter:impl Fn(&str)->bool){
    let removed=TASKS.with_borrow_mut(|tasks|tasks.extract_if(|k,_|filter(k)).map(|(_,v)|v.controller).collect::<Vec<_>>());
    for controller in removed{let _=call(&controller,"abort",&[]);}
}
pub fn abort(){cancel(|name|!matches!(name,"globe.js"|"earth.wasm"))}
pub fn stop_images(all:bool){cancel(|name|SKY.contains(&name)||all&&name=="land.webp")}

pub fn request(name:&str)->Promise{
    if let Some(p)=TASKS.with_borrow(|m|m.get(name).map(|v|v.promise.clone())){return p}
    let controller=match get(&global(),"AbortController").and_then(|c|Reflect::construct(&c.dyn_into::<Function>()?,&Array::new())){
        Ok(v)=>v,Err(e)=>return Promise::reject(&e)
    };
    let file=name.to_owned();
    let owner=controller.clone();
    let promise=future_to_promise(async move{
        let result=download(&file,&owner).await;
        TASKS.with_borrow_mut(|tasks|{
            if tasks.get(&file).is_some_and(|v|v.controller==owner){tasks.remove(&file);}
        });
        result
    });
    TASKS.with_borrow_mut(|tasks|tasks.insert(name.into(),Task{controller,promise:promise.clone()}));
    promise
}
pub async fn asset(name:&str)->R{JsFuture::from(request(name)).await}
fn live(signal:&J)->R<()>{
    if get(signal,"aborted")?.as_bool()==Some(false){Ok(())}else{Err(J::NULL)}
}
async fn verified(response:J,length:f64,hash:&str,signal:&J)->R{
    if !get(&response,"ok")?.is_truthy(){return Err("Missing asset".into())}
    let bytes=run(&response,"arrayBuffer",&[]).await?.dyn_into::<ArrayBuffer>()?;
    live(signal)?;
    if bytes.byte_length()as f64!=length{return Err("Invalid asset length".into())}
    let subtle=get(&global(),"crypto").and_then(|c|get(&c,"subtle")).unwrap_or_default();
    let digest=if get(&subtle,"digest").is_ok_and(|v|v.is_function()){
        let buffer=run(&subtle,"digest",&["SHA-256".into(),bytes.clone().into()]).await?.dyn_into::<ArrayBuffer>()?;
        Uint8Array::new(&buffer).to_vec()
    }else{
        use sha2::{Digest,Sha256};
        Sha256::digest(Uint8Array::new(&bytes).to_vec()).to_vec()
    };
    live(signal)?;
    let mut actual=String::with_capacity(64);
    for b in digest{use std::fmt::Write;let _=write!(actual,"{b:02x}");}
    if actual!=hash{return Err("Invalid asset".into())}
    Ok(bytes.into())
}
async fn download(file:&str,controller:&J)->R{
    let signal=get(controller,"signal")?;
    live(&signal)?;
    let bridge=get(&global(),"nkEarth")?;
    let files=get(&bridge,"optionalFiles")?;
    if !call(&get(&global(),"Object")?,"hasOwn",&[files.clone(),file.into()])?.is_truthy(){return Err("Unknown asset".into())}
    let entry=get(&files,file)?.dyn_into::<Array>()?;
    let length=entry.get(0).as_f64().ok_or(J::NULL)?;
    let hash=entry.get(1).as_string().ok_or(J::NULL)?;
    let base=get(&get(&bridge,"optionalRoot")?,"href")?.as_string().ok_or(J::NULL)?;
    let url=J::from_str(&web_sys::Url::new_with_base(file,&base)?.href());
    let cache=async{
        run(&get(&global(),"caches")?,"open",&[get(&bridge,"optionalName")?]).await
    }.await.ok();
    live(&signal)?;
    if let Some(c)=&cache{
        if let Ok(hit)=run(c,"match",std::slice::from_ref(&url)).await&&hit.is_truthy(){
            live(&signal)?;
            if let Ok(bytes)=verified(hit,length,&hash,&signal).await{return Ok(bytes)}
            live(&signal)?;
            let _=run(c,"delete",std::slice::from_ref(&url)).await;
        }
    }
    live(&signal)?;
    let opts=object(&[("signal",signal.clone()),("credentials","omit".into()),("redirect","error".into()),("cache","no-store".into())])?;
    let response=run(&global(),"fetch",&[url.clone(),opts]).await?;
    live(&signal)?;
    let bytes=verified(response,length,&hash,&signal).await?;
    if let Some(c)=cache&&let Ok(ctor)=get(&global(),"Response").and_then(|v|v.dyn_into::<Function>())
        &&let Ok(response)=Reflect::construct(&ctor,&Array::of1(&bytes)){
        let _=run(&c,"put",&[url,response]).await;
    }
    live(&signal)?;
    Ok(bytes)
}
