// One storage commit for every configuration change. Existing Rust and Vue
// namespaces are only used for the initial seed, never for reset fallback.
use crate::{settings,connection_fields};
use crate::migration_core as core;
use serde_json::{Value as V,json};
use web_sys::Storage;
use std::{cell::{Cell,RefCell}};
pub use crate::migration_core::{KEY,C,L,Map,skipped,unsafe_storage};
pub const P:&str=settings::KEY;
thread_local!{ static CURRENT:RefCell<Option<Map>>=const{RefCell::new(None)}; }

thread_local! {
    static PLACEHOLDER:Cell<bool>=const{Cell::new(false)};
    static MEMORY_ONLY:Cell<bool>=const{Cell::new(false)};
}
pub use crate::migration_core::{object,slot,keys,id,CN,LOG};
pub fn decode(k:&str,v:&str)->Option<V>{core::decode(k,v,&connection_fields::KEYS)}
pub fn project(m:&mut Map,changes:&Map,initial:bool)->Result<(),()>{
    let valid=|c:&V|->bool{serde_json::from_value::<connection_fields::Options>(c.clone()).is_ok()};
    let labels=|c:&V|->Result<V,()>{
        let mut old:connection_fields::Options=serde_json::from_value(c.clone()).map_err(|_|())?;
        old.migrate_labels();Ok(json!(old.source_labels))
    };
    core::project_core(m,changes,initial,P,&connection_fields::KEYS,&valid,&labels)
}
pub fn normalize(k:&str,v:String)->String{core::normalize(k,v,&connection_fields::KEYS)}
pub fn import_value(k:&str,v:String)->(String,usize){core::import_value(k,v,&connection_fields::KEYS)}

fn snapshot(s:&Storage,initial:bool)->Result<Map,()>{
    let raw=s.get_item(KEY).map_err(|_|())?;
    let valid_preferences=|raw:&str|serde_json::from_str::<settings::Preferences>(raw).is_ok();
    let valid_connections=|raw:&str|serde_json::from_str::<connection_fields::Options>(raw).is_ok();
    let snap=core::snapshot_map(raw.as_deref(),initial,P,&valid_preferences,&valid_connections)?;
    // If storage is full, reads still see the same layout. The next successful
    // settings write carries both the marker and the user's latest selection.
    if snap.commit{let _=commit(s,snap.map.clone());}
    Ok(snap.map)
}
pub fn load(s:&Storage)->Result<Map,()>{
    if MEMORY_ONLY.with(Cell::get)&&s.get_item(KEY).map_err(|_|())?.is_none(){
        return CURRENT.with(|v|v.borrow().clone()).ok_or(())
    }
    snapshot(s,false)
}
pub fn commit(s:&Storage,m:Map)->Result<(),()>{
    s.set_item(KEY,&serde_json::to_string(&m).map_err(|_|())?).map_err(|_|())?;
    PLACEHOLDER.with(|v|v.set(false));
    MEMORY_ONLY.with(|v|v.set(false));
    CURRENT.with(|v|v.replace(Some(m)));
    Ok(())
}
pub fn recover(s:&Storage)->Result<(),()>{
    // A cold-start placeholder has no user data. A running page can still
    // hold a valid, newer copy after another tab damages the stored JSON.
    let mut m=match load(s){
        Ok(m)=>m,
        Err(_) if !PLACEHOLDER.with(Cell::get)=>CURRENT.with(|v|v.borrow().clone()).ok_or(())?,
        Err(_)=>inherit(s)?
    };
    core::quarantine(&mut m);
    commit(s,m)?;
    core::set_unsafe(false);
    Ok(())
}
pub fn reload(s:&Storage)->Vec<String>{
    let mut next=snapshot(s,false).inspect(|_|PLACEHOLDER.with(|v|v.set(false))).unwrap_or_else(|_|{
        let mut m=CURRENT.with(|v|v.borrow().clone()).unwrap_or_default();
        core::quarantine(&mut m);m
    });
    if unsafe_storage(){core::quarantine(&mut next)}
    CURRENT.with(|v|{
        let mut current=v.borrow_mut();
        let old=current.get_or_insert_with(Map::new);
        let diff=old.keys().chain(next.keys()).filter(|k|old.get(*k)!=next.get(*k)).cloned().collect();
        *old=next;diff
    })
}
pub fn read(_s:&Storage,k:&str)->Option<String>{
    CURRENT.with(|v|v.borrow().as_ref()?.get(k).cloned())
}
pub fn write(s:&Storage,k:&str,val:&str)->Result<(),()>{
    let mut m=load(s)?;
    if k==P {
        let old=object(&m,P)?;
        let next:V=serde_json::from_str(val).map_err(|_|())?;
        if old["theme"]!=next["theme"]&&let Some(t)=next["theme"].as_str(){
            m.insert(slot("auto-theme"),(t=="System").to_string());
            if t!="System"{m.insert(slot("default-theme"),t.to_lowercase());}
        }
    }
    if k==C {
        let c:V=serde_json::from_str(val).map_err(|_|())?;
        let mut l=object(&m,L)?;
        l["labels"]=c["source_labels"].clone();
        l["density"]=json!(if c["small"]==true{"small"}else{"large"});
        m.insert(L.into(),l.to_string());
    }
    m.insert(k.into(),val.into());
    commit(s,m)
}
pub fn init(s:&Storage)->Result<(),()>{
    core::reset_skipped();
    seed(s).inspect_err(|_|{
        PLACEHOLDER.with(|v|v.set(true));
        let mut m=Map::new();
        m.insert(P.into(),json!({"backends_imported":true}).to_string());
        core::quarantine(&mut m);
        CURRENT.with(|v|v.replace(Some(m)));
    })
}
fn seed(s:&Storage)->Result<(),()>{
    let read=|k:&str|s.get_item(k).map_err(|_|());
    core::set_unsafe(false);
    if read(KEY)?.is_some(){
        let m=snapshot(s,true)?;
        CURRENT.with(|v|v.replace(Some(m)));
        return Ok(())
    }
    let mut m=inherit(s)?;
    if unsafe_storage(){core::quarantine(&mut m)}
    if commit(s,m.clone()).is_err(){
        core::quarantine(&mut m);
        MEMORY_ONLY.with(|v|v.set(true));
        CURRENT.with(|v|v.replace(Some(m)));
    }
    Ok(())
}


