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
}
impl State {
    pub fn groups(&mut self, groups: Vec<Group>, now: f64) {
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
