// One connection per document. Never retain a borrow of the page across I/O.
use crate::idb::*;
use crate::geo_rules::{self,Decision};
use js_sys::{Array,Function,Promise,Reflect,Uint8Array};
use std::{cell::{Cell,RefCell},rc::Rc,collections::{HashMap,HashSet}};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture,spawn_local,future_to_promise};
const BLOCK:u32=256*1024;
pub const CITY:&str="earth:https://cdn.jsdelivr.net/npm/dbip-city-lite/dbip-city-lite.mmdb.gz";
thread_local!{
    static OPEN:RefCell<Option<Promise>>=const{RefCell::new(None)};
    static DOWNLOADS:RefCell<HashMap<String,Promise>>=RefCell::new(HashMap::new());
}
fn text(v:J)->R<String>{v.as_string().ok_or(J::NULL)}
fn id(v:&J)->R<String>{text(get(v,"id")?)}
fn generation(s:&str)->bool{
    let mut it=s.split('-');
    it.next().is_some_and(|n|n.parse::<u64>().is_ok())&&
        (0..4).all(|_|it.next().is_some_and(|n|n.parse::<u32>().is_ok()))&&it.next().is_none()
}
fn size(file:&J)->R<u32>{
    if !generation(&id(file)?){return Err(J::NULL)}
    geo_rules::usable_size(get(file,"size")?.as_f64()).ok_or(J::NULL)
}
// A refresh compares only old?.id, even if the record cannot be opened.
fn previous_id(file:&J)->R{
    if file.is_object(){get(file,"id")}else{Ok(J::UNDEFINED)}
}
async fn database()->R{
    let p=OPEN.with_borrow_mut(|slot|slot.get_or_insert_with(||future_to_promise(async{
        let db=open("nodekeep-rust-b/geoip",true,&["files","chunks"]).await?;
        let d=db.clone();
        let change=Closure::once_into_js(move||{
            close(&d);OPEN.set(None);let _=set(&d,"onversionchange",&J::NULL);
        });
        if let Err(e)=set(&db,"onversionchange",&change){close(&db);return Err(e)}
        let _=sweep(&db).await;Ok(db)
    })).clone());
    let result=JsFuture::from(p.clone()).await;
    if result.is_err(){OPEN.with_borrow_mut(|slot|if slot.as_ref().is_some_and(|x|js_sys::Object::is(x,&p)){*slot=None})}
    result
}
async fn query(db:&J,name:&str,method:&str,args:&[J])->R{
    transaction(db,name,method=="delete",|_,s|call(&s,method,args)).await
}
async fn current(db:&J,url:&str)->R{
    query(db,"files","get",&[url.into()]).await
}
fn pair(id:&str,n:f64)->J{Array::of2(&id.into(),&n.into()).into()}
fn range(id:&str)->R{
    call(&get(&global(),"IDBKeyRange")?,"bound",&[pair(id,0.),pair(id,9007199254740991.)])
}
async fn discard(db:&J,id:&str)->R{
    query(db,"chunks","delete",&[range(id)?]).await
}
pub async fn chunk(id:&str,n:usize)->R{
    query(&database().await?,"chunks","get",&[pair(id,n as f64)]).await
}

