// MMDB v2 search and typed data decoding. Only the stream and IDB transactions
// are delegated to the browser. No address is sent to the database host.
use std::{cell::RefCell, collections::{BTreeMap,VecDeque}, net::IpAddr, rc::Rc};
use wasm_bindgen::prelude::*;
use serde_json::{Value as V,json};
use crate::{settings::Language,proxies::setting,browser::monotonic_ms};
type Result<T>=std::result::Result<T,JsValue>;
const CHUNK:usize=256*1024;
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch,js_name=nkGeoSource)]
    async fn source(url:&str,fresh:bool)->Result<JsValue>;
    #[wasm_bindgen(catch,js_name=nkGeoCommit)]
    async fn commit(url:&str,file:&JsValue,valid:bool)->Result<JsValue>;
    #[wasm_bindgen(catch,js_name=nkGeoRead)]
    async fn chunk(id:&str,n:usize)->Result<JsValue>;
}
struct Reader{
    kind:String,id:String,size:usize,count:usize,width:usize,ip:u64,base:usize,
    blocks:RefCell<VecDeque<(usize,Rc<Vec<u8>>)>>,
    records:RefCell<BTreeMap<usize,V>>
}
fn number(bytes:&[u8])->usize{bytes.iter().fold(0,|n,v|(n<<8)|*v as usize)}
impl Reader{
    async fn read(&self,mut at:usize,len:usize)->Result<Vec<u8>>{
        if at>self.size||len>self.size-at||len>CHUNK{return Err(JsValue::NULL)}
        let mut out=Vec::with_capacity(len);
        while out.len()<len{
            let index=at/CHUNK;
            let cached=self.blocks.borrow().iter().find(|(n,_)|*n==index).map(|(_,v)|v.clone());
            let bytes=if let Some(v)=cached{v}else{
                let val=chunk(&self.id,index).await?;
                if !val.is_instance_of::<js_sys::Uint8Array>(){return Err(JsValue::UNDEFINED)}
                let bytes=Rc::new(js_sys::Uint8Array::new(&val).to_vec());
                let mut cache=self.blocks.borrow_mut();
                if cache.len()>=8{cache.pop_front();}
                cache.push_back((index,bytes.clone()));bytes
            };
            let pos=at%CHUNK;
            if pos>=bytes.len(){return Err(JsValue::NULL)}
            let n=(len-out.len()).min(bytes.len()-pos);
            out.extend_from_slice(&bytes[pos..pos+n]);at+=n;
        }
        Ok(out)
    }
    async fn decode(&self,mut at:usize,depth:u8,budget:&mut usize)->Result<(V,usize)>{
        if depth>32||*budget==0{return Err(JsValue::NULL)}
        *budget-=1;
        let head=self.read(at,1).await?[0] as usize;at+=1;
        let mut kind=head>>5;
        if kind==1{
            let i=(head>>3)&3;
            let mut n=number(&self.read(at,i+1).await?);
            if i<3{n|=(head&7)<<((i+1)*8)}
            let dest=self.base.checked_add(n).and_then(|n|n.checked_add([0,2048,526336,0][i])).ok_or(JsValue::NULL)?;
            return Ok((Box::pin(self.decode(dest,depth+1,budget)).await?.0,at+i+1))
        }
        if kind==0{kind=self.read(at,1).await?[0] as usize+7;at+=1}
        let mut len=head&31;
        if len>=29{
            let count=len-28;
            len=[0,29,285,65821][count]+number(&self.read(at,count).await?);at+=count;
        }
        if kind==7||kind==11{
            if len>*budget{return Err(JsValue::NULL)}
            let mut out=if kind==7{json!({})}else{V::Null};
            for _ in 0..len{
                if kind==7{
                    let (k,end)=Box::pin(self.decode(at,depth+1,budget)).await?;
                    let (v,end)=Box::pin(self.decode(end,depth+1,budget)).await?;
                    out[k.as_str().ok_or(JsValue::NULL)?]=v;at=end
                }else{at=Box::pin(self.decode(at,depth+1,budget)).await?.1}
            }
            return Ok((out,at))
        }
        if kind==14{return Ok((json!(len!=0),at))}
        let data=self.read(at,len).await?;
        let v=match kind{
            2=>V::String(String::from_utf8(data).map_err(|_|JsValue::NULL)?),
            5|6 if len<=4=>json!(number(&data)),
            3 if len==8=>json!(f64::from_be_bytes(data.try_into().unwrap())),
            15 if len==4=>json!(f32::from_be_bytes(data.try_into().unwrap())),
            3|4|8|9|10|15=>V::Null,
            _=>return Err(JsValue::NULL)
        };
        Ok((v,at+len))
    }
    async fn open(file:&JsValue)->Result<Self>{
        let get=|k:&str|js_sys::Reflect::get(file,&k.into());
        let size=get("size")?.as_f64().ok_or(JsValue::NULL)? as usize;
        let mut reader=Self{kind:String::new(),id:get("id")?.as_string().ok_or(JsValue::NULL)?,size,count:0,width:0,ip:0,base:0,blocks:Default::default(),records:Default::default()};
        let start=size.saturating_sub(128*1024);
        let tail=reader.read(start,size-start).await?;
        let mark=b"\xab\xcd\xefMaxMind.com";
        let meta=start+tail.windows(mark.len()).rposition(|v|v==mark).ok_or(JsValue::NULL)?+mark.len();
        reader.base=meta;
        let data=reader.decode(meta,0,&mut 8192).await?.0;
        let n=|k:&str|data[k].as_u64().ok_or(JsValue::NULL);
        reader.kind=data["database_type"].as_str().unwrap_or_default().into();
        reader.ip=n("ip_version")?;
        reader.count=n("node_count")? as usize;
        let bits=n("record_size")?;
        if !matches!(bits,24|28|32)||!matches!(reader.ip,4|6)||reader.count==0{return Err(JsValue::NULL)}
        reader.width=bits as usize/4;
        reader.base=reader.width.checked_mul(reader.count).and_then(|n|n.checked_add(16)).filter(|n|*n<meta).ok_or(JsValue::NULL)?;
        reader.read(0,reader.width).await?;
        Ok(reader)
    }
    async fn load(url:&str)->Result<Self>{
        let file=source(url,false).await?;
        let mut old=None;
        if !file.is_null()&&let Ok(reader)=Self::open(&file).await{
            if js_sys::Date::now()-js_sys::Reflect::get(&file,&"updated".into())?.as_f64().unwrap_or_default()<=2592000000.{return Ok(reader)}
            old=Some(reader)
        }
        let latest=async{
            let file=source(url,true).await?;
            let result=Self::open(&file).await;
            let winner=commit(url,&file,result.is_ok()).await?;
            if winner.is_object(){return Self::open(&winner).await}
            result
        }.await;
        latest.or_else(|e|old.ok_or(e))
    }
    async fn lookup(&self,addr:IpAddr)->Result<V>{
        let (bits,n)=match addr{
            IpAddr::V4(ip)=>(u32::from(ip) as u128,if self.ip==6{128}else{32}),
            IpAddr::V6(ip) if self.ip==6=>(u128::from(ip),128),
            _=>return Ok(V::Null)
        };
        let mut node=0;
        for i in (0..n).rev(){
            if node>=self.count{break}
            let v=self.read(node*self.width,self.width).await?;
            let side=((bits>>i)&1) as usize;
            node=if self.width==7{
                if side==0{number(&v[..3])|((v[3] as usize&240)<<20)}
                else{number(&v[4..])|((v[3] as usize&15)<<24)}
            }else{let len=self.width/2;number(&v[side*len..(side+1)*len])}
        }
        if node<=self.count{return Ok(V::Null)}
        let Some(at)=(node-self.count).checked_add(self.base-16).filter(|n|*n>=self.base)else{return Ok(V::Null)};
        if let Some(record)=self.records.borrow().get(&at){return Ok(record.clone())}
        let v=match self.decode(at,0,&mut 8192).await{
            Ok((v,_))=>v,
            Err(e) if e.is_null()=>V::Null,
            Err(e)=>return Err(e)
        };
        let mut cache=self.records.borrow_mut();
        if cache.len()>=512{cache.pop_first();}
        cache.insert(at,v.clone());Ok(v)
    }
}

