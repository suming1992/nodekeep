use crate::wire::{Group, GroupItem};
use std::collections::HashMap;

#[derive(Default)]
pub struct Snapshot {
    pub groups: Vec<Group>,
    pub items: HashMap<String, GroupItem>,
    pub keys: Vec<String>,
    pub order: Vec<String>,
}

impl Snapshot {
    fn build(groups: &[Group], outbounds: &[GroupItem]) -> Self {
        let mut s = Self { groups: groups.to_vec(), ..Default::default() };
        let mut ranks = HashMap::new();
        if let Some(global) = s.group("GLOBAL") {
            for (i, item) in global.items.iter().enumerate() {
                ranks.entry(item.tag.clone()).or_insert(i);
            }
        }
        for g in groups {
            if !g.items.is_empty() && g.tag != "GLOBAL" { s.order.push(g.tag.clone()); }
        }
        // Object.values enumerates index keys first. GLOBAL ranks then take priority.
        s.order.sort_by_key(|n|n.parse::<u32>().ok().filter(|i|i.to_string()==*n).unwrap_or(u32::MAX));
        s.order.sort_by_key(|name| ranks.get(name).copied().unwrap_or(usize::MAX));
        for item in outbounds.iter().chain(groups.iter().flat_map(|g| &g.items)) {
            if let Some(old) = s.items.get_mut(&item.tag) {
                if item.time > old.time { old.time = item.time; old.delay = item.delay; }
            } else {
                s.keys.push(item.tag.clone());
                s.items.insert(item.tag.clone(), item.clone());
            }
        }
        // JS Object.keys enumerates canonical array indices before the other keys.
        s.keys.sort_by_key(|k| k.parse::<u32>().ok().filter(|n| n.to_string() == *k).unwrap_or(u32::MAX));
        s
    }
    pub fn group(&self, name: &str) -> Option<&Group> { self.groups.iter().find(|g| g.tag == name) }
}

#[derive(Default)]
pub struct State {
    groups: Option<Vec<Group>>,
    outbounds: Vec<GroupItem>,
    due: Option<f64>,
    pub visible: Snapshot,
    pending: HashMap<String, Selection>,
    tests: HashMap<u64,Waiter>,
    serial:u64,
    #[cfg(target_arch="wasm32")]
    queue: std::collections::VecDeque<(String,Test)>,
    running:usize,
    pub progress: HashMap<Test,Progress>,
}
impl State {
    pub fn groups(&mut self, groups: Vec<Group>, now: f64) {
        for group in &groups {
            if let Some(p) = self.pending.get_mut(&group.tag)
                && group.selected == p.name && now <= p.deadline { p.confirmed = true; }
        }
        self.groups = Some(groups);
        self.due = Some(now + 50.);
        self.check_tests(now);
    }
    pub fn outbounds(&mut self, items: Vec<GroupItem>, now: f64) {
        self.outbounds = items;
        self.due = Some(now + 50.);
        self.check_tests(now);
    }
    pub fn publish(&mut self, now: f64) -> bool {
        if !self.due.is_some_and(|t| t <= now) { return false; }
        self.refresh()
    }
    pub fn invalidate(&mut self){
        let visible=std::mem::take(&mut self.visible);
        *self=Self{visible,..Default::default()};
    }
    pub fn refresh(&mut self) -> bool {
        let Some(groups) = &self.groups else { return false };
        self.visible = Snapshot::build(groups, &self.outbounds);
        self.due = None;
        true
    }
}

#[cfg(target_arch="wasm32")]
pub fn setting(key: &str) -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok()??;
    crate::migration::read(&storage,&crate::migration::slot(key))

}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshots() {
        let mut s = State::default();
        let item = |name:&str,time| GroupItem{tag:name.into(),time,..Default::default()};
        let group = |name:&str,items| Group{tag:name.into(),items,..Default::default()};
        s.outbounds(vec![GroupItem{kind:"ssh".into(),delay:3,..item("x",2)}],0.);
        assert!(!s.publish(70.));
        s.groups(vec![group("a",vec![item("x",2)]),group("b",vec![item("2",1)]),group("GLOBAL",vec![item("b",0)])],90.);
        assert!(!s.publish(139.));
        assert!(s.publish(140.));
        assert_eq!(s.visible.order,["b","a"]);
        assert_eq!(s.visible.keys,["2","x","b"]);
        assert_eq!(s.visible.items["x"].delay,3);
        s.groups(vec![group("a",vec![item("x",4)])],150.);
        assert!(s.publish(200.));
        assert_eq!(s.visible.items["x"].kind,"ssh");
        assert_eq!(s.visible.items["x"].time,4);
    }
}

