// Curve control points and Sankey relaxation adapted from Apache ECharts 6.1.0
// (Apache-2.0). See THIRD_PARTY_NOTICES.md.
use std::collections::HashMap;
pub fn endpoint(get: impl Fn(&str) -> Option<String>, scheme: &str, host: String, port: String) -> (String, String, String, bool) {
    if let Some(host) = get("hostname") {
        (get("protocol").filter(|s|!s.is_empty()).unwrap_or_else(||"http".into()), host, get("port").unwrap_or_else(||"9090".into()), false)
    } else {
        (scheme.into(), host, if port.is_empty() {
            if scheme=="https"{"443"}else{"80"}.into()
        } else{port}, true)
    }
}

pub fn dimension(s: &str) -> bool {
    if s=="0"{return true}
    let Some(v) = ["rem", "em", "px", "%"].iter().find_map(|k|s.strip_suffix(k)) else{return false};
    let (a, b) = v.split_once('.').unwrap_or(("", v));
    !b.is_empty() && a.bytes().chain(b.bytes()).all(|c|c.is_ascii_digit())
}

pub fn brightness(data: &[u8]) -> &'static str {
    let (mut total, mut count) = (0., 0.);
    for p in data.chunks_exact(4) {
        let a = p[3] as f64;
        total+=(0.299*p[0] as f64+0.587*p[1] as f64+0.114*p[2] as f64)*a;
        count+=a
    }
    if total<count*140.{"dark"}else{"light"}
}

#[derive(Default)]
pub struct Clock{pub elapsed:f64,pub start:Option<f64>}

impl Clock {
    pub fn pause(&mut self, now: f64) {
        if let Some(t) = self.start.take(){self.elapsed+=now-t}
    }
    pub fn at(&self, now: f64) -> f64 {
        self.elapsed+self.start.map_or(0., |t|now-t)
    }
}

pub fn ticks(max: f64, side: bool, bottom: f64) -> (Vec<f64>, f64) {
    let x = max/if side{3.}else{2.};
    let e = 10f64.powf(x.log10().floor());
    let f = x/e;
    let step = e*if f<1.5{1.}else if f<2.5{2.}else if f<4.{3.}else if f<7.{5.}else{10.};
    let mut ticks = vec![];
    let mut t = step;
    while t<=max {
        ticks.push(t);
        t+=step
    }
    let min: f64 = if side{12.}else{0.};
    if (max-ticks.last().copied().unwrap_or(0.))/max*(bottom-min)>=9.{ticks.push(max)}
    let top = min.max(bottom-(bottom-4.5)*max/ticks.last().copied().unwrap_or(max));
    (ticks, top)
}

pub fn handles(a: [f64;2], p: [f64;2], b: [f64;2]) -> ([f64;2], [f64;2], bool) {
    let dist = |q: [f64;2]|(p[0]-q[0]).hypot(p[1]-q[1]);
    let (l, r) = (dist(a), dist(b));
    let(mut pre, mut next) = (p, p);
    if l>0. && r>0. {
        for i in 0..2 {
            let v = p[i];
            let out = (v+(b[i]-a[i])*0.5*r/(r+l)).clamp(v.min(b[i]), v.max(b[i]));
            pre[i] = (v-(out-v)*l/r).clamp(a[i].min(v), a[i].max(v));
            next[i] = v+(v-pre[i])*r/l
        }
    }
    (pre, next, l*l>=0.5)
}

#[derive(Default)]
pub struct Node {
    pub name: String, pub layer: usize, pub links: [Vec<usize>;2], depth: usize, value: f64, pub x: f64, pub y: f64, pub h: f64
}

impl Node {
    pub fn mid(&self) -> f64{self.y+self.h/2.}
}

#[derive(Default)]
pub struct Edge {
    pub ends: [usize;2], pub count: usize, value: f64, pub y: [f64;2], pub thick: f64
}

#[derive(Default)]
pub struct Graph {
    pub nodes: Vec<Node>, pub edges: Vec<Edge>, pub cols: Vec<Vec<usize>>, pub dx: f64, pub order: Vec<usize>
}

fn separate(nodes: &mut [Node], cols: &mut [Vec<usize>], height: f64, gap: f64) {
    for col in cols {
        col.sort_by(|&a, &b|nodes[a].y.total_cmp(&nodes[b].y));
        let mut end = 0f64;
        for &i in col.iter() {
            let n = &mut nodes[i];
            n.y = n.y.max(end);
            end = n.y+n.h+gap
        }
        if end-gap>height {
            end = height;
            for &i in col.iter().rev() {
                let n = &mut nodes[i];
                n.y = n.y.min(end-n.h);
                end = n.y-gap
            }
        }
    }
}