struct Pair(Reader,Reader);
impl Pair{
    async fn lookup(&self,ip:IpAddr)->Result<(V,V)>{
        Ok((self.0.lookup(ip).await?,self.1.lookup(ip).await?))
    }
}
type Answers=BTreeMap<IpAddr,String>;
#[derive(Default)]
struct Pending{
    readers:Option<Rc<Pair>>,
    busy:bool,
    answers:Answers,
    failed:bool,
    due:f64,
    backoff:f64,
    revision:u64,
}
#[derive(Default)]
pub struct Geo{
    key:Option<(u64,String,String)>,
    pending:Rc<RefCell<Pending>>,
    pub revision:u64,
    pub loading:bool,
    pub failed:bool,
    values:Answers,
}
fn url(k:&str,file:&str)->String{
    setting(k).filter(|s|!s.trim().is_empty()).unwrap_or_else(||format!("https://testingcf.jsdelivr.net/gh/P3TERX/GeoLite.mmdb@download/GeoLite2-{file}.mmdb"))
}
impl Geo{
    pub fn dirty(&self)->bool{
        let p=self.pending.borrow();
        p.revision!=self.revision||p.failed&&monotonic_ms()>=p.due
    }
    // Stays true while a background retry runs, so the button does not blink.
    pub fn retryable(&self)->bool{self.pending.borrow().failed}
    pub fn resolved(&self,s:&str)->bool{
        self.failed||s.parse::<IpAddr>().ok().is_none_or(|ip|self.values.contains_key(&ip))
    }
    pub fn value(&self,s:&str)->String{
        if self.key.is_none(){return String::new()}
        s.parse::<IpAddr>().ok().and_then(|ip|self.values.get(&ip).cloned()).unwrap_or_default()
    }
    pub fn sync(&mut self,enabled:bool,generation:u64,lang:Language,data:&crate::connections::Snapshot){
        let key=enabled.then(||(generation,url("geoip-country-database-url","Country"),url("geoip-asn-database-url","ASN")));
        if key!=self.key{
            *self=Self::default();self.key=key;
            crate::ui::notice("geo","","info");
        }
        let Some((_,country,asn))=self.key.clone()else{return};
        let mut p=self.pending.borrow_mut();
        self.revision=p.revision;
        self.failed=p.failed;
        if p.failed&&monotonic_ms()<p.due{
            self.loading=false;self.values.clear();return
        }
        let mut ips=std::collections::BTreeSet::new();
        for row in data.active.values().chain(data.closed.iter()){
            if let Ok(ip)=crate::connection_fields::address(&row.destination).0.parse::<IpAddr>(){ips.insert(ip);}
        }
        self.values.retain(|k,_|ips.contains(k));
        for (ip,v) in std::mem::take(&mut p.answers){
            if ips.contains(&ip){self.values.insert(ip,v);}
        }
        ips.retain(|ip|!self.values.contains_key(ip));
        self.loading=!ips.is_empty();
        if p.busy||ips.is_empty(){return}
        self.failed=false;
        p.busy=true;
        let readers=p.readers.clone();
        if readers.is_none()&&!p.failed{crate::ui::notice("geo",lang.text("Downloading GeoIP databases…","正在下载归属信息数据库…"),"info")}
        let weak=Rc::downgrade(&self.pending);
        wasm_bindgen_futures::spawn_local(async move{
            let result:Result<()>=async{
                let mut pair=if let Some(readers)=readers{readers}else{
                    use std::{future::Future,task::Poll};
                    let mut first=std::pin::pin!(Reader::load(&country));
                    let mut second=std::pin::pin!(Reader::load(&asn));
                    let (mut a,mut b)=(None,None);
                    std::future::poll_fn(|cx|{
                        if a.is_none()&&let Poll::Ready(v)=first.as_mut().poll(cx){a=Some(v)}
                        if b.is_none()&&let Poll::Ready(v)=second.as_mut().poll(cx){b=Some(v)}
                        if a.is_some()&&b.is_some(){Poll::Ready(())}else{Poll::Pending}
                    }).await;
                    let (a,b)=(a.unwrap()?,b.unwrap()?);
                    let Some(p)=weak.upgrade()else{return Ok(())};
                    let pair=Rc::new(Pair(a,b));
                    p.borrow_mut().readers=Some(pair.clone());
                    crate::ui::notice("geo","","info");
                    pair
                };
                for ip in ips{
                    if weak.strong_count()==0{return Ok(())}
                    let mut records=pair.lookup(ip).await;
                    if records.as_ref().err().is_some_and(|e|e.is_undefined()){
                        // A chunk was evicted since open. Revalidate both manifests once.
                        pair=Rc::new(Pair(Reader::load(&country).await?,Reader::load(&asn).await?));
                        if let Some(p)=weak.upgrade(){p.borrow_mut().readers=Some(pair.clone())}
                        records=pair.lookup(ip).await;
                    }
                    let (a,b)=records?;
                    let names=&a["country"]["names"];
                    let country=names[lang.code()].as_str().or_else(||names["en"].as_str())
                        .filter(|v|!v.is_empty()).or_else(||a["country"]["iso_code"].as_str()).unwrap_or("");
                    let org=b["autonomous_system_organization"].as_str().unwrap_or("");
                    let text=[country,org].into_iter().filter(|v|!v.is_empty()).collect::<Vec<_>>().join(" / ");
                    let Some(p)=weak.upgrade()else{return Ok(())};
                    let mut p=p.borrow_mut();
                    p.answers.insert(ip,text);p.revision+=1;
                }
                Ok(())
            }.await;
            if let Some(p)=weak.upgrade(){
                let mut p=p.borrow_mut();p.busy=false;p.revision+=1;
                if result.is_err(){
                    if !p.failed{crate::ui::notice("geo",lang.text("GeoIP download failed. Check database URLs.","归属信息数据库下载失败，可在设置里检查地址"),"failure")}
                    p.readers=None;p.answers.clear();p.failed=true;
                    p.backoff=(p.backoff*2.).clamp(60000.,1800000.);
                    p.due=monotonic_ms()+p.backoff;
                }else{p.failed=false;p.backoff=0.}
                drop(p);
                crate::browser::publish_geo();
            }
        });
    }
}
impl Drop for Geo{
    fn drop(&mut self){if self.key.is_some(){crate::ui::notice("geo","","info")}}
}

