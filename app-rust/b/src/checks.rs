use serde::{Serialize, Deserialize};
use wasm_bindgen::prelude::*;
use std::cell::RefCell;
use crate::proxies::setting;

pub const API:[&str;4]=["ipip.net","ip.sb","ipwho.is","ipapi.is"];
const URL:[&str;4]=["https://myip.ipip.net/json","https://api.ip.sb/geoip","https://ipwho.is","https://api.ipapi.is"];
const HOST:[&str;4]=["apps.bdimg.com","www.cloudflare.com","github.githubassets.com","yt3.ggpht.com"];
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch,js_name=nkCheck)]
    async fn request(key:usize,url:&str,image:bool)->Result<JsValue,JsValue>;
    #[wasm_bindgen(js_name=nkCancel)]
    fn cancel(key:usize);
}
#[derive(Default,Clone,Serialize,Deserialize)]
pub struct Info {
    pub ip:String,pub country:String,pub region:String,pub city:String,pub org:String,
    pub coords:Option<[f64;2]>,
}
fn parse(i:usize,s:&str)->Option<Info>{
    let v:serde_json::Value=serde_json::from_str(s).ok()?;
    if (i==0&&v["ret"]!="ok")||(i==2&&v["success"]!=true)||(i==3&&v.get("error").is_some()){return None}
    let field=|k:&str|v.pointer(k).and_then(|v|v.as_str()).unwrap_or("").trim().to_owned();
    let ip=field(if i==0{"/data/ip"}else{"/ip"});
    ip.parse::<std::net::IpAddr>().ok()?;
    let (lat,lon)=if i==3{("lat","lon")}else{("latitude","longitude")};
    let coords=v[lat].as_f64().zip(v[lon].as_f64()).filter(|(a,b)|a.abs()<=90.&&b.abs()<=180.).map(|(a,b)|[a,b]);
    let mut out=Info{ip,coords,country:field("/country"),region:field("/region"),city:field("/city"),..Default::default()};
    out.org=match i{
        0=>{
            out.country=field("/data/location/0");out.region=field("/data/location/1");out.city=field("/data/location/2");
            v["data"]["location"].as_array().into_iter().flatten().skip(3).filter_map(|x|x.as_str()).filter(|x|!x.is_empty()).collect::<Vec<_>>().join(" ")
        }
        1=>[field("/organization"),field("/asn_organization")].into_iter().find(|s|!s.is_empty()).unwrap_or_default(),
        2=>field("/connection/org"),
        _=>{out.country=field("/cc");[field("/asn_org"),field("/company_name")].into_iter().find(|s|!s.is_empty()).unwrap_or_default()}
    };
    Some(out)
}
#[derive(Default)]
pub struct State {
    pub active:bool,pub running:bool,pub times:[Vec<u32>;4],
    pub results:[Option<Result<Info,()>>;4],pub busy:[bool;4],
    epoch:u32, rounds:[u32;4], left:u8,pub revision:u64,
}
thread_local!{pub static STATE:RefCell<State>=RefCell::new(State::default());}
pub fn source(n:usize)->usize{
    let key=["ip-check-primary-api","ip-check-secondary-api","earth-ip-info-api"][n];
    let val=setting(key).unwrap_or_default();
    API.iter().position(|x|*x==val).unwrap_or(usize::from(n==1))
}
pub fn lookup(i:usize,force:bool){
    let Some(round)=STATE.with_borrow_mut(|s|{
        if !s.active||(!force&&(s.busy[i]||s.results[i].is_some())){return None}
        s.rounds[i]+=1;s.busy[i]=true;s.revision+=1;Some(s.rounds[i])
    })else{return};
    cancel(i);
    wasm_bindgen_futures::spawn_local(async move{
        if !STATE.with_borrow(|s|s.active&&s.rounds[i]==round){return}
        let result=request(i,URL[i],false).await.ok().and_then(|v|v.as_string()).and_then(|s|parse(i,&s)).ok_or(());
        STATE.with_borrow_mut(|s|if s.active&&s.rounds[i]==round{s.busy[i]=false;s.results[i]=Some(result);s.revision+=1});
    });
}
pub fn measure(){
    let Some(epoch)=STATE.with_borrow_mut(|s|{
        if s.running||!s.active{return None}
        s.running=true;s.left=4;s.times=Default::default();s.revision+=1;Some(s.epoch)
    })else{return};
    for (i,host) in HOST.iter().enumerate(){
        wasm_bindgen_futures::spawn_local(async move{
            for _ in 0..10{
                if !STATE.with_borrow(|s|s.active&&s.epoch==epoch){return}
                let url=format!("https://{host}/favicon.ico?_={}",js_sys::Date::now());
                let ms=request(4+i,&url,true).await.ok().and_then(|v|v.as_f64()).unwrap_or_default().round() as u32;
                STATE.with_borrow_mut(|s|if s.active&&s.epoch==epoch{s.times[i].push(ms);s.revision+=1});
            }
            STATE.with_borrow_mut(|s|if s.active&&s.epoch==epoch{s.left-=1;s.running=s.left!=0;s.revision+=1});
        });
    }
}
pub fn show(on:bool,network:bool,earth:bool){
    let start=STATE.with_borrow_mut(|s|{
        if s.active==on{return false}
        s.epoch+=1;s.active=on;s.running=false;s.busy=[false;4];s.revision+=1;
        for i in 0..4{s.rounds[i]+=1}
        if !on{for i in 0..8{cancel(i)}}
        on
    });
    if start{auto(network,earth)}
}
pub fn auto(network:bool,earth:bool){
    if network&&setting("auto-connection-check").as_deref()!=Some("false")&&STATE.with_borrow(|s|s.times.iter().all(Vec::is_empty)){measure()}
    if setting("auto-ip-check").as_deref()!=Some("false"){
        if network{lookup(source(0),false);lookup(source(1),false)}
        if earth{lookup(source(2),false)}
    }
}
