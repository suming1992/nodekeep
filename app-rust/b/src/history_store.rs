// The presentation Record sorts names. Persistence must instead break ties
// using Object.entries order, including numeric property names.
use super::{Counts,Delta};
use serde::{Deserialize,Serialize,Deserializer,Serializer,de::{Visitor,MapAccess},ser::SerializeMap};
use std::collections::{HashMap,HashSet};
#[derive(Default)]
struct Ordered(Vec<(String,Counts)>);
impl Serialize for Ordered{
    fn serialize<S:Serializer>(&self,s:S)->Result<S::Ok,S::Error>{
        let mut m=s.serialize_map(Some(self.0.len()))?;
        for(k,v) in &self.0{m.serialize_entry(k,v)?}
        m.end()
    }
}
impl<'a> Deserialize<'a> for Ordered{
    fn deserialize<D:Deserializer<'a>>(d:D)->Result<Self,D::Error>{
        struct Fields;
        impl<'a> Visitor<'a> for Fields{
            type Value=Ordered;
            fn expecting(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{f.write_str("counts")}
            fn visit_map<M:MapAccess<'a>>(self,mut m:M)->Result<Ordered,M::Error>{
                let mut v=vec![];while let Some(pair)=m.next_entry()?{v.push(pair)}
                Ok(Ordered(v))
            }
        }
        d.deserialize_map(Fields)
    }
}
#[derive(Default,Serialize,Deserialize)]
struct Saved{started:i64,revision:u64,recent:Vec<String>,groups:[Ordered;5]}
impl Saved{
    fn merge(&mut self,rows:&[Delta],ready:bool,clear:Option<i64>,domain:fn(&str)->String){
        let mut seen:HashSet<_>=self.recent.iter().map(String::as_str).collect();
        let fresh:Vec<_>=rows.iter().filter(|d|seen.insert(&d.0)).collect();
        drop(seen);
        self.recent.extend(fresh.iter().map(|d|d.0.clone()));
        self.recent.drain(..self.recent.len().saturating_sub(4000));
        self.revision=self.revision.saturating_add(1);
        if let Some(start)=clear{self.started=start;self.groups=Default::default();return}
        for(i,group)in self.groups.iter_mut().enumerate(){
            let mut positions=HashMap::new();
            let mut entries:Vec<(String,Counts)>=vec![];
            let mut insert=|name:&str,c:Counts|{
                let key=if i==1&&ready{domain(name)}else{name.into()};
                let n=*positions.entry(key.clone()).or_insert_with(||{entries.push((key,[0;3]));entries.len()-1});
                for(a,b)in entries[n].1.iter_mut().zip(c){*a=a.saturating_add(b)}
            };
            for(k,v)in &group.0{insert(k,*v)}
            for d in &fresh{insert(&d.1[i],[d.2,d.3,1])}
            let factor=if i==1&&!ready{3}else{1};
            if entries.len()>2000*factor{
                // ECMAScript enumerates integer indices before string keys.
                entries.sort_by_key(|(name,c)|{
                    let index=name.parse::<u32>().ok().filter(|n|n.to_string()==*name).unwrap_or(u32::MAX);
                    (std::cmp::Reverse(c[0]),index)
                });
                entries.truncate(1500*factor);
            }
            group.0=entries;
        }
    }
}
#[test]
fn ordered_merge(){
    let mut s=Saved::default();
    let row=|i:usize|Delta(i.to_string(),std::array::from_fn(|_|format!("z{}",4001-i)),2,3);
    let rows:Vec<_>=(0..2000).map(row).collect();
    s.merge(&rows,false,None,str::to_owned);
    assert_eq!(s.groups[0].0.len(),2000);
    s.merge(&[row(2000),row(2000)],true,None,|_|"__proto__".into());
    assert_eq!(s.groups[1].0,[("__proto__".into(),[4002,6003,2001])]);
    assert_eq!((s.groups[0].0.len(),s.groups[0].0[1499].0.as_str()),(1500,"z2502"));
    s.merge(&(2001..4001).map(row).collect::<Vec<_>>(),false,Some(9),str::to_owned);
    assert_eq!((s.recent.len(),s.recent[0].as_str()),(4000,"1"));
    s.merge(&[row(4000)],false,None,str::to_owned);
    assert!(s.groups[0].0.is_empty());
    assert!(serde_json::from_str::<Saved>("{}").is_err());
}