// Web Locks: resolve the acquisition separately from the promise held by the
// browser. Drop the callback only when request settles, even on rejection.
pub struct Lease(Option<Function>);
impl Drop for Lease{fn drop(&mut self){if let Some(f)=self.0.take(){send(&f,J::UNDEFINED)}}}
fn locks()->Option<J>{
    let manager=get(&get(&global(),"navigator").ok()?,"locks").ok()?;
    get(&manager,"request").ok()?.is_function().then_some(manager)
}
async fn acquire(name:String,shared:bool,probe:bool)->R<Lease>{
    let Some(manager)=locks()else{return Ok(Lease(None))};
    let options=object(&[("mode",if shared{"shared"}else{"exclusive"}.into()),("ifAvailable",probe.into())])?;
    let(ready,ok,no)=deferred();
    let(held,release,_)=deferred();
    let cb=Closure::<dyn FnMut(J)->J>::new(move|lock:J|{
        send(&ok,lock.clone());
        if lock.is_truthy(){held.clone().into()}else{J::UNDEFINED}
    });
    let pending=call(&manager,"request",&[name.into(),options,cb.as_ref().clone()])?.dyn_into::<Promise>()?;
    spawn_local(async move{
        if let Err(e)=JsFuture::from(pending).await{send(&no,e)}
        drop(cb)
    });
    if !JsFuture::from(ready).await?.is_truthy(){return Err(J::NULL)}
    Ok(Lease(Some(release)))
}
async fn sweep(db:&J)->R<()>{
    let keys=query(db,"chunks","getAllKeys",&[]).await?.dyn_into::<Array>()?;
    let mut ids=HashSet::new();
    for k in keys.iter(){
        let k=k.dyn_into::<Array>()?;
        let name=text(k.get(0))?;
        if k.length()!=2||!generation(&name)||k.get(1).as_f64().is_none(){return Err(J::NULL)}
        ids.insert(name);
    }
    for name in ids{
        if locks().is_none(){
            let time=name.split('-').next().and_then(|s|s.parse::<f64>().ok()).ok_or(J::NULL)?;
            if js_sys::Date::now()-time<=86400000.{continue}
        }
        let Ok(_writer)=acquire(format!("geo:{name}"),false,true).await else{continue};
        let Ok(_reader)=acquire(format!("city-reader:{name}"),false,true).await else{continue};
        let mut used=false;
        for f in query(db,"files","getAll",&[]).await?.dyn_into::<Array>()?.iter(){
            if f.is_null()||f.is_undefined(){return Err(J::NULL)}
            used|=previous_id(&f)?==name||(f.is_object()&&get(&f,"prior")?==name);
        }
        if !used{discard(db,&name).await?;}
    }
    Ok(())
}
pub fn retire(name:String){
    if locks().is_none(){return}
    spawn_local(async move{
        let Ok(_guard)=acquire(format!("city-reader:{name}"),false,true).await else{return};
        let Ok(db)=database().await else{return};
        if let Ok(file)=current(&db,CITY).await&&id(&file).is_ok_and(|n|n!=name){let _=discard(&db,&name).await;}
    })
}
pub async fn city_reader(mut file:J,staged:bool)->R{
    loop{
        size(&file)?;
        let name=id(&file)?;
        let lease=acquire(format!("city-reader:{name}"),true,false).await?;
        if !staged&&lease.0.is_some(){
            let latest=current(&database().await?,CITY).await?;
            if !latest.is_undefined()&&id(&latest)?!=name{file=latest;continue}
        }
        return crate::geo::open_city(file,lease).await.map(Into::into)
    }
}
pub async fn cached(url:&str)->R{
    let db=database().await?;
    let f=current(&db,url).await?;
    let Ok(bytes)=size(&f) else{return Ok(J::NULL)};
    let n=query(&db,"chunks","count",&[range(&id(&f)?)?]).await?;
    if n.as_f64()==Some(bytes.div_ceil(BLOCK)as f64){Ok(f)}else{Ok(J::NULL)}
}

