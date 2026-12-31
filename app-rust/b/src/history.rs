use crate::wire::ConnectionRow as Row;
use serde::{Deserialize,Serialize};
use std::collections::BTreeMap;

pub const TYPES:[&str;5]=["sourceIP","destination","process","outbound","proxyGroup"];
pub type Counts = [u64;3]; // download, upload, connections
pub type Group = BTreeMap<String,Counts>;

fn host(s:&str)->&str {
    let part=s.rsplit_once(':').filter(|(h,_)|!h.contains(':')||h.ends_with(']')).map_or(s,|(h,_)|h);
    part.trim_matches(['[',']'])
}

pub fn keys(r:&Row)->[&str;5] {
    let process=r.process_info.as_ref().and_then(|p|p.package_names.first().map(String::as_str)
        .filter(|s|!s.is_empty()).or_else(||p.process_path.rsplit(['/', '\\']).next().filter(|s|!s.is_empty())));
    [host(&r.source),if r.domain.is_empty(){host(&r.destination)}else{&r.domain},
     process.unwrap_or("-"),r.chain_list.first().map_or("-",String::as_str),r.chain_list.last().map_or("-",String::as_str)]
}

fn add(g:&mut Group,key:&str,c:Counts){
    let item=g.entry(key.to_owned()).or_default();
    for (n,v) in item.iter_mut().zip(c){*n=n.saturating_add(v)}
}

#[derive(Default,Serialize,Deserialize)]
pub struct Record {
    pub groups:[Group;5],
    pub started:i64,
    pub revision:u64,
    #[serde(default)]
    pub recent:std::collections::VecDeque<String>,
}
impl Record {
    #[cfg(test)]
    pub fn append(&mut self,r:&Row){
        let amounts=[r.downlink_total.max(0) as u64,r.uplink_total.max(0) as u64,1];
        for (i,(g,k)) in self.groups.iter_mut().zip(keys(r)).enumerate(){
            if i==1 {add(g,&crate::suffix::domain(k),amounts)}else{add(g,k,amounts)}
        }
    }
    pub fn regroup(&mut self){
        if !crate::suffix::ready(){return}
        for (k,c) in std::mem::take(&mut self.groups[1]){add(&mut self.groups[1],&crate::suffix::domain(&k),c)}
        self.trim(true);
    }
    pub fn trim(&mut self,ready:bool){
        for (i,g) in self.groups.iter_mut().enumerate(){
            let factor=if i==1&&!ready{3}else{1};
            if g.len()>2000*factor{
                let mut entries:Vec<_>=std::mem::take(g).into_iter().collect();
                entries.sort_by_key(|(_,c)|std::cmp::Reverse(c[0]));
                g.extend(entries.into_iter().take(1500*factor));
            }
        }
    }

}

#[derive(Clone,Serialize)]
struct Delta(String,[String;5],u64,u64);

const MAX_BYTES:usize=256*1024;
const MAX_ROWS:usize=2000;
fn excess(keys:&[String])->&[String]{&keys[..keys.len().saturating_sub(8)]}
// A header and newest-first JSON lines keep the byte limit exact without
// repeatedly encoding the entire batch. JSON escapes embedded newlines.
fn snapshot(id:&str,mark:&str,rows:&[Delta],times:&[i64],clear:Option<(usize,i64)>)->Option<String>{
    if id.is_empty(){return None}
    let (skip,floor)=clear.unwrap_or_default();
    let mut text=serde_json::to_string(&[id,mark]).ok()?;
    for (Delta(key,names,down,up),at) in rows[skip..].iter().zip(&times[skip..]).rev().take(MAX_ROWS){
        let mut fields=vec![key.clone(),down.to_string(),up.to_string(),(*at).max(floor).to_string()];
        fields.extend_from_slice(names);
        let line=serde_json::to_string(&fields).ok()?;
        if text.len()+1+line.len()>MAX_BYTES{break}
        text.push('\n');
        text.push_str(&line);
    }
    text.contains('\n').then_some(text)
}