// City lookups use a separate, explicitly requested generation. No destination
// address leaves this reader. Cache lifetime is one generation and language.
#[wasm_bindgen]
pub struct Cities {
    db:Reader,
    cache:RefCell<BTreeMap<IpAddr,V>>,
    lang:RefCell<String>,
    stopped:std::cell::Cell<bool>,
}
#[wasm_bindgen]
pub async fn open_city(file:JsValue)->Result<Cities>{
    let db=Reader::open(&file).await?;
    if !db.kind.to_ascii_lowercase().contains("city"){return Err(JsValue::NULL)}
    Ok(Cities{db,cache:Default::default(),lang:Default::default(),stopped:Default::default()})
}
impl Cities{
    async fn get(&self,ip:&str)->Result<V>{
        let Ok(ip)=ip.parse::<IpAddr>()else{return Ok(V::Null)};
        if let Some(v)=self.cache.borrow().get(&ip){return Ok(v.clone())}
        let record=self.db.lookup(ip).await?;
        let names=|k:&str|{
            let labels=&record[k]["names"];
            labels[&*self.lang.borrow()].as_str().or_else(||labels["en"].as_str()).unwrap_or("")
                .split(['(','（']).next().unwrap_or("").trim().to_owned()
        };
        let mut value=V::Null;
        if let (Some(lat),Some(lng))=(record["location"]["latitude"].as_f64(),record["location"]["longitude"].as_f64())
            &&lat.abs()<=90.&&lng.abs()<=180.{
            value=json!({"lat":lat,"lng":lng,"city":names("city"),"country":names("country")});
        }
        let mut cache=self.cache.borrow_mut();
        if cache.len()>=8192{cache.pop_first();}
        cache.insert(ip,value.clone());
        Ok(value)
    }
}
#[wasm_bindgen]
impl Cities{
    pub fn stop(&self){self.stopped.set(true)}
    pub async fn locate(&self,raw:String)->Result<String>{
        type Entry=(String,String,bool,u64,u64,u64);
        let (lang,origin,rows):(String,crate::checks::Info,Vec<Entry>)=serde_json::from_str(&raw).map_err(|_|JsValue::NULL)?;
        if *self.lang.borrow()!=lang{self.lang.replace(lang);self.cache.borrow_mut().clear()}
        let mut local=self.get(&origin.ip).await?;
        if let Some([lat,lng])=origin.coords{
            local["lat"]=json!(lat);local["lng"]=json!(lng);
            if !origin.city.is_empty(){local["city"]=json!(origin.city)}
            if !origin.country.is_empty(){local["country"]=json!(origin.country)}
        }
        if local.is_null(){return Ok("[]".into())}
        local["direct"]=json!(rows.iter().all(|r|r.2));local["count"]=json!(rows.len());
        let mut routes=BTreeMap::<String,(V,u64,u64,u64,bool,BTreeMap<String,u64>)>::new();
        for (ip,host,direct,down,up,total) in rows{
            if self.stopped.get(){return Err(JsValue::NULL)}
            let v=self.get(&ip).await?;
            if v.is_null(){continue}
            let key=format!("{:.4},{:.4}",v["lat"].as_f64().unwrap(),v["lng"].as_f64().unwrap());
            let (_,n,d,u,all,hosts)=routes.entry(key).or_insert_with(||(v,0,0,0,true,BTreeMap::new()));
            *n+=1;*d=d.saturating_add(down);*u=u.saturating_add(up);*all&=direct;
            let bytes=hosts.entry(host).or_default();*bytes=bytes.saturating_add(total);
        }
        let mut points=vec![local];
        for (mut v,n,d,u,all,hosts) in routes.into_values(){
            let mut top=hosts.into_iter().collect::<Vec<_>>();
            top.sort_by_key(|x|std::cmp::Reverse(x.1));top.truncate(5);
            v["count"]=json!(n);v["down"]=json!(d);v["up"]=json!(u);
            v["direct"]=json!(all);v["hosts"]=json!(top);
            points.push(v);
        }
        points[1..].sort_by_key(|v|std::cmp::Reverse(v["count"].as_u64()));
        Ok(serde_json::to_string(&points).unwrap())
    }
}
