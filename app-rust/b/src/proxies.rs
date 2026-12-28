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
}
impl State {
    pub fn groups(&mut self, groups: Vec<Group>, now: f64) {
        for group in &groups {
            if let Some(p) = self.pending.get_mut(&group.tag)
                && group.selected == p.name && now <= p.deadline { p.confirmed = true; }
        }
        self.groups = Some(groups);
        self.due = Some(now + 50.);
    }
    pub fn outbounds(&mut self, items: Vec<GroupItem>, now: f64) {
        self.outbounds = items;
        self.due = Some(now + 50.);
    }
    pub fn publish(&mut self, now: f64) -> bool {
        if !self.due.is_some_and(|t| t <= now) { return false; }
        self.refresh()
    }
    fn refresh(&mut self) -> bool {
        let Some(groups) = &self.groups else { return false };
        self.visible = Snapshot::build(groups, &self.outbounds);
        self.due = None;
        true
    }
}

#[cfg(target_arch="wasm32")]
pub fn setting(key: &str) -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok()??;
    let get = |name:&str| storage.get_item(name).ok().flatten();
    get(&format!("nodekeep-rust-b/proxies-v1/{key}"))
        .or_else(|| get(&format!("nodekeep-beta/config/{key}")))
        .or_else(|| if get("nodekeep-beta/reset").is_none() { get(&format!("config/{key}")) } else { None })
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
        if !g.selectable || !g.items.iter().any(|i| i.tag == name) { return Err(()); }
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
    fn current(s:&Session, generation:u64) -> bool {
        s.generation == generation && s.wanted && s.phase == Phase::Online
    }
    pub async fn select(handle:Handle, generation:u64, group:String, name:String) -> Result<bool,()> {
        let window = web_sys::window().ok_or(())?;
        let (backend, decision) = {
            let mut s = handle.borrow_mut();
            if !current(&s,generation) {return Ok(false)}
            let backend = s.profile.clone().ok_or(())?;
            let action = s.data.proxies.begin(&group,&name,monotonic_ms());
            s.data.revisions[0] += 1;
            (backend,action?)
        };
        if decision == Decision::Skip { return Ok(false); }
        let result = async {
            if decision == Decision::Send {
                let msg = wire::SelectOutbound{group:group.clone(),outbound:name.clone()};
                let rpc = transport::unary(&window,&backend,"SelectOutbound",&msg.encode_to_vec()).map_err(|_|())?;
                JsFuture::from(rpc).await.map_err(|_|())?;
                loop {
                    {
                        let s=handle.borrow();
                        if !current(&s,generation) {return Ok(false)}
                        let Some(p)=s.data.proxies.pending.get(&group) else {return Ok(false)};
                        if p.confirmed {break}
                        if monotonic_ms()>=p.deadline {return Err(())}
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
                    if setting("automatic-disconnection").as_deref()!=Some("false") {
                        for id in s.data.connections.published().matching_group(&group) {
                            if let Ok(promise)=transport::disconnect(&window,&backend,Some(&id)) {
                                spawn_local(async move {let _=JsFuture::from(promise).await;});
                            }
                        }
                    }
                    return Ok(true)
                }
            }
            Err(())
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
        c.toggle();
        assert_eq!(c.published().matching_group("G"),["new"]);
    }
}