struct CopyBatch{ id:String, mark:String, rows:Vec<Delta>, start:i64 }
impl CopyBatch{
    fn read(text:&str)->Option<Self>{
        if text.len()>MAX_BYTES{return None}
        let mut lines=text.lines();
        let fields=|s:&str|serde_json::from_str::<Vec<String>>(s).ok();
        let [id,mark]:[String;2]=fields(lines.next()?)?.try_into().ok()?;
        let mut rows=Vec::new();
        let mut start=i64::MAX;
        for line in lines{
            if rows.len()==MAX_ROWS{return None}
            let [key,d,u,t,a,b,c,e,f]:[String;9]=fields(line)?.try_into().ok()?;
            start=start.min(t.parse().ok()?);
            rows.push(Delta(key,[a,b,c,e,f],d.parse().ok()?,u.parse().ok()?));
        }
        rows.reverse();
        (!rows.is_empty()&&!id.is_empty()).then_some(Self{id,mark,rows,start})
    }
    fn valid(&self,saved:&Record)->bool{
        saved.started<=self.start && (saved.recent.len()<4000 ||
            !self.mark.is_empty() && saved.recent.contains(&self.mark))
    }
}
#[path="history_store.rs"] mod store;

#[derive(Default)]
struct SaveClock {
    next: f64,
    urgent: bool,
}
impl SaveClock {
    // Only a submission advances the deadline. An urgent tail waits for
    // the active transaction, never for the ordinary interval.
    fn submit(&mut self, now: f64, busy: bool, force: bool) -> bool {
        self.urgent |= force;
        if busy || (!self.urgent && now < self.next) {
            return false;
        }
        self.urgent = false;
        self.next = now + 30_000.;
        true
    }
}

#[test]
fn quiet_start_and_fixed_deadline() {
    let mut clock = SaveClock::default();
    let mut pending = Vec::new();
    let mut writes = Vec::new();
    for second in 0..30 {
        pending.push(second);
        if clock.submit(second as f64 * 1000., false, false) {
            writes.push(std::mem::take(&mut pending));
        }
    }
    assert_eq!(writes, [vec![0]]);
    // No further event. The timer alone must drain the entire tail.
    assert!(clock.submit(30_000., false, false));
    writes.push(pending);
    assert_eq!(writes.len(), 2);
    assert!(writes.into_iter().flatten().eq(0..30));
    assert!(clock.submit(95_000., false, false));
}

#[test]
fn inflight_append_clear_and_hide() {
    let mut clock = SaveClock::default();
    assert!(clock.submit(100., false, false));
    assert!(!clock.submit(200., true, false)); // appended during save
    assert!(!clock.submit(300., false, false)); // completion
    assert!(clock.submit(30_100., false, false));
    assert!(!clock.submit(30_200., true, true)); // clear during save
    assert!(clock.submit(30_300., false, false));
    assert!(clock.submit(30_400., false, true)); // hidden
    assert!(!clock.submit(30_500., false, false));
}

