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
#[cfg(target_arch="wasm32")]
pub(super) enum Job{Open,Save(Vec<Delta>,bool,Option<i64>),Expire(i64,i64,Vec<String>)}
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
pub(super) fn transact(id:String,job:Job)->impl Future<Output=R>{
    use std::{cell::RefCell,rc::Rc};
    // IDB opens are FIFO for a database, and readwrite transactions on
    // byBackend serialize even across different connections.
    let opening=open("nodekeep-rust-b/connection-history-v1",true,&["byBackend"]);
    async move{
        let db=opening.await?;
        let result=Rc::new(RefCell::new(J::UNDEFINED));
        let out=result.clone();
        let done=transaction(&db,"byBackend",true,move|tx,store|{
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
                    if let Job::Save(rows,ready,clear)=&job{value.merge(rows,*ready,*clear,crate::suffix::domain)}
                    let text=encode(&value)?;
                    if raw.is_undefined()||matches!(job,Job::Save(..)){
                        call(&store,if raw.is_undefined(){"add"}else{"put"},&[js_sys::JSON::parse(&text)?,key.clone()])?;
                    }
                    out.replace(text.into());Ok(())
                })?;
            }
            Ok(J::UNDEFINED)
        }).await;
        close(&db);done?;
        Ok(result.take())
    }
}