struct Selection {
    name: String,
    deadline: f64,
    confirmed: bool,
}
#[derive(Debug, PartialEq)]
enum Decision { Skip, ReadBack, Send }
impl State {
    pub fn selecting(&self, group: &str) -> Option<&str> {
        self.pending.get(group).map(|s| s.name.as_str())
    }
    fn begin(&mut self, group:&str, name:&str, now:f64) -> Result<Decision,()> {
        if group.is_empty() || name.is_empty() || self.pending.contains_key(group) { return Ok(Decision::Skip); }
        let g = self.visible.group(group).ok_or(())?;
        if !g.selectable || g.kind.eq_ignore_ascii_case("loadbalance") { return Ok(Decision::Skip); }
        if g.selected == name {
            self.refresh();
            let g = self.visible.group(group).ok_or(())?;
            if !g.selectable || g.selected == name { return Ok(Decision::Skip); }
        }
        let g = self.groups.as_ref().and_then(|gs| gs.iter().find(|g| g.tag == group)).ok_or(())?;
        if !g.selectable || g.kind.eq_ignore_ascii_case("loadbalance") || !g.items.iter().any(|i| i.tag == name) { return Err(()); }
        let confirmed = g.selected == name;
        self.pending.insert(group.into(), Selection { name:name.into(), deadline:now+5000., confirmed });
        Ok(if confirmed {Decision::ReadBack} else {Decision::Send})
    }
}

#[cfg(target_arch="wasm32")]
mod actions {
    use super::*;
    use crate::{browser::monotonic_ms, session::{Session,Phase}, transport, wire};
    use prost::Message;
    use std::{cell::RefCell,rc::Rc};
    use wasm_bindgen_futures::{JsFuture,spawn_local};
    type Handle = Rc<RefCell<Session>>;

    pub(super) async fn sleep(ms:i32) {
        let promise = js_sys::Promise::new(&mut |resolve,reject| {
            if web_sys::window().unwrap().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve,ms).is_err() {
                let _ = reject.call0(&wasm_bindgen::JsValue::NULL);
            }
        });
        let _ = JsFuture::from(promise).await;
    }
    pub(super) fn current(s:&Session, generation:u64) -> bool {
        s.proxy_epoch == generation && s.wanted && s.phase == Phase::Online
    }
    pub async fn select(handle:Handle, generation:u64, group:String, name:String) -> Result<bool,String> {
        let window = web_sys::window().ok_or_else(String::new)?;
        let (backend, decision) = {
            let mut s = handle.borrow_mut();
            if !current(&s,generation) {return Ok(false)}
            let backend = s.profile.clone().ok_or_else(String::new)?;
            let action = s.data.proxies.begin(&group,&name,monotonic_ms());
            s.data.revisions[0] += 1;
            (backend,action.map_err(|_|String::new())?)
        };
        if decision == Decision::Skip { return Ok(false); }
        let result = async {
            if decision == Decision::Send {
                let msg = wire::SelectOutbound{group:group.clone(),outbound:name.clone()};
                let rpc = transport::unary(&window,&backend,"SelectOutbound",&msg.encode_to_vec()).map_err(|_|String::new())?;
                JsFuture::from(rpc).await.map_err(|error|{
                    let mut text=error.as_string().unwrap_or_default();
                    if !backend.password.is_empty(){text=text.replace(&backend.password,"[redacted]");}
                    text.chars().take(512).collect::<String>()
                })?;
                loop {
                    {
                        let s=handle.borrow();
                        if !current(&s,generation) {return Ok(false)}
                        let Some(p)=s.data.proxies.pending.get(&group) else {return Ok(false)};
                        if p.confirmed {break}
                        if monotonic_ms()>=p.deadline {return Err(String::new())}
                    }
                    sleep(20).await;
                }
            }
            for attempt in 0..3 {
                if attempt>0 {sleep(300).await;}
                let mut s=handle.borrow_mut();
                if !current(&s,generation) || s.data.proxies.selecting(&group)!=Some(&name) {return Ok(false)}
                let proxies=&mut s.data.proxies;
                if proxies.groups.as_ref().is_some_and(|gs|gs.iter().any(|g|g.tag==group && g.selected==name)) {
                    proxies.refresh();
                    if automatic() {
                        for id in s.data.connections.live_matching_group(&group) {
                            if let Ok(promise)=s.disconnect(&window,Some(&id)) {
                                spawn_local(async move {let _=JsFuture::from(promise).await;});
                            }
                        }
                    }
                    return Ok(true)
                }
            }
            Err(String::new())
        }.await;
        let mut s=handle.borrow_mut();
        if !current(&s,generation) {return Ok(false)}
        s.data.proxies.pending.remove(&group);
        if result.is_err(){s.data.proxies.refresh();}
        s.data.revisions[0]+=1;
        result
    }
}
#[cfg(target_arch="wasm32")]
pub use actions::select;