fn expired(started:f64,before:i64)->bool{started<=before as f64}

#[test]
fn missing_start_does_not_block_other_backends(){
    let rows=[None,Some(12.),Some(10.),Some(9.)];
    let due:Vec<_>=rows.into_iter().enumerate()
        .filter_map(|(i,t)|expired(t.unwrap_or(f64::NAN),10).then_some(i)).collect();
    assert_eq!(due,[2,3]);
}

#[cfg(target_arch="wasm32")]
use crate::idb::*;

// Expiry only consults started. Do not deserialize unrelated groups or
// truncate the old recent list when resetting a registered backend.
#[cfg(target_arch="wasm32")]
fn expire(cursor:&J,id:&str,before:i64,now:i64,ids:&[String])->R<()>{
    let key=get(cursor,"key")?;
    if key==id{return Ok(())}
    let raw=get(cursor,"value")?;
    if raw.is_null()||raw.is_undefined(){return Err(J::NULL)}
    if !raw.is_object(){return Ok(())}
    let started=call(&global(),"Number",&[get(&raw,"started")?])?;
    if !expired(started.as_f64().ok_or(J::NULL)?,before){return Ok(())}
    if ids.iter().any(|k|key==k.as_str()){
        let rev=get(&raw,"revision")?;
        if rev.is_object()||rev.is_bigint(){return Err(J::NULL)}
        let recent=get(&raw,"recent")?;
        let groups=js_sys::Array::new();
        for _ in 0..5{groups.push(&js_sys::Object::new());}
        let reset=object(&[("started",(now as f64).into()),("revision",rev+J::from(1)),
            ("recent",if recent.is_undefined(){js_sys::Array::new().into()}else{recent}),
            ("groups",groups.into())])?;
        call(cursor,"update",&[reset])?;
    }else{call(cursor,"delete",&[])?;}
    Ok(())
}
// At most one ordinary batch is outstanding. A departing session may
// enqueue its tail behind that batch without waiting for its callback.
#[derive(Clone,Copy,Default)]
pub(super) struct Flight{pub count:usize,pub clearing:bool}
impl Flight{
    pub fn tail(self,pending:&[Delta],clear:Option<(usize,i64)>)->Option<Batch>{
        let rows=pending.get(self.count..)?;
        let clear=clear.filter(|_|!self.clearing)
            .map(|(n,at)|(n.saturating_sub(self.count),at));
        if rows.is_empty()&&clear.is_none(){return None}
        Some(Batch{rows:rows.to_vec(),clear})
    }
}
pub(super) struct Batch{pub rows:Vec<Delta>,pub clear:Option<(usize,i64)>}
impl Batch{
    fn apply(&self,value:&mut Saved,ready:bool){
        let mut rows=self.rows.as_slice();
        if let Some((count,at))=self.clear{
            let (before,after)=rows.split_at(count);
            value.merge(before,ready,Some(at),crate::suffix::domain);
            rows=after;
            if rows.is_empty(){return}
        }
        value.merge(rows,ready,None,crate::suffix::domain);
    }
}