pub struct Stage{
    db:J, pub file:J, name:String, signal:J, _writer:Lease,
}
impl Stage{
    pub async fn cancel(self){let _=discard(&self.db,&self.name).await;}
    pub async fn publish(&self,url:&str)->R{
        let db=&self.db;
        let file=self.file.clone();
        let prior=get(&file,"prior")?;
        let key=J::from_str(url);
        let signal=self.signal.clone();
        // Compare and swap within one transaction. A winning writer may
        // already have displaced our prior while we were checking the MMDB.
        let new=J::from_str(&self.name);
        let decision=Rc::new(Cell::new(Decision::Lost));
        let outcome=decision.clone();
        let old=transaction(db,"files",true,|tx,s|{
            let req=call(&s,"get",std::slice::from_ref(&key))?;
            tx.then(req.clone(),move|old|{
                let action=geo_rules::decide(&previous_id(&old)?,&prior,&new);
                active(&signal)?;
                if action==Decision::Publish{call(&s,"put",&[file.clone(),key.clone()])?;}
                outcome.set(action);
                Ok(())
            })?;
            Ok(req)
        }).await?;
        match decision.replace(Decision::Lost){
            Decision::AlreadyPublished=>return Ok(J::UNDEFINED),
            Decision::Lost=>{
                size(&old)?;
                discard(db,&self.name).await?;
                return Ok(old)
            }
            Decision::Publish=>()
        }
        // Never turn a successful commit into failure on malformed old metadata.
        let name=id(&old).ok();
        if url==CITY{
            if let Some(name)=name.filter(|s|generation(s)){retire(name)}
        }else if let Some(stale)=get(&old,"prior").ok().and_then(|v|v.as_string())
            &&generation(&stale)&&name.as_ref()!=Some(&stale)&&stale!=self.name{
            let _=discard(db,&stale).await;
        }
        Ok(J::UNDEFINED)
    }
}
pub async fn refresh(url:&str)->R{
    let p=DOWNLOADS.with_borrow_mut(|tasks|tasks.entry(url.into()).or_insert_with(||{
        let url=url.to_owned();
        future_to_promise(async move{
            let result=async{
                let abort=construct("AbortController",&[])?;
                let stage=download(&url,abort,None).await?;
                let result=async{
                    crate::geo::validate(&stage.file).await?;
                    let winner=stage.publish(&url).await?;
                    Ok(if winner.is_truthy(){winner}else{stage.file.clone()})
                }.await;
                if result.is_err(){stage.cancel().await}
                result
            }.await;
            DOWNLOADS.with_borrow_mut(|tasks|tasks.remove(&url));
            result
        })
    }).clone());
    JsFuture::from(p).await
}
fn construct(name:&str,args:&[J])->R{
    Reflect::construct(&get(&global(),name)?.dyn_into::<Function>()?,&args.iter().collect::<Array>())
}
fn active(signal:&J)->R<()>{
    if get(signal,"aborted")?.as_bool()!=Some(false){return Err(get(signal,"reason")?)}
    Ok(())
}
struct Timer{handle:Cell<J>,callback:Closure<dyn FnMut()>,ms:i32}
impl Timer{
    fn new(abort:J,city:bool)->R<Rc<Self>>{
        let callback=Closure::<dyn FnMut()>::new(move||{let _=call(&abort,"abort",&["network".into()]);});
        let timer=Rc::new(Self{handle:Cell::new(J::UNDEFINED),callback,ms:if city{30000}else{120000}});
        timer.reset()?;Ok(timer)
    }
    fn clear(&self){let _=call(&global(),"clearTimeout",&[self.handle.take()]);}
    fn reset(&self)->R<()>{
        self.clear();
        self.handle.set(call(&global(),"setTimeout",&[self.callback.as_ref().clone(),self.ms.into()])?);Ok(())
    }
}
impl Drop for Timer{fn drop(&mut self){self.clear()}}
#[derive(Default)]
struct Notice{title:String,files:Vec<(u32,f64)>,percent:i32}
thread_local!{static PROGRESS:RefCell<Option<(J,Notice)>>=const{RefCell::new(None)};}
fn notice()->Option<(J,usize)>{
    let label=call(&get(&global(),"document").ok()?,"querySelector",&["#ui-messages .info[data-key=\"geo\"] span".into()]).ok()?;
    let title=get(&label,"textContent").ok()?.as_string()?;
    PROGRESS.with_borrow_mut(|p|{
        if p.as_ref().is_none_or(|(l,_)|*l!=label){*p=Some((label.clone(),Notice{title,files:vec![],percent:-1}))}
        let (_,n)=p.as_mut()?;
        n.files.push((0,0.));Some((label,n.files.len()-1))
    })
}
fn report(slot:&Option<(J,usize)>,received:u32,total:f64){
    let Some((label,i))=slot else{return};
    if !get(label,"isConnected").is_ok_and(|v|v.is_truthy()){return}
    let title=PROGRESS.with_borrow_mut(|p|{
        let(l,n)=p.as_mut()?;if l!=label{return None}
        *n.files.get_mut(*i)?=(received,total);
        let mut sum=0.;let mut length=0.;
        for &(a,b)in &n.files{if !(b>0.&&b>=a as f64){length=0.;break}sum+=a as f64;length+=b}
        let percent=if length>0.{(100.*sum/length).floor() as i32}else{-1};
        if percent==n.percent{return None}
        n.percent=percent;
        Some(if percent<0{n.title.clone()}else{format!("{} {percent}%",n.title)})
    });
    if let Some(title)=title{let _=set(label,"textContent",&title.into());}
}