#[cfg(test)]
mod selection_tests {
    use super::*;
    fn data(selected:&str)->Vec<Group> {
        vec![Group{tag:"G".into(),selectable:true,selected:selected.into(),items:["X","Y"].map(|n|GroupItem{tag:n.into(),..Default::default()}).to_vec(),..Default::default()}]
    }
    #[test]
    fn same_name_and_driver_early_return() {
        let mut p=State::default();
        p.groups(data("X"),0.);p.refresh();
        assert_eq!(p.begin("G","X",1.),Ok(Decision::Skip));
        p.groups(data("Y"),2.);
        assert_eq!(p.begin("G","X",3.),Ok(Decision::Send));
        assert_eq!(p.begin("G","Y",4.),Ok(Decision::Skip));
        p.groups(data("X"),5004.);
        assert!(!p.pending["G"].confirmed);
        p.pending.clear();
        assert_eq!(p.begin("G","X",5005.),Ok(Decision::ReadBack));
    }
    #[test]
    fn published_order_and_pause() {
        use crate::{connections::Connections,wire::*};
        let mut c=Connections::default();
        let batch=|ids:Vec<(&str,Vec<&str>)>| ConnectionEvents{reset:true,events:ids.into_iter().map(|(id,chain)|ConnectionEvent{id:id.into(),connection:Some(ConnectionRow{outbound:"G".into(),chain_list:chain.into_iter().map(String::from).collect(),..Default::default()}),..Default::default()}).collect()};
        c.apply(batch(vec![("z",vec!["G","G"]),("a",vec![]),("x",vec!["GG"])]),false);
        c.toggle();c.apply(batch(vec![("new",vec!["G"])]),false);
        assert_eq!(c.published().matching_group("G"),["z","a"]);
        assert_eq!(c.live_matching_group("G"),["new"]);
        c.toggle();
        assert_eq!(c.published().matching_group("G"),["new"]);
        assert_eq!(c.live_matching_group("G"),c.published().matching_group("G"));
        c.apply(batch(vec![("z",vec!["G","G"]),("a",vec![]),("x",vec!["GG"])]),false);
        assert_eq!(c.live_matching_group("G"),["z","a"]);
        assert_eq!(c.live_matching_group("G"),c.published().matching_group("G"));
        c.toggle();
        c.apply(ConnectionEvents{reset:false,events:vec![
            ConnectionEvent{id:"z".into(),kind:2,closed_at:99,..Default::default()},
            ConnectionEvent{id:"z".into(),kind:0,connection:Some(ConnectionRow{id:"z".into(),outbound:"Other".into(),chain_list:vec!["Other".into()],..Default::default()}),..Default::default()},
        ]},false);
        assert_eq!(c.published().matching_group("G"),["z","a"]);
        assert_eq!(c.live_matching_group("G"),["a"]);
        assert_eq!(c.live_start("z"),Some(0));
        c.toggle();
        assert_eq!(c.published().matching_group("G"),["a"]);
    }
}

#[derive(Clone,Debug,Hash,PartialEq,Eq)]
pub enum Test { Node(String,String), Group(String), All }
#[derive(Default,Clone,Copy)]
pub struct Progress { pub total:usize, pub done:usize, pub failed:usize }