#[cfg(test)]
mod departure{
    use super::*;
    use super::super::{snapshot,CopyBatch,Record,MAX_BYTES,MAX_ROWS};
    #[test]
    fn clear_time_and_recent_window(){
        let text=snapshot("backend","anchor",&rows(),&[10,12,11],None).unwrap();
        let batch=CopyBatch::read(&text).unwrap();
        assert_eq!(batch.id,"backend");
        let mut saved=Record{started:11,..Default::default()};
        assert!(!batch.valid(&saved));
        saved.started=10;
        saved.recent.resize(3999,String::new());
        assert!(batch.valid(&saved));
        saved.recent.push_back("other".into());
        assert!(!batch.valid(&saved));
        saved.recent[0]="anchor".into();
        assert!(batch.valid(&saved));
        let missing=snapshot("backend","",&rows(),&[10;3],None).unwrap();
        assert!(!CopyBatch::read(&missing).unwrap().valid(&saved));
    }
    #[test]
    fn departure_includes_flight_and_replay_is_idempotent(){
        let rows=rows();
        let flight=Flight{count:2,clearing:false};
        assert_eq!(flight.tail(&rows,None).unwrap().rows.len(),1);
        let text=snapshot("b","",&rows,&[1,2,3],None).unwrap();
        let copy=CopyBatch::read(&text).unwrap();
        assert_eq!(copy.rows.len(),3);
        let mut saved=Saved::default();
        saved.merge(&rows[..flight.count],false,None,str::to_owned);
        for _ in 0..2{
            saved.merge(&copy.rows,false,None,str::to_owned);
            for g in &saved.groups{assert_eq!(g.0[0].1,[12288,3072,3])}
            assert_eq!(saved.recent.len(),3);
        }
        let tail=snapshot("b","",&rows,&[1,2,3],Some((2,5))).unwrap();
        let copy=CopyBatch::read(&tail).unwrap();
        assert_eq!((copy.rows.len(),copy.start),(1,5));
        assert_eq!(copy.rows[0].0,rows[2].0);
        assert!(snapshot("b","",&rows,&[1,2,3],Some((3,5))).is_none());
    }
    #[test]
    fn malformed_and_oversized_snapshots(){
        let keys:Vec<_>=(10..20).map(|i|i.to_string()).collect();
        assert!(super::super::excess(&keys[..8]).is_empty());
        assert_eq!(super::super::excess(&keys),["10","11"]);
        let mut v=rows();
        v[0].0="a".repeat(MAX_BYTES);
        v[2].1[0]="a\nb".into();
        let text=snapshot("b","",&v,&[1,2,3],None).unwrap();
        let copy=CopyBatch::read(&text).unwrap();
        assert_eq!((copy.rows.len(),copy.start),(2,2));
        assert_eq!(copy.rows[1].1[0],"a\nb");
        for bad in ["","null",&text[..text.len()-1],&"a".repeat(MAX_BYTES+1)]{
            assert!(CopyBatch::read(bad).is_none());
        }
        let mut many=vec![v[1].clone();MAX_ROWS+1];
        many[0].0="discard".into();
        let text=snapshot("b","",&many,&vec![2;many.len()],None).unwrap();
        let copy=CopyBatch::read(&text).unwrap();
        assert_eq!(copy.rows.len(),MAX_ROWS);
        assert!(copy.rows.iter().all(|d|d.0!="discard"));
    }
    fn rows()->Vec<Delta>{
        (1..=3).map(|i|Delta(format!("imm-close-{i}"),Default::default(),4096,1024)).collect()
    }
    #[test]
    fn immediate_three_and_cross_tab_duplicate(){
        let rows=rows();
        let mut saved=Saved::default();
        let batch=Flight::default().tail(&rows,None).unwrap();
        batch.apply(&mut saved,false);
        assert_eq!(saved.recent.len(),3);
        assert_eq!(saved.revision,1);
        batch.apply(&mut saved,false);
        for group in &saved.groups{assert_eq!(group.0[0].1,[12288,3072,3])}
        assert!(Flight{count:3,clearing:false}.tail(&rows,None).is_none());
    }
    #[test]
    fn save_then_clear_and_append_before_departure(){
        let rows=rows();
        let mut saved=Saved::default();
        saved.merge(&rows[..1],false,None,str::to_owned);
        let tail=Flight{count:1,clearing:false}.tail(&rows,Some((2,42))).unwrap();
        assert_eq!(tail.clear,Some((1,42)));
        tail.apply(&mut saved,false);
        assert_eq!(saved.started,42);
        assert_eq!(saved.recent.len(),3);
        assert_eq!(saved.groups[0].0[0].1,[4096,1024,1]);
        saved.merge(&rows,false,None,str::to_owned);
        assert_eq!(saved.groups[0].0[0].1,[4096,1024,1]);
    }
    #[test]
    fn never_replay_an_inflight_clear_over_another_tab(){
        let rows=rows();
        let mut saved=Saved::default();
        saved.merge(&rows[..1],false,Some(9),str::to_owned);
        saved.merge(&rows[1..2],false,None,str::to_owned);
        let flight=Flight{count:1,clearing:true};
        let tail=flight.tail(&rows,Some((1,9))).unwrap();
        assert!(tail.clear.is_none());
        tail.apply(&mut saved,false);
        assert_eq!(saved.groups[0].0[0].1,[8192,2048,2]);
        assert!(flight.tail(&rows[..1],Some((1,9))).is_none());
        let queued=Flight{count:3,clearing:false}.tail(&rows,Some((3,10))).unwrap();
        queued.apply(&mut saved,false);
        assert_eq!(saved.started,10);
        assert!(saved.groups[0].0.is_empty());
    }
}