// links[0] contains incoming edge indices, links[1] outgoing.
// Edge ends and y coordinates are stored in source, destination order.
pub fn layout(rows: &[[String;4]], w: f64, h: f64, cmp: impl Fn(&str, &str) -> std::cmp::Ordering) -> Graph {
    let mut g = Graph::default();
    let Graph{nodes,edges,cols,dx,order} = &mut g;
    let(mut ids, mut counts) = (HashMap::new(), HashMap::new());
    for row in rows {
        let mut prev = None;
        for (layer, name) in row.iter().enumerate() {
            if layer==2 && name==&row[3]{continue}
            let i = *ids.entry((layer, name)).or_insert_with(|| {
                nodes.push(Node {
                    layer, name: name.clone(), ..Default::default()
                });
                nodes.len()-1
            });
            if let Some(a) = prev {
                let ends = [a, i];
                let j = *counts.entry(ends).or_insert_with(|| {
                    nodes[a].links[1].push(edges.len());
                    nodes[i].links[0].push(edges.len());
                    edges.push(Edge{ends,..Default::default()});
                    edges.len()-1
                });
                edges[j].count+=1
            }
            prev = Some(i)
        }
    }
    if nodes.is_empty(){return g}
    order.extend(0..nodes.len());
    order.sort_by(|&a, &b|nodes[a].layer.cmp(&nodes[b].layer).then_with(||cmp(&nodes[a].name, &nodes[b].name)));
    for e in edges.iter_mut(){e.value=10.*((e.count+1) as f64).log10()}
    let sum = |v: &[usize]|v.iter().map(|&j|edges[j].value).sum::<f64>();
    for &i in order.iter() {
        let d = nodes[i].links[0].iter().map(|&j|nodes[edges[j].ends[0]].depth+1).max().unwrap_or(0);
        let n = &mut nodes[i];
        n.depth = d;
        n.value = sum(&n.links[0]).max(sum(&n.links[1]));
        if d>=cols.len(){cols.resize_with(d+1,Vec::new)}cols[d].push(i);
    }
    let height = h*0.9;
    let gap = cols.iter().map(|c|height*0.75/c.len() as f64).fold(4., f64::min);
    let scale = cols.iter().map(|c|(height-gap*(c.len()-1) as f64)/c.iter().map(|&i|nodes[i].value).sum::<f64>()).fold(f64::INFINITY, f64::min);
    *dx = (w*0.75-15.)/(cols.len()-1) as f64;
    for c in cols.iter() {
        for (j, &i) in c.iter().enumerate() {
            let n = &mut nodes[i];
            n.y = j as f64;
            n.h = n.value*scale;
            n.x = 0.05*w+n.depth as f64* *dx
        }
    }
    separate(nodes, cols, height, gap);
    // Preserve the original alternating passes and stable collision order.
    let mut alpha = 1.;
    for _ in 0..32 {
        alpha*=0.99;
        for side in [1, 0] {
            for c in 0..cols.len() {
                for &i in &cols[if side==1{cols.len()-1-c}else{c}] {
                    let links = &nodes[i].links[side];
                    if links.is_empty(){continue}
                    let center = links.iter().map(|&j| {
                        let e = &edges[j];
                        e.value*nodes[e.ends[side]].mid()
                    }).sum::<f64>()/sum(links);
                    nodes[i].y+=alpha*(center-nodes[i].mid());
                }
            }
            separate(nodes, cols, height, gap)
        }
    }
    for n in nodes.iter_mut(){n.y+=h*0.05}
    for i in 0..nodes.len() {
        for side in 0..2 {
            let mut links = std::mem::take(&mut nodes[i].links[side]);
            let y = |j: usize|nodes[edges[j].ends[side]].y;
            links.sort_by(|&a, &b|y(a).total_cmp(&y(b)));
            let mut pos = nodes[i].y;
            for &j in &links {
                let e = &mut edges[j];
                e.y[1-side] = pos;
                e.thick = (e.value*scale).max(1.);
                pos+=e.value*scale
            }
            nodes[i].links[side] = links;
        }
    }
    g
}

#[test]
fn login_defaults() {
    assert_eq!(endpoint(|_|None, "https", "h".into(), "".into()), ("https".into(), "h".into(), "443".into(), true));
    assert_eq!(endpoint(|k|(k=="hostname").then(||"remote".into()), "https", "".into(), "".into()), ("http".into(), "remote".into(), "9090".into(), false));
    assert_eq!(endpoint(|_|Some("".into()), "http", "".into(), "".into()).2, "");
}

#[test]
fn wall_and_sizes() {
    assert_eq!(brightness(&[0, 0, 0, 0, 255, 255, 255, 1]), "light");
    assert_eq!(brightness(&[139, 139, 139, 255]), "dark");
    for s in [".2rem", "12px", "0", "3.5%"]{assert!(dimension(s))}
    for s in ["-1px", "0.", "1.em", "1..2rem", "url(x)"]{assert!(!dimension(s))}
}

#[test]
fn active_time() {
    let mut c = Clock::default();
    c.start = Some(5.);
    c.pause(50.);
    c.pause(100.);
    assert_eq!(c.at(999.), 45.);
    c.start = Some(1000.);
    assert_eq!(c.at(1010.), 55.)
}

#[test]
fn curves() {
    assert_eq!(ticks(60000., false, 100.).0, [30000., 60000.]);
    assert_eq!(handles([0., 0.], [1., 1.], [2., 0.]), ([0.5, 1.], [1.5, 1.], true));
    assert!(!handles([0.;2], [0.;2], [1.;2]).2)
}

#[test]
fn flow() {
    let a = ["A", "R", "X", "X"].map(String::from);
    let b = ["B", "R", "Y", "X"].map(String::from);
    let g = layout(&[a.clone(), a, b], 500., 300., str::cmp);
    assert_eq!(g.cols.len(), 4);
    assert_eq!(g.edges.len(), 5);
    assert_eq!(g.edges[0].count, 2);
    for c in &g.cols {
        let mut end = 15.-1e-6;
        for &i in c {
            let n = &g.nodes[i];
            assert!(n.y>=end);
            end = n.y+n.h;
            assert!(end<=285.000001)
        }
    }
}
