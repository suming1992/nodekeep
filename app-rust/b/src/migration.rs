// One storage commit for every configuration change. Existing Rust and Vue
// namespaces are only used for the initial seed, never for reset fallback.
use crate::{settings,log_settings,connection_fields};
use serde_json::{Value as V,json};
use web_sys::Storage;
use std::{collections::BTreeMap,cell::{Cell,RefCell}};
pub const KEY:&str="nodekeep-rust-b/settings-v2";
pub const C:&str="nodekeep-rust-b/connections-v1";
pub const L:&str=log_settings::KEY;
pub const P:&str=settings::KEY;
pub type Map=BTreeMap<String,String>;
thread_local!{ static CURRENT:RefCell<Option<Map>>=const{RefCell::new(None)}; }

thread_local! {
    static SKIPPED:Cell<usize>=const{Cell::new(0)};
    static UNSAFE:Cell<bool>=const{Cell::new(true)};
    static PLACEHOLDER:Cell<bool>=const{Cell::new(false)};
    static MEMORY_ONLY:Cell<bool>=const{Cell::new(false)};
}
pub fn skipped()->usize{SKIPPED.with(Cell::get)}
fn skip(){SKIPPED.with(|n|n.set(n.get()+1))}
fn clean_list(k:&str,v:&mut V){
    let Some(items)=v.as_array_mut()else{return};
    if k=="connection-card-lines"{
        items.retain_mut(|row|{
            if !row.is_array(){skip();return false}
            if row.as_array().is_some_and(Vec::is_empty){return true}
            clean_list("connection-table-columns",row);
            row.as_array().is_some_and(|a|!a.is_empty())
        });
        return
    }
    items.retain(|item|{
        let valid=match k{
            "source-ip-label-list"=>item["key"].as_str().is_some_and(|v|!v.is_empty())
                &&item["label"].as_str().is_some_and(|v|!v.is_empty())
                &&(item["scope"].is_null()||item["scope"].as_array().is_some_and(|a|!a.is_empty()&&a.iter().all(|id|id.as_str().is_some_and(|s|!s.is_empty())))),
            "connection-table-columns"|"table-grouping"=>field(item).is_some(),
            _=>true
        };
        if !valid{skip()}valid
    })
}
pub fn unsafe_storage()->bool{UNSAFE.with(Cell::get)}
fn quarantine(m:&mut Map){
    UNSAFE.with(|v|v.set(true));
    for k in ["automatic-disconnection","disconnect-on-rule-disable"]{
        m.insert(slot(k),"false".into());
    }
}
fn isolate(m:&mut Map)->bool{
    let mut bad=false;
    for k in [P,L,C] {
        let Some(raw)=m.get(k)else{continue};
        let valid=match k{
            P=>serde_json::from_str::<settings::Preferences>(raw).is_ok(),
            C=>serde_json::from_str::<connection_fields::Options>(raw).is_ok(),
            _=>object(m,k).is_ok()
        };
        if !valid{
            skip();m.remove(k);
            if k==P{m.insert(P.into(),json!({"backends_imported":true,"backends":[]}).to_string());}
            bad=true;
        }
    }
    if bad{quarantine(m)}
    bad
}
fn snapshot(s:&Storage,initial:bool)->Result<Map,()>{
    let raw=s.get_item(KEY).map_err(|_|())?.ok_or(())?;
    let mut m=serde_json::from_str::<Map>(&raw).map_err(|_|())?;
    if !m.contains_key(P){return Err(())}
    let damaged=isolate(&mut m);
    // If storage is full, reads still see the same layout. The next successful
    // settings write carries both the marker and the user's latest selection.
    if crate::traffic_order::once(&mut m,C)&&initial&&!damaged{
        let _=commit(s,m.clone());
    }
    Ok(m)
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
    quarantine(&mut m);
    commit(s,m)?;
    UNSAFE.with(|v|v.set(false));
    Ok(())
}
pub fn reload(s:&Storage)->Vec<String>{
    let mut next=snapshot(s,false).inspect(|_|PLACEHOLDER.with(|v|v.set(false))).unwrap_or_else(|_|{
        let mut m=CURRENT.with(|v|v.borrow().clone()).unwrap_or_default();
        quarantine(&mut m);m
    });
    if unsafe_storage(){quarantine(&mut next)}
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
pub fn object(m:&Map,key:&str)->Result<V,()>{
    match m.get(key){None=>Ok(json!({})),Some(v)=>serde_json::from_str::<V>(v).ok().filter(V::is_object).ok_or(())}
}
pub fn slot(k:&str)->String{
    let ns=if matches!(k,"is-sidebar-collapsed"|"split-overview-page"){"config"}else{"proxies-v1"};
    format!("nodekeep-rust-b/{ns}/{k}")
}
const FIELDS:&str="auto-connection-check auto-disconnect-idle-udp auto-disconnect-idle-udp-time auto-import-settings auto-ip-check auto-theme auto-upgrade automatic-disconnection blur-intensity connection-card-group-key connection-card-lines connection-display-style connection-history-auto-cleanup-interval connection-show-closed-only connection-sort-direction connection-sort-type connection-table-columns connection-table-size custom-background-image custom-css custom-themes dark-theme dashboard-transparent default-theme disable-proxies-page-text-select disable-pull-to-refresh disconnect-on-rule-disable display-global-by-mode display-latency-in-rule display-now-node-in-rule earth-ip-info-api earth-projection earth-visual-mode emoji font geoip-asn-database-url geoip-country-database-url geoip-info-api group-test-urls hidden-group-map hidden-settings-items hide-unavailable-proxies icon-reflect-list import-settings-url independent-latency-test ip-check-primary-api ip-check-secondary-api ipv6-test is-sidebar-collapsed keyboard-shortcuts language log-display-style log-filter-enabled log-filter-regex log-level log-retention-limit logs-table-sorting low-latency manage-hidden-group-mode medium-latency min-proxy-card-width number-of-charts-in-sidebar overview-card-order proxy-card-size proxy-chain-direction proxy-folder-mode-setting proxy-folders proxy-group-icon-margin proxy-group-icon-size proxy-preview-type proxy-search-mode proxy-sort-type quick-filter-enabled quick-filter-regex resolve-client-hostname rule-display-style scroll-animation-effect search-hidden-columns settings-menu-order show-full-proxy-chain show-selected-for-now-node show-statistics-when-sidebar-collapsed source-ip-label-list speedtest-mode speedtest-timeout speedtest-url split-overview-page swipe-in-pages swipe-in-tabs table-column-pinning table-column-width table-expanded table-grouping table-sorting table-width-mode topology-apply-connection-filter truncate-proxy-name two-columns";
pub fn keys()->impl Iterator<Item=&'static str>{FIELDS.split_whitespace()}
const IDS:[(&str,&str);11]=[("dlSpeed","dl"),("ulSpeed","ul"),("dl","download"),("ul","upload"),("connectTime","time"),("sourceIP","source"),("sourcePort","port"),("sniffHost","sniff"),("destinationType","addressType"),("geoip","geo"),("remoteAddress","remote")];
pub fn id(k:&str,back:bool)->&str{
    IDS.into_iter().chain([("inboundUser","user")]).find_map(|(a,b)|if back{(k==b).then_some(a)}else{(k==a).then_some(b)}).unwrap_or(k)
}
fn field(v:&V)->Option<V>{
    let key=id(v.as_str()?,false);
    connection_fields::KEYS.contains(&key).then(||json!(key))
}
fn fields(v:&V)->Option<V>{Some(V::Array(v.as_array()?.iter().map(field).collect::<Option<_>>()?))}
pub const CN:&[(&str,&str)]=&[
 ("connection-display-style","mode"),("connection-show-closed-only","closed_only"),("quick-filter-enabled","quick"),
 ("quick-filter-regex","exclude"),("search-hidden-columns","hidden"),("source-ip-label-list","source_labels"),
 ("show-full-proxy-chain","full"),("proxy-chain-direction","reverse"),("connection-table-columns","columns"),
 ("table-column-width","widths"),("table-column-pinning","pinned"),("table-width-mode","manual"),
 ("connection-table-size","small"),("table-sorting","sorts"),("table-grouping","groups"),("table-expanded","expanded"),
 ("connection-card-lines","lines"),("connection-card-group-key","card_group"),("connection-sort-type","sort"),("connection-sort-direction","desc")];
pub const LOG:&[(&str,&str)]=&[("log-level","level"),("log-filter-regex","hide"),("log-filter-enabled","enabled"),("log-retention-limit","limit"),("log-display-style","style"),("logs-table-sorting","sorting"),("scroll-animation-effect","animation")];
pub fn decode(k:&str,v:&str)->Option<V>{
    let parse=||serde_json::from_str::<V>(v).ok();
    Some(match k{
      "connection-display-style"=>matches!(v,"auto"|"card"|"table").then(||json!(v))?,
      "connection-table-size"=>json!(match v{"small"=>true,"large"=>false,_=>return None}),
      "table-width-mode"=>json!(match v{"manual"=>true,"auto"=>false,_=>return None}),
      "proxy-chain-direction"=>json!(match v{"reverse"=>true,"normal"=>false,_=>return None}),
      "connection-sort-direction"=>json!(match v{"desc"=>true,"asc"=>false,_=>return None}),
      "connection-sort-type"=>json!(match v{"geo"|"geoip"=>"host","download"=>"download","upload"=>"upload","downloadSpeed"=>"dl","uploadSpeed"=>"ul",_=>id(v,false)}),
      "connection-card-group-key"=>if v=="null"||v.is_empty(){json!("")}else{field(&json!(v.trim_matches('"')))?},
      "connection-table-columns"|"table-grouping"=>fields(&parse()?)?,
      "connection-card-lines"=>V::Array(parse()?.as_array()?.iter().map(fields).collect::<Option<_>>()?),
      "table-column-width"=>{let mut out=json!({});for (key,n) in parse()?.as_object()?{
        out[id(key,false)]=json!(n.as_f64()?.clamp(1.,10000.) as i32);
      }out},
      "table-column-pinning"=>{let p=parse()?;let mut out=json!({});for side in ["left","right"]{
        for key in p[side].as_array()?{out[id(key.as_str()?,false)]=json!(side)}
      }out},
      "table-expanded"=>{let mut out=Vec::new();for (path,on) in parse()?.as_object()?{
        if on.as_bool()?{let mut s=String::new();let mut rest=path.as_str();
          loop{
            let (key,name)=rest.split_once(':')?;
            let split=name.match_indices('>').find(|(i,_)|!name[..*i].ends_with('=')
                &&name[*i+1..].split_once(':').is_some_and(|(k,_)|field(&json!(k)).is_some()));
            let n=split.map_or(name.len(),|(i,_)|i);
            s.push_str(&format!("/{}:{n}:{}",id(key,false),&name[..n]));
            if split.is_none(){break}
            rest=&name[n+1..];
          }
        out.push(s)}
      }json!(out)},
      "table-sorting"|"logs-table-sorting"=>{let mut list=serde_json::from_str::<Vec<crate::sorting::Sort>>(v).ok()?;
        if k=="table-sorting"{for sort in &mut list{sort.id=id(&sort.id,false).to_owned()}}
        json!(list)},
      "source-ip-label-list"=>{serde_json::from_str::<Vec<log_settings::Label>>(v).ok()?;parse()?},
      "custom-themes"|"group-test-urls"|"icon-reflect-list"|"overview-card-order"|"settings-menu-order"=>parse()?.as_array().map(|a|json!(a))?,
      "keyboard-shortcuts"|"hidden-group-map"|"hidden-settings-items"|"proxy-folders"=>parse()?.as_object().map(|a|json!(a))?,
      "auto-disconnect-idle-udp-time"|"speedtest-timeout"|"log-retention-limit"|"blur-intensity"|"low-latency"|"medium-latency"|"min-proxy-card-width"|"proxy-group-icon-margin"|"proxy-group-icon-size"|"number-of-charts-in-sidebar"|"dashboard-transparent"=>{
        let n=v.parse::<f64>().ok()?;if !n.is_finite()||n<0.{return None}json!(n)},
      "language"|"font"|"emoji"|"custom-background-image"|"custom-css"|"default-theme"|"dark-theme"|"quick-filter-regex"|"log-filter-regex"|"log-level"|"log-display-style"|"rule-display-style"|"geoip-info-api"|"ip-check-primary-api"|"ip-check-secondary-api"|"earth-ip-info-api"|"earth-visual-mode"|"earth-projection"|"proxy-card-size"|"proxy-folder-mode-setting"|"proxy-preview-type"|"proxy-search-mode"|"proxy-sort-type"|"speedtest-mode"|"connection-history-auto-cleanup-interval"|"speedtest-url"|"import-settings-url"|"geoip-country-database-url"|"geoip-asn-database-url"=>json!(v),
      _=>json!(v.parse::<bool>().ok()?)
    })
}
pub fn project(m:&mut Map,changes:&Map,initial:bool)->Result<(),()>{
    let mut c=object(m,C)?;let mut l=object(m,L)?;let mut p=object(m,P)?;
    if initial {
        if c["source_labels"].as_array().is_some_and(Vec::is_empty)&&l["labels"].as_array().is_some_and(|v|!v.is_empty()){
            c["source_labels"]=l["labels"].clone();
        }
        if l["density"]=="small"{c["small"]=json!(true)}
        if c["source_labels"].is_null() {
            if c["labels"].as_object().is_some_and(|o|!o.is_empty()){
                let mut old:connection_fields::Options=serde_json::from_value(c.clone()).map_err(|_|())?;
                old.migrate_labels();c["source_labels"]=json!(old.source_labels);
            }else if l["labels"].is_array(){c["source_labels"]=l["labels"].clone()}
        }
        if c["small"].is_null()&&l["density"].is_string(){c["small"]=json!(l["density"]=="small")}
    }
    for (k,v) in changes{
        let Some(value)=decode(k,v) else{if initial{skip();continue}else{return Err(())}};
        if let Some((_,field))=CN.iter().find(|x|x.0==k){
            if !initial||c[*field].is_null(){c[*field]=value}
        }else if let Some((_,field))=LOG.iter().find(|x|x.0==k){
            if !initial||l[*field].is_null(){l[*field]=value}
        }
        m.insert(slot(k),v.clone());
    }
    if c["source_labels"].is_array(){l["labels"]=c["source_labels"].clone()}
    if let Some(small)=c["small"].as_bool(){l["density"]=json!(if small{"small"}else{"large"})}
    if (!initial||p["language"].is_null())&&let Some(lang)=changes.get("language"){
        p["language"]=json!(if lang.starts_with("zh"){"Chinese"}else{"English"});
    }
    if (!initial||p["theme"].is_null())&&(changes.contains_key("auto-theme")||changes.contains_key("default-theme")){
        p["theme"]=json!(if m.get(&slot("auto-theme")).is_none_or(|v|v!="false"){"System"}
            else if m.get(&slot("default-theme")).is_some_and(|v|v.starts_with("dark")){"Dark"}else{"Light"});
    }
    serde_json::from_value::<connection_fields::Options>(c.clone()).map_err(|_|())?;
    m.insert(C.into(),c.to_string());m.insert(L.into(),l.to_string());m.insert(P.into(),p.to_string());Ok(())
}
pub fn init(s:&Storage)->Result<(),()>{
    SKIPPED.with(|n|n.set(0));
    seed(s).inspect_err(|_|{
        PLACEHOLDER.with(|v|v.set(true));
        let mut m=Map::new();
        m.insert(P.into(),json!({"backends_imported":true}).to_string());
        quarantine(&mut m);
        CURRENT.with(|v|v.replace(Some(m)));
    })
}
fn seed(s:&Storage)->Result<(),()>{
    let read=|k:&str|s.get_item(k).map_err(|_|());
    UNSAFE.with(|v|v.set(false));
    if read(KEY)?.is_some(){
        let m=snapshot(s,true)?;
        CURRENT.with(|v|v.replace(Some(m)));
        return Ok(())
    }
    let mut m=inherit(s)?;
    if unsafe_storage(){quarantine(&mut m)}
    if commit(s,m.clone()).is_err(){
        quarantine(&mut m);
        MEMORY_ONLY.with(|v|v.set(true));
        CURRENT.with(|v|v.replace(Some(m)));
    }
    Ok(())
}


fn inherit(s:&Storage)->Result<Map,()>{
    let read=|k:&str|s.get_item(k).map_err(|_|());
    let stable=read("nodekeep-beta/reset")?.is_none();
    let old=|k:&str|crate::legacy::read(read,stable,k);
    let mut m=Map::new();let mut changes=Map::new();
    for k in [C,L,P]{if let Some(v)=read(k)?{m.insert(k.into(),v);}}
    isolate(&mut m);
    // Compare native and legacy arrays separately before any lossy cleanup.
    crate::traffic_order::once(&mut m,C);
    for k in keys(){
        let mut val=read(&slot(k))?.or(old(&format!("config/{k}"))?);
        if val.is_none(){val=match k{
          "show-selected-for-now-node"=>old("config/show-seleted-for-now-node")?,
          "connection-table-size"=>old("config/connecticon-table-size")?,
          "connection-display-style"=>old("config/use-connection-card")?.or(old("config/use-connecticon-card")?).and_then(|v|Some(if v.parse::<bool>().ok()?{"card"}else{"table"}.into())),
          "earth-ip-info-api"=>old("config/earth-origin-source")?.and_then(|v|match v.as_str(){"china"=>Some("ipip.net".into()),"global"=>Some("ip.sb".into()),_=>None}),
          "ip-check-secondary-api"=>old("config/geoip-info-api")?.filter(|v|matches!(v.as_str(),"ip.sb"|"ipwho.is"|"ipapi.is")),
          _=>None}}
        if let Some(mut v)=val{
            if matches!(k,"automatic-disconnection"|"disconnect-on-rule-disable")&&v.parse::<bool>().is_err(){skip()}
            if matches!(k,"automatic-disconnection"|"disconnect-on-rule-disable")&&v!="true"{v="false".into()}
            v=normalize(k,crate::traffic_order::imported(k,v));
            changes.insert(k.into(),v);
        }
    }
    for (k,pack) in [("connection-history-aggregation-type",""),("connection-history-sorting",""),("connection-search-history",C),("log-search-history",L),("collapse-group-map",""),("proxy-group-filter-map",""),("ipv6-map","")]{
        let key=format!("cache/{k}");let mut value=read(&slot(&key))?.or(old(&key)?);
        if value.is_none()&&matches!(k,"collapse-group-map"|"ipv6-map"|"log-search-history"){value=old(&format!("config/{k}"))?}
        if let Some(v)=value{
            if pack.is_empty(){m.insert(slot(&key),v);}else if let Ok(a)=serde_json::from_str::<Vec<String>>(&v){
                let mut o=object(&m,pack)?;if o["history"].is_null(){o["history"]=json!(a);m.insert(pack.into(),o.to_string());}
            }
        }
    }
    let mut p=object(&m,P)?;
    if p["backends"].as_array().is_none_or(Vec::is_empty)&&let Some(raw)=p["endpoint"].as_str(){
        let b=json!({"id":"b-legacy","endpoint":raw,"password":"","label":null});
        p["backends"]=json!([b]);p["active_id"]=json!("b-legacy");
        p.as_object_mut().unwrap().remove("endpoint");
    }
    if p["backends_imported"]!=true&&let Some(raw)=old("setup/api-list")?{
        let list=serde_json::from_str::<Vec<V>>(&raw).unwrap_or_else(|_|{skip();vec![]});
        let active=old("setup/active-uuid")?;
        // Nested channels are an older stable format, not beta profiles.
        let channels=if read("nodekeep-beta/setup/api-list")?.is_none(){
            crate::legacy::channels(&list)
        }else{Vec::new()};
        if p["backends"].is_null(){p["backends"]=json!([])}
        for entry in list.iter().chain(&channels){
            let Some(b)=settings::import_backend(entry)else{skip();continue};
            if list.iter().chain(&channels).filter(|v|v["uuid"]==b.id).count()!=1{skip();continue}
            if p["active_id"].is_null()&&active.as_ref()==Some(&b.id)&&list.iter().any(|v|v["uuid"]==b.id){p["active_id"]=json!(b.id)}
            if p["backends"].as_array().ok_or(())?.iter().any(|v|v["id"]==b.id){continue}
            p["backends"].as_array_mut().ok_or(())?.push(json!(b));
        }
    }
    if p["language"].is_null()&&!changes.contains_key("language")&&web_sys::window().and_then(|w|w.navigator().language()).is_some_and(|l|l.starts_with("zh")){p["language"]=json!("Chinese")}
    p["imported"]=json!(true);p["backends_imported"]=json!(true);m.insert(P.into(),p.to_string());
    project(&mut m,&changes,true)?;
    Ok(m)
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

pub fn normalize(k:&str,mut v:String)->String{
    if matches!(k,"connection-table-columns"|"connection-card-lines"|"source-ip-label-list"|"table-grouping")
        &&let Ok(mut items)=serde_json::from_str::<V>(&v){
            clean_list(k,&mut items);v=items.to_string()
        }
    if k=="geoip-info-api"&&v=="ipip.net"{v="ip.sb".into()}
    if matches!(k,"default-theme"|"dark-theme"){v=match v.as_str(){"dark-apple"=>"dark","lofi"|"wireframe"=>"light","black"|"business"=>"dark-neutral",_=>&v}.into()}
    v
}
pub fn import_value(k:&str,v:String)->(String,usize){
    let before=skipped();
    let v=normalize(k,v);
    let n=SKIPPED.with(|count|count.replace(before))-before;
    (v,n)
}