impl Snapshot {
    pub fn terminal<'a>(&'a self,mut name:&'a str)->Option<&'a str> {
        if name.is_empty(){return None}
        for _ in 0..=self.groups.len() {
            let Some(g)=self.group(name) else{return self.items.contains_key(name).then_some(name)};
            if g.selected.is_empty() || (self.group(&g.selected).is_none() && !self.items.contains_key(&g.selected)) {return Some(name)}
            name=&g.selected;
        }
        None
    }
    pub fn delay(&self,name:&str)->i32 {
        self.terminal(name).filter(|tag| self.group(tag).is_none()).and_then(|tag|self.items.get(tag)).filter(|i|i.time>0).map_or(0,|i|i.delay.max(0))
    }
    fn plan(&self,test:&Test,dashboard:bool)->Option<(Vec<String>,bool)> {
        match test {
            Test::Node(_,n)=>Some((vec![n.clone()],false)),
            Test::Group(name)=>{
                let g=self.group(name)?;
                let nodes=g.items.iter().filter(|i|{
                    let kind=self.group(&i.tag).map(|g|&g.kind).or_else(||self.items.get(&i.tag).map(|i|&i.kind)).unwrap_or(&i.kind);
                    !matches!(kind.to_ascii_lowercase().as_str(),"reject"|"rejectdrop"|"block")
                }).map(|i|i.tag.clone()).collect();
                Some((nodes,!dashboard || !matches!(g.kind.to_ascii_lowercase().as_str(),"selector"|"loadbalance")))
            }
            Test::All=>Some((self.keys.iter().filter(|k|self.group(k).is_none() && !matches!(self.items[*k].kind.to_ascii_lowercase().as_str(),
                "direct"|"reject"|"rejectdrop"|"block"|"compatible"|"pass"|"passrule"|"rematch"|"dns"|"relay"|"selector"|"fallback"|"urltest"|"loadbalance")).cloned().collect(),false))
        }
    }
}

type Results=HashMap<String,i32>;
struct Waiter {
    baseline:HashMap<String,i64>,
    deadline:f64,
    settle:f64,
    latest:Results,
    finished:bool,
}
impl Waiter {
    fn advance(&mut self,now:f64,samples:&HashMap<&str,(i64,i32)>) {
        if self.finished || now>=self.deadline.min(self.settle) {return}
        self.latest.clear();
        for (name,time) in &self.baseline {
            if let Some(&(t,d))=samples.get(name.as_str()) && t>*time {self.latest.insert(name.clone(),d);}
        }
        if self.latest.len()==self.baseline.len(){self.finished=true;}
        else if !self.latest.is_empty(){self.settle=now+1500.;}
    }
}
impl State {
    fn samples(&self)->HashMap<&str,(i64,i32)> {
        let mut result=HashMap::new();
        for item in self.outbounds.iter().chain(self.groups.iter().flatten().flat_map(|g|&g.items)) {
            let entry=result.entry(item.tag.as_str()).or_insert((item.time,item.delay));
            if item.time>entry.0 {*entry=(item.time,item.delay);}
        }
        result
    }
    fn check_tests(&mut self,now:f64) {
        if self.tests.is_empty(){return}
        let mut waiters=std::mem::take(&mut self.tests);
        let samples=self.samples();
        for waiter in waiters.values_mut(){waiter.advance(now,&samples);}
        self.tests=waiters;
    }
    fn register(&mut self,name:&str,group:bool,timeout:f64,now:f64)->Option<u64> {
        if name.is_empty(){return None}
        let samples=self.samples();
        let groups=self.groups.as_ref()?;
        let g=groups.iter().find(|g|g.tag==name);
        let names=if group {g?.items.iter().map(|i|i.tag.as_str()).collect::<Vec<_>>()}
        else if g.is_some() || samples.contains_key(name){vec![name]}else{return None};
        let baseline=names.into_iter().map(|n|(n.to_string(),samples.get(n).map_or(-1,|s|s.0))).collect();
        self.serial+=1;
        self.tests.insert(self.serial,Waiter{baseline,latest:HashMap::new(),deadline:now+timeout.max(5000.)+if group{10000.}else{3000.},settle:f64::INFINITY,finished:false});
        Some(self.serial)
    }
}

#[cfg(target_arch="wasm32")]
mod latency {
    use super::*;
    use crate::{browser::monotonic_ms,session::Session,wire,transport};
    use actions::{sleep,current};
    use std::{cell::RefCell,rc::Rc};
    use prost::Message;
    use wasm_bindgen_futures::{JsFuture,spawn_local};
    type Handle=Rc<RefCell<Session>>;

