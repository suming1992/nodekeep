use crate::wire::{ConnectionEvents, ConnectionRow as Row};
use std::{collections::{BTreeMap, HashMap, VecDeque}, rc::Rc};

#[derive(Clone, Default)]
pub struct Snapshot {
    pub active: BTreeMap<String, Rc<Row>>,
    pub(crate) order: Vec<String>,
    pub closed: VecDeque<Rc<Row>>,
}

#[derive(Default)]
pub struct Connections {
    pub(crate) live: Snapshot,
    frozen: Option<Snapshot>,
    recent: VecDeque<String>,
}

impl Connections {
    pub fn published(&self) -> &Snapshot { self.frozen.as_ref().unwrap_or(&self.live) }
    pub fn paused(&self) -> bool { self.frozen.is_some() }
    pub fn live_matching_group(&self, group: &str) -> Vec<String> { self.live.matching_group(group) }
    pub fn live_start(&self, id: &str) -> Option<i64> { self.live.active.get(id).map(|r| r.created_at) }
    pub fn live_speeds(&self) -> HashMap<String,(i64,i64)> {
        let mut result=HashMap::new();
        for r in self.live.active.values(){
            let list=if r.chain_list.is_empty(){std::slice::from_ref(&r.outbound)}else{&r.chain_list};
            for (i,n) in list.iter().enumerate(){
                if list[..i].contains(n){continue}
                let pair=result.entry(n.clone()).or_insert((0i64,0i64));
                pair.0=pair.0.saturating_add(r.speed(true,false));pair.1=pair.1.saturating_add(r.speed(false,false));
            }
        }
        result
    }
    pub fn toggle(&mut self) {
        if self.frozen.take().is_none() { self.frozen = Some(self.live.clone()); }
    }

    pub fn disconnected(&mut self) {
        // The frozen view belongs to the user. Resume into the zeroed live data.
        for row in self.live.active.values_mut() {
            let row = Rc::make_mut(row);
            row.downlink = 0;
            row.uplink = 0;
        }
    }

    pub fn apply(&mut self, batch: ConnectionEvents, reconnect: bool) -> Vec<Rc<Row>> {
        let reset=batch.reset||reconnect;
        let s=&mut self.live;
        let mut previous = if reset {
            std::mem::take(&mut s.order).into_iter().filter_map(|id| s.active.remove(&id)).collect::<Vec<_>>()
        } else { Vec::new() };
        let mut reported = Vec::new();
        for event in batch.events {
            let mut id = event.id;
            if id.is_empty() {
                if let Some(row) = &event.connection { id.clone_from(&row.id); }
            }
            if id.is_empty() || !(0..=2).contains(&event.kind) { continue; }
            let closing = event.kind == 2;
            let row = if let Some(mut row) = event.connection {
                row.id.clone_from(&id);
                Rc::new(row)
            } else {
                let Some(current) = s.active.get_mut(&id) else { continue };
                let row = Rc::make_mut(current);
                if closing || event.closed_at <= 0 {
                    row.uplink_total = row.uplink_total.saturating_add(event.uplink_delta);
                    row.downlink_total = row.downlink_total.saturating_add(event.downlink_delta);
                    if !closing {
                        row.uplink = event.uplink_delta;
                        row.downlink = event.downlink_delta;
                        continue;
                    }
                }
                row.closed_at = event.closed_at;
                current.clone()
            };
            if closing || row.closed_at > 0 {
                s.active.remove(&id);
                s.order.retain(|v| v != &id);
                reported.push(row);
            } else {
                if s.active.insert(id.clone(), row).is_none() {
                    self.recent.retain(|v| v != &id);
                    s.closed.retain(|v| v.id != id);
                    s.order.push(id);
                }
            }
        }
        // Missing rows in a reset snapshot do not prove closure.
        let mut closed = Vec::new();
        for row in &reported {
            if !s.active.contains_key(&row.id) && !self.recent.contains(&row.id) {
                self.recent.push_back(row.id.clone());
                if self.recent.len()>2000 { self.recent.pop_front(); }
                closed.push(row.clone());
            }
        }
        previous.retain(|row| !reported.iter().any(|v| v.id == row.id));
        for row in previous.into_iter().chain(reported) {
            if s.active.contains_key(&row.id) || s.closed.iter().any(|v| v.id == row.id) { continue; }
            s.closed.push_back(row);
            if s.closed.len() > 500 { s.closed.pop_front(); }
        }
        closed
    }
}