// Drive both ends concurrently. The producer owns the progress callback until
// EOF, including when decompression rejects before the fetch reader finishes.
type Progress=Box<dyn Fn(u32)>;
async fn pump(source:J,writer:J,timer:Rc<Timer>,progress:Progress)->R{
    let mut bytes=0u32;
    loop{
        let next=match run(&source,"read",&[]).await{
            Ok(v)=>v,Err(_)=>{let _=run(&writer,"abort",&["network".into()]).await;return Err("network".into())}
        };
        if get(&next,"done")?.is_truthy(){timer.clear();return run(&writer,"close",&[]).await}
        let value=get(&next,"value")?.dyn_into::<Uint8Array>()?;
        if value.length()!=0{timer.reset()?;bytes=bytes.saturating_add(value.length());progress(bytes)}
        run(&writer,"write",&[value.into()]).await?;
    }
}
async fn flush(db:&J,name:&str,batch:&mut Vec<Uint8Array>,sizes:&mut Vec<u32>)->R<()>{
    transaction(db,"chunks",true,|_,s|{
        for block in batch.drain(..){
            let key=pair(name,sizes.len()as f64);
            sizes.push(block.length());
            call(&s,"put",&[block.into(),key])?;
        }
        Ok(J::UNDEFINED)
    }).await.map_err(|e|{
        if get(&e,"name").is_ok_and(|name|name=="QuotaExceededError"){e}
        else{J::from_str("storage")}
    })?;Ok(())
}
async fn blocks(db:&J,name:&str,reader:J,signal:&J,slot:Option<(J,usize)>,total:f64,city:bool)->R<u32>{
    let mut batch=Vec::new();let mut sizes=Vec::new();
    let(mut used,mut size)=(0u32,0u32);
    let mut block=Uint8Array::new_with_length(BLOCK);
    loop{
        let next=run(&reader,"read",&[]).await;
        active(signal)?;
        let next=next.map_err(|e|if city&&e!="network"{"decompress".into()}else{e})?;
        if get(&next,"done")?.is_truthy(){break}
        let bytes=get(&next,"value")?.dyn_into::<Uint8Array>()?;
        size=size.checked_add(bytes.length()).filter(|n|*n<=512*1024*1024).ok_or(J::NULL)?;
        report(&slot,size,total);
        let mut pos=0;
        while pos<bytes.length(){
            let n=(BLOCK-used).min(bytes.length()-pos);
            block.set(&bytes.subarray(pos,pos+n),used);pos+=n;used+=n;
            if used==BLOCK{
                batch.push(block);block=Uint8Array::new_with_length(BLOCK);used=0;
                if batch.len()==8{flush(db,name,&mut batch,&mut sizes).await?;}
            }
        }
    }
    if used>0{batch.push(block.slice(0,used))}
    if !batch.is_empty(){flush(db,name,&mut batch,&mut sizes).await?;}
    // Track typed-array lengths at put, then inspect committed keys only.
    let keys=query(db,"chunks","getAllKeys",&[range(name)?]).await?.dyn_into::<Array>()?;
    if size==0||keys.length()!=size.div_ceil(BLOCK)||keys.length()as usize!=sizes.len(){return Err("invalid".into())}
    for(i,key)in keys.iter().enumerate(){
        let key=key.dyn_into::<Array>()?;
        if key.length()!=2||key.get(0)!=name||key.get(1).as_f64()!=Some(i as f64)||sizes[i]!=BLOCK.min(size-i as u32*BLOCK){return Err("invalid".into())}
    }
    Ok(size)
}
pub async fn download(url:&str,abort:J,progress:Option<Progress>)->R<Stage>{
    let city=progress.is_some();
    let slot=if city{None}else{notice()};
    let db=database().await?;
    let previous=current(&db,url).await?;
    let prior=previous_id(&previous)?;
    let random=js_sys::Uint32Array::new_with_length(4);
    call(&get(&global(),"crypto")?,"getRandomValues",&[random.clone().into()])?;
    let name=format!("{}-{}-{}-{}-{}",js_sys::Date::now(),random.get_index(0),random.get_index(1),random.get_index(2),random.get_index(3));
    let signal=get(&abort,"signal")?;
    let timer=Timer::new(abort.clone(),city)?;
    let guard=acquire(format!("geo:{name}"),false,false).await?;
    let result=async{
        active(&signal)?;
        let options=object(&[("signal",signal.clone()),("credentials","omit".into()),("referrerPolicy","no-referrer".into())])?;
        let address=if city{url.strip_prefix("earth:").ok_or(J::NULL)?}else{url};
        let response=run(&global(),"fetch",&[address.into(),options]).await?;
        if !get(&response,"ok")?.is_truthy(){return Err("network".into())}
        let headers=get(&response,"headers")?;
        let total=if call(&headers,"get",&["Content-Encoding".into()])?.is_truthy(){0.}else{
            call(&headers,"get",&["Content-Length".into()])?.as_string().and_then(|s|s.parse().ok()).unwrap_or(0.)
        };
        let source=call(&get(&response,"body")?,"getReader",&[])?;
        let reader=if let Some(progress)=progress{
            let gzip=construct("DecompressionStream",&["gzip".into()])?;
            let writer=call(&get(&gzip,"writable")?,"getWriter",&[])?;
            let reader=call(&get(&gzip,"readable")?,"getReader",&[])?;
            let stop=abort.clone();let clock=timer.clone();
            spawn_local(async move{
                if let Err(e)=pump(source,writer.clone(),clock,progress).await{
                    let reason=if e=="network"{"network"}else{"decompress"};
                    let _=call(&stop,"abort",&[reason.into()]);
                    let _=run(&writer,"abort",&[reason.into()]).await;
                }
            });
            reader
        }else{source};
        let result=blocks(&db,&name,reader.clone(),&signal,slot,total,city).await;
        let n=match geo_rules::finish(result,active(&signal)){
            Ok(n)=>n,
            Err(cause)=>{
                let _=run(&reader,"cancel",&[]).await;
                return Err(cause)
            }
        };
        object(&[("id",name.clone().into()),("size",n.into()),("updated",js_sys::Date::now().into()),("prior",prior)])
    }.await;
    timer.clear();
    match result{
        Ok(file)=>Ok(Stage{db,file,name,signal,_writer:guard}),
        Err(e)=>{
            let _=call(&abort,"abort",&[]);
            let _=discard(&db,&name).await;
            Err(e)
        }
    }
}
