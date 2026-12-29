use crate::wire::Status;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub ms: i64,
    pub value: u64,
    pub init: bool,
}

pub struct Metrics {
    pub series: [VecDeque<Point>; 4],
    pub available: bool,
    pub speed: [u64; 2],
    pub totals: [u64; 2],
    pub memory: u64,
}

impl Default for Metrics {
    fn default() -> Self { Self::new(0) }
}

impl Metrics {
    pub fn reconnect(&mut self, now:i64) {
        if self.series.iter().flatten().all(|p|p.init){ *self=Self::new(now); }
    }
    pub fn new(now: i64) -> Self {
        Self {
            series: std::array::from_fn(|_| (0..62).rev().map(|i| Point {
                ms: now - i * 1000, value: 0, init: true,
            }).collect()),
            available: false, speed: [0;2], totals: [0;2], memory: 0,
        }
    }

    pub fn accept(&mut self, s: Status, active: usize, now: i64) {
        self.available = s.traffic_available;
        self.speed = [0;2];
        if self.available {
            self.speed = [s.upload, s.download].map(|n| n.max(0) as u64);
            self.totals = [s.upload_total, s.download_total].map(|n| n.max(0) as u64);
        }
        if s.memory != 0 { self.memory = s.memory; }
        for (i, value) in [self.speed[0], self.speed[1], s.memory, active as u64].into_iter().enumerate() {
            if (i < 2 && self.available) || (i >= 2 && s.memory != 0) {
                self.series[i].pop_front();
                self.series[i].push_back(Point { ms: now, value, init: false });
            }
        }
    }
}

#[test]
fn independent_histories() {
    let mut m=Metrics::new(61000);
    assert_eq!(m.series[0][0].ms,0);
    for i in 0..70 {
        m.accept(Status{traffic_available:true,upload:i,download:-1,upload_total:800,..Default::default()},3,62000+i*997);
    }
    assert_eq!(m.series[0].len(),62);
    assert_eq!(m.series[0][0].value,8);
    assert!(m.series[2][61].init);
    m.accept(Status{memory:9,..Default::default()},17,150000);
    assert_eq!(m.series[3][61].value,17);
    assert_eq!(m.series[1][61].ms,62000+69*997);
    assert_eq!(m.speed,[0,0]);
    assert_eq!(m.totals,[800,0]);
    assert!(Metrics::new(200000).series.iter().flatten().all(|p|p.init));
}

#[test]
fn reconnect_keeps_samples_until_profile_reset(){
    let mut metrics=Metrics::default();
    metrics.reconnect(1000);
    for time in [1000,2000,3000]{
        if time==3000{metrics.reconnect(time)}
        metrics.accept(Status{traffic_available:true,upload:time,..Default::default()},1,time);
    }
    assert_eq!(metrics.series[0].iter().filter(|p|!p.init).map(|p|p.ms).collect::<Vec<_>>(),[1000,2000,3000]);
    metrics=Metrics::default();
    metrics.reconnect(4000);
    assert!(metrics.series.iter().flatten().all(|p|p.init && p.value==0));
    assert_eq!(metrics.series[0][61].ms,4000);
}

// A display label is not part of the connection identity.
pub fn same_source(previous: Option<(&str,&str,&str)>, next: (&str,&str,&str))->bool{
    previous==Some(next)
}
#[test]
fn source_requires_same_backend_address_and_password(){
    let prior=Some(("a","http://localhost:1234","one"));
    assert!(same_source(prior,prior.unwrap()));
    assert!(!same_source(None,prior.unwrap()));
    for other in [("b","http://localhost:1234","one"),("a","http://localhost:1235","one"),("a","http://localhost:1234","two")]{
        assert!(!same_source(prior,other));
    }
}
