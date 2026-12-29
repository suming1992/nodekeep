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

#[cfg(target_arch="wasm32")]
mod database {
    use super::*;
    use wasm_bindgen::prelude::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen_futures::spawn_local;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(catch,js_name=nkHistory)]
        async fn transact(id:&str,mode:&str,body:&str)->Result<JsValue,JsValue>;
    }
    #[derive(Clone,Serialize)]
    struct Delta(String,[String;5],u64,u64);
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
        on_clear:Option<Box<dyn FnOnce(bool)>>,
        pending:Vec<Delta>,clear_to:Option<(usize,i64)>,reading:bool,
        pub id:String,
        pub data:Record,
        pub loaded:bool,
        pub dirty:bool,
        pub writing:bool,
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
            self.changed();
        }
        pub fn changed(&mut self){
            if !self.dirty{self.due=js_sys::Date::now()+30000.;}
            self.dirty=true;
            self.serial+=1;
        }
    }
    fn restore(x:&mut History,mut saved:Record){
        saved.regroup();
        for delta in &x.pending{delta.apply(&mut saved)}
        saved.trim(crate::suffix::ready());
        x.data=saved;x.serial+=1;x.failed=false;
    }
    pub fn open(h:&Shared,id:&str){
        let mut x=h.borrow_mut();
        if x.reading||x.loaded||id.is_empty()||x.failed&&js_sys::Date::now()<x.due{return}
        x.reading=true;x.id=id.into();
        let h=h.clone();
        let id=id.to_owned();
        spawn_local(async move{
            let result=transact(&id,"open","").await;
            let mut x=h.borrow_mut();
            x.reading=false;
            let Some(saved)=result.ok().and_then(|v|v.as_string()).and_then(|s|serde_json::from_str::<Record>(&s).ok())else{
                x.failed=true;x.due=js_sys::Date::now()+30000.;return
            };
            restore(&mut x,saved);x.loaded=true;
            drop(x);
            if Rc::strong_count(&h)==1{flush(&h,true)}
        });
    }
    pub fn flush(h:&Shared,force:bool){
        let mut x=h.borrow_mut();
        if !x.loaded{
            if x.failed&&!x.reading&&js_sys::Date::now()>=x.due{let id=x.id.clone();drop(x);open(h,&id)}
            return
        }
        if x.writing||!x.dirty||(!force&&x.due>js_sys::Date::now()){return}
        let clear=x.clear_to;
        let count=clear.map_or(x.pending.len(),|c|c.0);
        let Ok(body)=serde_json::to_string(&(&x.pending[..count],crate::suffix::ready(),clear.map(|v|v.1)))else{return};
        let id=x.id.clone();
        let serial=x.serial;
        x.writing=true;
        let h=h.clone();
        spawn_local(async move{
            let result=transact(&id,if clear.is_some(){"clear"}else{"save"},&body).await;
            let mut x=h.borrow_mut();
            x.writing=false;
            let Some(saved)=result.ok().and_then(|v|v.as_string()).and_then(|s|serde_json::from_str::<Record>(&s).ok())else{
                x.failed=true;x.due=js_sys::Date::now()+30000.;
                x.clear_to=None;
                let notify=x.on_clear.take();
                drop(x);
                if let Some(done)=notify{done(false)}
                return
            };
            x.pending.drain(..count);
            if x.clear_to==clear{
                x.clear_to=None;
                let dirty=x.serial!=serial;
                restore(&mut x,saved);
                x.dirty=dirty;
            }else if let Some((n,_))=&mut x.clear_to{*n=n.saturating_sub(count)}
            let notify=if clear.is_some(){x.on_clear.take()}else{None};
            let again=x.clear_to.is_some()||Rc::strong_count(&h)==1;
            drop(x);
            if let Some(done)=notify{done(true)}
            if again{flush(&h,true)}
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
        let id=h.borrow().id.clone();
        let body=serde_json::json!([before,now,ids]).to_string();
        spawn_local(async move{let _=transact(&id,"expire",&body).await;});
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

#[cfg(target_arch="wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn history_domain(host:&str)->String{crate::suffix::domain(host)}