#[cfg(target_arch="wasm32")]
mod database {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen_futures::spawn_local;
    use super::store::{Batch,Connection,Flight,Job,transact};
    const PREFIX:&str="nk/pending1/";
    fn storage()->Option<web_sys::Storage>{web_sys::window()?.local_storage().ok()?}
    fn keys_in(s:&web_sys::Storage)->Vec<String>{
        let mut keys:Vec<_>=(0..s.length().unwrap_or(0)).filter_map(|i|s.key(i).ok().flatten())
            .filter(|k|k.starts_with(PREFIX)).collect();
        keys.sort_unstable();
        keys
    }
    fn scan(keep:&mut dyn FnMut(String,CopyBatch)->bool){
        let Some(s)=storage()else{return};
        for key in keys_in(&s){
            let Ok(Some(raw))=s.get_item(&key)else{continue};
            if !CopyBatch::read(&raw).is_some_and(|batch|keep(key.clone(),batch)){
                let _=s.remove_item(&key);
            }
        }
    }
    pub fn prune(list:&[crate::settings::Backend]){
        scan(&mut |_,b|list.iter().any(|p|p.id==b.id))
    }
    fn cleared(id:&str,at:i64){
        // A departing tab may already have backed up the post-clear tail.
        scan(&mut |_,b|b.id!=id||b.start>=at)
    }
    fn backup(x:&History){
        if x.pending.is_empty(){return}
        let Some(s)=storage()else{return};
        let Some(text)=snapshot(&x.id,&x.mark,&x.pending,&x.times,x.clear_to)else{return};
        let key=format!("{PREFIX}{}-{}",js_sys::Date::now() as i64,js_sys::Math::random());
        if s.set_item(&key,&text).is_ok(){
            let keys=keys_in(&s);
            for k in excess(&keys){let _=s.remove_item(k);}
        }
    }
    impl Delta{
        fn apply(&self,r:&mut Record){
            if r.recent.contains(&self.0){return}
            r.recent.push_back(self.0.clone());
            if r.recent.len()>4000{r.recent.pop_front();}
            for (i,k) in self.1.iter().enumerate(){
                let key=if i==1{crate::suffix::domain(k)}else{k.clone()};
                add(&mut r.groups[i],&key,[self.2,self.3,1])
            }
        }
    }
    #[derive(Default)]
    pub struct History{
        times:Vec<i64>,mark:String,recovered:Vec<String>,
        on_clear:Option<Box<dyn FnOnce(bool)>>,
        pending:Vec<Delta>,clear_to:Option<(usize,i64)>,reading:bool,
        pub id:String,
        pub data:Record,
        pub loaded:bool,
        pub dirty:bool,
        connection:Option<Connection>,
        flight:Option<Flight>,
        clock:SaveClock,
        detached:bool,
        pub failed:bool,
        pub due:f64,
        pub serial:u64,
    }
    pub type Shared=Rc<RefCell<History>>;
    impl History{
        pub fn append(&mut self,r:&Row){
            if self.data.recent.contains(&r.id){return}
            let delta=Delta(r.id.clone(),keys(r).map(str::to_owned),r.downlink_total.max(0) as u64,r.uplink_total.max(0) as u64);
            delta.apply(&mut self.data);
            self.pending.push(delta);
            self.times.push(js_sys::Date::now() as i64);
            self.changed();
        }
        pub fn changed(&mut self){
            if !self.dirty{self.due=js_sys::Date::now()+30000.;}
            self.dirty=true;
            self.serial+=1;
        }
    }
    fn restore(x:&mut History,mut saved:Record){
        x.mark=saved.recent.back().cloned().unwrap_or_default();
        saved.regroup();
        for delta in &x.pending{delta.apply(&mut saved)}
        saved.trim(crate::suffix::ready());
        x.data=saved;x.serial+=1;x.failed=false;
    }
    pub fn open(h:&Shared,id:&str){
        let mut x=h.borrow_mut();
        if x.connection.as_ref().is_some_and(Connection::closed){
            x.connection=None;x.loaded=false;
        }
        if x.detached||x.flight.is_some()||x.reading||x.loaded||id.is_empty()||x.failed&&js_sys::Date::now()<x.due{return}
        x.reading=true;x.id=id.into();
        let h=h.clone();
        let id=id.to_owned();
        spawn_local(async move{
            let result=async{
                let db=Connection::connect().await?;
                // A backend switch can finish while the first open is pending.
                // Do not attach the late connection to a retired session.
                if h.borrow().detached{
                    let pending=Flight::default().tail(&h.borrow().pending,None);
                    if let Some(batch)=pending{
                        return transact(&db,id,Job::Save(batch,crate::suffix::ready())).await
                    }
                    return Ok(wasm_bindgen::JsValue::UNDEFINED)
                }
                let reading=transact(&db,id,Job::Open);
                h.borrow_mut().connection=Some(db);
                reading.await
            }.await;
            let mut x=h.borrow_mut();
            x.reading=false;
            if x.detached{return}
            let Some(saved)=result.ok().and_then(|v|v.as_string()).and_then(|s|serde_json::from_str::<Record>(&s).ok())else{
                x.connection=None;
                x.failed=true;x.due=js_sys::Date::now()+30000.;return
            };
            scan(&mut |key,b|{
                if b.id!=x.id||x.recovered.contains(&key){return true}
                if !b.valid(&saved){return false}
                x.recovered.push(key);
                let total=x.pending.len()+b.rows.len();
                x.times.resize(total,b.start);
                x.pending.extend(b.rows);
                x.changed();
                true
            });
            restore(&mut x,saved);x.loaded=true;
            let pending=!x.pending.is_empty();
            drop(x);
            if pending||Rc::strong_count(&h)==1{flush(&h,false)}
        });
    }
    // Submit the first batch after a quiet interval before the overview
    // shows its count. The regular tick drains later rows at the deadline.
    pub fn closed_batch(h:&Shared){
        let send={
            let x=h.borrow();
            !x.pending.is_empty()&&!x.failed&&x.flight.is_none()
        };
        if send{flush(h,false)}
    }
    pub fn finish(h:&Shared){
        let mut x=h.borrow_mut();
        backup(&x);
        x.detached=true;
        let Some(db)=x.connection.take() else{return};
        let flight=x.flight.unwrap_or_default();
        let batch=flight.tail(&x.pending,x.clear_to);
        let id=x.id.clone();
        let regroup=x.dirty&&x.flight.is_none();
        drop(x);
        if let Some(batch)=batch.or_else(||regroup.then(||Batch{rows:vec![],clear:None})){
            let clear=batch.clear;
            let saving=transact(&db,id.clone(),Job::Save(batch,crate::suffix::ready()));
            spawn_local(async move{if saving.await.is_ok()&&let Some((_,at))=clear{cleared(&id,at)}});
        }
        // Only the transaction and read have started here. A normal reload
        // can destroy the page before the read callback issues the write.
    }
    pub fn flush(h:&Shared,force:bool){
        let mut x=h.borrow_mut();
        if !x.loaded{
            if x.failed&&!x.reading&&js_sys::Date::now()>=x.due{let id=x.id.clone();drop(x);open(h,&id)}
            return
        }
        if x.detached||!x.dirty||x.connection.is_none(){return}
        // Preserve retry backoff and the delay for regroup-only changes.
        if !force&&!x.clock.urgent&&(x.failed||x.pending.is_empty())&&x.due>js_sys::Date::now(){return}
        let busy=x.flight.is_some();
        if let Some(f)=x.flight{
            if x.pending.len()==f.count&&(x.clear_to.is_none()||f.clearing){return}
        }
        if !x.clock.submit(crate::browser::monotonic_ms(),busy,force){return}
        let clear=x.clear_to;
        let count=x.pending.len();
        let job=Job::Save(Batch{rows:x.pending.clone(),clear},crate::suffix::ready());
        let id=x.id.clone();
        let serial=x.serial;
        let Some(db)=x.connection.as_ref()else{return};
        let saving=transact(db,id,job);
        x.flight=Some(Flight{count,clearing:clear.is_some()});
        drop(x);
        let h=h.clone();
        spawn_local(async move{
            let result=saving.await;
            let mut x=h.borrow_mut();
            x.flight=None;
            if result.is_ok()&&let Some((_,at))=clear{cleared(&x.id,if x.detached{at}else{i64::MAX})}
            if x.detached{return}
            let Some(saved)=result.ok().and_then(|v|v.as_string()).and_then(|s|serde_json::from_str::<Record>(&s).ok())else{
                x.failed=true;x.due=js_sys::Date::now()+30000.;
                x.clock.urgent=false;
                x.clear_to=None;
                let notify=x.on_clear.take();
                drop(x);
                if let Some(done)=notify{done(false)}
                return
            };
            x.pending.drain(..count);
            x.times.drain(..count);
            if !x.recovered.is_empty()&&let Some(s)=storage(){
                for key in x.recovered.drain(..){let _=s.remove_item(&key);}
            }
            if x.clear_to==clear{
                x.clear_to=None;
                let dirty=x.serial!=serial;
                restore(&mut x,saved);
                x.dirty=dirty;
            }else if let Some((n,_))=&mut x.clear_to{*n=n.saturating_sub(count)}
            let notify=if clear.is_some(){x.on_clear.take()}else{None};
            let again=x.clear_to.is_some()||!x.pending.is_empty()||Rc::strong_count(&h)==1;
            drop(x);
            if let Some(done)=notify{done(true)}
            if again{flush(&h,false)}
        });
    }
    pub fn clear(h:&Shared,notify:Option<Box<dyn FnOnce(bool)>>){
        let mut x=h.borrow_mut();
        if x.clear_to.is_some(){
            if x.on_clear.is_none(){x.on_clear=notify}
            return
        }
        if !x.loaded{
            drop(x);
            if let Some(done)=notify{done(false)}
            return
        }
        x.on_clear=notify;
        x.clear_to=Some((x.pending.len(),js_sys::Date::now() as i64));
        x.changed();x.due=0.;
        drop(x);
        flush(h,true)
    }
    pub fn cleanup(h:&Shared,ids:Vec<String>,days:u32){
        if days==0{return}
        let now=js_sys::Date::now() as i64;
        let before=now-i64::from(days)*86400000;
        if !h.borrow().loaded{return}
        if h.borrow().data.started<=before{clear(h,None)}
        let x=h.borrow();
        if let Some(db)=&x.connection{
            let expiry=transact(db,x.id.clone(),Job::Expire(before,now,ids));
            spawn_local(async move{let _=expiry.await;});
        }
    }
}
#[cfg(target_arch="wasm32")]
pub use database::*;

#[test]
fn five_groups_and_trim(){
    let mut record=Record::default();
    for i in 0..2001{
        record.append(&Row{source:"[::1]:80".into(),destination:format!("sub{i}.example.test:443"),chain_list:vec![format!("a{i}"),"group".into()],downlink_total:i,..Default::default()});
    }
    record.trim(false);
    assert_eq!(record.groups[0]["::1"],[2001000,0,2001]);
    assert_eq!(record.groups[3].len(),1500);
    assert_eq!(record.groups[1].len(),2001);
    record.trim(true);
    assert_eq!(record.groups[1].len(),1500);
    assert_eq!(record.groups[4]["group"][2],2001);
}