fn inherit(s:&Storage)->Result<Map,()>{
    let read=|k:&str|s.get_item(k).map_err(|_|());
    let valid_preferences=|raw:&str|serde_json::from_str::<settings::Preferences>(raw).is_ok();
    let valid_connections=|raw:&str|serde_json::from_str::<connection_fields::Options>(raw).is_ok();
    let import_backend=|entry:&V|->Option<V>{settings::import_backend(entry).map(|b|json!(b))};
    let navigator_chinese=||web_sys::window().and_then(|w|w.navigator().language()).is_some_and(|l|l.starts_with("zh"));
    let valid_options=|c:&V|->bool{serde_json::from_value::<connection_fields::Options>(c.clone()).is_ok()};
    let migrate_labels=|c:&V|->Result<V,()>{
        let mut old:connection_fields::Options=serde_json::from_value(c.clone()).map_err(|_|())?;
        old.migrate_labels();Ok(json!(old.source_labels))
    };
    core::inherit_core(&core::InheritHooks{
        read:&read,
        valid_preferences:&valid_preferences,
        valid_connections:&valid_connections,
        import_backend:&import_backend,
        navigator_chinese:&navigator_chinese,
        valid_options:&valid_options,
        migrate_labels:&migrate_labels,
        p_key:P,
        columns:&connection_fields::KEYS,
    })
}

// The only exception to read-only inheritance: explicitly erased secrets
// must not survive in a pre-v2 Rust profile. Never touch Vue credentials.
pub fn erase_legacy_password(s:&Storage,id:&str)->Result<(),()>{
    let Some(raw)=s.get_item(P).map_err(|_|())?else{return Ok(())};
    if serde_json::from_str::<settings::Preferences>(&raw).is_err(){
        return s.set_item(P,r#"{"backends_imported":true,"backends":[]}"#).map_err(|_|())
    }
    let mut data:V=serde_json::from_str(&raw).map_err(|_|())?;
    let mut changed=false;
    for profile in data["backends"].as_array_mut().into_iter().flatten(){
        if profile["id"]==id&&profile["password"].as_str().is_some_and(|p|!p.is_empty()){
            profile["password"]=json!("");changed=true;
        }
    }
    if changed{s.set_item(P,&data.to_string()).map_err(|_|())?}
    Ok(())
}