    async fn request(h:&Handle,generation:u64,name:&str,group:bool)->Option<Results> {
        let (ticket,rpc)={
            let mut s=h.borrow_mut();
            if !current(&s,generation){return None}
            let timeout=setting("speedtest-timeout").and_then(|s|s.parse::<f64>().ok()).filter(|n|n.is_finite()).unwrap_or(5000.);
            let target=if group{name.into()}else{s.data.proxies.visible.terminal(name)?.to_owned()};
            let id=s.data.proxies.register(&target,group,timeout,monotonic_ms())?;
            let msg=wire::UrlTest{outbound:target};
            (id,transport::unary(&web_sys::window().unwrap(),s.profile.as_ref()?,"URLTest",&msg.encode_to_vec()))
        };
        let ok=match rpc {Ok(p)=>JsFuture::from(p).await.is_ok(),Err(_)=>false};
        loop {
            {
                let mut s=h.borrow_mut();
                if !current(&s,generation){return None}
                let p=&mut s.data.proxies;
                let w=p.tests.get(&ticket)?;
                if !ok || w.finished || w.baseline.is_empty() || monotonic_ms()>=w.deadline.min(w.settle){
                    let w=p.tests.remove(&ticket)?;
                    return (ok && (w.finished || w.baseline.is_empty() || !w.latest.is_empty())).then_some(w.latest)
                }
            }
            sleep(20).await;
        }
    }

    async fn worker(h:Handle,generation:u64) {
        loop {
            let (name,key)={
                let mut s=h.borrow_mut();
                if !current(&s,generation){return}
                let p=&mut s.data.proxies;
                let Some(job)=p.queue.pop_front() else{p.running-=1;return};
                job
            };
            let delay=request(&h,generation,&name,false).await.and_then(|v|v.into_values().next()).unwrap_or(0);
            let mut s=h.borrow_mut();
            if !current(&s,generation){return}
            let p=&mut s.data.proxies;
            if let Some(tag)=p.visible.terminal(&name).map(str::to_owned)
                && let Some(i)=p.visible.items.get_mut(&tag){i.delay=delay;i.time=(js_sys::Date::now()/1000.) as i64;}
            let job=p.progress.get_mut(&key).unwrap();
            job.done+=1;
            job.failed+=usize::from(delay<=0);
            s.data.revisions[0]+=1;
        }
    }

    pub async fn measure(h:Handle,generation:u64,key:Test)->Result<Option<Progress>,()> {
        // The sing-box adapter deliberately has no custom URL or clearFixed call.
        let (nodes,native)={
            let mut s=h.borrow_mut();
            if !current(&s,generation){return Ok(None)}
            let p=&mut s.data.proxies;
            if p.progress.contains_key(&key){return Ok(None)}
            let plan=p.visible.plan(&key,setting("speedtest-mode").as_deref()!=Some("core")).ok_or(())?;
            p.progress.insert(key.clone(),Progress{total:plan.0.len(),..Default::default()});
            s.data.revisions[0]+=1;
            plan
        };
        let mut error=false;
        if let Test::Node(_,name)=&key {
            error=!request(&h,generation,name,false).await.is_some_and(|r|r.values().any(|d|*d>0));
        } else if let Test::Group(name)=&key && native {
            let results=request(&h,generation,name,true).await;
            let mut s=h.borrow_mut();
            if !current(&s,generation){return Ok(None)}
            let progress=s.data.proxies.progress.get_mut(&key).unwrap();
            progress.failed=nodes.iter().filter(|n|!results.as_ref().and_then(|r|r.get(*n)).is_some_and(|d|*d>0)).count();
            error=results.is_none();
        } else {
            {
                let mut s=h.borrow_mut();
                let p=&mut s.data.proxies;
                p.queue.extend(nodes.into_iter().map(|n|(n,key.clone())));
                for _ in 0..p.queue.len().min(5-p.running) {
                    p.running+=1;
                    spawn_local(worker(h.clone(),generation));
                }
            }
            loop {
                {
                    let s=h.borrow();
                    if !current(&s,generation){return Ok(None)}
                    let job=&s.data.proxies.progress[&key];
                    if job.done==job.total {break}
                }
                sleep(20).await;
            }
        }
        let mut s=h.borrow_mut();
        if !current(&s,generation){return Ok(None)}
        let p=&mut s.data.proxies;
        let mut progress=p.progress.remove(&key).unwrap();
        progress.done=progress.total;
        p.refresh();
        s.data.revisions[0]+=1;
        if error {Err(())}else{Ok(Some(progress))}
    }
}
#[cfg(target_arch="wasm32")]
pub use latency::measure;