impl Row {
    // sing-box always supplies a one-second sample, including idle zeroes.
    pub fn speed(&self, down: bool, closed: bool) -> i64 {
        if closed { 0 } else if down { self.downlink.max(0) } else { self.uplink.max(0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::ConnectionEvent as Event;
    fn add(id: &str) -> Event {
        Event { connection: Some(Row { id:id.into(), downlink_total:40, ..Row::default() }), ..Event::default() }
    }
    fn send(c: &mut Connections, events: Vec<Event>) { c.apply(ConnectionEvents { events, reset:false }, false); }
    fn row(id:&str,chain:&[&str],at:i64)->Event {
        Event{id:id.into(),connection:Some(Row{id:id.into(),created_at:at,outbound:chain.last().copied().unwrap_or_default().into(),chain_list:chain.iter().map(|v|v.to_string()).collect(),..Row::default()}),..Event::default()}
    }
    fn close(id:&str)->Event { Event{id:id.into(),kind:2,closed_at:99,..Event::default()} }
    #[test]
    fn zero_traffic_udp_remains_active_beyond_one_minute() {
        let mut c=Connections::default();
        let mut e=add("u");
        e.connection.as_mut().unwrap().network="udp".into();
        send(&mut c,vec![e]);
        for _ in 0..90 {
            send(&mut c,vec![Event{id:"u".into(),kind:1,..Default::default()}]);
            assert!(c.published().active.contains_key("u"));
            assert!(c.published().closed.is_empty());
        }
    }
    #[test]
    fn disconnect_clears_rates_without_losing_totals() {
        let mut c = Connections::default();
        send(&mut c, vec![add("a"), Event { id:"a".into(), kind:1, downlink_delta:10, uplink_delta:9, ..Event::default() }]);
        c.disconnected();
        let row = &c.published().active["a"];
        assert_eq!((row.downlink, row.uplink, row.downlink_total, row.uplink_total), (0, 0, 50, 9));
        c.apply(ConnectionEvents { events:vec![add("b")], reset:false }, true);
        assert!(!c.published().active.contains_key("a"));
    }

    #[test]
    fn paused_delta_close_and_resume() {
        let mut c=Connections::default();
        send(&mut c, vec![add("a")]);
        c.toggle();
        let mut e=Event { id:"a".into(),kind:1,downlink_delta:10,uplink_delta:-1,..Event::default() };
        send(&mut c,vec![e.clone()]);
        assert_eq!(c.live.active["a"].speed(true,false),10);
        assert_eq!(c.live.active["a"].speed(false,false),0);
        e.kind=2;
        send(&mut c,vec![e,add("b")]);
        assert_eq!(c.published().active["a"].downlink_total,40);
        c.toggle();
        assert_eq!(c.published().closed[0].downlink_total,60);
        assert_eq!(c.published().closed[0].speed(true,true),0);
        assert!(c.published().active.contains_key("b"));
    }
    #[test]
    fn auto_disconnect_targets_follow_live_while_paused() {
        let mut c=Connections::default();
        send(&mut c, vec![row("old",&["G"],1),row("gone",&["G"],2),row("other",&["X"],3)]);
        assert_eq!(c.live_matching_group("G"),["old","gone"]);
        assert_eq!(c.live_matching_group("G"),c.published().matching_group("G"));
        c.toggle();
        send(&mut c, vec![row("new",&["G"],4),row("new-x",&["X"],5),close("gone")]);
        assert_eq!(c.live_matching_group("G"),["old","new"]);
        assert_eq!(c.published().matching_group("G"),["old","gone"]);
        assert!(c.published().active.contains_key("gone"));
        assert!(!c.live.active.contains_key("gone"));
        assert_eq!(c.live_start("new"),Some(4));
        assert_eq!(c.live_start("gone"),None);
        c.toggle();
        assert_eq!(c.published().matching_group("G"),["old","new"]);
        assert_eq!(c.published().closed[0].id,"gone");
    }
    #[test]
    fn auto_disconnect_targets_reset_after_paused_reconnect() {
        for (reset,reconnect) in [(true,false),(false,true)] {
            let mut c=Connections::default();
            send(&mut c, vec![row("old",&["G"],1)]);
            c.toggle();
            c.disconnected();
            c.apply(ConnectionEvents{events:vec![row("fresh",&["G"],2),row("fresh-x",&["X"],3)],reset},reconnect);
            assert_eq!(c.live_matching_group("G"),["fresh"]);
            assert_eq!(c.published().matching_group("G"),["old"]);
            assert_eq!(c.live_start("old"),None);
            c.toggle();
            assert_eq!(c.published().matching_group("G"),["fresh"]);
            assert!(c.published().closed.iter().any(|v|v.id=="old"));
        }
    }
    #[test]
    fn live_start_tracks_live_incarnation_while_paused() {
        let mut c=Connections::default();
        send(&mut c, vec![row("a",&["G"],10)]);
        c.toggle();
        send(&mut c, vec![row("b",&["G"],20),close("a")]);
        assert_eq!(c.live_start("b"),Some(20));
        assert_eq!(c.live_start("a"),None);
        assert_eq!(c.published().active["a"].created_at,10);
        assert!(!c.published().active.contains_key("b"));
        send(&mut c, vec![row("a",&["X"],30)]);
        assert_eq!(c.live_start("a"),Some(30));
        assert_eq!(c.published().active["a"].created_at,10);
        assert_eq!(c.live_matching_group("G"),["b"]);
        assert_eq!(c.published().matching_group("G"),["a"]);
        c.toggle();
        assert_eq!(c.published().matching_group("G"),["b"]);
    }
    #[test]
    fn reset_history_and_reactivation() {
        let mut c=Connections::default();
        send(&mut c,(0..510).map(|i| add(&i.to_string())).collect());
        c.apply(ConnectionEvents::default(),true);
        assert_eq!(c.live.closed.len(),500);
        assert_eq!(c.live.closed[0].id,"10");
        send(&mut c,vec![add("10")]);
        assert_eq!(c.live.closed.len(),499);
    }
    fn traffic(id:&str,up:i64,down:i64)->Event {
        Event{id:id.into(),kind:1,uplink_delta:up,downlink_delta:down,..Event::default()}
    }
    #[test]
    fn live_speeds_follow_traffic_while_paused() {
        let mut c=Connections::default();
        let mut fallback=row("c",&[],3);
        fallback.connection.as_mut().unwrap().outbound="Auto".into();
        send(&mut c,vec![row("a",&["Proxy","Node-A"],1),row("b",&["Proxy","Node-B","Proxy","Node-A"],2),fallback,row("d",&["Auto","Node-A"],4)]);
        send(&mut c,vec![traffic("a",11,101),traffic("b",23,202),traffic("c",37,303),traffic("d",41,404)]);
        assert_eq!(c.live_speeds().get("Proxy"),Some(&(303,34)));
        assert_eq!(c.live_speeds().get("Node-A"),Some(&(707,75)));
        assert_eq!(c.live_speeds().get("Node-B"),Some(&(202,23)));
        assert_eq!(c.live_speeds().get("Auto"),Some(&(707,78)));
        c.toggle();
        let mut added=row("e",&["Proxy","Node-C"],5);
        added.connection.as_mut().unwrap().uplink=7;
        added.connection.as_mut().unwrap().downlink=70;
        send(&mut c,vec![traffic("a",50,500),traffic("b",60,600),added]);
        send(&mut c,vec![close("d")]);
        assert_eq!(c.live_speeds().get("Proxy"),Some(&(1170,117)));
        assert_eq!(c.live_speeds().get("Node-A"),Some(&(1100,110)));
        assert_eq!(c.live_speeds().get("Node-B"),Some(&(600,60)));
        assert_eq!(c.live_speeds().get("Node-C"),Some(&(70,7)));
        assert_eq!(c.live_speeds().get("Auto"),Some(&(303,37)));
        assert_eq!(c.published().active.len(),4);
        assert!(c.published().active.contains_key("d"));
        assert!(!c.published().active.contains_key("e"));
        assert_eq!(c.published().active["a"].speed(true,false),101);
        assert_eq!(c.published().active["a"].speed(false,false),11);
        assert_eq!(c.published().active["b"].speed(true,false),202);
        assert_eq!(c.published().active["c"].speed(false,false),37);
        c.toggle();
        assert_eq!(c.live_speeds().get("Proxy"),Some(&(1170,117)));
        assert_eq!(c.live_speeds().get("Auto"),Some(&(303,37)));
        assert!(c.published().active.contains_key("e"));
        assert!(!c.published().active.contains_key("d"));
    }
    #[test]
    fn live_speeds_clear_on_paused_reset_and_clamp() {
        let mut c=Connections::default();
        send(&mut c,vec![row("a",&["Proxy","Node-A"],1)]);
        send(&mut c,vec![traffic("a",13,31)]);
        assert_eq!(c.live_speeds().get("Proxy"),Some(&(31,13)));
        c.toggle();
        c.disconnected();
        assert_eq!(c.live_speeds().get("Proxy"),Some(&(0,0)));
        assert_eq!(c.published().active["a"].speed(true,false),31);
        assert_eq!(c.published().active["a"].speed(false,false),13);
        let mut fresh=row("fresh",&["Proxy","Node-B"],10);
        fresh.connection.as_mut().unwrap().uplink=29;
        fresh.connection.as_mut().unwrap().downlink=47;
        c.apply(ConnectionEvents{events:vec![fresh],reset:true},false);
        assert_eq!(c.live_speeds().get("Proxy"),Some(&(47,29)));
        assert_eq!(c.live_speeds().get("Node-B"),Some(&(47,29)));
        assert_eq!(c.live_speeds().get("Node-A"),None);
        assert!(c.published().active.contains_key("a"));
        assert!(!c.published().active.contains_key("fresh"));
        send(&mut c,vec![traffic("fresh",-5,-9)]);
        assert_eq!(c.live_speeds().get("Proxy"),Some(&(0,0)));
        send(&mut c,vec![close("fresh")]);
        assert_eq!(c.live_speeds().get("Proxy"),None);
        assert!(c.live_speeds().is_empty());
        assert_eq!(c.published().active["a"].speed(true,false),31);
        assert_eq!(c.published().active["a"].speed(false,false),13);
        c.toggle();
        assert!(c.live_speeds().is_empty());
        assert!(c.published().active.is_empty());
    }
}

impl Snapshot {
    pub fn matching_group(&self, group: &str) -> Vec<String> {
        self.order.iter().filter(|id| !id.is_empty() && !group.is_empty()
            && self.active.get(*id).is_some_and(|r| if r.chain_list.is_empty() {
                r.outbound == group
            } else { r.chain_list.iter().any(|v| v == group) })).cloned().collect()
    }
}

#[test]
fn history_batch_precedes_display_limit() {
    use crate::wire::ConnectionEvent;
    let mut c=Connections::default();
    let events=||(0..600).map(|n|ConnectionEvent{
        kind:2, connection:Some(Row{id:n.to_string(),..Default::default()}),..Default::default()
    }).collect();
    let batch=||ConnectionEvents{events:events(),reset:false};
    assert_eq!(c.apply(batch(),false).len(),600);
    assert_eq!(c.live.closed.len(),500);
    assert!(c.apply(batch(),true).is_empty());
    c.apply(ConnectionEvents{events:vec![ConnectionEvent{connection:Some(Row{id:"new".into(),..Default::default()}),..Default::default()}],reset:false},false);
    assert!(c.apply(ConnectionEvents::default(),true).is_empty());
}