#[cfg(target_arch="wasm32")]
pub(super) enum Job{Open,Save(Batch,bool),Expire(i64,i64,Vec<String>)}
#[cfg(target_arch="wasm32")]
pub(super) struct Connection{
    db:J, events:Events, closed:std::rc::Rc<std::cell::Cell<bool>>,
}
#[cfg(target_arch="wasm32")]
impl Connection{
    pub async fn connect()->R<Self>{
        let db=open("nodekeep-rust-b/connection-history-v1",true,&["byBackend"]).await?;
        let mut conn=Self{db,events:Events::default(),closed:Default::default()};
        for event in ["onversionchange","onclose"]{
            let closed=conn.closed.clone();
            let db=conn.db.clone();
            conn.events.on(&conn.db,event,move||{
                if !closed.replace(true){close(&db)}
            })?;
        }
        Ok(conn)
    }
    pub fn closed(&self)->bool{self.closed.get()}
}
#[cfg(target_arch="wasm32")]
impl Drop for Connection{
    fn drop(&mut self){if !self.closed.replace(true){close(&self.db)}}
}
#[cfg(target_arch="wasm32")]
fn decode(value:&J)->R<Saved>{
    use wasm_bindgen::JsCast;
    let groups=get(value,"groups")?.dyn_into::<js_sys::Array>()?;
    if groups.length()!=5{return Err(J::NULL)}
    for g in groups.iter(){if !g.is_object()||js_sys::Object::get_prototype_of(&g)!=get(&get(&global(),"Object")?,"prototype")?.into(){return Err(J::NULL)}}
    let text=js_sys::JSON::stringify(value)?.as_string().ok_or(J::NULL)?;
    serde_json::from_str(&text).map_err(|_|J::NULL)
}
#[cfg(target_arch="wasm32")]
fn encode(value:&Saved)->R<String>{serde_json::to_string(value).map_err(|_|J::NULL)}
#[cfg(target_arch="wasm32")]
pub(super) fn transact(conn:&Connection,id:String,job:Job)->impl Future<Output=R>+use<>{
    use std::{cell::RefCell,rc::Rc};
    let result=Rc::new(RefCell::new(J::UNDEFINED));
    let out=result.clone();
    let done=begin(&conn.db,"byBackend",true,move|tx,store|{
            let key=J::from_str(&id);
            if let Job::Expire(before,now,ids)=job{
                tx.then(call(&store,"openCursor",&[])?,move|cursor|{
                    if cursor.is_null(){return Ok(())}
                    expire(&cursor,&id,before,now,&ids)?;
                    call(&cursor,"continue",&[])?;Ok(())
                })?;
            }else{
                tx.then(call(&store,"get",std::slice::from_ref(&key))?,move|raw|{
                    let mut value=if raw.is_undefined(){Saved{started:js_sys::Date::now() as i64,..Default::default()}}else{decode(&raw)?};
                    if let Job::Save(batch,ready)=&job{batch.apply(&mut value,*ready)}
                    let text=encode(&value)?;
                    if raw.is_undefined()||matches!(job,Job::Save(..)){
                        call(&store,if raw.is_undefined(){"add"}else{"put"},&[js_sys::JSON::parse(&text)?,key.clone()])?;
                    }
                    out.replace(text.into());Ok(())
                })?;
            }
            Ok(J::UNDEFINED)
    });
    async move{
        done?.await?;
        Ok(result.take())
    }
}