#[cfg(test)]
mod latency_tests {
    use super::*;
    fn item(name:&str,kind:&str,time:i64)->GroupItem{GroupItem{tag:name.into(),kind:kind.into(),time,delay:42}}
    fn group(name:&str,next:&str)->Group{Group{tag:name.into(),kind:"selector".into(),selected:next.into(),items:vec![item("X","ssh",1),item("D","direct",0),item("B","block",0)],..Default::default()}}
    #[test]
    fn queue_resolution_and_filter() {
        let mut p=State::default();
        p.groups(vec![group("A","B2"),group("B2","X")],0.);p.refresh();
        assert_eq!(p.visible.terminal("A"),Some("X"));
        assert_eq!(p.visible.plan(&Test::All,true).unwrap().0,["X"]);
        assert_eq!(p.visible.plan(&Test::Group("A".into()),true).unwrap().0,["X","D"]);
        p.groups(vec![group("A","B2"),group("B2","A")],1.);p.refresh();
        assert_eq!(p.visible.terminal("A"),None);
        p.groups(vec![group("A","B2")],2.);p.refresh();
        assert_eq!(p.visible.terminal("A"),Some("A"));
        assert_eq!(p.visible.terminal("gone"),None);
    }
    #[test]
    fn strict_time_and_partial_settle() {
        let mut p=State::default();
        p.groups(vec![group("A","X")],0.);
        let node=p.register("X",false,1.,0.).unwrap();
        let batch=p.register("A",true,1.,0.).unwrap();
        assert_eq!(p.tests[&node].deadline,8000.);
        assert_eq!(p.tests[&batch].deadline,15000.);
        p.outbounds(vec![item("X","ssh",1)],10.);
        assert!(!p.tests[&node].finished);
        p.outbounds(vec![item("X","ssh",2)],100.);
        assert!(p.tests[&node].finished);
        assert_eq!(p.tests[&batch].settle,1600.);
        p.outbounds(vec![item("X","ssh",3),item("D","direct",2)],1601.);
        assert_eq!(p.tests[&batch].latest.len(),1);
    }
}

#[cfg(target_arch="wasm32")]
thread_local! {
    static UNSAVED_AUTO: std::cell::Cell<Option<bool>> = const {std::cell::Cell::new(None)};
}

#[cfg(target_arch="wasm32")]
pub fn set_automatic(enabled:bool){
    // Keep failed writes across page changes, including the connection detail tab.
    let pending=crate::save_notice::automatic_after_save(enabled,||
        web_sys::window().and_then(|w|w.local_storage().ok().flatten()).ok_or(()).and_then(|s|
            crate::migration::write(&s,"nodekeep-rust-b/proxies-v1/automatic-disconnection",
                if enabled{"true"}else{"false"})),
        || crate::ui::save_failed());
    UNSAVED_AUTO.with(|v|v.set(pending));
}

#[cfg(target_arch="wasm32")]
pub fn automatic()->bool{
    if crate::migration::unsafe_storage(){return false}
    UNSAVED_AUTO.with(|v|v.get()).unwrap_or_else(||
        matches!(setting("automatic-disconnection").as_deref(),None|Some("true")))
}
#[cfg(test)]
mod retry_tests{
    use super::*;
    #[test]
    fn keep_only_display_on_retry(){
        let mut state=State::default();
        state.groups(vec![Group{tag:"g".into(),selectable:true,items:vec![GroupItem{tag:"x".into(),..Default::default()}],..Default::default()}],0.);
        state.refresh();
        state.begin("g","x",0.).unwrap();
        state.register("x",false,5000.,1.).unwrap();
        state.invalidate();
        assert!(state.visible.group("g").is_some());
        assert!(state.tests.is_empty()&&state.pending.is_empty());
        assert!(state.begin("g","x",2.).is_err());
        assert!(state.register("x",false,5000.,3.).is_none());
    }
    #[test]
    fn index_keys_and_empty_selection(){
        let mut groups=vec![];
        for tag in ["a","02","42","0","+1","1","4294967295","4294967294"]{
            groups.push(Group{tag:tag.into(),items:vec![GroupItem{tag:"a".into(),time:9,delay:17,..Default::default()}],..Default::default()});
        }
        let s=Snapshot::build(&groups,&[GroupItem{tag:"x".into(),time:1,delay:9,..Default::default()}]);
        assert_eq!(s.order,["0","1","42","4294967294","a","02","+1","4294967295"]);
        assert_eq!(s.delay("a"),0);
        assert_eq!(s.delay("x"),9);
    }
}
