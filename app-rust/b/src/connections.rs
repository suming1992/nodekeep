use crate::wire::{ConnectionEvents, ConnectionRow as Row};
use std::{collections::{BTreeMap, VecDeque}, rc::Rc};

#[derive(Clone, Default)]
pub struct Snapshot {
    pub active: BTreeMap<String, Rc<Row>>,
    order: Vec<String>,
    pub closed: VecDeque<Rc<Row>>,
}

#[derive(Default)]
pub struct Connections {
    pub(crate) live: Snapshot,
    observed: BTreeMap<String, Observation>,
    pub(crate) due: Vec<(String,i64,u64)>,
    sequence:u64,
    frozen: Option<Snapshot>,
}

struct Observation {
    start:i64, up:i64, down:i64, seen:f64, idle:f64, closing:bool, serial:u64
}

impl Connections {
    pub fn reset_idle(&mut self){
        self.observed.clear();
        self.due.clear();
    }
    pub fn retry_idle(&mut self,id:&str,serial:u64){
        if let Some(obs)=self.observed.get_mut(id)&&obs.serial==serial{obs.closing=false}
    }
    fn observe(&mut self,id:&str,row:&Row,now:f64,baseline:bool,limit:f64){
        let (start,up,down)=(row.created_at,row.uplink_total,row.downlink_total);
        self.due.retain(|(k,_,_)|k!=id);
        if row.network!="udp"||start==0||up<0||down<0{
            self.observed.remove(id);
            return
        }
        if !baseline&&let Some(v)=self.observed.get_mut(id)
            &&v.start==start&&now-v.seen<=5000.&&up>=v.up&&down>=v.down{
            v.seen=now;
            if up!=v.up||down!=v.down{
                v.up=up;v.down=down;v.idle=now;
            }else if !v.closing&&now-v.idle>=limit{
                self.due.push((id.into(),start,v.serial))
            }
        }else{
            self.sequence+=1;
            self.observed.insert(id.into(),Observation{start,up,down,seen:now,idle:now,closing:false,serial:self.sequence});
        }
    }

    pub fn published(&self) -> &Snapshot { self.frozen.as_ref().unwrap_or(&self.live) }
    pub fn paused(&self) -> bool { self.frozen.is_some() }
    pub fn toggle(&mut self) {
        if self.frozen.take().is_none() { self.frozen = Some(self.live.clone()); }
    }

    pub fn disconnected(&mut self) {
        self.reset_idle();
        // The frozen view belongs to the user. Resume into the zeroed live data.
        for row in self.live.active.values_mut() {
            let row = Rc::make_mut(row);
            row.downlink = 0;
            row.uplink = 0;
        }
    }

    pub fn apply(&mut self, batch: ConnectionEvents, reconnect: bool) {
        #[cfg(target_arch="wasm32")]
        let (now,limit)=(crate::browser::monotonic_ms(),Self::limit());
        #[cfg(not(target_arch="wasm32"))]
        let (now,limit)=(0.,0.);
        self.apply_at(batch,reconnect,now,limit)
    }

    #[cfg(target_arch="wasm32")]
    fn limit()->f64{
        use crate::proxies::setting;
        if crate::migration::unsafe_storage()||setting("auto-disconnect-idle-udp").as_deref()!=Some("true"){return 0.}
        let minutes=setting("auto-disconnect-idle-udp-time").map_or(300.,|v|v.parse::<f64>().unwrap_or_default());
        if minutes.is_finite()&&minutes>0.{minutes*60000.}else{0.}
    }

    fn apply_at(&mut self,batch:ConnectionEvents,reconnect:bool,now:f64,limit:f64){
        let reset=batch.reset||reconnect;
        if reset||limit<=0.{self.reset_idle()}
        self.due.clear();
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
            if limit>0.{
                let prev=self.live.active.get(&id);
                if closing||event.connection.as_ref().map_or(event.closed_at>0,|r|r.closed_at>0||r.network!="udp"){
                    self.observed.remove(&id);self.due.retain(|(k,_,_)|k!=&id);
                }else if let Some(row)=&event.connection{
                    let baseline=reset||event.kind==0||prev.is_none_or(|v|v.created_at!=row.created_at);
                    if baseline||prev.is_some_and(|v|v.uplink_total!=row.uplink_total||v.downlink_total!=row.downlink_total){
                        self.observe(&id,row,now,baseline,limit)
                    }
                }
            }
            let s=&mut self.live;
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
                        if limit>0.&&row.network=="udp"{
                            if row.uplink<0||row.downlink<0{
                                self.observed.remove(&id);self.due.retain(|(k,_,_)|k!=&id);
                            }else if !reset&&event.kind==1{
                                let row=current.clone();
                                self.observe(&id,&row,now,false,limit)
                            }
                        }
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
                    s.closed.retain(|v| v.id != id);
                    s.order.push(id);
                }
            }
        }
        for (id,_,_) in &self.due{
            if let Some(v)=self.observed.get_mut(id){v.closing=true}
        }
        let s=&mut self.live;
        previous.retain(|row| !reported.iter().any(|v| v.id == row.id));
        for row in previous.into_iter().chain(reported) {
            if s.active.contains_key(&row.id) || s.closed.iter().any(|v| v.id == row.id) { continue; }
            s.closed.push_back(row);
            if s.closed.len() > 500 { s.closed.pop_front(); }
        }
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
    fn reset_history_and_reactivation() {
        let mut c=Connections::default();
        send(&mut c,(0..510).map(|i| add(&i.to_string())).collect());
        c.apply(ConnectionEvents::default(),true);
        assert_eq!(c.live.closed.len(),500);
        assert_eq!(c.live.closed[0].id,"10");
        send(&mut c,vec![add("10")]);
        assert_eq!(c.live.closed.len(),499);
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

#[cfg(test)]
mod idle_tests {
    use super::*;
    use crate::wire::ConnectionEvent as E;
    fn row(start:i64)->E{
        E{connection:Some(Row{id:"u".into(),created_at:start,network:"udp".into(),..Default::default()}),..Default::default()}
    }
    fn delta(n:i64)->E{E{id:"u".into(),kind:1,uplink_delta:n,..Default::default()}}
    fn send(c:&mut Connections,t:u32,events:Vec<E>)->bool{
        c.apply_at(ConnectionEvents{events,reset:false},false,t as f64,60000.);
        !c.due.is_empty()
    }
    #[test]
    fn idle_threshold_failure_and_pause(){
        let mut c=Connections::default();
        send(&mut c,0,vec![row(1)]);
        c.toggle();
        for i in 1..60{assert!(!send(&mut c,i*1000,vec![delta(0)]))}
        assert!(send(&mut c,60000,vec![delta(0)]));
        let serial=c.due[0].2;
        assert!(!send(&mut c,61000,vec![delta(0)]));
        c.retry_idle("u",serial);
        assert!(send(&mut c,62000,vec![delta(0)]));
        assert!(!send(&mut c,63000,vec![row(2)]));
        c.retry_idle("u",serial);
        assert!(!send(&mut c,64000,vec![delta(0)]));
    }
    #[test]
    fn idle_resets_and_full_replay(){
        for event in [vec![delta(3)],vec![delta(-1)],vec![row(1)],vec![row(2)],vec![delta(0),delta(1)],vec![E{kind:1,..row(1)}],vec![]]{
            let mut c=Connections::default();send(&mut c,0,vec![row(1)]);
            for i in 1..12{assert!(!send(&mut c,i*5000,vec![delta(0)]))}
            assert!(!send(&mut c,60000,event));
            assert!(!send(&mut c,61000,vec![delta(0)]));
        }
    }
}
